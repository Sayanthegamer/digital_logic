use crate::engine::{
    ChipBlueprint, Component, ComponentType, OutputSource, SourcePort, TargetPort, TraceNode,
};
use std::collections::HashSet;

use super::Editor;

impl Editor {
    pub fn get_inspected_blueprint_and_components(
        &self,
    ) -> Option<(&ChipBlueprint, Vec<Component>)> {
        if self.canvas.inspection_path.is_empty() {
            return None;
        }

        let bp_idx = self.get_blueprint_idx_for_path(&self.canvas.inspection_path)?;
        let blueprint = self.engine.library.get(bp_idx)?;
        Some((blueprint, blueprint.components.clone()))
    }

    pub fn get_blueprint_idx_for_path(&self, path: &[usize]) -> Option<usize> {
        if path.is_empty() {
            return None;
        }
        let first_comp_id = path[0];
        let curr_comp = self.get_component(first_comp_id)?;
        let mut curr_bp_idx = match curr_comp.comp_type {
            ComponentType::SubChip(idx) => idx,
            _ => return None,
        };

        for &comp_idx in path.iter().skip(1) {
            let blueprint = self.engine.library.get(curr_bp_idx)?;
            if comp_idx < blueprint.components.len() {
                let next_comp = &blueprint.components[comp_idx];
                curr_bp_idx = match next_comp.component_type {
                    ComponentType::SubChip(idx) => idx,
                    _ => return None,
                };
            } else {
                return None;
            }
        }
        Some(curr_bp_idx)
    }

    pub fn get_node_state_at_path(&self, node: &TraceNode, path: &[usize]) -> bool {
        let mut visited_paths = HashSet::new();
        self.get_node_state_at_path_inner(node, path, &mut visited_paths)
    }

    fn get_node_state_at_path_inner(
        &self,
        node: &TraceNode,
        path: &[usize],
        visited_paths: &mut HashSet<(Vec<usize>, TraceNode)>,
    ) -> bool {
        if !visited_paths.insert((path.to_vec(), *node)) {
            return false;
        }

        if path.is_empty() {
            match node {
                TraceNode::ChipInput(idx) => {
                    let inputs: Vec<&super::types::VisualComponent> = self
                        .circuit
                        .components
                        .iter()
                        .filter(|c| c.comp_type == ComponentType::Input)
                        .collect();
                    if let Some(comp) = inputs.get(*idx)
                        && let Some(&g_idx) = self.engine.visual_to_sim_map.get(&comp.id)
                    {
                        return self.read_gate_state(g_idx);
                    }
                }
                TraceNode::CompOutput {
                    component_idx,
                    port_idx,
                } => {
                    if let Some(&g_idx) = self
                        .engine
                        .port_to_sim_gate_map
                        .get(&(*component_idx, *port_idx))
                    {
                        return self.read_gate_state(g_idx);
                    }
                }
                TraceNode::CompInput {
                    component_idx,
                    port_idx,
                } => {
                    if let Some(conn) = self
                        .circuit
                        .connections
                        .iter()
                        .find(|c| c.tgt_comp_id == *component_idx && c.tgt_port == *port_idx)
                    {
                        let src_node = TraceNode::CompOutput {
                            component_idx: conn.src_comp_id,
                            port_idx: conn.src_port,
                        };
                        return self.get_node_state_at_path_inner(&src_node, &[], visited_paths);
                    }
                }
                _ => {}
            }
            return false;
        }

        let parent_path = &path[..path.len() - 1];
        let comp_id_in_parent = path[path.len() - 1];

        if let Some(bp_idx) = self.get_blueprint_idx_for_path(path)
            && let Some(blueprint) = self.engine.library.get(bp_idx)
        {
            let driver = self.trace_local_driver(node, blueprint, path);

            match driver {
                OutputSource::DrivenByGate(g_idx) => self.read_gate_state(g_idx),
                OutputSource::PassedThrough(in_idx) => {
                    let parent_node = TraceNode::CompInput {
                        component_idx: comp_id_in_parent,
                        port_idx: in_idx,
                    };
                    self.get_node_state_at_path_inner(&parent_node, parent_path, visited_paths)
                }
                OutputSource::Floating => false,
            }
        } else {
            false
        }
    }

    pub fn get_raw_node_state_at_path(&self, node: &TraceNode, path: &[usize]) -> u8 {
        let mut visited_paths = HashSet::new();
        self.get_raw_node_state_at_path_inner(node, path, &mut visited_paths)
    }

    fn get_raw_node_state_at_path_inner(
        &self,
        node: &TraceNode,
        path: &[usize],
        visited_paths: &mut HashSet<(Vec<usize>, TraceNode)>,
    ) -> u8 {
        if !visited_paths.insert((path.to_vec(), *node)) {
            return 0b00;
        }

        if path.is_empty() {
            match node {
                TraceNode::ChipInput(idx) => {
                    let inputs: Vec<&super::types::VisualComponent> = self
                        .circuit
                        .components
                        .iter()
                        .filter(|c| c.comp_type == ComponentType::Input)
                        .collect();
                    if let Some(comp) = inputs.get(*idx)
                        && let Some(&g_idx) = self.engine.visual_to_sim_map.get(&comp.id)
                    {
                        return self.read_gate_raw_state(g_idx);
                    }
                }
                TraceNode::CompOutput {
                    component_idx,
                    port_idx,
                } => {
                    if let Some(&g_idx) = self
                        .engine
                        .port_to_sim_gate_map
                        .get(&(*component_idx, *port_idx))
                    {
                        return self.read_gate_raw_state(g_idx);
                    }
                }
                TraceNode::CompInput {
                    component_idx,
                    port_idx,
                } => {
                    if let Some(conn) = self
                        .circuit
                        .connections
                        .iter()
                        .find(|c| c.tgt_comp_id == *component_idx && c.tgt_port == *port_idx)
                    {
                        let src_node = TraceNode::CompOutput {
                            component_idx: conn.src_comp_id,
                            port_idx: conn.src_port,
                        };
                        return self.get_raw_node_state_at_path_inner(
                            &src_node,
                            &[],
                            visited_paths,
                        );
                    }
                }
                _ => {}
            }
            return 0b00;
        }

        let parent_path = &path[..path.len() - 1];
        let comp_id_in_parent = path[path.len() - 1];

        if let Some(bp_idx) = self.get_blueprint_idx_for_path(path)
            && let Some(blueprint) = self.engine.library.get(bp_idx)
        {
            let driver = self.trace_local_driver(node, blueprint, path);

            match driver {
                OutputSource::DrivenByGate(g_idx) => self.read_gate_raw_state(g_idx),
                OutputSource::PassedThrough(in_idx) => {
                    let parent_node = TraceNode::CompInput {
                        component_idx: comp_id_in_parent,
                        port_idx: in_idx,
                    };
                    self.get_raw_node_state_at_path_inner(&parent_node, parent_path, visited_paths)
                }
                OutputSource::Floating => 0b00,
            }
        } else {
            0b00
        }
    }

    pub(crate) fn trace_local_driver(
        &self,
        node: &TraceNode,
        blueprint: &ChipBlueprint,
        path: &[usize],
    ) -> OutputSource {
        let mut visited = HashSet::new();
        self.trace_local_driver_visited(node, blueprint, path, &mut visited)
    }

    fn trace_local_driver_visited(
        &self,
        node: &TraceNode,
        blueprint: &ChipBlueprint,
        path: &[usize],
        visited: &mut HashSet<TraceNode>,
    ) -> OutputSource {
        if !visited.insert(*node) {
            return OutputSource::Floating;
        }

        match node {
            TraceNode::CompOutput {
                component_idx,
                port_idx,
            } => {
                let Some(component) = blueprint.components.get(*component_idx) else {
                    return OutputSource::Floating;
                };
                match component.component_type {
                    ComponentType::Nand | ComponentType::Clock | ComponentType::TriStateBuffer => {
                        if let Some(gate_idx) = self
                            .engine
                            .instance_tree
                            .get_instance(path, *component_idx)
                            .and_then(|node| node.gate_idx)
                        {
                            OutputSource::DrivenByGate(gate_idx)
                        } else if let Some(&top_comp_id) = path.first()
                            && let Some(top_node) =
                                self.engine.instance_tree.sub_instances.get(&top_comp_id)
                            && let (Some(base), Some(bp_idx)) =
                                (top_node.base_gate, top_node.blueprint_idx)
                            && let Some(tmpl) = self
                                .engine
                                .raw_template_cache
                                .get(&bp_idx)
                                .or_else(|| self.engine.template_cache.get(&bp_idx))
                            && let Some(rel_gate) = tmpl.resolve_component_gate(
                                &path[1..],
                                *component_idx,
                                if self.engine.raw_template_cache.contains_key(&bp_idx) {
                                    &self.engine.raw_template_cache
                                } else {
                                    &self.engine.template_cache
                                },
                            )
                        {
                            OutputSource::DrivenByGate(base + rel_gate)
                        } else {
                            OutputSource::Floating
                        }
                    }
                    ComponentType::SubChip(_) => {
                        if let Some(outputs) = self
                            .engine
                            .instance_tree
                            .get_instance(path, *component_idx)
                            .map(|node| &node.outputs)
                        {
                            if *port_idx < outputs.len() {
                                outputs[*port_idx]
                            } else {
                                OutputSource::Floating
                            }
                        } else if let Some(&top_comp_id) = path.first()
                            && let Some(top_node) =
                                self.engine.instance_tree.sub_instances.get(&top_comp_id)
                            && let (Some(base), Some(bp_idx)) =
                                (top_node.base_gate, top_node.blueprint_idx)
                            && let Some(tmpl) = self
                                .engine
                                .raw_template_cache
                                .get(&bp_idx)
                                .or_else(|| self.engine.template_cache.get(&bp_idx))
                            && let Some(outs) = tmpl.resolve_subchip_outputs(
                                &path[1..],
                                *component_idx,
                                if self.engine.raw_template_cache.contains_key(&bp_idx) {
                                    &self.engine.raw_template_cache
                                } else {
                                    &self.engine.template_cache
                                },
                            )
                        {
                            match outs.get(*port_idx).copied() {
                                Some(OutputSource::DrivenByGate(rel)) => {
                                    OutputSource::DrivenByGate(base + rel)
                                }
                                Some(other) => other,
                                None => OutputSource::Floating,
                            }
                        } else {
                            OutputSource::Floating
                        }
                    }
                    ComponentType::Junction => {
                        let in_node = TraceNode::CompInput {
                            component_idx: *component_idx,
                            port_idx: 0,
                        };
                        self.trace_local_driver_visited(&in_node, blueprint, path, visited)
                    }
                    ComponentType::BusJoiner | ComponentType::BusSplitter => {
                        let in_node = TraceNode::CompInput {
                            component_idx: *component_idx,
                            port_idx: *port_idx,
                        };
                        self.trace_local_driver_visited(&in_node, blueprint, path, visited)
                    }
                    ComponentType::Rom | ComponentType::Ram | ComponentType::Keyboard => {
                        if let Some(outputs) = self
                            .engine
                            .instance_tree
                            .get_instance(path, *component_idx)
                            .map(|node| &node.outputs)
                            && *port_idx < outputs.len()
                        {
                            outputs[*port_idx]
                        } else {
                            OutputSource::Floating
                        }
                    }
                    ComponentType::Input
                    | ComponentType::Output
                    | ComponentType::SevenSegment
                    | ComponentType::Display
                    | ComponentType::Uart => OutputSource::Floating,
                }
            }
            TraceNode::CompInput {
                component_idx,
                port_idx,
            } => {
                let conn = blueprint.connections.iter().find(|c| {
                    c.target
                        == TargetPort::ComponentInput {
                            component_idx: *component_idx,
                            port_idx: *port_idx,
                        }
                });

                if let Some(c) = conn {
                    match c.source {
                        SourcePort::ChipInput(i) => OutputSource::PassedThrough(i),
                        SourcePort::ComponentOutput {
                            component_idx: src_c,
                            port_idx: src_p,
                        } => self.trace_local_driver_visited(
                            &TraceNode::CompOutput {
                                component_idx: src_c,
                                port_idx: src_p,
                            },
                            blueprint,
                            path,
                            visited,
                        ),
                    }
                } else {
                    OutputSource::Floating
                }
            }
            TraceNode::ChipOutput(out_idx) => {
                let conn = blueprint
                    .connections
                    .iter()
                    .find(|c| c.target == TargetPort::ChipOutput(*out_idx));

                if let Some(c) = conn {
                    match c.source {
                        SourcePort::ChipInput(i) => OutputSource::PassedThrough(i),
                        SourcePort::ComponentOutput {
                            component_idx: src_c,
                            port_idx: src_p,
                        } => self.trace_local_driver_visited(
                            &TraceNode::CompOutput {
                                component_idx: src_c,
                                port_idx: src_p,
                            },
                            blueprint,
                            path,
                            visited,
                        ),
                    }
                } else {
                    OutputSource::Floating
                }
            }
            TraceNode::ChipInput(idx) => OutputSource::PassedThrough(*idx),
        }
    }

    pub(crate) fn count_blueprint_primitive_gates(&self, bp_idx: usize) -> usize {
        fn count_inner(
            library: &[ChipBlueprint],
            bp_idx: usize,
            memo: &mut std::collections::HashMap<usize, usize>,
            depth: usize,
        ) -> usize {
            if depth > 64 {
                return 0;
            }
            if let Some(&cached) = memo.get(&bp_idx) {
                return cached;
            }
            let Some(bp) = library.get(bp_idx) else {
                return 0;
            };
            let mut total = 0usize;
            for c in &bp.components {
                match c.component_type {
                    ComponentType::SubChip(sub_idx) => {
                        total += count_inner(library, sub_idx, memo, depth + 1);
                    }
                    ComponentType::Nand | ComponentType::Clock | ComponentType::TriStateBuffer => {
                        total += 1;
                    }
                    _ => {}
                }
            }
            memo.insert(bp_idx, total);
            total
        }
        let mut memo = std::collections::HashMap::new();
        count_inner(&self.engine.library, bp_idx, &mut memo, 0)
    }

    pub(crate) fn read_cached_node_raw_state(
        &self,
        node: &TraceNode,
        cache: &crate::editor::state::InspectionCache,
    ) -> u8 {
        if let Some(driver) = cache.node_drivers.get(node) {
            let path = &cache.path;
            match driver {
                OutputSource::DrivenByGate(g_idx) => self.read_gate_raw_state(*g_idx),
                OutputSource::PassedThrough(in_idx) => {
                    if path.is_empty() {
                        0b00
                    } else {
                        let parent_path = &path[..path.len() - 1];
                        let comp_id_in_parent = path[path.len() - 1];
                        let parent_node = TraceNode::CompInput {
                            component_idx: comp_id_in_parent,
                            port_idx: *in_idx,
                        };
                        self.get_raw_node_state_at_path(&parent_node, parent_path)
                    }
                }
                OutputSource::Floating => 0b00,
            }
        } else {
            self.get_raw_node_state_at_path(node, &cache.path)
        }
    }

    pub fn build_inspection_cache(&self) -> Option<crate::editor::state::InspectionCache> {
        use crate::editor::math::Vec2;
        use crate::editor::state::{InspectionCache, WorldGap};
        use crate::editor::types::{VisualComponent, VisualConnection};
        use crate::editor::wire_junctions::{
            JunctionType, RouteInputWire, RouteObstacle, compute_routed_wires_pure,
        };
        use std::collections::HashMap;

        let path = self.canvas.inspection_path.clone();
        if path.is_empty() {
            return None;
        }
        let bp_idx = self.get_blueprint_idx_for_path(&path)?;
        let blueprint = self.engine.library.get(bp_idx)?;

        // Build full VisualComponents for internal blueprint blocks so width/height match Main Canvas identically
        let mut internal_comps = Vec::with_capacity(blueprint.components.len());
        for (i, c) in blueprint.components.iter().enumerate() {
            let (w, h) = self.get_component_dimensions_full(
                c.component_type,
                c.bus_width,
                c.peripheral_cfg.as_ref(),
            );
            internal_comps.push(VisualComponent {
                id: 10_000 + i,
                comp_type: c.component_type,
                pos: Vec2::new(c.pos.0, c.pos.1),
                width: w,
                height: h,
                label: self.get_component_label(c.component_type),
                clock_period: c.clock_period,
                bus_width: c.bus_width,
                color: None,
                peripheral_cfg: c.peripheral_cfg.clone(),
            });
        }

        // Resolve any horizontal overlaps created by compact/dynamic chip widths
        crate::editor::layout::resolve_horizontal_overlaps(&mut internal_comps, 56.0);

        let mut min_x = f32::MAX;
        let mut max_x = f32::MIN;
        let mut min_y = f32::MAX;
        let mut max_y = f32::MIN;
        for c in &internal_comps {
            min_x = min_x.min(c.pos.x);
            max_x = max_x.max(c.pos.x + c.width);
            min_y = min_y.min(c.pos.y);
            max_y = max_y.max(c.pos.y + c.height);
        }
        if min_x > max_x {
            min_x = 200.0;
            max_x = 600.0;
            min_y = 100.0;
            max_y = 100.0;
        }

        let input_x = min_x - 160.0;
        let output_x = max_x + 160.0;
        let spacing_y = 60.0;
        let center_y = (min_y + max_y) * 0.5;
        let inputs_height = (blueprint.inputs.max(1) - 1) as f32 * spacing_y;
        let outputs_height = (blueprint.outputs.max(1) - 1) as f32 * spacing_y;
        let input_y_start = center_y - inputs_height * 0.5;
        let output_y_start = center_y - outputs_height * 0.5;

        let input_positions: Vec<Vec2> = (0..blueprint.inputs)
            .map(|i| Vec2::new(input_x, input_y_start + i as f32 * spacing_y))
            .collect();
        let output_positions: Vec<Vec2> = (0..blueprint.outputs)
            .map(|o| Vec2::new(output_x, output_y_start + o as f32 * spacing_y))
            .collect();

        let mut input_names = Vec::with_capacity(blueprint.inputs);
        for i in 0..blueprint.inputs {
            input_names.push(
                blueprint
                    .input_names
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| format!("IN {i}")),
            );
        }
        let mut output_names = Vec::with_capacity(blueprint.outputs);
        for o in 0..blueprint.outputs {
            output_names.push(
                blueprint
                    .output_names
                    .get(o)
                    .cloned()
                    .unwrap_or_else(|| format!("OUT {o}")),
            );
        }

        // Convert blueprint connections into VisualConnections + call unified corridor router
        let mut connections = Vec::with_capacity(blueprint.connections.len());
        let mut route_inputs = Vec::with_capacity(blueprint.connections.len());

        let comp_port_counts: Vec<(usize, usize)> = internal_comps
            .iter()
            .map(|vc| self.get_component_ports_count_for(vc))
            .collect();

        for conn in &blueprint.connections {
            let (src_id, src_port, src_pos, src_node) = match conn.source {
                SourcePort::ChipInput(i) => (
                    i,
                    0,
                    input_positions.get(i).copied().unwrap_or(Vec2::ZERO),
                    TraceNode::ChipInput(i),
                ),
                SourcePort::ComponentOutput {
                    component_idx,
                    port_idx,
                } => {
                    let pos = if let Some(vc) = internal_comps.get(component_idx) {
                        vc.output_port_pos(port_idx, comp_port_counts[component_idx].1)
                    } else {
                        Vec2::ZERO
                    };
                    (
                        10_000 + component_idx,
                        port_idx,
                        pos,
                        TraceNode::CompOutput {
                            component_idx,
                            port_idx,
                        },
                    )
                }
            };

            let (tgt_id, tgt_port, tgt_pos) = match conn.target {
                TargetPort::ChipOutput(o) => (
                    20_000 + o,
                    0,
                    output_positions.get(o).copied().unwrap_or(Vec2::ZERO),
                ),
                TargetPort::ComponentInput {
                    component_idx,
                    port_idx,
                } => {
                    let pos = if let Some(vc) = internal_comps.get(component_idx) {
                        vc.input_port_pos(port_idx, comp_port_counts[component_idx].0)
                    } else {
                        Vec2::ZERO
                    };
                    (10_000 + component_idx, port_idx, pos)
                }
            };

            let is_bus = match conn.source {
                SourcePort::ComponentOutput {
                    component_idx,
                    port_idx,
                } => internal_comps
                    .get(component_idx)
                    .is_some_and(|c| c.comp_type == ComponentType::BusJoiner && port_idx == 0),
                _ => false,
            } || match conn.target {
                TargetPort::ComponentInput {
                    component_idx,
                    port_idx,
                } => internal_comps
                    .get(component_idx)
                    .is_some_and(|c| c.comp_type == ComponentType::BusSplitter && port_idx == 0),
                _ => false,
            };

            let synth = VisualConnection {
                src_comp_id: src_id,
                src_port,
                tgt_comp_id: tgt_id,
                tgt_port,
            };
            connections.push((synth, src_node, is_bus));
            route_inputs.push(RouteInputWire {
                conn: synth,
                src_pos,
                tgt_pos,
                manual_nudge: 0.0,
            });
        }

        let obstacles: Vec<RouteObstacle> = internal_comps
            .iter()
            .filter(|c| c.comp_type != ComponentType::Junction)
            .map(|c| RouteObstacle {
                id: c.id,
                x1: c.pos.x - 8.0,
                y1: c.pos.y - 8.0,
                x2: c.pos.x + c.width + 8.0,
                y2: c.pos.y + c.height + 8.0,
            })
            .collect();

        let routed = compute_routed_wires_pure(&route_inputs, &obstacles);

        // Compute world-space crossings & T-junctions once for Look Inside
        let mut all_segs: Vec<(Vec2, Vec2, usize)> = Vec::new();
        for (idx, rw) in route_inputs.iter().enumerate() {
            let off = routed.offsets.get(&rw.conn).copied().unwrap_or(0.0);
            let det = routed.detours.get(&rw.conn).copied();
            let segs = Self::compute_wire_segments_screen_with_detour(
                rw.src_pos,
                rw.tgt_pos,
                off,
                det,
                rw.conn.tgt_port,
                1.0,
            );
            for (a, b) in segs {
                if a.distance(b) > 0.5 {
                    all_segs.push((a, b, idx));
                }
            }
        }

        let mut upper_gaps: HashMap<VisualConnection, Vec<WorldGap>> = HashMap::new();
        let mut t_junctions: Vec<(Vec2, VisualConnection)> = Vec::new();
        let mut seen_crossings: std::collections::HashSet<(i32, i32)> =
            std::collections::HashSet::new();
        let mut seen_tj: std::collections::HashSet<(i32, i32)> = std::collections::HashSet::new();

        for i in 0..all_segs.len() {
            let (a1, b1, ci) = all_segs[i];
            let h1 = (a1.y - b1.y).abs() < (a1.x - b1.x).abs();
            for &(a2, b2, cj) in &all_segs[(i + 1)..] {
                if ci == cj {
                    continue;
                }
                let h2 = (a2.y - b2.y).abs() < (a2.x - b2.x).abs();
                if h1 == h2 {
                    continue;
                }
                let (h_a, h_b, h_ci, v_a, v_b, v_ci) = if h1 {
                    (a1, b1, ci, a2, b2, cj)
                } else {
                    (a2, b2, cj, a1, b1, ci)
                };
                let h_min_x = h_a.x.min(h_b.x);
                let h_max_x = h_a.x.max(h_b.x);
                let h_y = (h_a.y + h_b.y) * 0.5;
                let v_min_y = v_a.y.min(v_b.y);
                let v_max_y = v_a.y.max(v_b.y);
                let v_x = (v_a.x + v_b.x) * 0.5;

                let conn_h = route_inputs[h_ci].conn;
                let conn_v = route_inputs[v_ci].conn;
                let same_net =
                    conn_h.src_comp_id == conn_v.src_comp_id && conn_h.src_port == conn_v.src_port;

                if same_net {
                    let x_on = v_x >= h_min_x - 2.0 && v_x <= h_max_x + 2.0;
                    let y_on = h_y >= v_min_y - 2.0 && h_y <= v_max_y + 2.0;
                    let strict = (v_x > h_min_x + 5.0 && v_x < h_max_x - 5.0)
                        || (h_y > v_min_y + 5.0 && h_y < v_max_y - 5.0);
                    if x_on && y_on && strict {
                        let key = ((v_x / 3.0).round() as i32, (h_y / 3.0).round() as i32);
                        if seen_tj.insert(key) {
                            t_junctions.push((Vec2::new(v_x, h_y), conn_h));
                        }
                    }
                } else if v_x > h_min_x + 5.0
                    && v_x < h_max_x - 5.0
                    && h_y > v_min_y + 5.0
                    && h_y < v_max_y - 5.0
                {
                    let key = ((v_x / 3.0).round() as i32, (h_y / 3.0).round() as i32);
                    if seen_crossings.insert(key) {
                        upper_gaps.entry(conn_h).or_default().push(WorldGap {
                            point_world: Vec2::new(v_x, h_y),
                            lower_conn: conn_v,
                        });
                    }
                }
            }
        }
        let _ = JunctionType::Connected;

        // Pre-resolve every local TraceNode -> OutputSource once so draw loop runs in O(1)
        let mut node_drivers = HashMap::new();
        for i in 0..blueprint.inputs {
            let n = TraceNode::ChipInput(i);
            node_drivers.insert(n, self.trace_local_driver(&n, blueprint, &path));
        }
        for o in 0..blueprint.outputs {
            let n = TraceNode::ChipOutput(o);
            node_drivers.insert(n, self.trace_local_driver(&n, blueprint, &path));
        }
        for (c_idx, &(in_c, out_c)) in comp_port_counts.iter().enumerate() {
            for p in 0..in_c {
                let n = TraceNode::CompInput {
                    component_idx: c_idx,
                    port_idx: p,
                };
                node_drivers.insert(n, self.trace_local_driver(&n, blueprint, &path));
            }
            for p in 0..out_c {
                let n = TraceNode::CompOutput {
                    component_idx: c_idx,
                    port_idx: p,
                };
                node_drivers.insert(n, self.trace_local_driver(&n, blueprint, &path));
            }
        }

        Some(InspectionCache {
            path,
            bp_idx,
            bp_name: blueprint.name.clone(),
            input_names,
            output_names,
            input_positions,
            output_positions,
            internal_comps,
            connections,
            wire_offsets: routed.offsets,
            wire_detours: routed.detours,
            upper_gaps,
            t_junctions,
            node_drivers,
        })
    }
}
