use super::peripherals::{PeripheralConfig, PeripheralDevice};
use super::simulator::Simulator;
use super::sleep::SleepDomain;
use super::types::*;
use std::collections::{HashMap, HashSet};

fn is_single_input_nand_inverter(
    comp_idx: usize,
    blueprint: &ChipBlueprint,
    conn_sources: &[Vec<SourcePort>],
) -> Option<SourcePort> {
    if blueprint.components.get(comp_idx)?.component_type != ComponentType::Nand {
        return None;
    }
    let port0 = conn_sources.get(comp_idx * 2)?.first().copied();
    let port1 = conn_sources.get(comp_idx * 2 + 1)?.first().copied();
    match (port0, port1) {
        (Some(s0), Some(s1)) if s0 == s1 => Some(s0),
        _ => None,
    }
}

fn collect_chip_input_reach(
    chip_in: usize,
    blueprint: &ChipBlueprint,
    inverter_out_to_targets: &HashMap<usize, Vec<(usize, usize)>>,
    chip_in_targets: &[Vec<(usize, usize)>],
) -> Vec<(usize, usize, bool)> {
    // Returns (target_comp_idx, target_port_idx, parity_is_positive) reachable through 0+ single-input inverters
    let mut visited: HashSet<(usize, bool)> = HashSet::new();
    let mut queue: Vec<(SourcePort, bool)> = vec![(SourcePort::ChipInput(chip_in), true)];
    let mut out = Vec::new();

    while let Some((src, parity)) = queue.pop() {
        let targets = match src {
            SourcePort::ChipInput(i) => chip_in_targets.get(i).map(|v| v.as_slice()).unwrap_or(&[]),
            SourcePort::ComponentOutput { component_idx, .. } => inverter_out_to_targets
                .get(&component_idx)
                .map(|v| v.as_slice())
                .unwrap_or(&[]),
        };
        for &(tgt_comp, tgt_port) in targets {
            out.push((tgt_comp, tgt_port, parity));
            if blueprint.components[tgt_comp].component_type == ComponentType::Nand
                && inverter_out_to_targets.contains_key(&tgt_comp)
                && visited.insert((tgt_comp, !parity))
            {
                queue.push((
                    SourcePort::ComponentOutput {
                        component_idx: tgt_comp,
                        port_idx: 0,
                    },
                    !parity,
                ));
            }
        }
    }
    out
}

pub fn find_gating_input(blueprint: &ChipBlueprint, library: &[ChipBlueprint]) -> Option<usize> {
    find_gating_input_with_polarity(blueprint, library).map(|(port, _)| port)
}

pub fn find_gating_input_with_polarity(
    blueprint: &ChipBlueprint,
    library: &[ChipBlueprint],
) -> Option<(usize, bool)> {
    if blueprint.inputs == 0 {
        return None;
    }

    // Chips exposing an asynchronous reset/clear input cannot safely hibernate under a single
    // enable/gating sleep domain, because resets must propagate even while EN/CE is inactive.
    let has_async_reset = blueprint.input_names.iter().any(|name| {
        matches!(
            name.trim().to_ascii_lowercase().as_str(),
            "rst"
                | "rst_n"
                | "/rst"
                | "n_rst"
                | "nrst"
                | "reset"
                | "reset_n"
                | "/reset"
                | "n_reset"
                | "nreset"
                | "clr"
                | "clr_n"
                | "/clr"
                | "n_clr"
                | "nclr"
                | "clear"
                | "clear_n"
                | "/clear"
        )
    });
    if has_async_reset {
        return None;
    }

    let num_components = blueprint.components.len();
    let mut comp_port_sources: Vec<Vec<SourcePort>> = vec![Vec::new(); num_components * 2];
    let mut chip_in_targets: Vec<Vec<(usize, usize)>> = vec![Vec::new(); blueprint.inputs];
    let mut comp_out_targets: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();

    for conn in &blueprint.connections {
        if let TargetPort::ComponentInput {
            component_idx,
            port_idx,
        } = conn.target
            && component_idx < num_components
        {
            if blueprint.components[component_idx].component_type == ComponentType::Nand
                && port_idx < 2
            {
                comp_port_sources[component_idx * 2 + port_idx].push(conn.source);
            }
            match conn.source {
                SourcePort::ChipInput(i) if i < blueprint.inputs => {
                    chip_in_targets[i].push((component_idx, port_idx));
                }
                SourcePort::ComponentOutput {
                    component_idx: s, ..
                } if s < num_components => {
                    comp_out_targets
                        .entry(s)
                        .or_default()
                        .push((component_idx, port_idx));
                }
                _ => {}
            }
        }
    }

    let mut inverter_out_to_targets: HashMap<usize, Vec<(usize, usize)>> = HashMap::new();
    for comp_idx in 0..num_components {
        if let Some(inv_src) =
            is_single_input_nand_inverter(comp_idx, blueprint, &comp_port_sources)
        {
            // Verify both ports truly have only 1 driver and match inv_src
            if comp_port_sources[comp_idx * 2].len() == 1
                && comp_port_sources[comp_idx * 2 + 1].len() == 1
                && comp_port_sources[comp_idx * 2][0] == inv_src
            {
                let targets = comp_out_targets.get(&comp_idx).cloned().unwrap_or_default();
                inverter_out_to_targets.insert(comp_idx, targets);
            }
        }
    }

    // Stage 1: Explicit Pin Name (Fast-Path)
    for (pos, name) in blueprint.input_names.iter().enumerate() {
        let lower = name.trim().to_ascii_lowercase();
        let is_explicit_low = matches!(
            lower.as_str(),
            "cs_n"
                | "/cs"
                | "n_cs"
                | "ncs"
                | "chip_select_n"
                | "ce_n"
                | "/ce"
                | "n_ce"
                | "nce"
                | "we_n"
                | "/we"
                | "n_we"
                | "nwe"
                | "write_enable_n"
                | "en_n"
                | "/en"
                | "n_en"
                | "nen"
                | "enable_n"
        );
        if is_explicit_low {
            return Some((pos, false));
        }

        let is_explicit_high = matches!(
            lower.as_str(),
            "cs" | "chip_select" | "chipselect" | "ce" | "enable" | "en" | "we" | "write_enable"
        );
        if is_explicit_high {
            // If all direct paths pass exclusively through an odd inverter, infer active-low; otherwise active-high
            let reach = collect_chip_input_reach(
                pos,
                blueprint,
                &inverter_out_to_targets,
                &chip_in_targets,
            );
            let direct_non_inv = chip_in_targets
                .get(pos)
                .map(|v| {
                    v.iter()
                        .any(|(c, _)| !inverter_out_to_targets.contains_key(c))
                })
                .unwrap_or(false);
            let active_high = direct_non_inv || !reach.iter().any(|(_, _, p)| !*p);
            return Some((pos, active_high));
        }
    }

    // Stage 2: Topological Graph Analysis

    // Case A: Hierarchical Subchip Gating Analysis
    let mut subchip_gating_scores: Vec<(usize, usize, usize)> = vec![(0, 0, 0); blueprint.inputs]; // (total, pos_pol, neg_pol)
    let mut has_subchips_with_gating = false;

    for (chip_in, scores) in subchip_gating_scores
        .iter_mut()
        .enumerate()
        .take(blueprint.inputs)
    {
        let reach = collect_chip_input_reach(
            chip_in,
            blueprint,
            &inverter_out_to_targets,
            &chip_in_targets,
        );
        for (tgt_comp, tgt_port, parity) in reach {
            if let ComponentType::SubChip(sub_idx) = blueprint.components[tgt_comp].component_type
                && let Some(sub_bp) = library.get(sub_idx)
                && let Some((sub_gating_port, sub_active_high)) =
                    find_gating_input_with_polarity(sub_bp, library)
            {
                has_subchips_with_gating = true;
                if tgt_port == sub_gating_port {
                    let effective_active_high = sub_active_high == parity;
                    scores.0 += 1;
                    if effective_active_high {
                        scores.1 += 1;
                    } else {
                        scores.2 += 1;
                    }
                }
            }
        }
    }

    if has_subchips_with_gating
        && let Some((best_idx, &(max_fanout, pos_cnt, neg_cnt))) = subchip_gating_scores
            .iter()
            .enumerate()
            .max_by_key(|entry| entry.1.0)
        && max_fanout > 0
    {
        return Some((best_idx, pos_cnt >= neg_cnt));
    }

    // Case B: Primitive Feedback Cycle (SCC) Analysis for Raw Gate Latches (Iterative Tarjan)
    if num_components == 0 {
        return None;
    }

    let mut adj = vec![Vec::new(); num_components];
    for conn in &blueprint.connections {
        if let (
            SourcePort::ComponentOutput {
                component_idx: src, ..
            },
            TargetPort::ComponentInput {
                component_idx: tgt, ..
            },
        ) = (conn.source, conn.target)
            && src < num_components
            && tgt < num_components
        {
            adj[src].push(tgt);
        }
    }

    let mut indices = vec![usize::MAX; num_components];
    let mut lowlink = vec![usize::MAX; num_components];
    let mut on_stack = vec![false; num_components];
    let mut tarjan_stack = Vec::new();
    let mut call_stack: Vec<(usize, usize)> = Vec::new();
    let mut index = 0usize;
    let mut sccs = Vec::new();

    for start in 0..num_components {
        if indices[start] != usize::MAX {
            continue;
        }
        call_stack.push((start, 0));

        while let Some((v, edge_idx)) = call_stack.pop() {
            if edge_idx == 0 {
                indices[v] = index;
                lowlink[v] = index;
                index += 1;
                tarjan_stack.push(v);
                on_stack[v] = true;
            }

            let mut descended = false;
            let mut cur = edge_idx;
            while cur < adj[v].len() {
                let w = adj[v][cur];
                if indices[w] == usize::MAX {
                    call_stack.push((v, cur + 1));
                    call_stack.push((w, 0));
                    descended = true;
                    break;
                } else if on_stack[w] {
                    lowlink[v] = lowlink[v].min(indices[w]);
                }
                cur += 1;
            }

            if descended {
                continue;
            }

            if lowlink[v] == indices[v] {
                let mut scc = Vec::new();
                while let Some(w) = tarjan_stack.pop() {
                    on_stack[w] = false;
                    scc.push(w);
                    if w == v {
                        break;
                    }
                }
                sccs.push(scc);
            }

            if let Some(&(parent, _)) = call_stack.last() {
                lowlink[parent] = lowlink[parent].min(lowlink[v]);
            }
        }
    }

    // Filter SCCs that represent feedback loops (size >= 2 or self-loops)
    let mut latch_core_nodes = HashSet::new();
    for scc in sccs {
        if scc.len() >= 2 {
            latch_core_nodes.extend(scc);
        } else if scc.len() == 1 {
            let node = scc[0];
            if adj[node].contains(&node) {
                latch_core_nodes.insert(node);
            }
        }
    }

    if latch_core_nodes.is_empty() {
        return None; // Pure combinational circuit (DAG) -> Zero false positives!
    }

    // Identify gating components: components OUTSIDE the feedback core that drive nodes inside the core
    let mut gating_components = HashSet::new();
    for conn in &blueprint.connections {
        if let (
            SourcePort::ComponentOutput {
                component_idx: src, ..
            },
            TargetPort::ComponentInput {
                component_idx: tgt, ..
            },
        ) = (conn.source, conn.target)
            && !latch_core_nodes.contains(&src)
            && latch_core_nodes.contains(&tgt)
        {
            gating_components.insert(src);
        }
    }

    // Score each ChipInput by its fan-out (directly or through 1-input inverters) to gating_components / latch_core_nodes
    let mut latch_input_scores: Vec<(usize, usize, usize)> = vec![(0, 0, 0); blueprint.inputs];
    for (chip_in, scores) in latch_input_scores
        .iter_mut()
        .enumerate()
        .take(blueprint.inputs)
    {
        let reach = collect_chip_input_reach(
            chip_in,
            blueprint,
            &inverter_out_to_targets,
            &chip_in_targets,
        );
        for (tgt, _port, parity) in reach {
            if !inverter_out_to_targets.contains_key(&tgt)
                && (gating_components.contains(&tgt) || latch_core_nodes.contains(&tgt))
            {
                scores.0 += 1;
                if parity {
                    scores.1 += 1;
                } else {
                    scores.2 += 1;
                }
            }
        }
    }

    if let Some((best_idx, &(max_fanout, pos_cnt, neg_cnt))) = latch_input_scores
        .iter()
        .enumerate()
        .max_by_key(|entry| entry.1.0)
        && max_fanout >= 2
    {
        return Some((best_idx, pos_cnt >= neg_cnt));
    }

    None
}

struct CompilerContext<'a> {
    blueprint: &'a ChipBlueprint,
    component_ports: &'a [(Vec<Vec<(usize, u8)>>, Vec<OutputSource>)],
    connections_map: HashMap<TargetPort, Vec<SourcePort>>,
}

fn build_balanced_bus_resolver_tree(sim: &mut Simulator, drivers: &[usize]) -> usize {
    debug_assert!(!drivers.is_empty());
    if drivers.len() == 1 {
        return drivers[0];
    }
    let mut layer: Vec<usize> = drivers.to_vec();
    while layer.len() > 1 {
        let mut next = Vec::with_capacity(layer.len().div_ceil(2));
        for pair in layer.chunks(2) {
            if pair.len() == 2 {
                let resolver = sim.add_gate(GateType::BusResolver);
                sim.connect(pair[0], resolver, 0);
                sim.connect(pair[1], resolver, 1);
                next.push(resolver);
            } else {
                next.push(pair[0]);
            }
        }
        layer = next;
    }
    layer[0]
}

impl<'a> CompilerContext<'a> {
    fn trace_drivers(
        &self,
        start_node: TraceNode,
        sim: &mut Simulator,
        resolver_cache: &mut HashMap<Vec<usize>, usize>,
        node_cache: &mut HashMap<TraceNode, OutputSource>,
    ) -> OutputSource {
        if let Some(&cached) = node_cache.get(&start_node) {
            return cached;
        }

        let mut visited = HashSet::new();
        let mut queue = vec![start_node];
        let mut gate_drivers = Vec::new();
        let mut chip_input_drivers = Vec::new();

        while let Some(current) = queue.pop() {
            if !visited.insert(current) {
                continue;
            }

            match current {
                TraceNode::ChipInput(idx) => {
                    if !chip_input_drivers.contains(&idx) {
                        chip_input_drivers.push(idx);
                    }
                }
                TraceNode::ChipOutput(out_idx) => {
                    let target_port = TargetPort::ChipOutput(out_idx);
                    if let Some(srcs) = self.connections_map.get(&target_port) {
                        for src in srcs {
                            match src {
                                SourcePort::ChipInput(i) => queue.push(TraceNode::ChipInput(*i)),
                                SourcePort::ComponentOutput {
                                    component_idx,
                                    port_idx,
                                } => {
                                    queue.push(TraceNode::CompOutput {
                                        component_idx: *component_idx,
                                        port_idx: *port_idx,
                                    });
                                }
                            }
                        }
                    }
                }
                TraceNode::CompInput {
                    component_idx,
                    port_idx,
                } => {
                    let target_port = TargetPort::ComponentInput {
                        component_idx,
                        port_idx,
                    };
                    if let Some(srcs) = self.connections_map.get(&target_port) {
                        for src in srcs {
                            match src {
                                SourcePort::ChipInput(i) => queue.push(TraceNode::ChipInput(*i)),
                                SourcePort::ComponentOutput {
                                    component_idx,
                                    port_idx,
                                } => {
                                    queue.push(TraceNode::CompOutput {
                                        component_idx: *component_idx,
                                        port_idx: *port_idx,
                                    });
                                }
                            }
                        }
                    }
                }
                TraceNode::CompOutput {
                    component_idx,
                    port_idx,
                } => {
                    let component = &self.blueprint.components[component_idx];
                    match &component.component_type {
                        ComponentType::SevenSegment
                        | ComponentType::Display
                        | ComponentType::Uart => {}
                        ComponentType::Nand
                        | ComponentType::Clock
                        | ComponentType::TriStateBuffer => {
                            let (_, ref outputs) = self.component_ports[component_idx];
                            if let Some(OutputSource::DrivenByGate(g_idx)) = outputs.first()
                                && !gate_drivers.contains(g_idx)
                            {
                                gate_drivers.push(*g_idx);
                            }
                        }
                        ComponentType::SubChip(_)
                        | ComponentType::Junction
                        | ComponentType::BusJoiner
                        | ComponentType::BusSplitter
                        | ComponentType::Rom
                        | ComponentType::Ram
                        | ComponentType::Keyboard => {
                            let (_, ref outputs) = self.component_ports[component_idx];
                            if port_idx < outputs.len() {
                                match outputs[port_idx] {
                                    OutputSource::DrivenByGate(g_idx) => {
                                        if !gate_drivers.contains(&g_idx) {
                                            gate_drivers.push(g_idx);
                                        }
                                    }
                                    OutputSource::Floating => {}
                                    OutputSource::PassedThrough(in_idx) => {
                                        queue.push(TraceNode::CompInput {
                                            component_idx,
                                            port_idx: in_idx,
                                        });
                                    }
                                }
                            }
                        }
                        ComponentType::Input | ComponentType::Output => {}
                    }
                }
            }
        }

        gate_drivers.sort();
        let resolved_gate = if gate_drivers.is_empty() {
            None
        } else if gate_drivers.len() == 1 {
            Some(gate_drivers[0])
        } else if let Some(&cached) = resolver_cache.get(&gate_drivers) {
            Some(cached)
        } else {
            let root = build_balanced_bus_resolver_tree(sim, &gate_drivers);
            resolver_cache.insert(gate_drivers, root);
            Some(root)
        };

        let result = if let Some(g_idx) = resolved_gate {
            OutputSource::DrivenByGate(g_idx)
        } else if let Some(&in_idx) = chip_input_drivers.first() {
            OutputSource::PassedThrough(in_idx)
        } else {
            OutputSource::Floating
        };

        node_cache.insert(start_node, result);
        result
    }
}

impl Simulator {
    /// Statically validates an entire library of `ChipBlueprint`s in O(V + E) time
    /// without allocating any primitive simulation gates. Checks for:
    /// - Out-of-bounds `SubChip` indices
    /// - Recursive `SubChip` dependency cycles (via 3-color DFS)
    /// - Out-of-bounds component or port indices on connections
    pub fn validate_library(library: &[ChipBlueprint]) -> Result<(), String> {
        // 0 = unvisited, 1 = visiting (on stack), 2 = validated
        let mut state = vec![0u8; library.len()];

        fn dfs_validate(
            bp_idx: usize,
            library: &[ChipBlueprint],
            state: &mut [u8],
        ) -> Result<(), String> {
            if state[bp_idx] == 1 {
                return Err("Recursion cycle detected in custom chip blueprints".to_string());
            }
            if state[bp_idx] == 2 {
                return Ok(());
            }
            state[bp_idx] = 1;

            let blueprint = library
                .get(bp_idx)
                .ok_or_else(|| format!("Blueprint not found at index {}", bp_idx))?;

            for comp in &blueprint.components {
                if let ComponentType::SubChip(sub_idx) = comp.component_type {
                    if sub_idx >= library.len() {
                        return Err(format!("Blueprint not found at index {}", sub_idx));
                    }
                    dfs_validate(sub_idx, library, state)?;
                }
            }

            for conn in &blueprint.connections {
                match conn.source {
                    SourcePort::ComponentOutput {
                        component_idx,
                        port_idx,
                    } => {
                        if component_idx >= blueprint.components.len() {
                            return Err(format!(
                                "Invalid source component index {}",
                                component_idx
                            ));
                        }
                        let comp = &blueprint.components[component_idx];
                        let (_, out_ports) = comp.port_counts(library);
                        if port_idx >= out_ports {
                            return Err(format!("Invalid source port index {}", port_idx));
                        }
                    }
                    SourcePort::ChipInput(idx) => {
                        if idx >= blueprint.inputs {
                            return Err(format!("Invalid chip input index {}", idx));
                        }
                    }
                }

                match conn.target {
                    TargetPort::ComponentInput {
                        component_idx,
                        port_idx,
                    } => {
                        if component_idx >= blueprint.components.len() {
                            return Err(format!(
                                "Invalid target component index {}",
                                component_idx
                            ));
                        }
                        let comp = &blueprint.components[component_idx];
                        let (in_ports, _) = comp.port_counts(library);
                        if port_idx >= in_ports {
                            return Err(format!("Invalid target port index {}", port_idx));
                        }
                    }
                    TargetPort::ChipOutput(idx) => {
                        if idx >= blueprint.outputs {
                            return Err(format!("Invalid chip output index {}", idx));
                        }
                    }
                }
            }

            state[bp_idx] = 2;
            Ok(())
        }

        for i in 0..library.len() {
            if state[i] == 0 {
                dfs_validate(i, library, &mut state)?;
            }
        }
        Ok(())
    }

    pub fn instantiate_chip_with_mapping(
        &mut self,
        blueprint_idx: usize,
        library: &[ChipBlueprint],
        active_clocks: &mut Vec<CompiledClock>,
        blueprint_stack: &mut Vec<usize>,
    ) -> Result<(InstantiatedInterface, InstanceTree), String> {
        if blueprint_stack.contains(&blueprint_idx) {
            return Err("Recursion cycle detected in custom chip blueprints".to_string());
        }
        blueprint_stack.push(blueprint_idx);

        let blueprint = library
            .get(blueprint_idx)
            .ok_or_else(|| format!("Blueprint not found at index {}", blueprint_idx))?;

        // Validate all connections to prevent out-of-bounds panics
        for conn in &blueprint.connections {
            // Check source
            match conn.source {
                SourcePort::ComponentOutput {
                    component_idx,
                    port_idx,
                } => {
                    if component_idx >= blueprint.components.len() {
                        return Err(format!("Invalid source component index {}", component_idx));
                    }
                    let comp = &blueprint.components[component_idx];
                    let (_, out_ports) =
                        comp.component_type.get_port_counts(comp.bus_width, library);
                    if port_idx >= out_ports {
                        return Err(format!("Invalid source port index {}", port_idx));
                    }
                }
                SourcePort::ChipInput(idx) => {
                    if idx >= blueprint.inputs {
                        return Err(format!("Invalid chip input index {}", idx));
                    }
                }
            }

            // Check target
            match conn.target {
                TargetPort::ComponentInput {
                    component_idx,
                    port_idx,
                } => {
                    if component_idx >= blueprint.components.len() {
                        return Err(format!("Invalid target component index {}", component_idx));
                    }
                    let comp = &blueprint.components[component_idx];
                    let (in_ports, _) =
                        comp.component_type.get_port_counts(comp.bus_width, library);
                    if port_idx >= in_ports {
                        return Err(format!("Invalid target port index {}", port_idx));
                    }
                }
                TargetPort::ChipOutput(idx) => {
                    if idx >= blueprint.outputs {
                        return Err(format!("Invalid chip output index {}", idx));
                    }
                }
            }
        }

        let mut component_ports = Vec::new();
        let mut tree = InstanceTree::default();
        let mut subchip_sleep_info = Vec::new();

        for (comp_idx, component) in blueprint.components.iter().enumerate() {
            let mut sub_node = InstanceTree::default();
            match &component.component_type {
                ComponentType::Nand => {
                    let nand_idx = self.add_gate(GateType::Nand);
                    sub_node.gate_idx = Some(nand_idx);
                    sub_node.outputs = vec![OutputSource::DrivenByGate(nand_idx)];
                    component_ports.push((
                        vec![vec![(nand_idx, 0)], vec![(nand_idx, 1)]],
                        vec![OutputSource::DrivenByGate(nand_idx)],
                    ));
                }
                ComponentType::TriStateBuffer => {
                    let sim_idx = self.add_gate(GateType::TriStateBuffer);
                    sub_node.gate_idx = Some(sim_idx);
                    sub_node.outputs = vec![OutputSource::DrivenByGate(sim_idx)];
                    component_ports.push((
                        vec![vec![(sim_idx, 0)], vec![(sim_idx, 1)]],
                        vec![OutputSource::DrivenByGate(sim_idx)],
                    ));
                }
                ComponentType::Junction => {
                    sub_node.outputs = vec![OutputSource::PassedThrough(0)];
                    component_ports.push((vec![vec![]], vec![OutputSource::PassedThrough(0)]));
                }
                ComponentType::BusJoiner | ComponentType::BusSplitter => {
                    let w = component.bus_width();
                    let outputs: Vec<OutputSource> =
                        (0..w).map(OutputSource::PassedThrough).collect();
                    sub_node.outputs = outputs.clone();
                    component_ports.push((vec![vec![]; w], outputs));
                }
                ComponentType::Clock => {
                    let clock_idx = self.add_gate(GateType::Input);
                    sub_node.gate_idx = Some(clock_idx);
                    sub_node.outputs = vec![OutputSource::DrivenByGate(clock_idx)];

                    let period = component.clock_period.unwrap_or(20);
                    active_clocks.push(CompiledClock {
                        gate_idx: clock_idx,
                        period,
                        counter: 0,
                        visual_id: None,
                    });

                    component_ports.push((vec![], vec![OutputSource::DrivenByGate(clock_idx)]));
                }
                ComponentType::SevenSegment => {
                    let mut inputs = Vec::new();
                    for _ in 0..8 {
                        let sim_idx = self.add_gate(GateType::Output);
                        inputs.push(vec![(sim_idx, 0)]);
                    }
                    component_ports.push((inputs, vec![]));
                }
                ComponentType::Rom
                | ComponentType::Ram
                | ComponentType::Display
                | ComponentType::Keyboard
                | ComponentType::Uart => {
                    let cfg = component
                        .peripheral_cfg
                        .clone()
                        .or_else(|| PeripheralConfig::default_for(component.component_type))
                        .expect("peripheral config");
                    let p_idx = self.register_peripheral(comp_idx, &cfg);
                    let p = &self.peripherals[p_idx];
                    let ins: Vec<Vec<(usize, u8)>> =
                        p.input_gates.iter().map(|&g| vec![(g, 0)]).collect();
                    let outs: Vec<OutputSource> = p
                        .output_gates
                        .iter()
                        .map(|&g| OutputSource::DrivenByGate(g))
                        .collect();
                    component_ports.push((ins, outs));
                }
                ComponentType::SubChip(sub_idx) => {
                    let start_gate_idx = self.nodes.len();
                    let (sub_interface, sub_tree) = self.instantiate_chip_with_mapping(
                        *sub_idx,
                        library,
                        active_clocks,
                        blueprint_stack,
                    )?;
                    let end_gate_idx = self.nodes.len();

                    if let Some(sub_bp) = library.get(*sub_idx)
                        && let Some((gating_port, active_high)) =
                            find_gating_input_with_polarity(sub_bp, library)
                    {
                        let latches: Vec<usize> = (start_gate_idx..end_gate_idx)
                            .filter(|&g| {
                                g < self.nodes.gate_types.len()
                                    && self.nodes.gate_types[g] == GateType::Nand
                            })
                            .collect();
                        if !latches.is_empty() {
                            subchip_sleep_info.push((
                                comp_idx,
                                gating_port,
                                active_high,
                                (start_gate_idx..end_gate_idx).collect::<Vec<_>>(),
                                latches,
                            ));
                        }
                    }

                    sub_node = sub_tree;
                    component_ports.push((sub_interface.inputs, sub_interface.outputs));
                }
                ComponentType::Input | ComponentType::Output => {
                    return Err(
                        "Blueprint components cannot contain top-level Input or Output internally"
                            .to_string(),
                    );
                }
            }
            tree.sub_instances.insert(comp_idx, sub_node);
        }

        let mut connections_map: HashMap<TargetPort, Vec<SourcePort>> = HashMap::new();
        for conn in &blueprint.connections {
            let is_bus = match (conn.source, conn.target) {
                (
                    SourcePort::ComponentOutput {
                        component_idx: src_idx,
                        port_idx: src_port,
                    },
                    TargetPort::ComponentInput {
                        component_idx: tgt_idx,
                        port_idx: tgt_port,
                    },
                ) => {
                    let src_comp = &blueprint.components[src_idx];
                    let tgt_comp = &blueprint.components[tgt_idx];
                    src_comp.component_type == ComponentType::BusJoiner
                        && src_port == 0
                        && tgt_comp.component_type == ComponentType::BusSplitter
                        && tgt_port == 0
                }
                _ => false,
            };

            if is_bus {
                let (src_idx, tgt_idx) = match (conn.source, conn.target) {
                    (
                        SourcePort::ComponentOutput {
                            component_idx: src_idx,
                            ..
                        },
                        TargetPort::ComponentInput {
                            component_idx: tgt_idx,
                            ..
                        },
                    ) => (src_idx, tgt_idx),
                    _ => unreachable!(),
                };
                let w = blueprint.components[src_idx].bus_width();
                for i in 0..w {
                    connections_map
                        .entry(TargetPort::ComponentInput {
                            component_idx: tgt_idx,
                            port_idx: i,
                        })
                        .or_default()
                        .push(SourcePort::ComponentOutput {
                            component_idx: src_idx,
                            port_idx: i,
                        });
                }
            } else {
                connections_map
                    .entry(conn.target)
                    .or_default()
                    .push(conn.source);
            }
        }

        let context = CompilerContext {
            blueprint,
            component_ports: &component_ports,
            connections_map,
        };

        let mut resolver_cache: HashMap<Vec<usize>, usize> = HashMap::new();
        let mut node_cache: HashMap<TraceNode, OutputSource> = HashMap::new();

        let mut inputs = vec![Vec::new(); blueprint.inputs];
        for (comp_idx, component) in blueprint.components.iter().enumerate() {
            let (input_ports_count, _) = component.port_counts(library);

            for port_idx in 0..input_ports_count {
                let start_node = TraceNode::CompInput {
                    component_idx: comp_idx,
                    port_idx,
                };
                let driver =
                    context.trace_drivers(start_node, self, &mut resolver_cache, &mut node_cache);

                match driver {
                    OutputSource::DrivenByGate(src_g_idx) => {
                        let targets = &component_ports[comp_idx].0[port_idx];
                        for &(tgt_g_idx, tgt_port) in targets {
                            self.connect(src_g_idx, tgt_g_idx, tgt_port);
                        }

                        for &(s_comp_idx, s_gating_port, active_high, ref gates, ref latches) in
                            &subchip_sleep_info
                        {
                            if s_comp_idx == comp_idx && s_gating_port == port_idx {
                                let domain_id = self.sleep_domains.len();
                                let domain = SleepDomain::new(
                                    domain_id,
                                    src_g_idx,
                                    active_high,
                                    gates.clone(),
                                    latches.clone(),
                                );
                                self.register_sleep_domain(domain);
                            }
                        }
                    }
                    OutputSource::PassedThrough(in_idx) => {
                        if in_idx < inputs.len() {
                            let targets = &component_ports[comp_idx].0[port_idx];
                            inputs[in_idx].extend(targets.iter().copied());
                        }
                    }
                    OutputSource::Floating => {}
                }
            }
        }

        let mut outputs = Vec::new();
        for j in 0..blueprint.outputs {
            let start_node = TraceNode::ChipOutput(j);
            let driver =
                context.trace_drivers(start_node, self, &mut resolver_cache, &mut node_cache);
            outputs.push(driver);
        }

        tree.outputs = outputs.clone();

        blueprint_stack.pop();
        Ok((InstantiatedInterface { inputs, outputs }, tree))
    }

    pub fn instantiate_chip(
        &mut self,
        blueprint_idx: usize,
        library: &[ChipBlueprint],
    ) -> Result<InstantiatedInterface, String> {
        let mut dummy_clocks = Vec::new();
        let mut dummy_stack = Vec::new();
        self.instantiate_chip_with_mapping(
            blueprint_idx,
            library,
            &mut dummy_clocks,
            &mut dummy_stack,
        )
        .map(|(interface, _)| interface)
    }
}

#[derive(Debug, Clone)]
pub struct SubchipTemplate {
    pub gate_types: Vec<GateType>,
    pub internal_connections: Vec<(usize, usize, u8)>, // (local_src, local_tgt, port)
    pub interface: InstantiatedInterface,
    pub instance_tree: InstanceTree,
    pub relative_clocks: Vec<(usize, usize)>, // (local_gate_idx, period)
    pub sleep_domains: Vec<(usize, bool, Vec<usize>, Vec<usize>)>, // (local_ctrl, active_high, local_gates, local_latches)
    pub lut_specs: Vec<(usize, u8, std::sync::Arc<Vec<u8>>)>, // (local_gate_idx, num_inputs, 4-state table)
    pub relative_peripherals: Vec<(usize, PeripheralConfig, Vec<usize>, Vec<usize>)>, // (comp_idx, cfg, local_in, local_out)
    pub leaf_gate_offsets: Vec<Option<usize>>, // indexed by blueprint component_idx
    pub child_offsets: Vec<Option<(usize, usize)>>, // indexed by blueprint component_idx -> (sub_bp_idx, local_base_offset)
}

impl SubchipTemplate {
    /// Resolves the relative gate offset of a primitive component inside a nested SubChip path
    /// using pure arithmetic over cached templates (zero per-gate `InstanceTree` HashMap allocations).
    pub fn resolve_component_gate(
        &self,
        path: &[usize],
        comp_idx: usize,
        cache: &HashMap<usize, SubchipTemplate>,
    ) -> Option<usize> {
        let mut curr_tmpl = self;
        let mut offset = 0usize;
        for &child_comp_idx in path {
            let (sub_bp_idx, rel_base) = (*curr_tmpl.child_offsets.get(child_comp_idx)?)?;
            offset += rel_base;
            curr_tmpl = cache.get(&sub_bp_idx)?;
        }
        let leaf = (*curr_tmpl.leaf_gate_offsets.get(comp_idx)?)?;
        Some(offset + leaf)
    }

    /// Resolves the relative `OutputSource` of a nested SubChip inside `path` using arithmetic offset.
    pub fn resolve_subchip_outputs(
        &self,
        path: &[usize],
        comp_idx: usize,
        cache: &HashMap<usize, SubchipTemplate>,
    ) -> Option<Vec<OutputSource>> {
        let mut curr_tmpl = self;
        let mut offset = 0usize;
        for &child_comp_idx in path {
            let (sub_bp_idx, rel_base) = (*curr_tmpl.child_offsets.get(child_comp_idx)?)?;
            offset += rel_base;
            curr_tmpl = cache.get(&sub_bp_idx)?;
        }
        let (sub_bp_idx, rel_base) = (*curr_tmpl.child_offsets.get(comp_idx)?)?;
        offset += rel_base;
        let target_tmpl = cache.get(&sub_bp_idx)?;
        let mut outs = target_tmpl.interface.outputs.clone();
        for out in &mut outs {
            if let OutputSource::DrivenByGate(g) = out {
                *g += offset;
            }
        }
        Some(outs)
    }

    pub fn instantiate_into(
        &self,
        sim: &mut Simulator,
        active_clocks: &mut Vec<CompiledClock>,
    ) -> (InstantiatedInterface, InstanceTree) {
        let mut lut_by_local: HashMap<usize, (u8, &std::sync::Arc<Vec<u8>>)> =
            HashMap::with_capacity(self.lut_specs.len());
        for (local_idx, num_inputs, table) in &self.lut_specs {
            lut_by_local.insert(*local_idx, (*num_inputs, table));
        }

        let fast_contiguous = sim.nodes.free_list.is_empty();
        let base_idx = sim.nodes.capacity();
        let mut local_to_global = if fast_contiguous {
            Vec::new()
        } else {
            Vec::with_capacity(self.gate_types.len())
        };

        // 1. Allocate all gates (supporting both raw primitives and LUT-6 supergates)
        for (local_i, &gt) in self.gate_types.iter().enumerate() {
            let g_idx = if gt == GateType::Lut
                && let Some(&(num_in, table)) = lut_by_local.get(&local_i)
            {
                sim.add_lut_gate(num_in, table.clone())
            } else {
                sim.add_gate(gt)
            };
            if !fast_contiguous {
                local_to_global.push(g_idx);
            }
        }

        let map_idx = |local: usize| -> usize {
            if fast_contiguous {
                base_idx + local
            } else {
                local_to_global[local]
            }
        };

        // 2. Wire up internal connections
        for &(src, tgt, port) in &self.internal_connections {
            sim.connect(map_idx(src), map_idx(tgt), port);
        }

        // 3. Offset clocks
        for &(local_gate, period) in &self.relative_clocks {
            active_clocks.push(CompiledClock {
                gate_idx: map_idx(local_gate),
                period,
                counter: 0,
                visual_id: None,
            });
        }

        // 4. Offset sleep domains
        for &(local_ctrl, active_high, ref local_gates, ref local_latches) in &self.sleep_domains {
            let domain_id = sim.sleep_domains.len();
            let remapped_gates = local_gates.iter().map(|&g| map_idx(g)).collect();
            let remapped_latches = local_latches.iter().map(|&l| map_idx(l)).collect();
            let domain = SleepDomain::new(
                domain_id,
                map_idx(local_ctrl),
                active_high,
                remapped_gates,
                remapped_latches,
            );
            sim.register_sleep_domain(domain);
        }

        // 4b. Offset peripherals
        for (comp_idx, cfg, local_ins, local_outs) in &self.relative_peripherals {
            let in_gates: Vec<usize> = local_ins.iter().map(|&g| map_idx(g)).collect();
            let out_gates: Vec<usize> = local_outs.iter().map(|&g| map_idx(g)).collect();
            let p_idx = sim.peripherals.len();
            sim.peripherals.push(PeripheralDevice::from_config(
                *comp_idx, cfg, in_gates, out_gates,
            ));
            for &g in &sim.peripherals[p_idx].output_gates {
                if matches!(
                    cfg,
                    PeripheralConfig::Rom { .. } | PeripheralConfig::Ram { .. }
                ) {
                    sim.nodes.states[g] = 0b00;
                }
            }
            sim.rebuild_peripheral_trigger_gates();
        }

        // 5. Offset interface
        let mut interface = self.interface.clone();
        for targets in &mut interface.inputs {
            for (tgt_gate, _) in targets {
                *tgt_gate = map_idx(*tgt_gate);
            }
        }
        for out in &mut interface.outputs {
            if let OutputSource::DrivenByGate(g) = out {
                *g = map_idx(*g);
            }
        }

        // 6. Lightweight top-level InstanceTree (no per-gate nested HashMap bloat)
        let mut tree = InstanceTree {
            outputs: interface.outputs.clone(),
            base_gate: if fast_contiguous {
                Some(base_idx)
            } else {
                None
            },
            ..Default::default()
        };
        if !fast_contiguous {
            tree.gate_idx = None;
        }

        (interface, tree)
    }
}

fn is_lut6_collapsible(bp_idx: usize, library: &[ChipBlueprint]) -> bool {
    let mut stack = vec![bp_idx];
    let mut visited = HashSet::new();
    let Some(root_bp) = library.get(bp_idx) else {
        return false;
    };
    if root_bp.inputs == 0 || root_bp.inputs > 6 || root_bp.outputs == 0 {
        return false;
    }

    while let Some(idx) = stack.pop() {
        if !visited.insert(idx) {
            continue;
        }
        let Some(bp) = library.get(idx) else {
            return false;
        };
        if find_gating_input_with_polarity(bp, library).is_some() {
            return false;
        }
        // Check for stateful/special components or feedback cycles
        let n = bp.components.len();
        let mut adj = vec![Vec::new(); n];
        for comp in &bp.components {
            match comp.component_type {
                ComponentType::Clock
                | ComponentType::TriStateBuffer
                | ComponentType::SevenSegment
                | ComponentType::Input
                | ComponentType::Output
                | ComponentType::Rom
                | ComponentType::Ram
                | ComponentType::Display
                | ComponentType::Keyboard
                | ComponentType::Uart => return false,
                ComponentType::SubChip(sub_idx) => stack.push(sub_idx),
                _ => {}
            }
        }
        for conn in &bp.connections {
            if let (
                SourcePort::ComponentOutput {
                    component_idx: s, ..
                },
                TargetPort::ComponentInput {
                    component_idx: t, ..
                },
            ) = (conn.source, conn.target)
                && s < n
                && t < n
            {
                adj[s].push(t);
            }
        }
        // Kahn's DAG check (also ensures combinational)
        let mut indeg = vec![0usize; n];
        for edges in &adj {
            for &t in edges {
                indeg[t] += 1;
            }
        }
        let mut q: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
        let mut seen = 0usize;
        while let Some(u) = q.pop() {
            seen += 1;
            for &v in &adj[u] {
                indeg[v] -= 1;
                if indeg[v] == 0 {
                    q.push(v);
                }
            }
        }
        if seen != n {
            return false;
        }
    }
    true
}

fn compile_lut6_supergate_template(
    blueprint_idx: usize,
    library: &[ChipBlueprint],
    raw_cache: &mut HashMap<usize, SubchipTemplate>,
) -> Result<SubchipTemplate, String> {
    let raw_tmpl = compile_subchip_template_with_options(blueprint_idx, library, raw_cache, false)?;
    let blueprint = &library[blueprint_idx];
    let n = blueprint.inputs;

    let mut sim = Simulator::new();
    let mut clocks = Vec::new();
    let mut in_gates = Vec::with_capacity(n);
    for _ in 0..n {
        in_gates.push(sim.add_gate(GateType::Input));
    }
    let (raw_iface, _) = raw_tmpl.instantiate_into(&mut sim, &mut clocks);
    for (i, &in_g) in in_gates.iter().enumerate() {
        for &(tgt_g, port) in &raw_iface.inputs[i] {
            sim.connect(in_g, tgt_g, port);
        }
    }
    sim.calculate_depths();

    let total_combos = 1usize << (2 * n);
    let mut output_tables: Vec<Option<Vec<u8>>> = raw_iface
        .outputs
        .iter()
        .map(|o| match o {
            OutputSource::DrivenByGate(_) => Some(vec![0b00u8; total_combos]),
            _ => None,
        })
        .collect();

    for combo in 0..total_combos {
        for (i, &in_g) in in_gates.iter().enumerate() {
            let val = ((combo >> (2 * (n - 1 - i))) & 0b11) as u8;
            if sim.nodes.states[in_g] != val || combo == 0 {
                sim.nodes.states[in_g] = val;
                sim.enqueue_dependents(in_g);
            }
        }
        if combo == 0 {
            sim.settle()?;
        } else {
            sim.propagate_events(100)?;
        }
        for (out_idx, out_src) in raw_iface.outputs.iter().enumerate() {
            if let OutputSource::DrivenByGate(raw_g) = *out_src
                && let Some(ref mut tbl) = output_tables[out_idx]
            {
                tbl[combo] = sim.get_raw_state(raw_g);
            }
        }
    }

    let mut gate_types = Vec::new();
    let mut lut_specs = Vec::new();
    let mut inputs = vec![Vec::new(); n];
    let mut outputs = Vec::with_capacity(blueprint.outputs);

    for (out_idx, out_src) in raw_iface.outputs.iter().enumerate() {
        match *out_src {
            OutputSource::DrivenByGate(_) => {
                let local_g = gate_types.len();
                gate_types.push(GateType::Lut);
                let tbl = output_tables[out_idx].take().unwrap_or_default();
                lut_specs.push((local_g, n as u8, std::sync::Arc::new(tbl)));
                for (i, input_targets) in inputs.iter_mut().enumerate() {
                    input_targets.push((local_g, i as u8));
                }
                outputs.push(OutputSource::DrivenByGate(local_g));
            }
            OutputSource::PassedThrough(in_idx) => {
                outputs.push(OutputSource::PassedThrough(in_idx))
            }
            OutputSource::Floating => outputs.push(OutputSource::Floating),
        }
    }

    Ok(SubchipTemplate {
        gate_types,
        internal_connections: Vec::new(),
        interface: InstantiatedInterface { inputs, outputs },
        instance_tree: InstanceTree::default(),
        relative_clocks: Vec::new(),
        sleep_domains: Vec::new(),
        lut_specs,
        relative_peripherals: Vec::new(),
        leaf_gate_offsets: vec![None; blueprint.components.len()],
        child_offsets: vec![None; blueprint.components.len()],
    })
}

/// Compiles a `ChipBlueprint` into a reusable `SubchipTemplate` using cached child templates
/// (preventing redundant recursive flattening), arithmetic child/leaf offsets, balanced
/// `BusResolver` trees, and optional 4-state LUT-6 supergate collapsing for closed combinational chips.
pub fn compile_subchip_template_with_options(
    blueprint_idx: usize,
    library: &[ChipBlueprint],
    cache: &mut HashMap<usize, SubchipTemplate>,
    collapse_lut6: bool,
) -> Result<SubchipTemplate, String> {
    if let Some(existing) = cache.get(&blueprint_idx) {
        return Ok(existing.clone());
    }

    let blueprint = library
        .get(blueprint_idx)
        .ok_or_else(|| format!("Blueprint not found at index {}", blueprint_idx))?;

    if collapse_lut6 && is_lut6_collapsible(blueprint_idx, library) {
        let mut raw_cache = HashMap::new();
        let tmpl = compile_lut6_supergate_template(blueprint_idx, library, &mut raw_cache)?;
        cache.insert(blueprint_idx, tmpl.clone());
        return Ok(tmpl);
    }

    // Validate all connections before allocation
    for conn in &blueprint.connections {
        match conn.source {
            SourcePort::ComponentOutput {
                component_idx,
                port_idx,
            } => {
                if component_idx >= blueprint.components.len() {
                    return Err(format!("Invalid source component index {}", component_idx));
                }
                let comp = &blueprint.components[component_idx];
                let (_, out_ports) = comp.port_counts(library);
                if port_idx >= out_ports {
                    return Err(format!("Invalid source port index {}", port_idx));
                }
            }
            SourcePort::ChipInput(idx) => {
                if idx >= blueprint.inputs {
                    return Err(format!("Invalid chip input index {}", idx));
                }
            }
        }
        match conn.target {
            TargetPort::ComponentInput {
                component_idx,
                port_idx,
            } => {
                if component_idx >= blueprint.components.len() {
                    return Err(format!("Invalid target component index {}", component_idx));
                }
                let comp = &blueprint.components[component_idx];
                let (in_ports, _) = comp.port_counts(library);
                if port_idx >= in_ports {
                    return Err(format!("Invalid target port index {}", port_idx));
                }
            }
            TargetPort::ChipOutput(idx) => {
                if idx >= blueprint.outputs {
                    return Err(format!("Invalid chip output index {}", idx));
                }
            }
        }
    }

    // Ensure child SubChip templates are compiled in cache first (O(unique blueprints))
    for comp in &blueprint.components {
        if let ComponentType::SubChip(sub_idx) = comp.component_type
            && !cache.contains_key(&sub_idx)
        {
            compile_subchip_template_with_options(sub_idx, library, cache, collapse_lut6)?;
        }
    }

    let mut scratch_sim = Simulator::new();
    let mut active_clocks = Vec::new();
    let mut component_ports = Vec::with_capacity(blueprint.components.len());
    let mut leaf_gate_offsets = vec![None; blueprint.components.len()];
    let mut child_offsets = vec![None; blueprint.components.len()];
    let mut subchip_sleep_info = Vec::new();
    let mut relative_peripherals = Vec::new();

    for (comp_idx, component) in blueprint.components.iter().enumerate() {
        match &component.component_type {
            ComponentType::Nand => {
                let g = scratch_sim.add_gate(GateType::Nand);
                leaf_gate_offsets[comp_idx] = Some(g);
                component_ports.push((
                    vec![vec![(g, 0)], vec![(g, 1)]],
                    vec![OutputSource::DrivenByGate(g)],
                ));
            }
            ComponentType::TriStateBuffer => {
                let g = scratch_sim.add_gate(GateType::TriStateBuffer);
                leaf_gate_offsets[comp_idx] = Some(g);
                component_ports.push((
                    vec![vec![(g, 0)], vec![(g, 1)]],
                    vec![OutputSource::DrivenByGate(g)],
                ));
            }
            ComponentType::Junction => {
                component_ports.push((vec![vec![]], vec![OutputSource::PassedThrough(0)]));
            }
            ComponentType::BusJoiner | ComponentType::BusSplitter => {
                let w = component.bus_width();
                let outputs: Vec<OutputSource> = (0..w).map(OutputSource::PassedThrough).collect();
                component_ports.push((vec![vec![]; w], outputs));
            }
            ComponentType::Clock => {
                let g = scratch_sim.add_gate(GateType::Input);
                leaf_gate_offsets[comp_idx] = Some(g);
                let period = component.clock_period.unwrap_or(20);
                active_clocks.push(CompiledClock {
                    gate_idx: g,
                    period,
                    counter: 0,
                    visual_id: None,
                });
                component_ports.push((vec![], vec![OutputSource::DrivenByGate(g)]));
            }
            ComponentType::SevenSegment => {
                let mut ins = Vec::with_capacity(8);
                for _ in 0..8 {
                    let g = scratch_sim.add_gate(GateType::Output);
                    ins.push(vec![(g, 0)]);
                }
                component_ports.push((ins, vec![]));
            }
            ComponentType::Rom
            | ComponentType::Ram
            | ComponentType::Display
            | ComponentType::Keyboard
            | ComponentType::Uart => {
                let cfg = component
                    .peripheral_cfg
                    .clone()
                    .or_else(|| PeripheralConfig::default_for(component.component_type))
                    .expect("peripheral config");
                let p_idx = scratch_sim.register_peripheral(comp_idx, &cfg);
                let p = &scratch_sim.peripherals[p_idx];
                let ins: Vec<Vec<(usize, u8)>> =
                    p.input_gates.iter().map(|&g| vec![(g, 0)]).collect();
                let outs: Vec<OutputSource> = p
                    .output_gates
                    .iter()
                    .map(|&g| OutputSource::DrivenByGate(g))
                    .collect();
                relative_peripherals.push((
                    comp_idx,
                    cfg,
                    p.input_gates.clone(),
                    p.output_gates.clone(),
                ));
                component_ports.push((ins, outs));
            }
            ComponentType::SubChip(sub_idx) => {
                let child_tmpl = cache.get(sub_idx).ok_or_else(|| {
                    format!("Missing compiled child template for index {}", sub_idx)
                })?;
                let start_gate = scratch_sim.nodes.capacity();
                let (sub_iface, _) =
                    child_tmpl.instantiate_into(&mut scratch_sim, &mut active_clocks);
                let end_gate = scratch_sim.nodes.capacity();
                child_offsets[comp_idx] = Some((*sub_idx, start_gate));
                for (c_id, c_cfg, c_ins, c_outs) in &child_tmpl.relative_peripherals {
                    relative_peripherals.push((
                        *c_id,
                        c_cfg.clone(),
                        c_ins.iter().map(|&g| start_gate + g).collect(),
                        c_outs.iter().map(|&g| start_gate + g).collect(),
                    ));
                }

                if let Some(sub_bp) = library.get(*sub_idx)
                    && let Some((gating_port, active_high)) =
                        find_gating_input_with_polarity(sub_bp, library)
                {
                    let latches: Vec<usize> = (start_gate..end_gate)
                        .filter(|&g| {
                            g < scratch_sim.nodes.gate_types.len()
                                && scratch_sim.nodes.gate_types[g] == GateType::Nand
                        })
                        .collect();
                    if !latches.is_empty() {
                        subchip_sleep_info.push((
                            comp_idx,
                            gating_port,
                            active_high,
                            (start_gate..end_gate).collect::<Vec<_>>(),
                            latches,
                        ));
                    }
                }

                component_ports.push((sub_iface.inputs, sub_iface.outputs));
            }
            ComponentType::Input | ComponentType::Output => {
                return Err(
                    "Blueprint components cannot contain top-level Input or Output internally"
                        .to_string(),
                );
            }
        }
    }

    let mut connections_map: HashMap<TargetPort, Vec<SourcePort>> = HashMap::new();
    for conn in &blueprint.connections {
        let is_bus = match (conn.source, conn.target) {
            (
                SourcePort::ComponentOutput {
                    component_idx: src_idx,
                    port_idx: src_port,
                },
                TargetPort::ComponentInput {
                    component_idx: tgt_idx,
                    port_idx: tgt_port,
                },
            ) => {
                let src_comp = &blueprint.components[src_idx];
                let tgt_comp = &blueprint.components[tgt_idx];
                src_comp.component_type == ComponentType::BusJoiner
                    && src_port == 0
                    && tgt_comp.component_type == ComponentType::BusSplitter
                    && tgt_port == 0
            }
            _ => false,
        };
        if is_bus {
            let (src_idx, tgt_idx) = match (conn.source, conn.target) {
                (
                    SourcePort::ComponentOutput {
                        component_idx: src_idx,
                        ..
                    },
                    TargetPort::ComponentInput {
                        component_idx: tgt_idx,
                        ..
                    },
                ) => (src_idx, tgt_idx),
                _ => unreachable!(),
            };
            let w = blueprint.components[src_idx].bus_width();
            for i in 0..w {
                connections_map
                    .entry(TargetPort::ComponentInput {
                        component_idx: tgt_idx,
                        port_idx: i,
                    })
                    .or_default()
                    .push(SourcePort::ComponentOutput {
                        component_idx: src_idx,
                        port_idx: i,
                    });
            }
        } else {
            connections_map
                .entry(conn.target)
                .or_default()
                .push(conn.source);
        }
    }

    let context = CompilerContext {
        blueprint,
        component_ports: &component_ports,
        connections_map,
    };

    let mut resolver_cache: HashMap<Vec<usize>, usize> = HashMap::new();
    let mut node_cache: HashMap<TraceNode, OutputSource> = HashMap::new();
    let mut inputs = vec![Vec::new(); blueprint.inputs];

    for (comp_idx, component) in blueprint.components.iter().enumerate() {
        let (input_ports_count, _) = component.port_counts(library);
        for port_idx in 0..input_ports_count {
            let start_node = TraceNode::CompInput {
                component_idx: comp_idx,
                port_idx,
            };
            let driver = context.trace_drivers(
                start_node,
                &mut scratch_sim,
                &mut resolver_cache,
                &mut node_cache,
            );
            match driver {
                OutputSource::DrivenByGate(src_g_idx) => {
                    let targets = &component_ports[comp_idx].0[port_idx];
                    for &(tgt_g_idx, tgt_port) in targets {
                        scratch_sim.connect(src_g_idx, tgt_g_idx, tgt_port);
                    }
                    for &(s_comp_idx, s_gating_port, active_high, ref gates, ref latches) in
                        &subchip_sleep_info
                    {
                        if s_comp_idx == comp_idx && s_gating_port == port_idx {
                            let domain_id = scratch_sim.sleep_domains.len();
                            scratch_sim.register_sleep_domain(SleepDomain::new(
                                domain_id,
                                src_g_idx,
                                active_high,
                                gates.clone(),
                                latches.clone(),
                            ));
                        }
                    }
                }
                OutputSource::PassedThrough(in_idx) => {
                    if in_idx < inputs.len() {
                        let targets = &component_ports[comp_idx].0[port_idx];
                        inputs[in_idx].extend(targets.iter().copied());
                    }
                }
                OutputSource::Floating => {}
            }
        }
    }

    let mut outputs = Vec::with_capacity(blueprint.outputs);
    for j in 0..blueprint.outputs {
        let driver = context.trace_drivers(
            TraceNode::ChipOutput(j),
            &mut scratch_sim,
            &mut resolver_cache,
            &mut node_cache,
        );
        outputs.push(driver);
    }

    let num_gates = scratch_sim.nodes.len();
    let gate_types = scratch_sim.nodes.gate_types[..num_gates].to_vec();

    let mut internal_connections = Vec::new();
    let mut lut_specs = Vec::new();
    for (tgt, &gt) in gate_types.iter().enumerate().take(num_gates) {
        if gt == GateType::Lut {
            if let Some(binding) = scratch_sim.nodes.lut_binding(tgt) {
                lut_specs.push((tgt, binding.num_inputs, binding.table.clone()));
                for p in 0..binding.num_inputs as usize {
                    let src = binding.inputs[p];
                    if src != crate::engine::storage::NO_SOURCE {
                        internal_connections.push((src as usize, tgt, p as u8));
                    }
                }
            }
        } else {
            let src_a = scratch_sim.nodes.sources[tgt][0];
            let src_b = scratch_sim.nodes.sources[tgt][1];
            if src_a != crate::engine::storage::NO_SOURCE {
                internal_connections.push((src_a as usize, tgt, 0));
            }
            if src_b != crate::engine::storage::NO_SOURCE {
                internal_connections.push((src_b as usize, tgt, 1));
            }
        }
    }

    let relative_clocks = active_clocks
        .iter()
        .map(|c| (c.gate_idx, c.period))
        .collect();

    let sleep_domains = scratch_sim
        .sleep_domains
        .iter()
        .map(|d| {
            (
                d.control_gate,
                d.active_high,
                d.gates.clone(),
                d.latch_indices.clone(),
            )
        })
        .collect();

    let tmpl = SubchipTemplate {
        gate_types,
        internal_connections,
        interface: InstantiatedInterface { inputs, outputs },
        instance_tree: InstanceTree::default(),
        relative_clocks,
        sleep_domains,
        lut_specs,
        relative_peripherals,
        leaf_gate_offsets,
        child_offsets,
    };
    cache.insert(blueprint_idx, tmpl.clone());
    Ok(tmpl)
}

pub fn compile_subchip_template(
    blueprint_idx: usize,
    library: &[ChipBlueprint],
) -> Result<SubchipTemplate, String> {
    let mut cache = HashMap::new();
    compile_subchip_template_with_options(blueprint_idx, library, &mut cache, false)
}
