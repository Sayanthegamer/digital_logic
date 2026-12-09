use super::debugger::{Breakpoint, DebugStopEvent, DebuggerState};
use super::peripherals::{DisplayFrame, MemoryWindow, PeripheralKind};
use super::simulator::Simulator;
use super::turbo::{ExecutionMode, TurboEngine, TurboStatus};
use super::types::CompiledClock;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_PROBE_SAMPLES: usize = 512;
const SNAPSHOT_PUBLISH_INTERVAL: Duration = Duration::from_millis(16);

#[derive(Debug, Clone)]
pub struct SimSnapshot {
    pub states: Vec<u8>,
    pub sim_tick_counter: u64,
    pub propagation_error: Option<String>,
    pub probe_history: Vec<(u64, Vec<u8>)>,
    pub sleeping_domains: Vec<bool>,
    pub display_frames: HashMap<usize, Arc<DisplayFrame>>,
    pub uart_logs: HashMap<usize, String>,
    pub peripheral_last_addrs: HashMap<usize, Option<usize>>,
    pub keyboard_masks: HashMap<usize, u16>,
    pub memory_window: Option<Arc<MemoryWindow>>,
    pub turbo_status: TurboStatus,
    pub debug_stop: Option<DebugStopEvent>,
}

pub enum SimCommand {
    ReplaceSimulator {
        simulator: Box<Simulator>,
        clocks: Vec<CompiledClock>,
        probes: Vec<usize>,
    },
    ReplaceSimulatorPreserving {
        simulator: Box<Simulator>,
        clocks: Vec<CompiledClock>,
        probes: Vec<usize>,
    },
    SetPlaying(bool),
    SetTicksPerFrame(usize),
    SetSpeedLimit(Option<u32>),
    StepOnce,
    StepN(usize),
    StepClockEdge,
    RunUntilBreak {
        max_ticks: usize,
    },
    SetBreakpoints(Vec<Breakpoint>),
    ClearDebugStop,
    SetExecutionMode(ExecutionMode),
    SetInput {
        gate_idx: usize,
        value: bool,
    },
    SetClockPeriod {
        visual_id: usize,
        period: usize,
    },
    SetProbes(Vec<usize>),
    WriteMemory {
        comp_id: usize,
        offset: usize,
        words: Vec<u32>,
    },
    SetKeyboardMask {
        comp_id: usize,
        mask: u16,
    },
    ClearDisplay {
        comp_id: usize,
    },
    ClearUart {
        comp_id: usize,
    },
    ReadMemoryWindow {
        comp_id: usize,
        start: usize,
        len: usize,
    },
    Shutdown,
}

pub struct SimulationWorker {
    cmd_tx: mpsc::Sender<SimCommand>,
    snapshot: Arc<Mutex<Option<Arc<SimSnapshot>>>>,
    handle: Option<JoinHandle<()>>,
}

impl SimulationWorker {
    pub fn spawn(egui_ctx: Option<egui::Context>) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<SimCommand>();
        let snapshot = Arc::new(Mutex::new(None));
        let snap_clone = Arc::clone(&snapshot);

        let handle = thread::Builder::new()
            .name("logic_sim_worker".to_string())
            .spawn(move || {
                Self::worker_loop(cmd_rx, snap_clone, egui_ctx);
            })
            .expect("Failed to spawn simulation worker thread");

        Self {
            cmd_tx,
            snapshot,
            handle: Some(handle),
        }
    }

    pub fn send(&self, cmd: SimCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub fn latest_snapshot(&self) -> Option<Arc<SimSnapshot>> {
        self.snapshot.lock().ok().and_then(|g| g.clone())
    }

    pub fn shutdown(mut self) {
        let _ = self.cmd_tx.send(SimCommand::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }

    fn sync_peripheral_caches(
        sim: &mut Simulator,
        display_frames: &mut HashMap<usize, Arc<DisplayFrame>>,
        uart_logs: &mut HashMap<usize, String>,
        last_addrs: &mut HashMap<usize, Option<usize>>,
        keyboard_masks: &mut HashMap<usize, u16>,
    ) {
        let mut active_displays = HashSet::new();
        let mut active_uarts = HashSet::new();
        last_addrs.clear();
        keyboard_masks.clear();

        for p in &mut sim.peripherals {
            let comp_id = p.visual_id;
            match &mut p.kind {
                PeripheralKind::Rom { last_addr, .. } | PeripheralKind::Ram { last_addr, .. } => {
                    last_addrs.insert(comp_id, *last_addr);
                }
                PeripheralKind::Display {
                    width,
                    height,
                    pixels,
                    dirty,
                    generation,
                    ..
                } => {
                    active_displays.insert(comp_id);
                    if *dirty || !display_frames.contains_key(&comp_id) {
                        display_frames.insert(
                            comp_id,
                            Arc::new(DisplayFrame {
                                width: *width,
                                height: *height,
                                pixels: (**pixels).clone(),
                                generation: *generation,
                            }),
                        );
                        *dirty = false;
                    }
                }
                PeripheralKind::Keyboard { key_mask } => {
                    keyboard_masks.insert(comp_id, *key_mask);
                }
                PeripheralKind::UartTx { buffer, dirty } => {
                    active_uarts.insert(comp_id);
                    if *dirty || !uart_logs.contains_key(&comp_id) {
                        let bytes: Vec<u8> = buffer.iter().copied().collect();
                        let text = String::from_utf8_lossy(&bytes).into_owned();
                        uart_logs.insert(comp_id, text);
                        *dirty = false;
                    }
                }
            }
        }

        display_frames.retain(|id, _| active_displays.contains(id));
        uart_logs.retain(|id, _| active_uarts.contains(id));
    }

    #[inline]
    fn propagate_with_mode(sim: &mut Simulator, turbo: &TurboEngine) -> Result<usize, String> {
        if turbo.status().active_mode == ExecutionMode::Standard {
            sim.propagate_events(100)
        } else {
            turbo.propagate(sim, 256)
        }
    }

    fn advance_one_tick(
        sim: &mut Simulator,
        clocks: &mut [CompiledClock],
        turbo: &TurboEngine,
        sim_tick_counter: &mut u64,
    ) -> Result<bool, String> {
        *sim_tick_counter = sim_tick_counter.wrapping_add(1);
        let mut any_rising_edge = false;
        for clock in clocks.iter_mut() {
            clock.counter += 1;
            let half_period = (clock.period / 2).max(1);
            if clock.counter >= half_period {
                clock.counter = 0;
                if sim.nodes.contains(clock.gate_idx) {
                    let cur = sim.get_state(clock.gate_idx);
                    if !cur {
                        any_rising_edge = true;
                    }
                    if turbo.status().active_mode == ExecutionMode::Standard {
                        sim.set_input(clock.gate_idx, !cur);
                    } else {
                        // Direct state write in Turbo mode avoids event_queue + BitSet churn on every half-tick.
                        sim.nodes.states[clock.gate_idx] = if !cur { 0b10 } else { 0b01 };
                    }
                }
            }
        }
        Self::propagate_with_mode(sim, turbo)?;
        Ok(any_rising_edge)
    }

    fn worker_loop(
        cmd_rx: mpsc::Receiver<SimCommand>,
        snapshot_slot: Arc<Mutex<Option<Arc<SimSnapshot>>>>,
        egui_ctx: Option<egui::Context>,
    ) {
        let mut sim = Simulator::new();
        let mut clocks: Vec<CompiledClock> = Vec::new();
        let mut probes: Vec<usize> = Vec::new();
        let mut probe_ring: VecDeque<(u64, Vec<u8>)> = VecDeque::with_capacity(MAX_PROBE_SAMPLES);
        let mut is_playing = false;
        let mut ticks_per_frame = 1usize;
        let mut target_speed_limit_hz: Option<u32> = None;
        let mut next_paced_tick = Instant::now();
        let mut sim_tick_counter = 0u64;
        let mut propagation_error: Option<String> = None;

        let mut requested_mode = ExecutionMode::Standard;
        let mut turbo = TurboEngine::default();
        let mut debugger = DebuggerState::new();

        let mut cached_display_frames: HashMap<usize, Arc<DisplayFrame>> = HashMap::new();
        let mut cached_uart_logs: HashMap<usize, String> = HashMap::new();
        let mut cached_last_addrs: HashMap<usize, Option<usize>> = HashMap::new();
        let mut cached_keyboard_masks: HashMap<usize, u16> = HashMap::new();
        let mut cached_memory_window: Option<Arc<MemoryWindow>> = None;
        let mut last_publish = Instant::now() - SNAPSHOT_PUBLISH_INTERVAL;

        #[allow(clippy::too_many_arguments)]
        let publish = |sim: &mut Simulator,
                       tick: u64,
                       err: &Option<String>,
                       probe_ring: &VecDeque<(u64, Vec<u8>)>,
                       frames: &mut HashMap<usize, Arc<DisplayFrame>>,
                       uarts: &mut HashMap<usize, String>,
                       last_addrs: &mut HashMap<usize, Option<usize>>,
                       key_masks: &mut HashMap<usize, u16>,
                       mem_win: &Option<Arc<MemoryWindow>>,
                       turbo_status: &TurboStatus,
                       debug_stop: &Option<DebugStopEvent>| {
            Self::sync_peripheral_caches(sim, frames, uarts, last_addrs, key_masks);
            let snap = Arc::new(SimSnapshot {
                states: sim.nodes.states.clone(),
                sim_tick_counter: tick,
                propagation_error: err.clone(),
                probe_history: probe_ring.iter().cloned().collect(),
                sleeping_domains: sim.sleep_domains.iter().map(|d| d.is_sleeping).collect(),
                display_frames: frames.clone(),
                uart_logs: uarts.clone(),
                peripheral_last_addrs: last_addrs.clone(),
                keyboard_masks: key_masks.clone(),
                memory_window: mem_win.clone(),
                turbo_status: turbo_status.clone(),
                debug_stop: debug_stop.clone(),
            });
            if let Ok(mut guard) = snapshot_slot.lock() {
                *guard = Some(snap);
            }
            if let Some(ref ctx) = egui_ctx {
                ctx.request_repaint();
            }
        };

        let sample_probes =
            |sim: &Simulator, tick: u64, probes: &[usize], ring: &mut VecDeque<(u64, Vec<u8>)>| {
                if probes.is_empty() {
                    return;
                }
                let sample: Vec<u8> = probes.iter().map(|&g| sim.get_raw_state(g)).collect();
                if ring.len() >= MAX_PROBE_SAMPLES {
                    ring.pop_front();
                }
                ring.push_back((tick, sample));
            };

        loop {
            let idle_while_playing = !sim.has_pending_events() && clocks.is_empty();
            let first_cmd = if !is_playing || idle_while_playing {
                match cmd_rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => break,
                }
            } else if !sim.has_pending_events()
                && target_speed_limit_hz.is_some()
                && Instant::now() < next_paced_tick
            {
                let wait = next_paced_tick.saturating_duration_since(Instant::now());
                match cmd_rx.recv_timeout(wait) {
                    Ok(c) => Some(c),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            } else {
                match cmd_rx.try_recv() {
                    Ok(c) => Some(c),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            };

            let mut immediate_publish = false;
            let mut pending_cmds = Vec::new();
            if let Some(c) = first_cmd {
                pending_cmds.push(c);
                while let Ok(more) = cmd_rx.try_recv() {
                    pending_cmds.push(more);
                }
            }

            let mut should_exit = false;
            for cmd in pending_cmds {
                match cmd {
                    SimCommand::Shutdown => {
                        should_exit = true;
                        break;
                    }
                    SimCommand::ReplaceSimulator {
                        simulator,
                        clocks: new_clocks,
                        probes: new_probes,
                    } => {
                        sim = *simulator;
                        clocks = new_clocks;
                        probes = new_probes;
                        sim_tick_counter = 0;
                        probe_ring.clear();
                        cached_display_frames.clear();
                        cached_uart_logs.clear();
                        cached_memory_window = None;
                        propagation_error = None;
                        debugger.last_stop = None;
                        if requested_mode != ExecutionMode::Standard {
                            sim.truncate_sleep_domains(0);
                        }
                        turbo = TurboEngine::compile_from_simulator(&sim, requested_mode);
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        immediate_publish = true;
                    }
                    SimCommand::ReplaceSimulatorPreserving {
                        simulator,
                        clocks: new_clocks,
                        probes: new_probes,
                    } => {
                        let mut old_peripherals = std::mem::take(&mut sim.peripherals);
                        sim = *simulator;
                        let mut restored_kb = Vec::new();
                        for (p_idx, new_p) in sim.peripherals.iter_mut().enumerate() {
                            if let Some(old_p) = old_peripherals
                                .iter_mut()
                                .find(|op| op.visual_id == new_p.visual_id)
                                && new_p.is_compatible_for_preserve(old_p)
                            {
                                new_p.preserve_runtime_state_from(old_p);
                                if let Some(mask) = new_p.keyboard_mask() {
                                    restored_kb.push((new_p.visual_id, mask, p_idx));
                                }
                            }
                        }
                        for (vis_id, mask, _) in restored_kb {
                            sim.set_keyboard_mask(vis_id, mask);
                        }
                        if sim.has_pending_events() {
                            let _ = sim.propagate_events(100);
                        }
                        clocks = new_clocks;
                        probes = new_probes;
                        probe_ring.clear();
                        cached_display_frames.clear();
                        cached_uart_logs.clear();
                        cached_memory_window = None;
                        propagation_error = None;
                        turbo = TurboEngine::compile_from_simulator(&sim, requested_mode);
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        immediate_publish = true;
                    }
                    SimCommand::SetPlaying(play) => {
                        is_playing = play;
                        if play {
                            debugger.last_stop = None;
                            next_paced_tick = Instant::now();
                        } else {
                            immediate_publish = true;
                        }
                    }
                    SimCommand::SetTicksPerFrame(t) => {
                        ticks_per_frame = t.max(1);
                    }
                    SimCommand::SetSpeedLimit(limit) => {
                        target_speed_limit_hz = limit;
                        next_paced_tick = Instant::now();
                    }
                    SimCommand::SetExecutionMode(mode) => {
                        requested_mode = mode;
                        if requested_mode != ExecutionMode::Standard {
                            sim.truncate_sleep_domains(0);
                        }
                        turbo = TurboEngine::compile_from_simulator(&sim, requested_mode);
                        immediate_publish = true;
                    }
                    SimCommand::SetBreakpoints(bps) => {
                        debugger.breakpoints = bps;
                        immediate_publish = true;
                    }
                    SimCommand::ClearDebugStop => {
                        debugger.last_stop = None;
                        immediate_publish = true;
                    }
                    SimCommand::SetProbes(new_probes) => {
                        probes = new_probes;
                        probe_ring.clear();
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        immediate_publish = true;
                    }
                    SimCommand::SetClockPeriod { visual_id, period } => {
                        if let Some(c) = clocks.iter_mut().find(|c| c.visual_id == Some(visual_id))
                        {
                            c.period = period.max(2);
                        }
                    }
                    SimCommand::SetInput { gate_idx, value } => {
                        if sim.nodes.contains(gate_idx) {
                            sim.set_input(gate_idx, value);
                            match Self::propagate_with_mode(&mut sim, &turbo) {
                                Ok(_) => propagation_error = None,
                                Err(e) => propagation_error = Some(e),
                            }
                            sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                            immediate_publish = true;
                        }
                    }
                    SimCommand::StepOnce => {
                        debugger.last_stop = None;
                        match Self::advance_one_tick(
                            &mut sim,
                            &mut clocks,
                            &turbo,
                            &mut sim_tick_counter,
                        ) {
                            Ok(_) => propagation_error = None,
                            Err(e) => propagation_error = Some(e),
                        }
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        immediate_publish = true;
                    }
                    SimCommand::StepN(count) => {
                        debugger.last_stop = None;
                        is_playing = false;
                        for _ in 0..count.max(1) {
                            match Self::advance_one_tick(
                                &mut sim,
                                &mut clocks,
                                &turbo,
                                &mut sim_tick_counter,
                            ) {
                                Ok(_) => propagation_error = None,
                                Err(e) => {
                                    propagation_error = Some(e);
                                    break;
                                }
                            }
                            if debugger.has_enabled_breakpoints()
                                && debugger.check_breakpoints(&sim, sim_tick_counter).is_some()
                            {
                                break;
                            }
                        }
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        immediate_publish = true;
                    }
                    SimCommand::StepClockEdge => {
                        debugger.last_stop = None;
                        is_playing = false;
                        let max_search = if clocks.is_empty() { 1 } else { 4096 };
                        for _ in 0..max_search {
                            match Self::advance_one_tick(
                                &mut sim,
                                &mut clocks,
                                &turbo,
                                &mut sim_tick_counter,
                            ) {
                                Ok(rising) => {
                                    propagation_error = None;
                                    if rising {
                                        break;
                                    }
                                }
                                Err(e) => {
                                    propagation_error = Some(e);
                                    break;
                                }
                            }
                        }
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        immediate_publish = true;
                    }
                    SimCommand::RunUntilBreak { max_ticks } => {
                        debugger.last_stop = None;
                        is_playing = false;
                        for _ in 0..max_ticks.max(1) {
                            match Self::advance_one_tick(
                                &mut sim,
                                &mut clocks,
                                &turbo,
                                &mut sim_tick_counter,
                            ) {
                                Ok(_) => propagation_error = None,
                                Err(e) => {
                                    propagation_error = Some(e);
                                    break;
                                }
                            }
                            if debugger.has_enabled_breakpoints()
                                && debugger.check_breakpoints(&sim, sim_tick_counter).is_some()
                            {
                                break;
                            }
                            if clocks.is_empty() && !sim.has_pending_events() {
                                break;
                            }
                        }
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        immediate_publish = true;
                    }
                    SimCommand::WriteMemory {
                        comp_id,
                        offset,
                        words,
                    } => {
                        sim.write_peripheral_memory(comp_id, offset, &words);
                        if sim.has_pending_events() {
                            match Self::propagate_with_mode(&mut sim, &turbo) {
                                Ok(_) => propagation_error = None,
                                Err(e) => propagation_error = Some(e),
                            }
                        }
                        immediate_publish = true;
                    }
                    SimCommand::SetKeyboardMask { comp_id, mask } => {
                        sim.set_keyboard_mask(comp_id, mask);
                        if sim.has_pending_events() {
                            match Self::propagate_with_mode(&mut sim, &turbo) {
                                Ok(_) => propagation_error = None,
                                Err(e) => propagation_error = Some(e),
                            }
                        }
                        immediate_publish = true;
                    }
                    SimCommand::ClearDisplay { comp_id } => {
                        sim.clear_display(comp_id);
                        immediate_publish = true;
                    }
                    SimCommand::ClearUart { comp_id } => {
                        sim.clear_uart(comp_id);
                        immediate_publish = true;
                    }
                    SimCommand::ReadMemoryWindow {
                        comp_id,
                        start,
                        len,
                    } => {
                        cached_memory_window =
                            sim.read_memory_window(comp_id, start, len).map(Arc::new);
                        immediate_publish = true;
                    }
                }
            }
            if should_exit {
                break;
            }

            let mut ran_any = false;
            if is_playing && (sim.has_pending_events() || !clocks.is_empty()) {
                let now = Instant::now();
                let paced_due = match target_speed_limit_hz {
                    Some(hz) if !sim.has_pending_events() => {
                        if now < next_paced_tick {
                            0
                        } else if hz < 60 {
                            next_paced_tick =
                                now + Duration::from_secs_f64(1.0 / (hz.max(1) as f64));
                            1
                        } else {
                            next_paced_tick = now + SNAPSHOT_PUBLISH_INTERVAL;
                            ((hz as f64) / 60.0).round().max(1.0) as usize
                        }
                    }
                    _ => ticks_per_frame.max(1),
                };

                let batch_start = now;
                let mut remaining = paced_due;
                let mut batch_ticks = 0usize;
                let check_bps = debugger.has_enabled_breakpoints();

                while remaining > 0 {
                    // Next-Clock-Edge Skipping when settled and clocks are active (disabled if tick breakpoints active)
                    if !check_bps && !sim.has_pending_events() && !clocks.is_empty() {
                        let min_to_edge = clocks
                            .iter()
                            .map(|c| {
                                let half = (c.period / 2).max(1);
                                half.saturating_sub(c.counter).max(1)
                            })
                            .min()
                            .unwrap_or(1);
                        let skip = min_to_edge.min(remaining);
                        if skip > 1 {
                            sim_tick_counter = sim_tick_counter.wrapping_add((skip - 1) as u64);
                            for c in &mut clocks {
                                c.counter += skip - 1;
                            }
                            remaining -= skip - 1;
                        }
                    }

                    match Self::advance_one_tick(
                        &mut sim,
                        &mut clocks,
                        &turbo,
                        &mut sim_tick_counter,
                    ) {
                        Ok(_) => propagation_error = None,
                        Err(e) => {
                            propagation_error = Some(e);
                            is_playing = false;
                            immediate_publish = true;
                            break;
                        }
                    }
                    sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                    ran_any = true;
                    remaining -= 1;

                    if check_bps && debugger.check_breakpoints(&sim, sim_tick_counter).is_some() {
                        is_playing = false;
                        immediate_publish = true;
                        break;
                    }

                    if clocks.is_empty() && !sim.has_pending_events() {
                        break;
                    }
                    batch_ticks += 1;
                    // Check wall-clock budget every 256 ticks instead of every tick (avoids 32k+ clock_gettime syscalls/frame)
                    // and use 14ms of the 16ms frame budget so 128x128 @ 30+ FPS runs smoothly in the GUI.
                    if (batch_ticks & 255) == 0
                        && batch_start.elapsed() >= Duration::from_millis(14)
                    {
                        break;
                    }
                }
            }

            let throttled_due = ran_any && last_publish.elapsed() >= SNAPSHOT_PUBLISH_INTERVAL;
            if immediate_publish || throttled_due {
                publish(
                    &mut sim,
                    sim_tick_counter,
                    &propagation_error,
                    &probe_ring,
                    &mut cached_display_frames,
                    &mut cached_uart_logs,
                    &mut cached_last_addrs,
                    &mut cached_keyboard_masks,
                    &cached_memory_window,
                    turbo.status(),
                    &debugger.last_stop,
                );
                last_publish = Instant::now();
            }
        }
    }
}

impl Drop for SimulationWorker {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(SimCommand::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}
