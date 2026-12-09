use crate::editor::math::Vec2;
use crate::editor::state::{CanvasSnapshot, EditingTarget};
use crate::engine::{
    ChipBlueprint, CompiledClock, Component, ComponentType, Connection, GateType, OutputSource,
    Simulator, SourcePort, TargetPort,
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum CanvasNode {
    CompInput { comp_id: usize, port_idx: usize },
    CompOutput { comp_id: usize, port_idx: usize },
}

use super::Editor;
use super::types::*;

impl Editor {
    /// Reads the latest 4-state signal for `gate_idx` from the background worker snapshot if active,
    /// falling back to the direct `Simulator` state for synchronous tests.
    #[inline]
    pub fn read_gate_raw_state(&self, gate_idx: usize) -> u8 {
        if let Some(ref snap) = self.engine.latest_snapshot
            && let Some(&val) = snap.states.get(gate_idx)
        {
            return val;
        }
        self.engine.simulator.get_raw_state(gate_idx)
    }

    #[inline]
    pub fn read_gate_state(&self, gate_idx: usize) -> bool {
        self.read_gate_raw_state(gate_idx) == 0b10
    }

    pub fn set_input_and_sync(&mut self, gate_idx: usize, value: bool) {
        self.engine.simulator.set_input(gate_idx, value);
        if let Some(ref worker) = self.engine.worker {
            worker.send(crate::engine::worker::SimCommand::SetInput { gate_idx, value });
        }
    }

    pub fn get_component_ports_count(&self, comp_type: ComponentType) -> (usize, usize) {
        self.get_component_ports_count_with_width(comp_type, None)
    }

    pub fn get_wire_state(&self, src_comp_id: usize, src_port: usize) -> bool {
        if let Some(&gate_idx) = self
            .engine
            .port_to_sim_gate_map
            .get(&(src_comp_id, src_port))
        {
            self.read_gate_state(gate_idx)
        } else if let Some(&gate_idx) = self.engine.visual_to_sim_map.get(&src_comp_id) {
            self.read_gate_state(gate_idx)
        } else {
            false
        }
    }

    pub fn get_raw_wire_state(&self, src_comp_id: usize, src_port: usize) -> u8 {
        if let Some(&gate_idx) = self
            .engine
            .port_to_sim_gate_map
            .get(&(src_comp_id, src_port))
        {
            self.read_gate_raw_state(gate_idx)
        } else if let Some(&gate_idx) = self.engine.visual_to_sim_map.get(&src_comp_id) {
            self.read_gate_raw_state(gate_idx)
        } else {
            0b00
        }
    }

    pub fn get_component_ports_count_with_width(
        &self,
        comp_type: ComponentType,
        bus_width: Option<usize>,
    ) -> (usize, usize) {
        comp_type.get_port_counts(bus_width, &self.engine.library)
    }

    pub fn get_component_ports_count_full(
        &self,
        comp_type: ComponentType,
        bus_width: Option<usize>,
        peripheral_cfg: Option<&crate::engine::PeripheralConfig>,
    ) -> (usize, usize) {
        comp_type.get_port_counts_with_cfg(bus_width, peripheral_cfg, &self.engine.library)
    }

    pub fn get_component_ports_count_for(&self, comp: &VisualComponent) -> (usize, usize) {
        comp.port_counts(&self.engine.library)
    }

    pub fn get_component_label(&self, comp_type: ComponentType) -> String {
        match comp_type {
            ComponentType::Nand => "NAND".to_string(),
            ComponentType::Input => "IN".to_string(),
            ComponentType::Output => "OUT".to_string(),
            ComponentType::Clock => "CLK".to_string(),
            ComponentType::SevenSegment => "7SEG".to_string(),
            ComponentType::TriStateBuffer => "TRI".to_string(),
            ComponentType::Junction => "".to_string(),
            ComponentType::BusJoiner => "JOIN".to_string(),
            ComponentType::BusSplitter => "SPLIT".to_string(),
            ComponentType::Rom => "ROM".to_string(),
            ComponentType::Ram => "RAM".to_string(),
            ComponentType::Display => "DISPLAY".to_string(),
            ComponentType::Keyboard => "KEYBOARD".to_string(),
            ComponentType::Uart => "UART TX".to_string(),
            ComponentType::SubChip(idx) => self
                .engine
                .library
                .get(idx)
                .map_or("UNKNOWN".to_string(), |bp| bp.name.clone()),
        }
    }

    pub fn update_expanded_connections(&mut self) {
        self.engine.expanded_connections.clear();
        let comp_by_id: std::collections::HashMap<usize, &VisualComponent> =
            self.circuit.components.iter().map(|c| (c.id, c)).collect();

        // Trace any BusJoiner output width that propagates through Junctions
        let mut junction_bus_widths: HashMap<usize, usize> = HashMap::new();
        let mut changed = true;
        while changed {
            changed = false;
            for conn in &self.circuit.connections {
                let src_width = match comp_by_id.get(&conn.src_comp_id) {
                    Some(c) if c.comp_type == ComponentType::BusJoiner && conn.src_port == 0 => {
                        Some(c.bus_width())
                    }
                    Some(c) if c.comp_type == ComponentType::Junction => {
                        junction_bus_widths.get(&c.id).copied()
                    }
                    _ => None,
                };
                if let Some(w) = src_width
                    && let Some(tgt) = comp_by_id.get(&conn.tgt_comp_id)
                    && tgt.comp_type == ComponentType::Junction
                    && !junction_bus_widths.contains_key(&tgt.id)
                {
                    junction_bus_widths.insert(tgt.id, w);
                    changed = true;
                }
            }
        }

        for conn in &self.circuit.connections {
            let src_comp = comp_by_id.get(&conn.src_comp_id);
            let tgt_comp = comp_by_id.get(&conn.tgt_comp_id);

            let src_bus_width = match src_comp {
                Some(c) if c.comp_type == ComponentType::BusJoiner && conn.src_port == 0 => {
                    Some(c.bus_width())
                }
                Some(c) if c.comp_type == ComponentType::Junction => {
                    junction_bus_widths.get(&c.id).copied()
                }
                _ => None,
            };

            let tgt_bus_width = match tgt_comp {
                Some(c) if c.comp_type == ComponentType::BusSplitter && conn.tgt_port == 0 => {
                    Some(c.bus_width())
                }
                Some(c)
                    if c.comp_type == ComponentType::Junction
                        && junction_bus_widths.contains_key(&c.id) =>
                {
                    junction_bus_widths.get(&c.id).copied()
                }
                _ => None,
            };

            if let (Some(w_src), Some(w_tgt)) = (src_bus_width, tgt_bus_width) {
                let w = w_src.min(w_tgt);
                for i in 0..w {
                    self.engine.expanded_connections.push(VisualConnection {
                        src_comp_id: conn.src_comp_id,
                        src_port: i,
                        tgt_comp_id: conn.tgt_comp_id,
                        tgt_port: i,
                    });
                }
            } else {
                self.engine.expanded_connections.push(*conn);
            }
        }
    }

    fn compute_library_fingerprint(&self) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        let mut hasher = DefaultHasher::new();
        self.engine.library.len().hash(&mut hasher);
        for bp in &self.engine.library {
            bp.name.hash(&mut hasher);
            bp.inputs.hash(&mut hasher);
            bp.outputs.hash(&mut hasher);
            crate::editor::global_library::GlobalLibrary::blueprint_hash(bp, &HashMap::new())
                .hash(&mut hasher);
        }
        hasher.finish()
    }

    fn can_compile_incrementally(&self, current_library_hash: u64) -> bool {
        if self.engine.compiled_components.is_empty()
            || self.circuit.components.is_empty()
            || self.engine.compiled_library_hash != current_library_hash
        {
            return false;
        }

        // Every previously compiled component must either still exist with the exact same
        // (comp_type, bus_width, clock_period, peripheral_cfg) or have a bounded deletion dead-slot ratio (< 33%).
        let mut freed_subchip_gates = 0usize;
        for (&old_id, &(old_type, old_bw, old_cp)) in &self.engine.compiled_components {
            if let Some(comp) = self.get_component(old_id) {
                let prev_cfg = self
                    .engine
                    .compiled_peripheral_cfgs
                    .get(&old_id)
                    .and_then(|c| c.as_ref());
                if comp.comp_type != old_type
                    || comp.bus_width != old_bw
                    || comp.clock_period != old_cp
                    || comp.peripheral_cfg.as_ref() != prev_cfg
                {
                    return false;
                }
            } else if matches!(old_type, ComponentType::SubChip(_)) {
                let Some(span) = self.engine.subchip_owned_gates.get(&old_id) else {
                    return false;
                };
                freed_subchip_gates += span.len();
            }
        }
        let cap = self.engine.simulator.nodes.capacity();
        if cap > 0 && (self.engine.simulator.nodes.free_list.len() + freed_subchip_gates) * 3 >= cap
        {
            return false;
        }
        true
    }

    pub fn io_capsule_width(label: &str) -> f32 {
        (label.chars().count() as f32 * 7.5 + 52.0).clamp(70.0, 200.0)
    }

    pub fn compile(&mut self) {
        if !self.ui.suppress_compile_revision_bump {
            self.bump_circuit_revision();
        }
        self.rebuild_comp_map();
        // Fix up sub-chip and named IO dimensions so existing projects get clean non-overlapping geometry
        for i in 0..self.circuit.components.len() {
            let ct = self.circuit.components[i].comp_type;
            if matches!(ct, ComponentType::SubChip(_)) {
                let (w, h) = self.get_component_dimensions(ct);
                self.circuit.components[i].width = w;
                self.circuit.components[i].height = h;
            } else if ct.is_peripheral() {
                if self.circuit.components[i].peripheral_cfg.is_none() {
                    self.circuit.components[i].peripheral_cfg =
                        crate::engine::PeripheralConfig::default_for(ct);
                }
                let (w, h) = self.get_component_dimensions_for(&self.circuit.components[i]);
                self.circuit.components[i].width = w;
                self.circuit.components[i].height = h;
            } else if matches!(ct, ComponentType::Input | ComponentType::Output) {
                let w = Self::io_capsule_width(&self.circuit.components[i].label);
                self.circuit.components[i].width = self.circuit.components[i].width.max(w);
            }
        }

        let current_library_hash = self.compute_library_fingerprint();
        if self.engine.compiled_library_hash != current_library_hash {
            self.engine.template_cache.clear();
            self.engine.raw_template_cache.clear();
        }
        let reset_peripherals = self.engine.peripheral_reset_pending;
        if !reset_peripherals && self.can_compile_incrementally(current_library_hash) {
            self.compile_incremental();
        } else {
            self.compile_full(current_library_hash);
        }
        self.engine.peripheral_reset_pending = false;

        // Refresh pinned probe gate indices after recompile
        for probe in &mut self.engine.pinned_probes {
            if let Some(&g_idx) = self
                .engine
                .port_to_sim_gate_map
                .get(&(probe.src_comp_id, probe.src_port))
            {
                probe.gate_idx = g_idx;
            } else if let Some(&g_idx) = self.engine.visual_to_sim_map.get(&probe.src_comp_id) {
                probe.gate_idx = g_idx;
            }
        }

        // Refresh debugger watchpoint gate indices after recompile (and drop deleted components)
        let mut refreshed_wps = std::mem::take(&mut self.engine.debugger.watchpoints);
        refreshed_wps.retain_mut(|wp| {
            let gates = self.resolve_watchpoint_gates(wp.comp_id);
            if gates.is_empty() {
                false
            } else {
                wp.gates = gates;
                true
            }
        });
        self.engine.debugger.watchpoints = refreshed_wps;

        if let Some(ref worker) = self.engine.worker {
            use crate::engine::worker::SimCommand;
            if reset_peripherals {
                worker.send(SimCommand::ReplaceSimulator {
                    simulator: Box::new(self.engine.simulator.clone()),
                    clocks: self.engine.active_clocks.clone(),
                    probes: self.engine.pinned_probe_gates(),
                });
            } else {
                worker.send(SimCommand::ReplaceSimulatorPreserving {
                    simulator: Box::new(self.engine.simulator.clone()),
                    clocks: self.engine.active_clocks.clone(),
                    probes: self.engine.pinned_probe_gates(),
                });
            }
            self.sync_worker_controls();
        }

        self.recompute_wire_offsets(None);
        self.rebuild_spatial_grid();
    }

    /// O(Δ) Incremental Delta-Compiler: patches only top-level canvas nets and added/removed
    /// components without reallocating or re-sorting any surviving SubChip instances.
    fn compile_incremental(&mut self) {
        // 1. Remove any deleted primitive or SubChip components from the existing Simulator
        let old_ids: Vec<usize> = self.engine.compiled_components.keys().copied().collect();
        let mut removed_subchip_gates = HashSet::new();
        for old_id in old_ids {
            if !self.circuit.comp_map.contains_key(&old_id) {
                self.engine.compiled_components.remove(&old_id);
                self.engine.compiled_peripheral_cfgs.remove(&old_id);
                self.engine.instance_tree.sub_instances.remove(&old_id);
                self.engine
                    .active_clocks
                    .retain(|c| c.visual_id != Some(old_id));
                self.engine
                    .top_level_sleep_info
                    .retain(|info| info.0 != old_id);
                if let Some(removed_p) = self.engine.simulator.remove_peripheral(old_id) {
                    for g in removed_p.input_gates {
                        if self.engine.simulator.nodes.contains(g) {
                            self.engine.simulator.remove_gate(g);
                        }
                    }
                    for g in removed_p.output_gates {
                        if self.engine.simulator.nodes.contains(g) {
                            self.engine.simulator.remove_gate(g);
                        }
                    }
                }
                if let Some(span) = self.engine.subchip_owned_gates.remove(&old_id) {
                    span.for_each(|g| {
                        removed_subchip_gates.insert(g);
                    });
                }
                if let Some(sim_idx) = self.engine.visual_to_sim_map.remove(&old_id)
                    && self.engine.simulator.nodes.contains(sim_idx)
                {
                    self.engine.simulator.remove_gate(sim_idx);
                }
                if let Some((inputs, _)) = self.engine.component_ports.remove(&old_id) {
                    for targets in inputs {
                        for (g_idx, _) in targets {
                            if !removed_subchip_gates.contains(&g_idx)
                                && self.engine.simulator.nodes.contains(g_idx)
                            {
                                self.engine.simulator.remove_gate(g_idx);
                            }
                        }
                    }
                }
            }
        }

        // 2. Wake & remove previous top-level canvas sleep domains, deleted SubChip sleep domains,
        // and dynamic BusResolver gates
        self.engine
            .simulator
            .truncate_sleep_domains(self.engine.base_sleep_domains_count);
        if !removed_subchip_gates.is_empty() {
            self.engine
                .simulator
                .remove_sleep_domains_for_gates(&removed_subchip_gates);
            for g_idx in removed_subchip_gates {
                if self.engine.simulator.nodes.contains(g_idx) {
                    self.engine.simulator.remove_gate(g_idx);
                }
            }
            self.engine
                .active_clocks
                .retain(|c| self.engine.simulator.nodes.contains(c.gate_idx));
        }
        for r_idx in self.engine.dynamic_resolvers.drain(..) {
            if self.engine.simulator.nodes.contains(r_idx) {
                self.engine.simulator.remove_gate(r_idx);
            }
        }
        for (inputs, _) in self.engine.component_ports.values() {
            for targets in inputs {
                for &(tgt_g_idx, tgt_port) in targets {
                    self.engine.simulator.disconnect_input(tgt_g_idx, tgt_port);
                }
            }
        }

        // 3. Allocate any newly added components into the existing Simulator
        let mut added_gates: Vec<usize> = Vec::new();
        let components_snapshot = self.circuit.components.clone();
        let inspected_top_id = self.canvas.inspection_path.first().copied();
        let mut template_cache = std::mem::take(&mut self.engine.template_cache);
        let mut raw_template_cache = std::mem::take(&mut self.engine.raw_template_cache);

        for comp in &components_snapshot {
            if !self.engine.compiled_components.contains_key(&comp.id) {
                let mut sim = std::mem::take(&mut self.engine.simulator);
                let mut visual_to_sim_map = std::mem::take(&mut self.engine.visual_to_sim_map);
                let mut component_ports = std::mem::take(&mut self.engine.component_ports);
                let mut instance_tree = std::mem::take(&mut self.engine.instance_tree);
                let mut active_clocks = std::mem::take(&mut self.engine.active_clocks);
                let mut top_level_sleep_info =
                    std::mem::take(&mut self.engine.top_level_sleep_info);
                let mut subchip_owned_gates = std::mem::take(&mut self.engine.subchip_owned_gates);

                let before_len = sim.nodes.capacity();
                self.allocate_single_visual_component(
                    comp,
                    inspected_top_id,
                    &mut sim,
                    &mut visual_to_sim_map,
                    &mut component_ports,
                    &mut instance_tree,
                    &mut active_clocks,
                    &mut top_level_sleep_info,
                    &mut subchip_owned_gates,
                    &mut template_cache,
                    &mut raw_template_cache,
                );
                if let Some(span) = subchip_owned_gates.get(&comp.id) {
                    span.for_each(|g| added_gates.push(g));
                } else {
                    for g in before_len..sim.nodes.capacity() {
                        if sim.nodes.contains(g) {
                            added_gates.push(g);
                        }
                    }
                    if let Some(&g) = visual_to_sim_map.get(&comp.id) {
                        added_gates.push(g);
                    }
                }

                self.engine.simulator = sim;
                self.engine.visual_to_sim_map = visual_to_sim_map;
                self.engine.component_ports = component_ports;
                self.engine.instance_tree = instance_tree;
                self.engine.active_clocks = active_clocks;
                self.engine.top_level_sleep_info = top_level_sleep_info;
                self.engine.subchip_owned_gates = subchip_owned_gates;
                self.engine
                    .compiled_components
                    .insert(comp.id, (comp.comp_type, comp.bus_width, comp.clock_period));
                self.engine
                    .compiled_peripheral_cfgs
                    .insert(comp.id, comp.peripheral_cfg.clone());
            }
        }
        self.engine.template_cache = template_cache;
        self.engine.raw_template_cache = raw_template_cache;
        self.engine.base_sleep_domains_count = self.engine.simulator.sleep_domains.len();

        // 4. Re-wire top-level component inputs and output port map
        self.update_expanded_connections();
        let mut conn_map: HashMap<(usize, usize), Vec<&VisualConnection>> = HashMap::new();
        for conn in &self.engine.expanded_connections {
            conn_map
                .entry((conn.tgt_comp_id, conn.tgt_port))
                .or_default()
                .push(conn);
        }

        let mut sim = std::mem::take(&mut self.engine.simulator);
        let component_ports = std::mem::take(&mut self.engine.component_ports);
        let top_level_sleep_info = std::mem::take(&mut self.engine.top_level_sleep_info);
        let mut dynamic_resolvers = Vec::new();
        let mut net_cache = HashMap::new();

        self.wire_up_component_inputs(
            &mut sim,
            &conn_map,
            &component_ports,
            &mut net_cache,
            &top_level_sleep_info,
            &mut dynamic_resolvers,
        );

        let port_to_sim_gate_map = self.resolve_port_to_sim_gate_map(
            &mut sim,
            &conn_map,
            &component_ports,
            &mut net_cache,
            &mut dynamic_resolvers,
        );

        if !added_gates.is_empty() || !dynamic_resolvers.is_empty() {
            added_gates.extend(dynamic_resolvers.iter().copied());
            sim.update_depths_incremental(&added_gates);
        }

        let budget_multiplier = 100;
        match sim.propagate_events(budget_multiplier) {
            Ok(_) => self.engine.propagation_error = None,
            Err(e) => self.engine.propagation_error = Some(e),
        }

        self.engine.simulator = sim;
        self.engine.component_ports = component_ports;
        self.engine.top_level_sleep_info = top_level_sleep_info;
        self.engine.port_to_sim_gate_map = port_to_sim_gate_map;
        self.engine.dynamic_resolvers = dynamic_resolvers;
        self.engine.last_compile_was_incremental = true;
    }

    fn compile_full(&mut self, current_library_hash: u64) {
        // Snapshot existing Input / Clock states and contiguous SubChip / primitive gate slices
        // so interactive canvas edits preserve running circuit memory without per-gate HashMaps.
        let mut prev_visual_states: HashMap<usize, u8> = HashMap::new();
        for (&comp_id, &gate_idx) in &self.engine.visual_to_sim_map {
            if self.engine.simulator.nodes.contains(gate_idx) {
                prev_visual_states.insert(comp_id, self.engine.simulator.get_raw_state(gate_idx));
            }
        }
        let mut prev_clock_counters: HashMap<usize, usize> = HashMap::new();
        for clk in &self.engine.active_clocks {
            if let Some(vis_id) = clk.visual_id {
                prev_clock_counters.insert(vis_id, clk.counter);
            }
        }
        let mut prev_subchip_slices: HashMap<usize, (usize, Vec<u8>)> = HashMap::new();
        for (&comp_id, sub_node) in &self.engine.instance_tree.sub_instances {
            if let (Some(base), Some(bp_idx)) = (sub_node.base_gate, sub_node.blueprint_idx) {
                let len = self
                    .engine
                    .template_cache
                    .get(&bp_idx)
                    .or_else(|| self.engine.raw_template_cache.get(&bp_idx))
                    .map(|t| t.gate_types.len())
                    .unwrap_or(0);
                if len > 0 && base + len <= self.engine.simulator.nodes.states.len() {
                    prev_subchip_slices.insert(
                        comp_id,
                        (
                            bp_idx,
                            self.engine.simulator.nodes.states[base..base + len].to_vec(),
                        ),
                    );
                }
            } else if let Some(g_idx) = sub_node.gate_idx
                && self.engine.simulator.nodes.contains(g_idx)
            {
                prev_visual_states
                    .entry(comp_id)
                    .or_insert_with(|| self.engine.simulator.get_raw_state(g_idx));
            }
        }

        let mut prev_peripherals = if self.engine.peripheral_reset_pending {
            Vec::new()
        } else {
            self.engine.simulator.peripherals.clone()
        };

        let mut sim = Simulator::new();
        let mut visual_to_sim_map = HashMap::new();
        let mut component_ports = HashMap::new(); // visual_id -> (inputs_aliases, outputs_drivers)
        let mut instance_tree = crate::engine::types::InstanceTree::default();
        let mut active_clocks = Vec::new();
        let mut template_cache = std::mem::take(&mut self.engine.template_cache);
        let mut raw_template_cache = std::mem::take(&mut self.engine.raw_template_cache);
        let inspected_top_id = self.canvas.inspection_path.first().copied();

        // 1. Allocate all visual components in the simulator
        let mut top_level_sleep_info = Vec::new();
        let mut subchip_owned_gates = HashMap::new();
        self.allocate_visual_components(
            inspected_top_id,
            &mut sim,
            &mut visual_to_sim_map,
            &mut component_ports,
            &mut instance_tree,
            &mut active_clocks,
            &mut top_level_sleep_info,
            &mut subchip_owned_gates,
            &mut template_cache,
            &mut raw_template_cache,
        );
        let base_sleep_domains_count = sim.sleep_domains.len();

        self.update_expanded_connections();

        // Build conn_map to eliminate O(N) scans in trace_canvas_node
        let mut conn_map: HashMap<(usize, usize), Vec<&VisualConnection>> = HashMap::new();
        for conn in &self.engine.expanded_connections {
            conn_map
                .entry((conn.tgt_comp_id, conn.tgt_port))
                .or_default()
                .push(conn);
        }

        // 2. Wire up all component inputs on the canvas in the simulator
        let mut net_cache = HashMap::new();
        let mut dynamic_resolvers = Vec::new();
        self.wire_up_component_inputs(
            &mut sim,
            &conn_map,
            &component_ports,
            &mut net_cache,
            &top_level_sleep_info,
            &mut dynamic_resolvers,
        );

        // 3. Resolve the visual output port states map
        let port_to_sim_gate_map = self.resolve_port_to_sim_gate_map(
            &mut sim,
            &conn_map,
            &component_ports,
            &mut net_cache,
            &mut dynamic_resolvers,
        );

        // Pre-compute Depth & compact large circuits into flat CSR adjacency (preserving contiguous SubChip offsets)
        sim.calculate_depths();
        if sim.nodes.len() >= 1024 {
            sim.nodes.freeze_csr();
        }

        for clock in &mut active_clocks {
            if let Some(vis_id) = clock.visual_id
                && let Some(&saved_counter) = prev_clock_counters.get(&vis_id)
            {
                clock.counter = saved_counter;
            }
        }

        // Restore preserved Input/Clock/primitive states and contiguous SubChip state slices
        for comp in &self.circuit.components {
            if matches!(comp.comp_type, ComponentType::Input | ComponentType::Clock)
                && let Some(&prev_state) = prev_visual_states.get(&comp.id)
                && (prev_state == 0b01 || prev_state == 0b10)
                && let Some(&gate_idx) = visual_to_sim_map.get(&comp.id)
            {
                sim.set_input(gate_idx, prev_state == 0b10);
            } else if let ComponentType::SubChip(bp_idx) = comp.comp_type
                && let Some((old_bp_idx, saved_slice)) = prev_subchip_slices.get(&comp.id)
                && *old_bp_idx == bp_idx
                && let Some(sub_node) = instance_tree.sub_instances.get(&comp.id)
                && let Some(new_base) = sub_node.base_gate
                && new_base + saved_slice.len() <= sim.nodes.states.len()
            {
                for (offset, &st) in saved_slice.iter().enumerate() {
                    if st == 0b01 || st == 0b10 {
                        let g_idx = new_base + offset;
                        if sim.nodes.states[g_idx] != st {
                            sim.nodes.states[g_idx] = st;
                            sim.enqueue_internal(g_idx);
                            sim.enqueue_dependents(g_idx);
                        }
                    }
                }
            }
        }

        // Restore preserved peripheral contents (RAM, Display, Keyboard, UART) across unrelated edits
        if !prev_peripherals.is_empty() {
            let mut restored_kb = Vec::new();
            for new_p in &mut sim.peripherals {
                if let Some(old_p) = prev_peripherals
                    .iter_mut()
                    .find(|op| op.visual_id == new_p.visual_id)
                    && new_p.is_compatible_for_preserve(old_p)
                {
                    new_p.preserve_runtime_state_from(old_p);
                    if let Some(mask) = new_p.keyboard_mask() {
                        restored_kb.push((new_p.visual_id, mask));
                    }
                }
            }
            for (vis_id, mask) in restored_kb {
                sim.set_keyboard_mask(vis_id, mask);
            }
        }

        // Settle initial states
        match sim.settle() {
            Ok(_) => self.engine.propagation_error = None,
            Err(e) => self.engine.propagation_error = Some(e),
        }

        let mut compiled_components = HashMap::with_capacity(self.circuit.components.len());
        let mut compiled_peripheral_cfgs = HashMap::with_capacity(self.circuit.components.len());
        for comp in &self.circuit.components {
            compiled_components
                .insert(comp.id, (comp.comp_type, comp.bus_width, comp.clock_period));
            compiled_peripheral_cfgs.insert(comp.id, comp.peripheral_cfg.clone());
        }

        self.engine.simulator = sim;
        self.engine.visual_to_sim_map = visual_to_sim_map;
        self.engine.port_to_sim_gate_map = port_to_sim_gate_map;
        self.engine.component_ports = component_ports;
        self.engine.compiled_components = compiled_components;
        self.engine.compiled_peripheral_cfgs = compiled_peripheral_cfgs;
        self.engine.top_level_sleep_info = top_level_sleep_info;
        self.engine.subchip_owned_gates = subchip_owned_gates;
        self.engine.base_sleep_domains_count = base_sleep_domains_count;
        self.engine.dynamic_resolvers = dynamic_resolvers;
        self.engine.compiled_library_hash = current_library_hash;
        self.engine.last_compile_was_incremental = false;
        self.engine.instance_tree = instance_tree;
        self.engine.template_cache = template_cache;
        self.engine.raw_template_cache = raw_template_cache;
        self.engine.active_clocks = active_clocks;
    }

    #[allow(clippy::too_many_arguments)]
    fn allocate_visual_components(
        &self,
        inspected_top_id: Option<usize>,
        sim: &mut Simulator,
        visual_to_sim_map: &mut HashMap<usize, usize>,
        component_ports: &mut HashMap<usize, (Vec<Vec<(usize, u8)>>, Vec<OutputSource>)>,
        instance_tree: &mut crate::engine::types::InstanceTree,
        active_clocks: &mut Vec<CompiledClock>,
        top_level_sleep_info: &mut Vec<(usize, usize, bool, Vec<usize>, Vec<usize>)>,
        subchip_owned_gates: &mut HashMap<usize, crate::editor::state::OwnedGateSpan>,
        template_cache: &mut HashMap<usize, crate::engine::compiler::SubchipTemplate>,
        raw_template_cache: &mut HashMap<usize, crate::engine::compiler::SubchipTemplate>,
    ) {
        for comp in &self.circuit.components {
            self.allocate_single_visual_component(
                comp,
                inspected_top_id,
                sim,
                visual_to_sim_map,
                component_ports,
                instance_tree,
                active_clocks,
                top_level_sleep_info,
                subchip_owned_gates,
                template_cache,
                raw_template_cache,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn allocate_single_visual_component(
        &self,
        comp: &VisualComponent,
        inspected_top_id: Option<usize>,
        sim: &mut Simulator,
        visual_to_sim_map: &mut HashMap<usize, usize>,
        component_ports: &mut HashMap<usize, (Vec<Vec<(usize, u8)>>, Vec<OutputSource>)>,
        instance_tree: &mut crate::engine::types::InstanceTree,
        active_clocks: &mut Vec<CompiledClock>,
        top_level_sleep_info: &mut Vec<(usize, usize, bool, Vec<usize>, Vec<usize>)>,
        subchip_owned_gates: &mut HashMap<usize, crate::editor::state::OwnedGateSpan>,
        template_cache: &mut HashMap<usize, crate::engine::compiler::SubchipTemplate>,
        raw_template_cache: &mut HashMap<usize, crate::engine::compiler::SubchipTemplate>,
    ) {
        match comp.comp_type {
            ComponentType::Nand => {
                let sim_idx = sim.add_gate(GateType::Nand);
                visual_to_sim_map.insert(comp.id, sim_idx);
                component_ports.insert(
                    comp.id,
                    (
                        vec![vec![(sim_idx, 0u8)], vec![(sim_idx, 1u8)]],
                        vec![OutputSource::DrivenByGate(sim_idx)],
                    ),
                );
                instance_tree.sub_instances.insert(
                    comp.id,
                    crate::engine::types::InstanceTree {
                        gate_idx: Some(sim_idx),
                        sub_instances: Default::default(),
                        outputs: vec![OutputSource::DrivenByGate(sim_idx)],
                        base_gate: None,
                        blueprint_idx: None,
                    },
                );
            }
            ComponentType::Input => {
                let sim_idx = sim.add_gate(GateType::Input);
                visual_to_sim_map.insert(comp.id, sim_idx);
                component_ports
                    .insert(comp.id, (vec![], vec![OutputSource::DrivenByGate(sim_idx)]));
            }
            ComponentType::Output => {
                let sim_idx = sim.add_gate(GateType::Output);
                visual_to_sim_map.insert(comp.id, sim_idx);
                component_ports.insert(comp.id, (vec![vec![(sim_idx, 0u8)]], vec![]));
            }
            ComponentType::Clock => {
                let sim_idx = sim.add_gate(GateType::Input);
                visual_to_sim_map.insert(comp.id, sim_idx);

                let period = comp.clock_period.unwrap_or(20);
                active_clocks.push(CompiledClock {
                    gate_idx: sim_idx,
                    period,
                    counter: 0,
                    visual_id: Some(comp.id),
                });

                component_ports
                    .insert(comp.id, (vec![], vec![OutputSource::DrivenByGate(sim_idx)]));
                instance_tree.sub_instances.insert(
                    comp.id,
                    crate::engine::types::InstanceTree {
                        gate_idx: Some(sim_idx),
                        sub_instances: Default::default(),
                        outputs: vec![OutputSource::DrivenByGate(sim_idx)],
                        base_gate: None,
                        blueprint_idx: None,
                    },
                );
            }
            ComponentType::TriStateBuffer => {
                let sim_idx = sim.add_gate(GateType::TriStateBuffer);
                visual_to_sim_map.insert(comp.id, sim_idx);
                component_ports.insert(
                    comp.id,
                    (
                        vec![vec![(sim_idx, 0u8)], vec![(sim_idx, 1u8)]],
                        vec![OutputSource::DrivenByGate(sim_idx)],
                    ),
                );
                instance_tree.sub_instances.insert(
                    comp.id,
                    crate::engine::types::InstanceTree {
                        gate_idx: Some(sim_idx),
                        sub_instances: Default::default(),
                        outputs: vec![OutputSource::DrivenByGate(sim_idx)],
                        base_gate: None,
                        blueprint_idx: None,
                    },
                );
            }
            ComponentType::Junction => {
                // Support up to 64 pass-through channels so wide multi-bit buses can traverse Junctions
                let max_w = 64;
                component_ports.insert(
                    comp.id,
                    (
                        vec![vec![]; max_w],
                        (0..max_w).map(OutputSource::PassedThrough).collect(),
                    ),
                );
            }
            ComponentType::BusJoiner => {
                let w = comp.bus_width();
                component_ports.insert(
                    comp.id,
                    (
                        vec![vec![]; w],
                        (0..w).map(OutputSource::PassedThrough).collect(),
                    ),
                );
            }
            ComponentType::BusSplitter => {
                let w = comp.bus_width();
                component_ports.insert(
                    comp.id,
                    (
                        vec![vec![]; w],
                        (0..w).map(OutputSource::PassedThrough).collect(),
                    ),
                );
            }
            ComponentType::SevenSegment => {
                let mut inputs = Vec::new();
                // Port ordering: A, B, C, D, E, F, G, minus (8 ports total)
                for _ in 0..8 {
                    let sim_idx = sim.add_gate(GateType::Output);
                    inputs.push(vec![(sim_idx, 0u8)]);
                }
                component_ports.insert(comp.id, (inputs, vec![]));
            }
            ComponentType::Rom
            | ComponentType::Ram
            | ComponentType::Display
            | ComponentType::Keyboard
            | ComponentType::Uart => {
                let cfg = comp
                    .peripheral_cfg
                    .clone()
                    .or_else(|| crate::engine::PeripheralConfig::default_for(comp.comp_type))
                    .expect("peripheral config");
                let p_idx = sim.register_peripheral(comp.id, &cfg);
                let p = &sim.peripherals[p_idx];
                let inputs: Vec<Vec<(usize, u8)>> =
                    p.input_gates.iter().map(|&g| vec![(g, 0u8)]).collect();
                let outputs: Vec<OutputSource> = p
                    .output_gates
                    .iter()
                    .map(|&g| OutputSource::DrivenByGate(g))
                    .collect();
                component_ports.insert(comp.id, (inputs, outputs));
            }
            ComponentType::SubChip(sub_idx) => {
                let is_inspected_top = inspected_top_id == Some(comp.id);
                let active_cache = if is_inspected_top {
                    raw_template_cache
                } else {
                    template_cache
                };

                let tmpl_res = if let Some(tmpl) = active_cache.get(&sub_idx) {
                    Ok(tmpl.clone())
                } else {
                    crate::engine::compiler::compile_subchip_template_with_options(
                        sub_idx,
                        &self.engine.library,
                        active_cache,
                        !is_inspected_top,
                    )
                };

                if let Ok(tmpl) = tmpl_res {
                    let count = tmpl.gate_types.len();
                    let span = if sim.nodes.free_list.is_empty() {
                        let start = sim.nodes.capacity();
                        crate::editor::state::OwnedGateSpan::Range(start, start + count)
                    } else {
                        let free_len = sim.nodes.free_list.len();
                        let pop_count = count.min(free_len);
                        let old_cap = sim.nodes.capacity();
                        let mut gates = Vec::with_capacity(count);
                        for i in 0..pop_count {
                            gates.push(sim.nodes.free_list[free_len - 1 - i] as usize);
                        }
                        for g in old_cap..old_cap + (count - pop_count) {
                            gates.push(g);
                        }
                        crate::editor::state::OwnedGateSpan::List(gates)
                    };

                    let (sub_interface, mut sub_tree) = tmpl.instantiate_into(sim, active_clocks);
                    sub_tree.blueprint_idx = Some(sub_idx);

                    if let Some(sub_bp) = self.engine.library.get(sub_idx)
                        && let Some((gating_port, active_high)) =
                            crate::engine::compiler::find_gating_input_with_polarity(
                                sub_bp,
                                &self.engine.library,
                            )
                    {
                        let mut gates = Vec::with_capacity(span.len());
                        span.for_each(|g| {
                            if sim.nodes.contains(g) {
                                gates.push(g);
                            }
                        });
                        let latches: Vec<usize> = gates
                            .iter()
                            .copied()
                            .filter(|&g| sim.nodes.gate_types[g] == GateType::Nand)
                            .collect();
                        if !latches.is_empty() {
                            top_level_sleep_info.push((
                                comp.id,
                                gating_port,
                                active_high,
                                gates,
                                latches,
                            ));
                        }
                    }

                    subchip_owned_gates.insert(comp.id, span);
                    component_ports.insert(comp.id, (sub_interface.inputs, sub_interface.outputs));
                    instance_tree.sub_instances.insert(comp.id, sub_tree);
                }
            }
        }
    }

    fn wire_up_component_inputs(
        &self,
        sim: &mut Simulator,
        conn_map: &HashMap<(usize, usize), Vec<&VisualConnection>>,
        component_ports: &HashMap<usize, (Vec<Vec<(usize, u8)>>, Vec<OutputSource>)>,
        net_cache: &mut HashMap<Vec<usize>, OutputSource>,
        top_level_sleep_info: &[(usize, usize, bool, Vec<usize>, Vec<usize>)],
        dynamic_resolvers: &mut Vec<usize>,
    ) {
        for comp in &self.circuit.components {
            let (inputs_count, _) = self.get_component_ports_count_for(comp);

            for port_idx in 0..inputs_count {
                let start_node = CanvasNode::CompInput {
                    comp_id: comp.id,
                    port_idx,
                };
                let driver = self.trace_canvas_node(
                    start_node,
                    sim,
                    conn_map,
                    component_ports,
                    net_cache,
                    dynamic_resolvers,
                );

                if let OutputSource::DrivenByGate(src_g_idx) = driver
                    && let Some((inputs, _)) = component_ports.get(&comp.id)
                    && port_idx < inputs.len()
                {
                    let targets = &inputs[port_idx];
                    for &(tgt_g_idx, tgt_port) in targets {
                        sim.connect(src_g_idx, tgt_g_idx, tgt_port);
                    }

                    for &(s_comp_id, s_gating_port, active_high, ref gates, ref latches) in
                        top_level_sleep_info
                    {
                        if s_comp_id == comp.id && s_gating_port == port_idx {
                            let domain_id = sim.sleep_domains.len();
                            let domain = crate::engine::sleep::SleepDomain::new(
                                domain_id,
                                src_g_idx,
                                active_high,
                                gates.clone(),
                                latches.clone(),
                            );
                            sim.register_sleep_domain(domain);
                        }
                    }
                }
            }
        }
    }

    fn resolve_port_to_sim_gate_map(
        &self,
        sim: &mut Simulator,
        conn_map: &HashMap<(usize, usize), Vec<&VisualConnection>>,
        component_ports: &HashMap<usize, (Vec<Vec<(usize, u8)>>, Vec<OutputSource>)>,
        net_cache: &mut HashMap<Vec<usize>, OutputSource>,
        dynamic_resolvers: &mut Vec<usize>,
    ) -> HashMap<(usize, usize), usize> {
        let mut port_to_sim_gate_map = HashMap::new();
        for comp in &self.circuit.components {
            let (_, outputs_count) = self.get_component_ports_count_for(comp);

            for port_idx in 0..outputs_count {
                let start_node = CanvasNode::CompOutput {
                    comp_id: comp.id,
                    port_idx,
                };
                let driver = self.trace_canvas_node(
                    start_node,
                    sim,
                    conn_map,
                    component_ports,
                    net_cache,
                    dynamic_resolvers,
                );
                if let OutputSource::DrivenByGate(g_idx) = driver {
                    port_to_sim_gate_map.insert((comp.id, port_idx), g_idx);
                }
            }
        }
        port_to_sim_gate_map
    }

    fn trace_canvas_node(
        &self,
        start_node: CanvasNode,
        sim: &mut Simulator,
        conn_map: &HashMap<(usize, usize), Vec<&VisualConnection>>,
        component_ports: &HashMap<usize, (Vec<Vec<(usize, u8)>>, Vec<OutputSource>)>,
        net_cache: &mut HashMap<Vec<usize>, OutputSource>,
        dynamic_resolvers: &mut Vec<usize>,
    ) -> OutputSource {
        let mut visited = HashSet::new();
        let mut queue = vec![start_node];
        let mut drivers = Vec::new();

        while let Some(current) = queue.pop() {
            if !visited.insert(current) {
                continue;
            }

            match current {
                CanvasNode::CompOutput { comp_id, port_idx } => {
                    if let Some((_, outputs)) = component_ports.get(&comp_id)
                        && port_idx < outputs.len()
                    {
                        match outputs[port_idx] {
                            OutputSource::DrivenByGate(g_idx) => {
                                if !drivers.contains(&g_idx) {
                                    drivers.push(g_idx);
                                }
                            }
                            OutputSource::Floating => {}
                            OutputSource::PassedThrough(in_idx) => {
                                queue.push(CanvasNode::CompInput {
                                    comp_id,
                                    port_idx: in_idx,
                                });
                            }
                        }
                    }
                }
                CanvasNode::CompInput { comp_id, port_idx } => {
                    if let Some(conns) = conn_map.get(&(comp_id, port_idx)) {
                        for conn in conns {
                            queue.push(CanvasNode::CompOutput {
                                comp_id: conn.src_comp_id,
                                port_idx: conn.src_port,
                            });
                        }
                    }
                }
            }
        }

        drivers.sort();
        if let Some(cached) = net_cache.get(&drivers) {
            return *cached;
        }

        let result = if drivers.is_empty() {
            OutputSource::Floating
        } else if drivers.len() == 1 {
            OutputSource::DrivenByGate(drivers[0])
        } else {
            let mut layer: Vec<usize> = drivers.clone();
            while layer.len() > 1 {
                let mut next = Vec::with_capacity(layer.len().div_ceil(2));
                for pair in layer.chunks(2) {
                    if pair.len() == 2 {
                        let resolver = sim.add_gate(GateType::BusResolver);
                        dynamic_resolvers.push(resolver);
                        sim.connect(pair[0], resolver, 0);
                        sim.connect(pair[1], resolver, 1);
                        next.push(resolver);
                    } else {
                        next.push(pair[0]);
                    }
                }
                layer = next;
            }
            OutputSource::DrivenByGate(layer[0])
        };

        net_cache.insert(drivers, result);
        result
    }

    /// Translates the current canvas components and connections into a reusable ChipBlueprint
    pub(crate) fn package_current_canvas(&self) -> Option<ChipBlueprint> {
        // Collect Inputs and Outputs from canvas, sorted by Y position to preserve order
        let mut visual_inputs: Vec<&VisualComponent> = self
            .circuit
            .components
            .iter()
            .filter(|c| c.comp_type == ComponentType::Input)
            .collect();
        visual_inputs.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));

        let mut visual_outputs: Vec<&VisualComponent> = self
            .circuit
            .components
            .iter()
            .filter(|c| c.comp_type == ComponentType::Output)
            .collect();
        visual_outputs.sort_by(|a, b| a.pos.y.total_cmp(&b.pos.y));

        // Resolve port name collisions and sanitize blank labels
        let mut input_names = Vec::new();
        let mut input_counts = HashMap::new();
        for comp in &visual_inputs {
            let base_label = if comp.label == "IN" || comp.label.trim().is_empty() {
                format!("IN_{}", input_names.len())
            } else {
                comp.label.clone()
            };

            let final_label = match input_counts.get_mut(&base_label) {
                Some(count) => {
                    *count += 1;
                    format!("{}_{}", base_label, *count - 1)
                }
                None => {
                    let label = base_label.clone();
                    input_counts.insert(base_label, 1);
                    label
                }
            };
            input_names.push(final_label);
        }

        let mut output_names = Vec::new();
        let mut output_counts = HashMap::new();
        for comp in &visual_outputs {
            let base_label = if comp.label == "OUT" || comp.label.trim().is_empty() {
                format!("OUT_{}", output_names.len())
            } else {
                comp.label.clone()
            };

            let final_label = match output_counts.get_mut(&base_label) {
                Some(count) => {
                    *count += 1;
                    format!("{}_{}", base_label, *count - 1)
                }
                None => {
                    let label = base_label.clone();
                    output_counts.insert(base_label, 1);
                    label
                }
            };
            output_names.push(final_label);
        }

        // Collect internal components
        let visual_internals: Vec<&VisualComponent> = self
            .circuit
            .components
            .iter()
            .filter(|c| c.comp_type != ComponentType::Input && c.comp_type != ComponentType::Output)
            .collect();

        // Create blueprint components
        let mut components = Vec::new();
        let mut comp_id_to_bp_idx = HashMap::new(); // visual component ID -> blueprint component index

        for (idx, comp) in visual_internals.iter().enumerate() {
            components.push(Component {
                component_type: comp.comp_type,
                pos: (comp.pos.x, comp.pos.y),
                clock_period: comp.clock_period,
                bus_width: comp.bus_width,
                peripheral_cfg: comp.peripheral_cfg.clone(),
            });
            comp_id_to_bp_idx.insert(comp.id, idx);
        }

        // Translate connections
        let mut connections = Vec::new();

        for conn in &self.circuit.connections {
            // 1. Resolve source
            let source_port =
                if let Some(in_idx) = visual_inputs.iter().position(|c| c.id == conn.src_comp_id) {
                    // Connection starts at a top-level Input pin
                    Some(SourcePort::ChipInput(in_idx))
                } else if let Some(&comp_idx) = comp_id_to_bp_idx.get(&conn.src_comp_id) {
                    // Connection starts at an internal component output
                    Some(SourcePort::ComponentOutput {
                        component_idx: comp_idx,
                        port_idx: conn.src_port,
                    })
                } else {
                    None
                };

            // 2. Resolve target
            let target_port = if let Some(out_idx) =
                visual_outputs.iter().position(|c| c.id == conn.tgt_comp_id)
            {
                // Connection targets a top-level Output pin
                Some(TargetPort::ChipOutput(out_idx))
            } else if let Some(&comp_idx) = comp_id_to_bp_idx.get(&conn.tgt_comp_id) {
                // Connection targets an internal component input
                Some(TargetPort::ComponentInput {
                    component_idx: comp_idx,
                    port_idx: conn.tgt_port,
                })
            } else {
                None
            };

            if let (Some(source), Some(target)) = (source_port, target_port) {
                connections.push(Connection { source, target });
            }
        }

        if components.is_empty() && connections.is_empty() {
            // Cannot package empty circuit
            return None;
        }

        Some(ChipBlueprint {
            name: self.ui.chip_name_input.clone(),
            inputs: visual_inputs.len(),
            outputs: visual_outputs.len(),
            input_names,
            output_names,
            components,
            connections,
        })
    }

    pub fn get_component_dimensions(&self, comp_type: ComponentType) -> (f32, f32) {
        self.get_component_dimensions_full(comp_type, None, None)
    }

    pub fn get_component_dimensions_with_width(
        &self,
        comp_type: ComponentType,
        bus_width: Option<usize>,
    ) -> (f32, f32) {
        self.get_component_dimensions_full(comp_type, bus_width, None)
    }

    pub fn get_component_dimensions_for(&self, comp: &VisualComponent) -> (f32, f32) {
        self.get_component_dimensions_full(
            comp.comp_type,
            comp.bus_width,
            comp.peripheral_cfg.as_ref(),
        )
    }

    pub fn get_component_dimensions_full(
        &self,
        comp_type: ComponentType,
        bus_width: Option<usize>,
        peripheral_cfg: Option<&crate::engine::PeripheralConfig>,
    ) -> (f32, f32) {
        let (inputs, outputs) =
            self.get_component_ports_count_full(comp_type, bus_width, peripheral_cfg);
        let max_ports = inputs.max(outputs);
        let mut height = 40.0 + (max_ports as f32 * 16.0);
        let mut width = match comp_type {
            ComponentType::SubChip(idx) => {
                height = crate::editor::types::SUBCHIP_HEADER_H
                    + (max_ports.max(1) as f32 * 20.0)
                    + 12.0;
                if let Some(bp) = self.engine.library.get(idx) {
                    let max_in = bp
                        .input_names
                        .iter()
                        .map(|n| n.chars().count())
                        .max()
                        .unwrap_or(0);
                    let max_out = bp
                        .output_names
                        .iter()
                        .map(|n| n.chars().count())
                        .max()
                        .unwrap_or(0);
                    let title_len = bp.name.chars().count();

                    // Header strip owns the title; pin rows only need left + center gutter + right labels + leads.
                    let left_w = (max_in as f32 * 6.5) + 10.0;
                    let right_w = (max_out as f32 * 6.5) + 10.0;
                    let title_w = (title_len as f32 * 7.8) + 42.0;
                    let pin_row_w =
                        left_w + right_w + 26.0 + crate::editor::types::SUBCHIP_PIN_LEAD * 2.0;

                    pin_row_w.max(title_w).clamp(130.0, 290.0)
                } else {
                    130.0
                }
            }
            ComponentType::Rom => {
                height = crate::editor::types::SUBCHIP_HEADER_H
                    + (max_ports.max(4) as f32 * 16.0)
                    + 16.0;
                168.0
            }
            ComponentType::Ram => {
                height = crate::editor::types::SUBCHIP_HEADER_H
                    + (max_ports.max(4) as f32 * 15.0)
                    + 16.0;
                188.0
            }
            ComponentType::Display => {
                let port_h = crate::editor::types::SUBCHIP_HEADER_H
                    + (max_ports.max(4) as f32 * 14.0)
                    + 16.0;
                height = port_h.max(crate::editor::types::SUBCHIP_HEADER_H + 150.0);
                220.0
            }
            ComponentType::Keyboard => {
                height = crate::editor::types::SUBCHIP_HEADER_H
                    + (max_ports.max(4) as f32 * 15.5)
                    + 16.0;
                188.0
            }
            ComponentType::Uart => {
                height = crate::editor::types::SUBCHIP_HEADER_H
                    + (max_ports.max(4) as f32 * 16.0)
                    + 16.0;
                210.0
            }
            ComponentType::BusJoiner | ComponentType::BusSplitter => 50.0,
            _ => 70.0,
        };
        if comp_type == ComponentType::Junction {
            width = 12.0;
            height = 12.0;
        }
        (width, height)
    }

    pub fn unpack_blueprint_to_canvas(&mut self, bp_idx: usize) {
        if self.canvas.editing_target != EditingTarget::MainCanvas {
            self.save_and_repack_blueprint();
        }
        let bp = if let Some(bp) = self.engine.library.get(bp_idx) {
            bp.clone()
        } else {
            return;
        };

        self.ui.stashed_main_revision =
            Some((self.ui.circuit_revision, self.current_shape_counts()));
        self.canvas.stashed_main_canvas = Some(CanvasSnapshot {
            components: self.circuit.components.clone(),
            connections: self.circuit.connections.clone(),
            annotations: self.circuit.annotations.clone(),
            next_component_id: self.circuit.next_component_id,
            pan: self.canvas.pan,
            zoom: self.canvas.zoom,
            wire_nudges: self.circuit.wire_nudges.clone(),
            wire_offsets: self.circuit.wire_offsets.clone(),
        });
        self.canvas.stashed_main_history = Some((
            std::mem::take(&mut self.history.undo_stack),
            std::mem::take(&mut self.history.redo_stack),
        ));
        self.history.stashed_main_revisions = Some((
            std::mem::take(&mut self.history.undo_revisions),
            std::mem::take(&mut self.history.redo_revisions),
        ));
        if self.canvas.stashed_main_chip_name.is_none() {
            self.canvas.stashed_main_chip_name = Some(self.ui.chip_name_input.clone());
        }
        self.ui.chip_name_input = bp.name.clone();

        self.circuit.components.clear();
        self.circuit.connections.clear();
        self.circuit.annotations.clear();
        self.circuit.next_component_id = 1;
        self.canvas.selected_comp_id = None;
        self.canvas.selected_comp_ids.clear();
        self.canvas.inspection_path.clear();
        self.canvas.editing_target = EditingTarget::LibraryChip(bp_idx);
        if !self.canvas.open_tabs.contains(&self.canvas.editing_target) {
            self.canvas.open_tabs.push(self.canvas.editing_target);
        }
        self.engine.compiled_components.clear();

        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;

        for comp in &bp.components {
            let (w, h) = self.get_component_dimensions_full(
                comp.component_type,
                comp.bus_width,
                comp.peripheral_cfg.as_ref(),
            );
            min_x = min_x.min(comp.pos.0);
            max_x = max_x.max(comp.pos.0 + w);
            min_y = min_y.min(comp.pos.1);
            max_y = max_y.max(comp.pos.1 + h);
        }

        if min_x > max_x {
            min_x = 200.0;
            max_x = 600.0;
            min_y = 100.0;
            max_y = 100.0;
        }

        let mut bp_comp_idx_to_visual_id = HashMap::new();

        for (i, comp) in bp.components.iter().enumerate() {
            let vis_id = self.circuit.next_component_id;
            self.circuit.next_component_id += 1;

            let label = self.get_component_label(comp.component_type);
            let (width, height) = self.get_component_dimensions_full(
                comp.component_type,
                comp.bus_width,
                comp.peripheral_cfg.as_ref(),
            );

            self.circuit.components.push(VisualComponent {
                id: vis_id,
                comp_type: comp.component_type,
                pos: Vec2::new(comp.pos.0, comp.pos.1),
                width,
                height,
                label,
                clock_period: comp.clock_period,
                bus_width: comp.bus_width,
                color: None,
                peripheral_cfg: comp.peripheral_cfg.clone(),
            });
            bp_comp_idx_to_visual_id.insert(i, vis_id);
        }

        let mut bp_in_to_visual_id = HashMap::new();
        let center_y = (min_y + max_y) / 2.0;
        let spacing_y = 60.0;
        let inputs_height = (bp.inputs.max(1) - 1) as f32 * spacing_y;
        let input_y_start = center_y - (inputs_height / 2.0);

        for i in 0..bp.inputs {
            let vis_id = self.circuit.next_component_id;
            self.circuit.next_component_id += 1;
            let label = bp
                .input_names
                .get(i)
                .cloned()
                .unwrap_or_else(|| "IN".to_string());
            let w = Self::io_capsule_width(&label);
            self.circuit.components.push(VisualComponent {
                id: vis_id,
                comp_type: ComponentType::Input,
                pos: Vec2::new(min_x - w - 90.0, input_y_start + i as f32 * spacing_y),
                width: w,
                height: 40.0,
                label,
                clock_period: None,
                bus_width: None,
                color: None,
                peripheral_cfg: None,
            });
            bp_in_to_visual_id.insert(i, vis_id);
        }

        let mut bp_out_to_visual_id = HashMap::new();
        let outputs_height = (bp.outputs.max(1) - 1) as f32 * spacing_y;
        let output_y_start = center_y - (outputs_height / 2.0);

        for i in 0..bp.outputs {
            let vis_id = self.circuit.next_component_id;
            self.circuit.next_component_id += 1;
            let label = bp
                .output_names
                .get(i)
                .cloned()
                .unwrap_or_else(|| "OUT".to_string());
            let w = Self::io_capsule_width(&label);
            self.circuit.components.push(VisualComponent {
                id: vis_id,
                comp_type: ComponentType::Output,
                pos: Vec2::new(max_x + 150.0, output_y_start + i as f32 * spacing_y),
                width: w,
                height: 40.0,
                label,
                clock_period: None,
                bus_width: None,
                color: None,
                peripheral_cfg: None,
            });
            bp_out_to_visual_id.insert(i, vis_id);
        }

        crate::editor::layout::resolve_horizontal_overlaps(&mut self.circuit.components, 56.0);

        for conn in bp.connections {
            let src_comp_id = match conn.source {
                SourcePort::ChipInput(idx) => bp_in_to_visual_id.get(&idx).copied(),
                SourcePort::ComponentOutput {
                    component_idx,
                    port_idx: _,
                } => bp_comp_idx_to_visual_id.get(&component_idx).copied(),
            };
            let src_port = match conn.source {
                SourcePort::ChipInput(_) => 0,
                SourcePort::ComponentOutput {
                    component_idx: _,
                    port_idx,
                } => port_idx,
            };

            let tgt_comp_id = match conn.target {
                TargetPort::ChipOutput(idx) => bp_out_to_visual_id.get(&idx).copied(),
                TargetPort::ComponentInput {
                    component_idx,
                    port_idx: _,
                } => bp_comp_idx_to_visual_id.get(&component_idx).copied(),
            };
            let tgt_port = match conn.target {
                TargetPort::ChipOutput(_) => 0,
                TargetPort::ComponentInput {
                    component_idx: _,
                    port_idx,
                } => port_idx,
            };

            if let (Some(src_id), Some(tgt_id)) = (src_comp_id, tgt_comp_id) {
                self.circuit.connections.push(VisualConnection {
                    src_comp_id: src_id,
                    src_port,
                    tgt_comp_id: tgt_id,
                    tgt_port,
                });
            }
        }

        self.canvas.pan = Vec2::new(0.0, 0.0);
        self.ui.suppress_compile_revision_bump = true;
        self.compile();
        self.ui.suppress_compile_revision_bump = false;
        self.center_camera_on_components();
        self.ui.opened_blueprint_hash = Some(self.compute_active_blueprint_hash());
        self.ui.opened_blueprint_revision =
            Some((self.ui.circuit_revision, self.current_shape_counts()));
        self.ui.opened_blueprint_name = Some(self.ui.chip_name_input.clone());
    }

    pub fn center_camera_on_components(&mut self) {
        if self.circuit.components.is_empty() {
            self.canvas.pan = Vec2::ZERO;
            self.canvas.zoom = 1.0;
            return;
        }

        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;

        for comp in &self.circuit.components {
            min_x = min_x.min(comp.pos.x);
            max_x = max_x.max(comp.pos.x + comp.width);
            min_y = min_y.min(comp.pos.y);
            max_y = max_y.max(comp.pos.y + comp.height);
        }

        self.apply_camera_bounds(min_x, max_x, min_y, max_y);
    }

    pub fn center_camera_on_inspection_view(&mut self) {
        if let Some(cache) = self.build_inspection_cache() {
            let mut min_x = f32::MAX;
            let mut max_x = f32::MIN;
            let mut min_y = f32::MAX;
            let mut max_y = f32::MIN;

            for comp in &cache.internal_comps {
                min_x = min_x.min(comp.pos.x);
                max_x = max_x.max(comp.pos.x + comp.width);
                min_y = min_y.min(comp.pos.y);
                max_y = max_y.max(comp.pos.y + comp.height);
            }
            for &p in &cache.input_positions {
                min_x = min_x.min(p.x - 40.0);
                max_x = max_x.max(p.x);
                min_y = min_y.min(p.y - 20.0);
                max_y = max_y.max(p.y + 20.0);
            }
            for &p in &cache.output_positions {
                min_x = min_x.min(p.x);
                max_x = max_x.max(p.x + 40.0);
                min_y = min_y.min(p.y - 20.0);
                max_y = max_y.max(p.y + 20.0);
            }
            if min_x > max_x {
                min_x = 100.0;
                max_x = 600.0;
                min_y = 100.0;
                max_y = 300.0;
            }
            *self.canvas.inspection_cache.borrow_mut() = Some(cache);
            self.apply_camera_bounds(min_x, max_x, min_y, max_y);
        }
    }

    fn apply_camera_bounds(&mut self, min_x: f32, max_x: f32, min_y: f32, max_y: f32) {
        let width = max_x - min_x;
        let height = max_y - min_y;

        let padded_width = width + 400.0;
        let padded_height = height + 400.0;

        let (view_x, view_y, view_w, view_h) = self.ui.canvas_viewport.unwrap_or((
            0.0,
            0.0,
            self.screen_width(),
            self.screen_height(),
        ));

        let zoom_x = view_w / padded_width;
        let zoom_y = view_h / padded_height;
        let target_zoom = zoom_x.min(zoom_y).clamp(0.01, 2.0);

        self.canvas.zoom = target_zoom;
        let scx = view_x + view_w / 2.0;
        let scy = view_y + view_h / 2.0;

        let cx = (min_x + max_x) / 2.0;
        let cy = (min_y + max_y) / 2.0;

        self.canvas.pan = Vec2::new(scx - cx * target_zoom, scy - cy * target_zoom);
    }

    pub fn save_and_repack_blueprint(&mut self) {
        if let EditingTarget::LibraryChip(bp_idx) = self.canvas.editing_target {
            if let Some(new_bp) = self.package_current_canvas() {
                let mut updated_bp = new_bp;
                if let Some(entry) = self.engine.library.get_mut(bp_idx) {
                    updated_bp.name = entry.name.clone();
                    *entry = updated_bp.clone();
                }
                if let Some(loc) = self.global_library.flat_index_to_location(bp_idx) {
                    match loc {
                        crate::editor::global_library::ChipLocation::Ungrouped(idx) => {
                            if idx < self.global_library.ungrouped.len() {
                                self.global_library.ungrouped[idx] = updated_bp;
                            }
                        }
                        crate::editor::global_library::ChipLocation::InFolder(fi, ci) => {
                            if fi < self.global_library.folders.len()
                                && ci < self.global_library.folders[fi].chips.len()
                            {
                                self.global_library.folders[fi].chips[ci] = updated_bp;
                            }
                        }
                    }
                    crate::editor::global_library::save_global_library(&self.global_library);
                }
            }

            if let Some(stashed) = self.canvas.stashed_main_canvas.take() {
                self.circuit.components = stashed.components;
                self.circuit.connections = stashed.connections;
                self.circuit.annotations = stashed.annotations;
                self.circuit.next_component_id = stashed.next_component_id;
                self.canvas.pan = stashed.pan;
                self.canvas.zoom = stashed.zoom;
                self.circuit.wire_nudges = stashed.wire_nudges;
                self.circuit.wire_offsets = stashed.wire_offsets;
            }

            if let Some((u, r)) = self.canvas.stashed_main_history.take() {
                self.history.undo_stack = u;
                self.history.redo_stack = r;
            }
            if let Some((ur, rr)) = self.history.stashed_main_revisions.take() {
                self.history.undo_revisions = ur;
                self.history.redo_revisions = rr;
            } else {
                self.history.undo_revisions.clear();
                self.history.redo_revisions.clear();
            }
            if let Some(name) = self.canvas.stashed_main_chip_name.take() {
                self.ui.chip_name_input = name;
            }

            self.canvas.editing_target = EditingTarget::MainCanvas;
            self.ui.opened_blueprint_hash = None;
            self.ui.opened_blueprint_revision = None;
            self.ui.opened_blueprint_name = None;
            self.engine.compiled_components.clear();
            self.ui.suppress_compile_revision_bump = true;
            self.compile();
            self.ui.suppress_compile_revision_bump = false;
            if let Some((rev, _)) = self.ui.stashed_main_revision.take() {
                self.ui.circuit_revision = rev;
            }
        }
    }

    pub fn cancel_and_return(&mut self) {
        if let EditingTarget::LibraryChip(_) = self.canvas.editing_target {
            if let Some(stashed) = self.canvas.stashed_main_canvas.take() {
                self.circuit.components = stashed.components;
                self.circuit.connections = stashed.connections;
                self.circuit.annotations = stashed.annotations;
                self.circuit.next_component_id = stashed.next_component_id;
                self.canvas.pan = stashed.pan;
                self.canvas.zoom = stashed.zoom;
                self.circuit.wire_nudges = stashed.wire_nudges;
                self.circuit.wire_offsets = stashed.wire_offsets;
            }

            if let Some((u, r)) = self.canvas.stashed_main_history.take() {
                self.history.undo_stack = u;
                self.history.redo_stack = r;
            }
            if let Some((ur, rr)) = self.history.stashed_main_revisions.take() {
                self.history.undo_revisions = ur;
                self.history.redo_revisions = rr;
            } else {
                self.history.undo_revisions.clear();
                self.history.redo_revisions.clear();
            }
            if let Some(name) = self.canvas.stashed_main_chip_name.take() {
                self.ui.chip_name_input = name;
            }

            self.canvas.editing_target = EditingTarget::MainCanvas;
            self.ui.opened_blueprint_hash = None;
            self.ui.opened_blueprint_revision = None;
            self.ui.opened_blueprint_name = None;
            self.engine.compiled_components.clear();
            self.ui.suppress_compile_revision_bump = true;
            self.compile();
            self.ui.suppress_compile_revision_bump = false;
            if let Some((rev, _)) = self.ui.stashed_main_revision.take() {
                self.ui.circuit_revision = rev;
            }
        }
    }
}
