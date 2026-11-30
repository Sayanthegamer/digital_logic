use super::Editor;
use super::types::*;
use crate::editor::math::{Rect, Vec2};
use crate::engine::ComponentType;

fn get_wire_bounds(src_pos: Vec2, tgt_pos: Vec2, offset: f32, tgt_port: usize) -> Rect {
    let segments = Editor::compute_wire_segments_world(src_pos, tgt_pos, offset, tgt_port);
    let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut min_y, mut max_y) = (f32::INFINITY, f32::NEG_INFINITY);
    for (a, b) in segments {
        for p in [a, b] {
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
    }
    Rect::new(min_x, min_y, max_x - min_x, max_y - min_y)
}

impl Editor {
    pub fn handle_canvas_left_release(&mut self, mouse_pos_world: Vec2) {
        self.canvas.dragging_wire = None;
        self.canvas.alignment_guides.clear();
        // If it was an Input component and it was clicked (not dragged far)
        if let Some(comp_id) = self.canvas.dragging_comp_id
            && self.canvas.drag_dist_pixels < 5.0
        {
            let comp_type = self.get_component(comp_id).map(|c| c.comp_type);
            if comp_type == Some(ComponentType::Input)
                && let Some(&gate_idx) = self.engine.visual_to_sim_map.get(&comp_id)
            {
                let curr_val = self.read_gate_state(gate_idx);
                self.set_input_and_sync(gate_idx, !curr_val);
            }
        }

        // If drag selection box was active, parse selection
        if let Some(start) = self.canvas.selection_box_start {
            let end = mouse_pos_world;
            let x_min = start.x.min(end.x);
            let x_max = start.x.max(end.x);
            let y_min = start.y.min(end.y);
            let y_max = start.y.max(end.y);

            let box_w = x_max - x_min;
            let box_h = y_max - y_min;

            if box_w > 5.0 || box_h > 5.0 {
                self.canvas.selected_comp_ids.clear();
                self.canvas.selected_connections.clear();
                self.canvas.selected_comp_id = None;
                let box_rect = Rect::new(x_min, y_min, box_w, box_h);

                if self.canvas.spatial_grid.item_cells.len() != self.circuit.components.len()
                    || self.canvas.wire_spatial_grid.item_cells.len()
                        != self.circuit.connections.len()
                {
                    self.rebuild_comp_map();
                    self.rebuild_spatial_grid();
                }

                for cid in self.canvas.spatial_grid.query_rect(box_rect) {
                    if let Some(comp) = self.get_component(cid) {
                        let comp_rect = Rect::new(comp.pos.x, comp.pos.y, comp.width, comp.height);
                        if comp_rect.overlaps(&box_rect) {
                            self.canvas.selected_comp_ids.insert(comp.id);
                        }
                    }
                }

                for conn in &self.canvas.wire_spatial_grid.query_rect(box_rect) {
                    if let (Some(src), Some(tgt)) = (
                        self.get_component(conn.src_comp_id),
                        self.get_component(conn.tgt_comp_id),
                    ) {
                        let (_, outputs) = self.get_component_ports_count_with_width(
                            src.comp_type,
                            Some(src.bus_width()),
                        );
                        let (inputs, _) = self.get_component_ports_count_with_width(
                            tgt.comp_type,
                            Some(tgt.bus_width()),
                        );
                        let src_pos = src.output_port_pos(conn.src_port, outputs);
                        let tgt_pos = tgt.input_port_pos(conn.tgt_port, inputs);

                        let offset = self.get_connection_routing_offset(conn);
                        let wire_rect = get_wire_bounds(src_pos, tgt_pos, offset, conn.tgt_port);
                        if wire_rect.overlaps(&box_rect) {
                            self.canvas.selected_connections.insert(*conn);
                        }
                    }
                }
                if self.canvas.selected_comp_ids.len() == 1 {
                    self.canvas.selected_comp_id =
                        self.canvas.selected_comp_ids.iter().next().copied();
                }
            } else {
                self.canvas.selected_comp_ids.clear();
                self.canvas.selected_connections.clear();
                self.canvas.selected_comp_id = None;
            }
            self.canvas.selection_box_start = None;
        }

        // End drag: push compact MoveComponents delta command and recompute affected wires only
        let was_dragging_comp = self.canvas.dragging_comp_id.is_some();
        let mut affected_comps = std::collections::HashSet::new();
        let mut moves = Vec::new();
        if let Some(id) = self.canvas.dragging_comp_id {
            affected_comps.insert(id);
        }
        for (&id, &start_pos) in &self.canvas.drag_start_positions {
            affected_comps.insert(id);
            if let Some(c) = self.get_component(id)
                && c.pos != start_pos
            {
                moves.push((id, start_pos, c.pos));
            }
        }
        if !self.canvas.drag_snapshot_pushed && !moves.is_empty() {
            self.push_undo_command(crate::editor::state::UndoCommand::MoveComponents(moves));
        }

        self.canvas.dragging_comp_id = None;
        self.canvas.drag_start_positions.clear();
        self.canvas.dragging_annotation_idx = None;
        self.canvas.drag_snapshot_pushed = false;

        if was_dragging_comp {
            let filter = (!affected_comps.is_empty()).then_some(&affected_comps);
            self.recompute_wire_offsets(filter);
        }

        // Handle wiring connection release
        if let Some((src_id, src_port, src_is_input)) = self.canvas.active_wire_drag {
            let mut connection_made = false;

            if let Some((tgt_id, tgt_port, tgt_is_input)) = self.canvas.hovered_port
                && tgt_is_input != src_is_input
                && tgt_id != src_id
            {
                if self.canvas.frame_input.shift_down {
                    if self.connect_wire_bundle(
                        src_id,
                        src_port,
                        src_is_input,
                        tgt_id,
                        tgt_port,
                        tgt_is_input,
                    ) > 0
                    {
                        connection_made = true;
                    }
                } else {
                    let (out_id, out_port, in_id, in_port) = if src_is_input {
                        (tgt_id, tgt_port, src_id, src_port)
                    } else {
                        (src_id, src_port, tgt_id, tgt_port)
                    };

                    let is_junction = self
                        .get_component(in_id)
                        .is_some_and(|c| c.comp_type == crate::engine::ComponentType::Junction);
                    let mut replaced = Vec::new();
                    if !is_junction {
                        self.circuit.connections.retain(|c| {
                            let drop_conn = c.tgt_comp_id == in_id && c.tgt_port == in_port;
                            if drop_conn {
                                replaced.push(*c);
                            }
                            !drop_conn
                        });
                    }

                    self.circuit.connections.retain(|c| {
                        !(c.src_comp_id == out_id
                            && c.src_port == out_port
                            && c.tgt_comp_id == in_id
                            && c.tgt_port == in_port)
                    });

                    let new_conn = VisualConnection {
                        src_comp_id: out_id,
                        src_port: out_port,
                        tgt_comp_id: in_id,
                        tgt_port: in_port,
                    };
                    self.circuit.connections.push(new_conn);
                    self.push_undo_command(crate::editor::state::UndoCommand::AddConnection {
                        conn: new_conn,
                        replaced,
                    });
                    connection_made = true;
                }
            }

            self.canvas.active_wire_drag = None;
            if connection_made {
                self.compile();
            }
        }
    }
}
