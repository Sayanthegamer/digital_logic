use super::simulator::Simulator;
use super::types::CompiledClock;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_PROBE_SAMPLES: usize = 512;

#[derive(Debug, Clone)]
pub struct SimSnapshot {
    pub states: Vec<u8>,
    pub sim_tick_counter: u64,
    pub propagation_error: Option<String>,
    pub probe_history: Vec<(u64, Vec<u8>)>,
    pub sleeping_domains: Vec<bool>,
}

pub enum SimCommand {
    ReplaceSimulator {
        simulator: Box<Simulator>,
        clocks: Vec<CompiledClock>,
        probes: Vec<usize>,
    },
    SetPlaying(bool),
    SetTicksPerFrame(usize),
    StepOnce,
    SetInput {
        gate_idx: usize,
        value: bool,
    },
    SetClockPeriod {
        visual_id: usize,
        period: usize,
    },
    SetProbes(Vec<usize>),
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
        let mut sim_tick_counter = 0u64;
        let mut propagation_error: Option<String> = None;

        let publish = |sim: &Simulator,
                       tick: u64,
                       err: &Option<String>,
                       probe_ring: &VecDeque<(u64, Vec<u8>)>| {
            let snap = Arc::new(SimSnapshot {
                states: sim.nodes.states.clone(),
                sim_tick_counter: tick,
                propagation_error: err.clone(),
                probe_history: probe_ring.iter().cloned().collect(),
                sleeping_domains: sim.sleep_domains.iter().map(|d| d.is_sleeping).collect(),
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
            let cmd_opt = if is_playing {
                match cmd_rx.try_recv() {
                    Ok(c) => Some(c),
                    Err(mpsc::TryRecvError::Empty) => None,
                    Err(mpsc::TryRecvError::Disconnected) => break,
                }
            } else {
                match cmd_rx.recv() {
                    Ok(c) => Some(c),
                    Err(_) => break,
                }
            };

            let mut dirty_publish = false;
            if let Some(cmd) = cmd_opt {
                match cmd {
                    SimCommand::Shutdown => break,
                    SimCommand::ReplaceSimulator {
                        simulator,
                        clocks: new_clocks,
                        probes: new_probes,
                    } => {
                        sim = *simulator;
                        clocks = new_clocks;
                        probes = new_probes;
                        probe_ring.clear();
                        propagation_error = None;
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        dirty_publish = true;
                    }
                    SimCommand::SetPlaying(play) => {
                        is_playing = play;
                    }
                    SimCommand::SetTicksPerFrame(t) => {
                        ticks_per_frame = t.max(1);
                    }
                    SimCommand::SetProbes(new_probes) => {
                        probes = new_probes;
                        probe_ring.clear();
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        dirty_publish = true;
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
                            match sim.propagate_events(100) {
                                Ok(_) => propagation_error = None,
                                Err(e) => propagation_error = Some(e),
                            }
                            sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                            dirty_publish = true;
                        }
                    }
                    SimCommand::StepOnce => {
                        sim_tick_counter = sim_tick_counter.wrapping_add(1);
                        for clock in &mut clocks {
                            clock.counter += 1;
                            let half_period = (clock.period / 2).max(1);
                            if clock.counter >= half_period {
                                clock.counter = 0;
                                let cur = sim.get_state(clock.gate_idx);
                                sim.set_input(clock.gate_idx, !cur);
                            }
                        }
                        match sim.propagate_events(100) {
                            Ok(_) => propagation_error = None,
                            Err(e) => propagation_error = Some(e),
                        }
                        sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                        dirty_publish = true;
                    }
                }
            }

            if is_playing {
                let batch_start = Instant::now();
                let mut remaining = ticks_per_frame;
                let mut ran_any = false;

                while remaining > 0 {
                    // Next-Clock-Edge Skipping when settled and clocks are active
                    if !sim.has_pending_events() && !clocks.is_empty() {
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

                    sim_tick_counter = sim_tick_counter.wrapping_add(1);
                    for clock in &mut clocks {
                        clock.counter += 1;
                        let half_period = (clock.period / 2).max(1);
                        if clock.counter >= half_period {
                            clock.counter = 0;
                            if sim.nodes.contains(clock.gate_idx) {
                                let cur = sim.get_state(clock.gate_idx);
                                sim.set_input(clock.gate_idx, !cur);
                            }
                        }
                    }

                    match sim.propagate_events(100) {
                        Ok(_) => propagation_error = None,
                        Err(e) => {
                            propagation_error = Some(e);
                            is_playing = false;
                            break;
                        }
                    }
                    sample_probes(&sim, sim_tick_counter, &probes, &mut probe_ring);
                    ran_any = true;
                    remaining -= 1;

                    if batch_start.elapsed() >= Duration::from_millis(8) {
                        break;
                    }
                }

                if ran_any {
                    dirty_publish = true;
                }
                if !sim.has_pending_events() && clocks.is_empty() {
                    // Settled combinational circuit with no clocks: idle cleanly without spinning
                    thread::sleep(Duration::from_millis(8));
                } else {
                    thread::sleep(Duration::from_millis(2));
                }
            }

            if dirty_publish {
                publish(&sim, sim_tick_counter, &propagation_error, &probe_ring);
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
