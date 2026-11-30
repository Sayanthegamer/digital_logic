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
                        return self.engine.simulator.get_state(g_idx);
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
                        return self.engine.simulator.get_state(g_idx);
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
                        return self.engine.simulator.get_raw_state(g_idx);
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
                        return self.engine.simulator.get_raw_state(g_idx);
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
                    ComponentType::Input | ComponentType::Output | ComponentType::SevenSegment => {
                        OutputSource::Floating
                    }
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
}
