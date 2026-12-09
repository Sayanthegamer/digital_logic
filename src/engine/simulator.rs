use super::peripherals::{
    MemoryWindow, PeripheralConfig, PeripheralDevice, PeripheralKind, RGBA_BLACK, UART_RING_CAP,
    decode_pixel_color, read_bits_from_gates,
};
use super::sleep::SleepDomain;
use super::storage::{NO_SOURCE, SoAGateStorage};
use super::types::*;
use fixedbitset::FixedBitSet;
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone)]
pub struct Simulator {
    pub nodes: SoAGateStorage,
    pub event_queue: Vec<Vec<usize>>,
    pub dynamic_threshold: usize,
    pub sleep_domains: Vec<SleepDomain>,
    pub sleeping_gates: FixedBitSet,
    /// O(1) bitset marking gates that act as `control_gate` for at least one `SleepDomain`.
    pub sleep_control_gates: FixedBitSet,
    /// Attached motherboard peripherals (ROM, RAM, Display, Keyboard, UART) coupled via boundary gates.
    pub peripherals: Vec<PeripheralDevice>,
    /// O(1) bitset marking `GateType::Output` sink gates belonging to a `PeripheralDevice`.
    pub peripheral_trigger_gates: FixedBitSet,
    /// Maps boundary input gate index -> index into `self.peripherals`.
    pub gate_to_peripheral: HashMap<usize, usize>,
    /// Reusable scratch buffers to eliminate per-tick heap allocations in `propagate_events`.
    scratch_queue: Vec<usize>,
    scratch_updates: Vec<(usize, u8)>,
    scratch_par_updates: Vec<Option<(usize, u8)>>,
    scratch_next_enqueues: Vec<usize>,
    scratch_dep_buf: Vec<usize>,
    scratch_dirty_peripherals: Vec<usize>,
    scratch_dirty_peripheral_set: FixedBitSet,
}

impl Default for Simulator {
    fn default() -> Self {
        Self::new()
    }
}

impl Simulator {
    pub fn new() -> Self {
        Self {
            nodes: SoAGateStorage::new(),
            event_queue: Vec::new(),
            dynamic_threshold: crate::engine::profiler::detect_parallel_crossover_threshold(),
            sleep_domains: Vec::new(),
            sleeping_gates: FixedBitSet::new(),
            sleep_control_gates: FixedBitSet::new(),
            peripherals: Vec::new(),
            peripheral_trigger_gates: FixedBitSet::new(),
            gate_to_peripheral: HashMap::new(),
            scratch_queue: Vec::new(),
            scratch_updates: Vec::new(),
            scratch_par_updates: Vec::new(),
            scratch_next_enqueues: Vec::new(),
            scratch_dep_buf: Vec::new(),
            scratch_dirty_peripherals: Vec::new(),
            scratch_dirty_peripheral_set: FixedBitSet::new(),
        }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
        self.event_queue.clear();
        self.sleep_domains.clear();
        self.sleeping_gates.clear();
        self.sleep_control_gates.clear();
        self.peripherals.clear();
        self.peripheral_trigger_gates.clear();
        self.gate_to_peripheral.clear();
        self.scratch_queue.clear();
        self.scratch_updates.clear();
        self.scratch_par_updates.clear();
        self.scratch_next_enqueues.clear();
        self.scratch_dep_buf.clear();
        self.scratch_dirty_peripherals.clear();
        self.scratch_dirty_peripheral_set.clear();
    }

    #[inline]
    pub fn has_pending_events(&self) -> bool {
        self.event_queue.iter().any(|q| !q.is_empty())
    }

    pub fn set_single_threaded(&mut self, single: bool) {
        if single {
            self.dynamic_threshold = usize::MAX;
        } else {
            self.dynamic_threshold = crate::engine::profiler::detect_parallel_crossover_threshold();
        }
    }

    pub fn register_sleep_domain(&mut self, mut domain: SleepDomain) {
        if domain.control_gate >= self.sleep_control_gates.len() {
            self.sleep_control_gates
                .grow((domain.control_gate + 64).max(self.sleep_control_gates.len() * 2));
        }
        self.sleep_control_gates.insert(domain.control_gate);

        if domain.control_gate < self.nodes.states.len() {
            let ctrl_val = self.nodes.states[domain.control_gate];
            if domain.should_sleep(ctrl_val) {
                domain.hibernate(self);
            }
        }
        self.sleep_domains.push(domain);
    }

    pub fn is_domain_sleeping(&self, domain_id: usize) -> bool {
        self.sleep_domains
            .iter()
            .find(|d| d.id == domain_id)
            .map(|d| d.is_sleeping)
            .unwrap_or(false)
    }

    /// Adds a gate of a specific type to the simulator.
    /// Inputs are initially set to None (floating).
    /// Returns the unique index of the added gate.
    pub fn add_gate(&mut self, gate_type: GateType) -> usize {
        // 0b00 = Floating, 0b01 = Low, 0b10 = High, 0b11 = Contention
        let initial_state = match gate_type {
            GateType::Nand => 0b10,
            GateType::Input | GateType::Output => 0b01,
            GateType::TriStateBuffer | GateType::BusResolver | GateType::Lut => 0b00,
        };

        let index = self.nodes.insert(gate_type, initial_state);
        self.nodes.in_queue.set(index, true);

        if self.event_queue.is_empty() {
            self.event_queue.push(Vec::new());
        }
        self.event_queue[0].push(index);

        index
    }

    pub fn add_lut_gate(&mut self, num_inputs: u8, table: Arc<Vec<u8>>) -> usize {
        let index = self.nodes.insert_lut(0b00, num_inputs, table);
        self.nodes.in_queue.set(index, true);
        if self.event_queue.is_empty() {
            self.event_queue.push(Vec::new());
        }
        self.event_queue[0].push(index);
        index
    }

    /// Removes a gate and automatically disconnects all dependents and sources
    pub fn remove_gate(&mut self, gate_idx: usize) {
        if !self.nodes.contains(gate_idx) {
            return;
        }

        // 1. Tell all dependents to forget about us without heap allocation
        self.scratch_dep_buf.clear();
        self.nodes.for_each_dependent(gate_idx, |dep| {
            self.scratch_dep_buf.push(dep);
        });
        for i in 0..self.scratch_dep_buf.len() {
            let dep_idx = self.scratch_dep_buf[i];
            let mut needs_enqueue = false;
            if self.nodes.contains(dep_idx) {
                if self.nodes.gate_types[dep_idx] == GateType::Lut
                    && let Some(b_idx) = self.nodes.gate_to_lut.get(dep_idx).copied()
                    && b_idx != NO_SOURCE
                    && let Some(binding) = self.nodes.lut_bindings.get_mut(b_idx as usize)
                {
                    for p in 0..binding.num_inputs as usize {
                        if binding.inputs[p] == gate_idx as u32 {
                            binding.inputs[p] = NO_SOURCE;
                            needs_enqueue = true;
                        }
                    }
                }
                if self.nodes.sources[dep_idx][0] == gate_idx as u32 {
                    self.nodes.sources[dep_idx][0] = NO_SOURCE;
                    needs_enqueue = true;
                }
                if self.nodes.sources[dep_idx][1] == gate_idx as u32 {
                    self.nodes.sources[dep_idx][1] = NO_SOURCE;
                    needs_enqueue = true;
                }
            }
            if needs_enqueue {
                self.enqueue(dep_idx);
            }
        }

        // 2. Tell our sources to stop tracking us as a dependent
        if self.nodes.gate_types[gate_idx] == GateType::Lut {
            for port in 0..6u8 {
                self.nodes.disconnect_input(gate_idx, port);
            }
        } else {
            self.nodes.disconnect_input(gate_idx, 0);
            self.nodes.disconnect_input(gate_idx, 1);
        }

        self.nodes.remove(gate_idx);
    }

    /// Connects the output of source_idx to target_idx on the specified port.
    /// port is 0 for input_a_source, 1 for input_b_source (0..6 for Lut gates).
    pub fn connect(&mut self, source_idx: usize, target_idx: usize, port: u8) {
        self.nodes.connect(source_idx, target_idx, port);
        // Queue the target gate because its connection just changed
        self.enqueue(target_idx);
    }

    /// Disconnects the specified input port of `target_idx` and enqueues `target_idx` if it changed.
    pub fn disconnect_input(&mut self, target_idx: usize, port: u8) {
        if self.nodes.disconnect_input(target_idx, port) {
            self.enqueue(target_idx);
        }
    }

    /// Wakes and removes any sleep domains at or above `keep_len`, rebuilding `sleep_control_gates`.
    pub fn truncate_sleep_domains(&mut self, keep_len: usize) {
        if self.sleep_domains.len() <= keep_len {
            return;
        }
        for d_idx in keep_len..self.sleep_domains.len() {
            if self.sleep_domains[d_idx].is_sleeping {
                let mut d = std::mem::take(&mut self.sleep_domains[d_idx]);
                d.wake(self);
                self.sleep_domains[d_idx] = d;
            }
        }
        self.sleep_domains.truncate(keep_len);
        self.rebuild_sleep_control_gates();
    }

    /// Wakes and removes any sleep domains referencing gates in `removed_gates`.
    pub fn remove_sleep_domains_for_gates(
        &mut self,
        removed_gates: &std::collections::HashSet<usize>,
    ) {
        if self.sleep_domains.is_empty() || removed_gates.is_empty() {
            return;
        }
        let mut keep = Vec::with_capacity(self.sleep_domains.len());
        let mut domains = std::mem::take(&mut self.sleep_domains);
        for mut domain in domains.drain(..) {
            let touches = removed_gates.contains(&domain.control_gate)
                || domain.gates.iter().any(|g| removed_gates.contains(g))
                || domain
                    .latch_indices
                    .iter()
                    .any(|g| removed_gates.contains(g));
            if touches {
                if domain.is_sleeping {
                    domain.wake(self);
                }
            } else {
                keep.push(domain);
            }
        }
        for (idx, d) in keep.iter_mut().enumerate() {
            d.id = idx;
        }
        self.sleep_domains = keep;
        self.rebuild_sleep_control_gates();
    }

    fn rebuild_sleep_control_gates(&mut self) {
        self.sleep_control_gates.clear();
        for domain in &self.sleep_domains {
            if domain.control_gate >= self.sleep_control_gates.len() {
                self.sleep_control_gates.grow(domain.control_gate + 64);
            }
            self.sleep_control_gates.insert(domain.control_gate);
        }
    }

    /// Sets the value of an Input gate.
    /// If the state changes, enqueues all dependents for evaluation without heap allocation.
    pub fn set_input(&mut self, gate_idx: usize, value: bool) {
        self.set_input_raw(gate_idx, if value { 0b10 } else { 0b01 });
    }

    /// Sets the raw 4-state signal (`0b00` Floating, `0b01` Low, `0b10` High, `0b11` Contention)
    /// of an Input gate, enabling tri-state peripheral outputs (e.g. ROM/RAM Hi-Z when `OE != 1`).
    pub fn set_input_raw(&mut self, gate_idx: usize, new_state: u8) {
        assert!(
            self.nodes.contains(gate_idx),
            "Gate index out of bounds: {}",
            gate_idx
        );
        assert!(
            self.nodes.gate_types[gate_idx] == GateType::Input,
            "Cannot set input on a non-Input gate: {:?}",
            self.nodes.gate_types[gate_idx]
        );
        assert!(new_state <= 0b11, "Invalid 4-state signal: {}", new_state);

        if self.nodes.states[gate_idx] != new_state {
            self.nodes.states[gate_idx] = new_state;

            // Trigger sleep domain state transitions if this gate controls a domain
            self.sync_sleep_domains_for_control_gate(gate_idx, new_state);

            self.enqueue_dependents(gate_idx);
        }
    }

    /// Allocates boundary sink (`GateType::Output`) and driver (`GateType::Input`) gates
    /// for a peripheral device and registers its O(1) trigger bitset entries.
    pub fn register_peripheral(&mut self, visual_id: usize, cfg: &PeripheralConfig) -> usize {
        let cfg = cfg.sanitized();
        let (in_count, out_count) = cfg.port_counts();
        let mut input_gates = Vec::with_capacity(in_count);
        for _ in 0..in_count {
            input_gates.push(self.add_gate(GateType::Output));
        }
        let mut output_gates = Vec::with_capacity(out_count);
        let init_out_state = match cfg {
            PeripheralConfig::Rom { .. } | PeripheralConfig::Ram { .. } => 0b00,
            _ => 0b01,
        };
        for _ in 0..out_count {
            let g = self.add_gate(GateType::Input);
            self.nodes.states[g] = init_out_state;
            output_gates.push(g);
        }

        let p_idx = self.peripherals.len();
        for &g in &input_gates {
            if g >= self.peripheral_trigger_gates.len() {
                self.peripheral_trigger_gates
                    .grow((g + 64).max(self.peripheral_trigger_gates.len() * 2));
            }
            self.peripheral_trigger_gates.insert(g);
            self.gate_to_peripheral.insert(g, p_idx);
        }

        self.peripherals.push(PeripheralDevice::from_config(
            visual_id,
            &cfg,
            input_gates,
            output_gates,
        ));
        p_idx
    }

    pub fn rebuild_peripheral_trigger_gates(&mut self) {
        self.peripheral_trigger_gates.clear();
        self.gate_to_peripheral.clear();
        for (p_idx, p) in self.peripherals.iter().enumerate() {
            for &g in &p.input_gates {
                if g >= self.peripheral_trigger_gates.len() {
                    self.peripheral_trigger_gates
                        .grow((g + 64).max(self.peripheral_trigger_gates.len() * 2));
                }
                self.peripheral_trigger_gates.insert(g);
                self.gate_to_peripheral.insert(g, p_idx);
            }
        }
    }

    pub fn find_peripheral(&self, comp_id: usize) -> Option<&PeripheralDevice> {
        self.peripherals.iter().find(|p| p.visual_id == comp_id)
    }

    pub fn find_peripheral_mut(&mut self, comp_id: usize) -> Option<&mut PeripheralDevice> {
        self.peripherals.iter_mut().find(|p| p.visual_id == comp_id)
    }

    pub fn remove_peripheral(&mut self, comp_id: usize) -> Option<PeripheralDevice> {
        let pos = self
            .peripherals
            .iter()
            .position(|p| p.visual_id == comp_id)?;
        let removed = self.peripherals.remove(pos);
        self.rebuild_peripheral_trigger_gates();
        Some(removed)
    }

    pub fn write_peripheral_memory(&mut self, comp_id: usize, offset: usize, words: &[u32]) {
        if let Some(p_idx) = self.peripherals.iter().position(|p| p.visual_id == comp_id) {
            self.peripherals[p_idx].write_memory(offset, words);
            if let PeripheralKind::Rom { last_addr, .. } | PeripheralKind::Ram { last_addr, .. } =
                &mut self.peripherals[p_idx].kind
            {
                *last_addr = None;
            }
            self.evaluate_peripheral_combinational(p_idx);
        }
    }

    pub fn set_keyboard_mask(&mut self, comp_id: usize, mask: u16) {
        if let Some(p_idx) = self.peripherals.iter().position(|p| p.visual_id == comp_id) {
            if let PeripheralKind::Keyboard { ref mut key_mask } = self.peripherals[p_idx].kind {
                *key_mask = mask;
            }
            self.evaluate_peripheral(p_idx);
        }
    }

    pub fn clear_display(&mut self, comp_id: usize) {
        if let Some(p) = self.find_peripheral_mut(comp_id)
            && matches!(p.kind, PeripheralKind::Display { .. })
        {
            p.clear_memory();
        }
    }

    pub fn clear_uart(&mut self, comp_id: usize) {
        if let Some(p) = self.find_peripheral_mut(comp_id)
            && matches!(p.kind, PeripheralKind::UartTx { .. })
        {
            p.clear_memory();
        }
    }

    pub fn read_memory_window(
        &self,
        comp_id: usize,
        start: usize,
        len: usize,
    ) -> Option<MemoryWindow> {
        self.find_peripheral(comp_id)
            .and_then(|p| p.read_memory_window(start, len))
    }

    /// Evaluates combinational read outputs (ROM / RAM / Keyboard) without triggering rising-edge writes.
    fn evaluate_peripheral_combinational(&mut self, p_idx: usize) {
        let mut updates = [(0usize, 0u8); 32];
        let mut update_count = 0usize;

        {
            let states = &self.nodes.states;
            let p = &mut self.peripherals[p_idx];
            match &mut p.kind {
                PeripheralKind::Rom {
                    addr_bits,
                    data_bits,
                    memory,
                    last_addr,
                } => {
                    let ab = *addr_bits as usize;
                    let db = (*data_bits as usize).min(p.output_gates.len()).min(32);
                    let oe = p
                        .input_gates
                        .get(ab)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);
                    if oe == 0b10 {
                        let mask = (1usize << *addr_bits) - 1;
                        let addr =
                            read_bits_from_gates(states, &p.input_gates[..ab]) as usize & mask;
                        *last_addr = Some(addr);
                        let word = memory.get(addr).copied().unwrap_or(0);
                        for (b, &out_g) in p.output_gates[..db].iter().enumerate() {
                            updates[update_count] =
                                (out_g, if ((word >> b) & 1) != 0 { 0b10 } else { 0b01 });
                            update_count += 1;
                        }
                    } else {
                        for &out_g in &p.output_gates[..db] {
                            updates[update_count] = (out_g, 0b00);
                            update_count += 1;
                        }
                    }
                }
                PeripheralKind::Ram {
                    addr_bits,
                    data_bits,
                    memory,
                    last_addr,
                } => {
                    let ab = *addr_bits as usize;
                    let db = (*data_bits as usize).min(p.output_gates.len()).min(32);
                    let oe = p
                        .input_gates
                        .get(ab + *data_bits as usize + 1)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);
                    if oe == 0b10 {
                        let mask = (1usize << *addr_bits) - 1;
                        let addr =
                            read_bits_from_gates(states, &p.input_gates[..ab]) as usize & mask;
                        *last_addr = Some(addr);
                        let word = memory.get(addr).copied().unwrap_or(0);
                        for (b, &out_g) in p.output_gates[..db].iter().enumerate() {
                            updates[update_count] =
                                (out_g, if ((word >> b) & 1) != 0 { 0b10 } else { 0b01 });
                            update_count += 1;
                        }
                    } else {
                        for &out_g in &p.output_gates[..db] {
                            updates[update_count] = (out_g, 0b00);
                            update_count += 1;
                        }
                    }
                }
                PeripheralKind::Keyboard { key_mask } => {
                    let n = p.output_gates.len().min(16);
                    for (b, &out_g) in p.output_gates[..n].iter().enumerate() {
                        updates[update_count] = (
                            out_g,
                            if ((*key_mask >> b) & 1) != 0 {
                                0b10
                            } else {
                                0b01
                            },
                        );
                        update_count += 1;
                    }
                }
                PeripheralKind::Display { .. } | PeripheralKind::UartTx { .. } => {}
            }
        }

        for &(g, st) in &updates[..update_count] {
            if self.nodes.contains(g) {
                self.set_input_raw(g, st);
            }
        }
    }

    pub fn evaluate_peripheral_public(&mut self, p_idx: usize) {
        if p_idx < self.peripherals.len() {
            self.evaluate_peripheral(p_idx);
        }
    }

    /// Zero-queue peripheral evaluator for Turbo Fast-Path / Cranelift JIT.
    /// Writes peripheral outputs directly to `self.nodes.states` without touching `event_queue`
    /// or `in_queue`, and returns `true` iff any output gate state changed.
    #[inline]
    pub fn evaluate_peripheral_turbo(&mut self, p_idx: usize) -> bool {
        if p_idx >= self.peripherals.len() {
            return false;
        }
        let states = &mut self.nodes.states;
        let p = &mut self.peripherals[p_idx];
        match &mut p.kind {
            PeripheralKind::Rom {
                addr_bits,
                data_bits,
                memory,
                last_addr,
            } => {
                let ab = *addr_bits as usize;
                let db = (*data_bits as usize).min(p.output_gates.len()).min(32);
                let oe = p
                    .input_gates
                    .get(ab)
                    .and_then(|&g| states.get(g).copied())
                    .unwrap_or(0b00);
                let mut changed = false;
                if oe == 0b10 {
                    let mask = (1usize << *addr_bits) - 1;
                    let addr = read_bits_from_gates(states, &p.input_gates[..ab]) as usize & mask;
                    *last_addr = Some(addr);
                    let word = memory.get(addr).copied().unwrap_or(0);
                    for (b, &out_g) in p.output_gates[..db].iter().enumerate() {
                        let target = if ((word >> b) & 1) != 0 { 0b10 } else { 0b01 };
                        if out_g < states.len() && states[out_g] != target {
                            states[out_g] = target;
                            changed = true;
                        }
                    }
                } else {
                    for &out_g in &p.output_gates[..db] {
                        if out_g < states.len() && states[out_g] != 0b00 {
                            states[out_g] = 0b00;
                            changed = true;
                        }
                    }
                }
                changed
            }
            PeripheralKind::Ram {
                addr_bits,
                data_bits,
                memory,
                last_addr,
            } => {
                let ab = *addr_bits as usize;
                let db_raw = *data_bits as usize;
                let db = db_raw.min(p.output_gates.len()).min(32);
                let mask = (1usize << *addr_bits) - 1;
                let addr = read_bits_from_gates(states, &p.input_gates[..ab]) as usize & mask;
                let we = p
                    .input_gates
                    .get(ab + db_raw)
                    .and_then(|&g| states.get(g).copied())
                    .unwrap_or(0b00);
                let oe = p
                    .input_gates
                    .get(ab + db_raw + 1)
                    .and_then(|&g| states.get(g).copied())
                    .unwrap_or(0b00);
                let clk = p
                    .input_gates
                    .get(ab + db_raw + 2)
                    .and_then(|&g| states.get(g).copied())
                    .unwrap_or(0b00);

                let rising_edge = p.prev_clk == 0b01 && clk == 0b10;
                p.prev_clk = clk;

                if rising_edge && we == 0b10 {
                    let din = read_bits_from_gates(states, &p.input_gates[ab..ab + db_raw])
                        & PeripheralConfig::data_mask(*data_bits);
                    if addr < memory.len() {
                        std::sync::Arc::make_mut(memory)[addr] = din;
                    }
                    *last_addr = Some(addr);
                }

                let mut changed = false;
                if oe == 0b10 {
                    if *last_addr == Some(addr)
                        && db > 0
                        && p.output_gates[0] < states.len()
                        && states[p.output_gates[0]] != 0b00
                    {
                        return false;
                    }
                    *last_addr = Some(addr);
                    let word = memory.get(addr).copied().unwrap_or(0);
                    for (b, &out_g) in p.output_gates[..db].iter().enumerate() {
                        let target = if ((word >> b) & 1) != 0 { 0b10 } else { 0b01 };
                        if out_g < states.len() && states[out_g] != target {
                            states[out_g] = target;
                            changed = true;
                        }
                    }
                } else {
                    for &out_g in &p.output_gates[..db] {
                        if out_g < states.len() && states[out_g] != 0b00 {
                            states[out_g] = 0b00;
                            changed = true;
                        }
                    }
                }
                changed
            }
            PeripheralKind::Display {
                width,
                height,
                color_mode,
                pixels,
                dirty,
                generation,
            } => {
                let xb = PeripheralConfig::bits_for_dim(*width) as usize;
                let yb = PeripheralConfig::bits_for_dim(*height) as usize;
                let cb = color_mode.color_bits() as usize;
                let clear = p
                    .input_gates
                    .get(xb + yb + cb + 2)
                    .and_then(|&g| states.get(g).copied())
                    .unwrap_or(0b00);
                let clk = p
                    .input_gates
                    .get(xb + yb + cb + 1)
                    .and_then(|&g| states.get(g).copied())
                    .unwrap_or(0b00);
                let rising_edge = p.prev_clk == 0b01 && clk == 0b10;
                p.prev_clk = clk;

                if clear == 0b10 {
                    if pixels.iter().any(|&px| px != RGBA_BLACK) {
                        std::sync::Arc::make_mut(pixels).fill(RGBA_BLACK);
                        *dirty = true;
                        *generation = generation.wrapping_add(1);
                    }
                } else if rising_edge {
                    let we = p
                        .input_gates
                        .get(xb + yb + cb)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);
                    if we == 0b10 {
                        let x = read_bits_from_gates(states, &p.input_gates[..xb]) as usize;
                        let y = read_bits_from_gates(states, &p.input_gates[xb..xb + yb]) as usize;
                        if x < *width as usize && y < *height as usize {
                            let raw_color =
                                read_bits_from_gates(states, &p.input_gates[xb + yb..xb + yb + cb]);
                            let rgba = decode_pixel_color(raw_color, *color_mode);
                            let idx = y * (*width as usize) + x;
                            if idx < pixels.len() && pixels[idx] != rgba {
                                std::sync::Arc::make_mut(pixels)[idx] = rgba;
                                *dirty = true;
                                *generation = generation.wrapping_add(1);
                            }
                        }
                    }
                }
                false
            }
            PeripheralKind::Keyboard { key_mask } => {
                let n = p.output_gates.len().min(16);
                let mut changed = false;
                for (b, &out_g) in p.output_gates[..n].iter().enumerate() {
                    let target = if ((*key_mask >> b) & 1) != 0 {
                        0b10
                    } else {
                        0b01
                    };
                    if out_g < states.len() && states[out_g] != target {
                        states[out_g] = target;
                        changed = true;
                    }
                }
                changed
            }
            PeripheralKind::UartTx { buffer, dirty } => {
                let clk = p
                    .input_gates
                    .get(8)
                    .and_then(|&g| states.get(g).copied())
                    .unwrap_or(0b00);
                let rising_edge = p.prev_clk == 0b01 && clk == 0b10;
                p.prev_clk = clk;
                if rising_edge {
                    let byte = (read_bits_from_gates(states, &p.input_gates[..8]) & 0xFF) as u8;
                    if buffer.len() >= UART_RING_CAP {
                        buffer.pop_front();
                    }
                    buffer.push_back(byte);
                    *dirty = true;
                }
                false
            }
        }
    }

    fn evaluate_peripheral(&mut self, p_idx: usize) {
        let mut updates = [(0usize, 0u8); 32];
        let mut update_count = 0usize;

        {
            let states = &self.nodes.states;
            let p = &mut self.peripherals[p_idx];
            match &mut p.kind {
                PeripheralKind::Rom {
                    addr_bits,
                    data_bits,
                    memory,
                    last_addr,
                } => {
                    let ab = *addr_bits as usize;
                    let db = (*data_bits as usize).min(p.output_gates.len()).min(32);
                    let oe = p
                        .input_gates
                        .get(ab)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);
                    if oe == 0b10 {
                        let mask = (1usize << *addr_bits) - 1;
                        let addr =
                            read_bits_from_gates(states, &p.input_gates[..ab]) as usize & mask;
                        *last_addr = Some(addr);
                        let word = memory.get(addr).copied().unwrap_or(0);
                        for (b, &out_g) in p.output_gates[..db].iter().enumerate() {
                            updates[update_count] =
                                (out_g, if ((word >> b) & 1) != 0 { 0b10 } else { 0b01 });
                            update_count += 1;
                        }
                    } else {
                        for &out_g in &p.output_gates[..db] {
                            updates[update_count] = (out_g, 0b00);
                            update_count += 1;
                        }
                    }
                }
                PeripheralKind::Ram {
                    addr_bits,
                    data_bits,
                    memory,
                    last_addr,
                } => {
                    let ab = *addr_bits as usize;
                    let db_raw = *data_bits as usize;
                    let db = db_raw.min(p.output_gates.len()).min(32);
                    let mask = (1usize << *addr_bits) - 1;
                    let addr = read_bits_from_gates(states, &p.input_gates[..ab]) as usize & mask;
                    let din = read_bits_from_gates(states, &p.input_gates[ab..ab + db_raw])
                        & PeripheralConfig::data_mask(*data_bits);
                    let we = p
                        .input_gates
                        .get(ab + db_raw)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);
                    let oe = p
                        .input_gates
                        .get(ab + db_raw + 1)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);
                    let clk = p
                        .input_gates
                        .get(ab + db_raw + 2)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);

                    let rising_edge = p.prev_clk == 0b01 && clk == 0b10;
                    p.prev_clk = clk;

                    if rising_edge && we == 0b10 {
                        if addr < memory.len() {
                            std::sync::Arc::make_mut(memory)[addr] = din;
                        }
                        *last_addr = Some(addr);
                    }

                    if oe == 0b10 {
                        *last_addr = Some(addr);
                        let word = memory.get(addr).copied().unwrap_or(0);
                        for (b, &out_g) in p.output_gates[..db].iter().enumerate() {
                            updates[update_count] =
                                (out_g, if ((word >> b) & 1) != 0 { 0b10 } else { 0b01 });
                            update_count += 1;
                        }
                    } else {
                        for &out_g in &p.output_gates[..db] {
                            updates[update_count] = (out_g, 0b00);
                            update_count += 1;
                        }
                    }
                }
                PeripheralKind::Display {
                    width,
                    height,
                    color_mode,
                    pixels,
                    dirty,
                    generation,
                } => {
                    let xb = PeripheralConfig::bits_for_dim(*width) as usize;
                    let yb = PeripheralConfig::bits_for_dim(*height) as usize;
                    let cb = color_mode.color_bits() as usize;
                    let x = read_bits_from_gates(states, &p.input_gates[..xb]) as usize;
                    let y = read_bits_from_gates(states, &p.input_gates[xb..xb + yb]) as usize;
                    let raw_color =
                        read_bits_from_gates(states, &p.input_gates[xb + yb..xb + yb + cb]);
                    let we = p
                        .input_gates
                        .get(xb + yb + cb)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);
                    let clk = p
                        .input_gates
                        .get(xb + yb + cb + 1)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);
                    let clear = p
                        .input_gates
                        .get(xb + yb + cb + 2)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);

                    let rising_edge = p.prev_clk == 0b01 && clk == 0b10;
                    p.prev_clk = clk;

                    if clear == 0b10 {
                        if pixels.iter().any(|&px| px != RGBA_BLACK) {
                            std::sync::Arc::make_mut(pixels).fill(RGBA_BLACK);
                            *dirty = true;
                            *generation = generation.wrapping_add(1);
                        }
                    } else if rising_edge
                        && we == 0b10
                        && x < *width as usize
                        && y < *height as usize
                    {
                        let rgba = decode_pixel_color(raw_color, *color_mode);
                        let idx = y * (*width as usize) + x;
                        if idx < pixels.len() {
                            std::sync::Arc::make_mut(pixels)[idx] = rgba;
                            *dirty = true;
                            *generation = generation.wrapping_add(1);
                        }
                    }
                }
                PeripheralKind::Keyboard { key_mask } => {
                    let n = p.output_gates.len().min(16);
                    for (b, &out_g) in p.output_gates[..n].iter().enumerate() {
                        updates[update_count] = (
                            out_g,
                            if ((*key_mask >> b) & 1) != 0 {
                                0b10
                            } else {
                                0b01
                            },
                        );
                        update_count += 1;
                    }
                }
                PeripheralKind::UartTx { buffer, dirty } => {
                    let clk = p
                        .input_gates
                        .get(8)
                        .and_then(|&g| states.get(g).copied())
                        .unwrap_or(0b00);
                    let rising_edge = p.prev_clk == 0b01 && clk == 0b10;
                    p.prev_clk = clk;
                    if rising_edge {
                        let byte = (read_bits_from_gates(states, &p.input_gates[..8]) & 0xFF) as u8;
                        if buffer.len() >= UART_RING_CAP {
                            buffer.pop_front();
                        }
                        buffer.push_back(byte);
                        *dirty = true;
                    }
                }
            }
        }

        for &(g, st) in &updates[..update_count] {
            if self.nodes.contains(g) {
                self.set_input_raw(g, st);
            }
        }
    }

    pub fn enqueue_internal(&mut self, gate_idx: usize) {
        self.enqueue(gate_idx);
    }

    pub fn enqueue_dependents(&mut self, gate_idx: usize) {
        self.scratch_dep_buf.clear();
        self.nodes.for_each_dependent(gate_idx, |dep| {
            self.scratch_dep_buf.push(dep);
        });
        for i in 0..self.scratch_dep_buf.len() {
            let dep = self.scratch_dep_buf[i];
            self.enqueue(dep);
        }
    }

    #[inline(always)]
    fn enqueue(&mut self, gate_idx: usize) {
        // Gates inside sleeping domains are skipped from scheduling
        if gate_idx < self.sleeping_gates.len() && self.sleeping_gates.contains(gate_idx) {
            return;
        }

        if self.nodes.contains(gate_idx) && !self.nodes.in_queue.contains(gate_idx) {
            self.nodes.in_queue.set(gate_idx, true);
            let depth = self.nodes.depths[gate_idx] as usize;
            if self.event_queue.len() <= depth {
                self.event_queue.resize(depth + 1, Vec::new());
            }
            self.event_queue[depth].push(gate_idx);
        }
    }

    #[inline]
    fn sync_sleep_domains_for_control_gate(&mut self, ctrl_gate_idx: usize, new_state: u8) {
        if ctrl_gate_idx >= self.sleep_control_gates.len()
            || !self.sleep_control_gates.contains(ctrl_gate_idx)
        {
            return;
        }

        for d_idx in 0..self.sleep_domains.len() {
            if self.sleep_domains[d_idx].control_gate == ctrl_gate_idx {
                let should_sleep = self.sleep_domains[d_idx].should_sleep(new_state);
                if should_sleep && !self.sleep_domains[d_idx].is_sleeping {
                    let mut d = std::mem::take(&mut self.sleep_domains[d_idx]);
                    d.hibernate(self);
                    self.sleep_domains[d_idx] = d;
                } else if !should_sleep && self.sleep_domains[d_idx].is_sleeping {
                    let mut d = std::mem::take(&mut self.sleep_domains[d_idx]);
                    d.wake(self);
                    self.sleep_domains[d_idx] = d;
                }
            }
        }
    }

    pub fn calculate_depths(&mut self) {
        let num_nodes = self.nodes.capacity();
        if num_nodes == 0 {
            return;
        }

        let mut index = 0;
        let mut indices = vec![None; num_nodes];
        let mut lowlinks = vec![0; num_nodes];
        let mut on_stack = vec![false; num_nodes];
        let mut stack = Vec::new();
        let mut sccs = Vec::new();

        let mut call_stack = Vec::new();

        for start_node in 0..num_nodes {
            if !self.nodes.contains(start_node) || indices[start_node].is_some() {
                continue;
            }

            call_stack.push((start_node, 0));

            while let Some((v, edge_idx)) = call_stack.pop() {
                if edge_idx == 0 {
                    indices[v] = Some(index);
                    lowlinks[v] = index;
                    index += 1;
                    stack.push(v);
                    on_stack[v] = true;
                }

                let mut returned = false;
                let dependents_len = self.nodes.dependent_count(v);

                let mut current_edge = edge_idx;
                while current_edge < dependents_len {
                    let Some(w) = self.nodes.dependent_at(v, current_edge) else {
                        current_edge += 1;
                        continue;
                    };
                    if !self.nodes.contains(w) {
                        current_edge += 1;
                        continue;
                    }
                    if indices[w].is_none() {
                        call_stack.push((v, current_edge + 1));
                        call_stack.push((w, 0));
                        returned = true;
                        break;
                    } else if on_stack[w] {
                        lowlinks[v] = lowlinks[v].min(indices[w].unwrap());
                    }
                    current_edge += 1;
                }

                if returned {
                    continue;
                }

                if lowlinks[v] == indices[v].unwrap() {
                    let mut scc = Vec::new();
                    loop {
                        let w = stack.pop().unwrap();
                        on_stack[w] = false;
                        scc.push(w);
                        if w == v {
                            break;
                        }
                    }
                    sccs.push(scc);
                }

                if let Some(&(parent, _)) = call_stack.last() {
                    lowlinks[parent] = lowlinks[parent].min(lowlinks[v]);
                }
            }
        }

        sccs.reverse();

        let num_sccs = sccs.len();
        let mut node_to_scc = vec![usize::MAX; num_nodes];
        for (scc_idx, scc) in sccs.iter().enumerate() {
            for &node in scc {
                if node < num_nodes {
                    node_to_scc[node] = scc_idx;
                }
            }
        }

        let mut scc_depth = vec![0; num_sccs];
        for scc_idx in 0..num_sccs {
            let current_depth = scc_depth[scc_idx];
            for &node in &sccs[scc_idx] {
                self.nodes.for_each_dependent(node, |dep| {
                    if dep < num_nodes {
                        let dep_scc = node_to_scc[dep];
                        if dep_scc != usize::MAX && dep_scc != scc_idx {
                            scc_depth[dep_scc] = scc_depth[dep_scc].max(current_depth + 1);
                        }
                    }
                });
            }
        }

        for (scc_idx, scc) in sccs.iter().enumerate() {
            let depth = scc_depth[scc_idx] as u32;
            for &node in scc {
                self.nodes.depths[node] = depth;
            }
        }

        // Re-bucket all currently queued gates into their newly calculated topological depth queues
        let mut queued = Vec::new();
        for q in &mut self.event_queue {
            queued.append(q);
        }
        for idx in queued {
            self.nodes.in_queue.set(idx, false);
            self.enqueue(idx);
        }
    }

    /// Incrementally updates topological depths starting from `dirty_roots` in O(Delta) time
    /// without running a full-graph Tarjan SCC traversal across unrelated SubChips.
    /// Falls back to `calculate_depths()` only if a newly introduced cycle causes excessive relaxation.
    pub fn update_depths_incremental(&mut self, dirty_roots: &[usize]) {
        if dirty_roots.is_empty() {
            return;
        }

        let mut work = std::collections::VecDeque::new();
        let mut in_work = std::collections::HashSet::new();
        for &g in dirty_roots {
            if self.nodes.contains(g) && in_work.insert(g) {
                work.push_back(g);
            }
        }

        let max_relaxations = dirty_roots.len().max(64) * 32;
        let mut relaxations = 0usize;
        let mut touched = Vec::new();

        while let Some(g) = work.pop_front() {
            in_work.remove(&g);
            if !self.nodes.contains(g) {
                continue;
            }

            let mut target_depth = 0u32;
            if self.nodes.gate_types[g] == GateType::Lut {
                if let Some(binding) = self.nodes.lut_binding(g) {
                    for &src in &binding.inputs[..binding.num_inputs as usize] {
                        if src != NO_SOURCE && self.nodes.contains(src as usize) {
                            target_depth = target_depth.max(self.nodes.depths[src as usize] + 1);
                        }
                    }
                }
            } else {
                let src_a = self.nodes.sources[g][0];
                let src_b = self.nodes.sources[g][1];
                if src_a != NO_SOURCE && self.nodes.contains(src_a as usize) {
                    target_depth = target_depth.max(self.nodes.depths[src_a as usize] + 1);
                }
                if src_b != NO_SOURCE && self.nodes.contains(src_b as usize) {
                    target_depth = target_depth.max(self.nodes.depths[src_b as usize] + 1);
                }
            }

            if self.nodes.depths[g] != target_depth {
                self.nodes.depths[g] = target_depth;
                touched.push(g);
                relaxations += 1;
                if relaxations > max_relaxations {
                    self.calculate_depths();
                    return;
                }

                self.nodes.for_each_dependent(g, |dep| {
                    if self.nodes.contains(dep) && in_work.insert(dep) {
                        work.push_back(dep);
                    }
                });
            }
        }

        if touched.is_empty() {
            return;
        }

        // Re-bucket any touched gates currently queued into their updated depth buckets
        let touched_set: std::collections::HashSet<usize> = touched.into_iter().collect();
        let mut requeue = Vec::new();
        for q in &mut self.event_queue {
            let mut i = 0;
            while i < q.len() {
                if touched_set.contains(&q[i]) {
                    let g = q.swap_remove(i);
                    self.nodes.in_queue.set(g, false);
                    requeue.push(g);
                } else {
                    i += 1;
                }
            }
        }
        for g in requeue {
            self.enqueue(g);
        }
    }

    /// Enqueues all active gates and runs event propagation to settle the circuit into stable rest state
    pub fn settle(&mut self) -> Result<usize, String> {
        for idx in 0..self.nodes.capacity() {
            if self.nodes.contains(idx) {
                self.enqueue(idx);
            }
        }
        let mut steps = self.propagate_events(200)?;
        if !self.peripherals.is_empty() {
            for p_idx in 0..self.peripherals.len() {
                self.evaluate_peripheral_combinational(p_idx);
            }
            if self.has_pending_events() {
                steps += self.propagate_events(200)?;
            }
        }
        Ok(steps)
    }

    pub fn defragment_and_sort_by_depth(&mut self) -> Vec<usize> {
        let capacity = self.nodes.capacity();

        let is_already_compact_and_sorted =
            self.nodes.len() == capacity && self.nodes.depths.windows(2).all(|w| w[0] <= w[1]);

        if is_already_compact_and_sorted {
            return (0..capacity).collect();
        }

        let mut old_to_new = vec![usize::MAX; capacity];
        let mut valid_nodes: Vec<usize> = (0..capacity)
            .filter(|&idx| self.nodes.contains(idx))
            .collect();

        valid_nodes.sort_by_key(|&idx| self.nodes.depths[idx]);

        let was_csr = self.nodes.is_csr_frozen();
        let mut new_storage = SoAGateStorage::with_capacity(valid_nodes.len());
        for &old_idx in &valid_nodes {
            let new_idx = if self.nodes.gate_types[old_idx] == GateType::Lut {
                if let Some(binding) = self.nodes.lut_binding(old_idx) {
                    let idx = new_storage.insert_lut(
                        self.nodes.states[old_idx],
                        binding.num_inputs,
                        binding.table.clone(),
                    );
                    new_storage.states[idx] = self.nodes.states[old_idx];
                    idx
                } else {
                    new_storage.insert(GateType::Nand, self.nodes.states[old_idx])
                }
            } else {
                new_storage.insert(self.nodes.gate_types[old_idx], self.nodes.states[old_idx])
            };
            new_storage.depths[new_idx] = self.nodes.depths[old_idx];
            new_storage
                .in_queue
                .set(new_idx, self.nodes.in_queue.contains(old_idx));
            old_to_new[old_idx] = new_idx;
        }

        for (new_idx, &old_idx) in valid_nodes.iter().enumerate() {
            if self.nodes.gate_types[old_idx] == GateType::Lut {
                if let Some(old_binding) = self.nodes.lut_binding(old_idx) {
                    let mut remapped_inputs = [NO_SOURCE; 6];
                    for (dst, &s) in remapped_inputs
                        .iter_mut()
                        .zip(old_binding.inputs.iter())
                        .take(old_binding.num_inputs as usize)
                    {
                        if s != NO_SOURCE && (s as usize) < old_to_new.len() {
                            let r = old_to_new[s as usize];
                            if r != usize::MAX {
                                *dst = r as u32;
                            }
                        }
                    }
                    let b_idx = new_storage.gate_to_lut[new_idx] as usize;
                    new_storage.lut_bindings[b_idx].inputs = remapped_inputs;
                    new_storage.sources[new_idx][0] = remapped_inputs[0];
                    new_storage.sources[new_idx][1] = remapped_inputs[1];
                }
            } else {
                let src_a = self.nodes.sources[old_idx][0];
                let src_b = self.nodes.sources[old_idx][1];

                if src_a != NO_SOURCE && (src_a as usize) < old_to_new.len() {
                    let remapped = old_to_new[src_a as usize];
                    if remapped != usize::MAX {
                        new_storage.sources[new_idx][0] = remapped as u32;
                    }
                }
                if src_b != NO_SOURCE && (src_b as usize) < old_to_new.len() {
                    let remapped = old_to_new[src_b as usize];
                    if remapped != usize::MAX {
                        new_storage.sources[new_idx][1] = remapped as u32;
                    }
                }
            }

            self.nodes.for_each_dependent(old_idx, |dep| {
                if dep < old_to_new.len() {
                    let remapped = old_to_new[dep];
                    if remapped != usize::MAX {
                        new_storage.dependents[new_idx].push(remapped as u32);
                    }
                }
            });
        }

        if was_csr {
            new_storage.freeze_csr();
        }

        for depth_queue in &mut self.event_queue {
            for idx in depth_queue.iter_mut() {
                if *idx < old_to_new.len() && old_to_new[*idx] != usize::MAX {
                    *idx = old_to_new[*idx];
                }
            }
        }

        // Remap sleep domains and rebuild sleeping_gates + sleep_control_gates bitsets to match new indices
        self.sleeping_gates.clear();
        self.sleep_control_gates.clear();
        for domain in &mut self.sleep_domains {
            if domain.control_gate < old_to_new.len()
                && old_to_new[domain.control_gate] != usize::MAX
            {
                domain.control_gate = old_to_new[domain.control_gate];
            }
            if domain.control_gate >= self.sleep_control_gates.len() {
                self.sleep_control_gates.grow(domain.control_gate + 64);
            }
            self.sleep_control_gates.insert(domain.control_gate);

            for g in &mut domain.gates {
                if *g < old_to_new.len() && old_to_new[*g] != usize::MAX {
                    *g = old_to_new[*g];
                }
                if domain.is_sleeping {
                    if *g >= self.sleeping_gates.len() {
                        self.sleeping_gates.grow(*g + 1);
                    }
                    self.sleeping_gates.insert(*g);
                }
            }
            for latch in &mut domain.latch_indices {
                if *latch < old_to_new.len() && old_to_new[*latch] != usize::MAX {
                    *latch = old_to_new[*latch];
                }
            }
        }

        for p in &mut self.peripherals {
            for g in &mut p.input_gates {
                if *g < old_to_new.len() && old_to_new[*g] != usize::MAX {
                    *g = old_to_new[*g];
                }
            }
            for g in &mut p.output_gates {
                if *g < old_to_new.len() && old_to_new[*g] != usize::MAX {
                    *g = old_to_new[*g];
                }
            }
        }

        self.nodes = new_storage;
        self.rebuild_peripheral_trigger_gates();
        old_to_new
    }

    pub fn propagate_events(&mut self, budget_multiplier: usize) -> Result<usize, String> {
        let mut total_steps = 0;
        let max_steps = self.nodes.capacity().max(1) * budget_multiplier.max(100);

        // Synchronize all sleep domains with current control values
        if !self.sleep_domains.is_empty() {
            for d_idx in 0..self.sleep_domains.len() {
                let ctrl_gate = self.sleep_domains[d_idx].control_gate;
                if ctrl_gate < self.nodes.states.len() {
                    let ctrl_val = self.nodes.states[ctrl_gate];
                    let should_sleep = self.sleep_domains[d_idx].should_sleep(ctrl_val);
                    if should_sleep && !self.sleep_domains[d_idx].is_sleeping {
                        let mut d = std::mem::take(&mut self.sleep_domains[d_idx]);
                        d.hibernate(self);
                        self.sleep_domains[d_idx] = d;
                    } else if !should_sleep && self.sleep_domains[d_idx].is_sleeping {
                        let mut d = std::mem::take(&mut self.sleep_domains[d_idx]);
                        d.wake(self);
                        self.sleep_domains[d_idx] = d;
                    }
                }
            }
        }

        let mut depth = 0;
        while depth < self.event_queue.len() {
            if self.event_queue[depth].is_empty() {
                depth += 1;
                continue;
            }

            // Swap capacity with reusable scratch_queue instead of dropping Vec capacity every tick
            self.scratch_queue.clear();
            std::mem::swap(&mut self.event_queue[depth], &mut self.scratch_queue);

            for &idx in &self.scratch_queue {
                self.nodes.in_queue.set(idx, false);
            }

            let states = &self.nodes.states;
            let gate_types = &self.nodes.gate_types;
            let sources = &self.nodes.sources;
            let allocated = &self.nodes.allocated;
            let gate_to_lut = &self.nodes.gate_to_lut;
            let lut_bindings = &self.nodes.lut_bindings;

            let compute_state = |&idx: &usize| -> Option<(usize, u8)> {
                if idx >= states.len() || !allocated.contains(idx) {
                    return None;
                }

                let curr_state = states[idx];
                let new_state = match gate_types[idx] {
                    GateType::Input => curr_state,
                    GateType::Output => {
                        let src_a = sources[idx][0];
                        if src_a != NO_SOURCE && (src_a as usize) < states.len() {
                            states[src_a as usize]
                        } else {
                            0b00
                        }
                    }
                    GateType::Nand => {
                        let src_a = sources[idx][0];
                        let val_a = if src_a != NO_SOURCE && (src_a as usize) < states.len() {
                            states[src_a as usize]
                        } else {
                            0b00
                        };
                        let src_b = sources[idx][1];
                        let val_b = if src_b != NO_SOURCE && (src_b as usize) < states.len() {
                            states[src_b as usize]
                        } else {
                            0b00
                        };
                        // Dominant Low (0b01) or unconnected Floating (0b00) forces NAND output High (0b10).
                        // If neither input is Low/Floating and either is Contention (0b11), propagate Contention (0b11).
                        if val_a <= 0b01 || val_b <= 0b01 {
                            0b10
                        } else if val_a == 0b11 || val_b == 0b11 {
                            0b11
                        } else {
                            0b01
                        }
                    }
                    GateType::TriStateBuffer => {
                        let src_a = sources[idx][0];
                        let val_a = if src_a != NO_SOURCE && (src_a as usize) < states.len() {
                            states[src_a as usize]
                        } else {
                            0b00
                        };
                        let src_b = sources[idx][1];
                        let val_b = if src_b != NO_SOURCE && (src_b as usize) < states.len() {
                            states[src_b as usize]
                        } else {
                            0b00
                        };
                        if val_b == 0b11 {
                            0b11
                        } else if val_b == 0b10 {
                            if val_a == 0b11 {
                                0b11
                            } else if (val_a & 0b10) != 0 {
                                0b10
                            } else {
                                0b01
                            }
                        } else {
                            0b00
                        }
                    }
                    GateType::BusResolver => {
                        let src_a = sources[idx][0];
                        let val_a = if src_a != NO_SOURCE && (src_a as usize) < states.len() {
                            states[src_a as usize]
                        } else {
                            0b00
                        };
                        let src_b = sources[idx][1];
                        let val_b = if src_b != NO_SOURCE && (src_b as usize) < states.len() {
                            states[src_b as usize]
                        } else {
                            0b00
                        };
                        val_a | val_b
                    }
                    GateType::Lut => {
                        let b_idx = gate_to_lut[idx] as usize;
                        let binding = &lut_bindings[b_idx];
                        let mut key = 0usize;
                        for &src in &binding.inputs[..binding.num_inputs as usize] {
                            let val = if src != NO_SOURCE && (src as usize) < states.len() {
                                states[src as usize]
                            } else {
                                0b00
                            };
                            key = (key << 2) | ((val & 0b11) as usize);
                        }
                        binding.table.get(key).copied().unwrap_or(0b00)
                    }
                };

                if new_state != curr_state {
                    Some((idx, new_state))
                } else {
                    None
                }
            };

            self.scratch_updates.clear();
            let batch_len = self.scratch_queue.len();
            if batch_len >= self.dynamic_threshold {
                self.scratch_par_updates.resize(batch_len, None);
                let queue_slice = &self.scratch_queue;
                self.scratch_par_updates
                    .par_iter_mut()
                    .enumerate()
                    .for_each(|(i, slot)| {
                        *slot = compute_state(&queue_slice[i]);
                    });
                self.scratch_updates
                    .extend(self.scratch_par_updates.iter().flatten().copied());
            } else {
                self.scratch_updates
                    .extend(self.scratch_queue.iter().filter_map(compute_state));
            }

            // Return allocated capacity back to event_queue[depth] if it is still empty
            if self.event_queue[depth].is_empty() {
                self.scratch_queue.clear();
                std::mem::swap(&mut self.event_queue[depth], &mut self.scratch_queue);
            }

            self.scratch_next_enqueues.clear();
            self.scratch_dirty_peripherals.clear();
            self.scratch_dirty_peripheral_set.clear();
            for i in 0..self.scratch_updates.len() {
                let (idx, new_state) = self.scratch_updates[i];
                self.nodes.states[idx] = new_state;
                self.scratch_next_enqueues.push(idx);

                // O(1)-filtered sleep domain check
                self.sync_sleep_domains_for_control_gate(idx, new_state);

                // O(1)-filtered peripheral boundary trigger check
                if idx < self.peripheral_trigger_gates.len()
                    && self.peripheral_trigger_gates.contains(idx)
                    && let Some(&p_idx) = self.gate_to_peripheral.get(&idx)
                {
                    if p_idx >= self.scratch_dirty_peripheral_set.len() {
                        self.scratch_dirty_peripheral_set.grow(p_idx + 16);
                    }
                    if !self.scratch_dirty_peripheral_set.contains(p_idx) {
                        self.scratch_dirty_peripheral_set.insert(p_idx);
                        self.scratch_dirty_peripherals.push(p_idx);
                    }
                }
            }

            total_steps += batch_len;
            if total_steps >= max_steps {
                // Cleanly drain queues and reset in_queue flags so subsequent steps aren't wedged
                for q in &mut self.event_queue {
                    q.clear();
                }
                self.nodes.in_queue.clear();
                return Err(format!(
                    "Oscillation detected: exceeded max_steps limit of {}",
                    max_steps
                ));
            }

            // Enqueue all dependents without cloning
            for i in 0..self.scratch_next_enqueues.len() {
                let idx = self.scratch_next_enqueues[i];
                self.enqueue_dependents(idx);
            }

            // Evaluate any peripherals whose boundary input gates changed during this depth pass
            if !self.scratch_dirty_peripherals.is_empty() {
                let dirty_len = self.scratch_dirty_peripherals.len();
                for i in 0..dirty_len {
                    let p_idx = self.scratch_dirty_peripherals[i];
                    self.evaluate_peripheral(p_idx);
                }
            }

            if self.event_queue[depth].is_empty() {
                depth += 1;
            }

            if depth >= self.event_queue.len()
                && let Some(first_non_empty) = self.event_queue.iter().position(|q| !q.is_empty())
            {
                depth = first_non_empty;
            }
        }

        Ok(total_steps)
    }

    pub fn get_raw_state(&self, gate_idx: usize) -> u8 {
        if self.nodes.contains(gate_idx) {
            self.nodes.states[gate_idx]
        } else {
            0b00
        }
    }

    pub fn get_state(&self, gate_idx: usize) -> bool {
        if self.nodes.contains(gate_idx) {
            self.nodes.states[gate_idx] == 0b10
        } else {
            false
        }
    }
}
