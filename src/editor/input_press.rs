use super::Editor;
use super::types::*;
use crate::editor::math::{Rect, Vec2};
use crate::engine::ComponentType;

impl Editor {
    pub fn handle_canvas_left_press(&mut self, mouse_pos_world: Vec2) {
        self.ui.show_context_menu = None;
        // Click on floating corner minimap to pan camera smoothly
        if self.ui.show_minimap && self.circuit.components.len() >= 12 {
            let sw = self.screen_width();
            let sh = self.screen_height();
            let (vx, vy, vw, vh) = self.ui.canvas_viewport.unwrap_or((0.0, 0.0, sw, sh));
            if vw > 360.0 && vh > 240.0 {
                let map_w = 136.0;
                let map_h = 88.0;
                let mx = vx + vw - map_w - 14.0;
                let my = vy + vh - map_h - 14.0;
                let screen_pt = self.to_screen_space(mouse_pos_world);
                if screen_pt.x >= mx
                    && screen_pt.x <= mx + map_w
                    && screen_pt.y >= my
                    && screen_pt.y <= my + map_h
                {
                    let (mut wmin_x, mut wmin_y) = (f32::MAX, f32::MAX);
                    let (mut wmax_x, mut wmax_y) = (f32::MIN, f32::MIN);
                    for c in &self.circuit.components {
                        wmin_x = wmin_x.min(c.pos.x);
                        wmin_y = wmin_y.min(c.pos.y);
                        wmax_x = wmax_x.max(c.pos.x + c.width);
                        wmax_y = wmax_y.max(c.pos.y + c.height);
                    }
                    let span_x = (wmax_x - wmin_x).max(100.0);
                    let span_y = (wmax_y - wmin_y).max(100.0);
                    let scale = ((map_w - 12.0) / span_x).min((map_h - 12.0) / span_y);
                    let target_wx = wmin_x + ((screen_pt.x - (mx + 6.0)) / scale);
                    let target_wy = wmin_y + ((screen_pt.y - (my + 6.0)) / scale);
                    let center_screen = Vec2::new(vx + vw * 0.5, vy + vh * 0.5);
                    self.canvas.target_pan =
                        Some(center_screen - Vec2::new(target_wx, target_wy) * self.canvas.zoom);
                    return;
                }
            }
        }

        let mut clicked_something = false;

        let shift_down = self.canvas.frame_input.shift_down;
        let ctrl_down = self.canvas.frame_input.ctrl_down;
        let bypass_wiring = shift_down || ctrl_down;

        if !bypass_wiring && let Some((comp_id, port_idx, is_input)) = self.canvas.hovered_port {
            self.canvas.active_wire_drag = Some((comp_id, port_idx, is_input));
            clicked_something = true;
        }

        if !clicked_something {
            if self.canvas.spatial_grid.item_cells.len() != self.circuit.components.len()
                || self.canvas.wire_spatial_grid.item_cells.len() != self.circuit.connections.len()
            {
                self.rebuild_comp_map();
                self.rebuild_spatial_grid();
            }

            let probe_rect = Rect::new(mouse_pos_world.x - 4.0, mouse_pos_world.y - 4.0, 8.0, 8.0);
            let cand_ids = self.canvas.spatial_grid.query_rect(probe_rect);
            let mut found_comp: Option<VisualComponent> = None;
            let mut best_z = usize::MIN;
            for cid in cand_ids {
                if let Some(&idx) = self.circuit.comp_map.get(&cid)
                    && let Some(comp) = self.circuit.components.get(idx)
                    && mouse_pos_world.x >= comp.pos.x
                    && mouse_pos_world.x <= comp.pos.x + comp.width
                    && mouse_pos_world.y >= comp.pos.y
                    && mouse_pos_world.y <= comp.pos.y + comp.height
                    && (found_comp.is_none() || idx >= best_z)
                {
                    best_z = idx;
                    found_comp = Some(comp.clone());
                }
            }

            if let Some(comp) = found_comp {
                self.canvas.selected_comp_id = Some(comp.id);
                self.canvas.selected_annotation_idx = None;
                self.canvas.last_clicked_annotation_idx = None;

                if self.canvas.selected_comp_ids.contains(&comp.id) {
                    // Already selected, keep multi-selection
                } else if shift_down {
                    self.canvas.selected_comp_ids.insert(comp.id);
                } else {
                    self.canvas.selected_comp_ids.clear();
                    self.canvas.selected_connections.clear();
                    self.canvas.selected_comp_ids.insert(comp.id);
                }

                self.canvas.dragging_comp_id = Some(comp.id);
                self.canvas.drag_offset = mouse_pos_world;
                self.canvas.drag_dist_pixels = 0.0;
                self.canvas.drag_snapshot_pushed = false;

                self.canvas.drag_start_positions.clear();
                self.canvas.drag_start_sizes.clear();
                for &id in &self.canvas.selected_comp_ids {
                    let comp_data = self
                        .get_component(id)
                        .map(|c| (c.pos, Vec2::new(c.width, c.height)));
                    if let Some((pos, size)) = comp_data {
                        self.canvas.drag_start_positions.insert(id, pos);
                        self.canvas.drag_start_sizes.insert(id, size);
                    }
                }
                clicked_something = true;
            } else {
                let mut clicked_ann = None;
                for (idx, ann) in self.circuit.annotations.iter().enumerate() {
                    let (raw_w, raw_h) = self.measure_text_dims(&ann.text, 11.5);
                    let card_w = raw_w.clamp(80.0, 440.0);
                    let wrapped_rows = (raw_w / 440.0).ceil().max(1.0);
                    let card_h = (raw_h * wrapped_rows).max(18.0);
                    let rect = Rect::new(
                        ann.pos.x - 6.0,
                        ann.pos.y - 12.0,
                        card_w + 16.0,
                        card_h + 12.0,
                    );
                    if rect.contains(mouse_pos_world) {
                        clicked_ann = Some(idx);
                        break;
                    }
                }

                if let Some(idx) = clicked_ann {
                    let now = self.ui.elapsed_time;
                    if Some(idx) == self.canvas.last_clicked_annotation_idx
                        && now - self.canvas.last_click_time < 0.3
                    {
                        self.canvas.focus_annotation_text = true;
                    }
                    self.canvas.last_click_time = now;
                    self.canvas.last_clicked_annotation_idx = Some(idx);

                    self.canvas.selected_annotation_idx = Some(idx);
                    self.canvas.dragging_annotation_idx = Some(idx);
                    self.canvas.selected_comp_id = None;
                    self.canvas.selected_comp_ids.clear();
                    self.canvas.selected_connections.clear();
                    self.canvas.drag_offset = self.circuit.annotations[idx].pos - mouse_pos_world;
                    clicked_something = true;
                } else {
                    self.canvas.selected_comp_id = None;
                    self.canvas.selected_annotation_idx = None;
                    self.canvas.last_clicked_annotation_idx = None;

                    if self.canvas.selected_tool.is_none() {
                        let mut clicked_wire = None;
                        let wire_tol = 10.0 / self.canvas.zoom.max(0.1);
                        let wire_query = Rect::new(
                            mouse_pos_world.x - wire_tol - 24.0,
                            mouse_pos_world.y - wire_tol - 24.0,
                            (wire_tol + 24.0) * 2.0,
                            (wire_tol + 24.0) * 2.0,
                        );
                        let wire_candidates = self.canvas.wire_spatial_grid.query_rect(wire_query);
                        for conn in &wire_candidates {
                            if let (Some(src), Some(tgt)) = (
                                self.get_component(conn.src_comp_id),
                                self.get_component(conn.tgt_comp_id),
                            ) {
                                let (src_pos, tgt_pos) = self.get_connection_ports(conn, src, tgt);

                                let offset = self.get_connection_routing_offset(conn);
                                self.canvas
                                    .current_wire_detour_screen
                                    .set(self.get_connection_detour_y(conn));
                                let hit = self.hit_test_manhattan_wire(
                                    src_pos,
                                    tgt_pos,
                                    offset,
                                    conn.tgt_port,
                                    mouse_pos_world,
                                    10.0 / self.canvas.zoom,
                                );
                                self.canvas.current_wire_detour_screen.set(None);
                                if hit {
                                    clicked_wire = Some(*conn);
                                    break;
                                }
                            }
                        }

                        if let Some(wire) = clicked_wire {
                            if shift_down {
                                self.canvas.selected_connections.insert(wire);
                            } else {
                                self.canvas.selected_comp_ids.clear();
                                self.canvas.selected_connections.clear();
                                self.canvas.selected_connections.insert(wire);
                            }
                            clicked_something = true;
                            self.canvas.dragging_wire = Some(wire);
                        } else {
                            self.canvas.selected_comp_ids.clear();
                            self.canvas.selected_connections.clear();
                            self.canvas.selection_box_start = Some(mouse_pos_world);
                        }
                    }
                }
            }
        }

        if !clicked_something && let Some(tool) = self.canvas.selected_tool {
            match tool {
                ActiveTool::PlaceComponent(comp_type) => {
                    let (inputs, outputs) = self.get_component_ports_count(comp_type);
                    let max_ports = inputs.max(outputs);
                    let mut height = 40.0 + (max_ports as f32 * 16.0);
                    let mut width = match comp_type {
                        ComponentType::SubChip(_) => 100.0,
                        ComponentType::BusJoiner | ComponentType::BusSplitter => 50.0,
                        _ => 70.0,
                    };

                    if comp_type == ComponentType::Junction {
                        width = 12.0;
                        height = 12.0;
                    }

                    let label = self.get_component_label(comp_type);

                    let new_id = self.circuit.next_component_id;
                    let target_pos = mouse_pos_world - Vec2::new(width / 2.0, height / 2.0);
                    let snapped_pos = if self.ui.snap_to_grid {
                        Vec2::new(
                            (target_pos.x / 20.0).round() * 20.0,
                            (target_pos.y / 20.0).round() * 20.0,
                        )
                    } else {
                        target_pos
                    };
                    let clock_period = match comp_type {
                        ComponentType::Clock => Some(20),
                        _ => None,
                    };
                    let bus_width = match comp_type {
                        ComponentType::BusJoiner | ComponentType::BusSplitter => Some(4),
                        _ => None,
                    };

                    let new_comp = VisualComponent {
                        id: new_id,
                        comp_type,
                        pos: snapped_pos,
                        width,
                        height,
                        label,
                        clock_period,
                        bus_width,
                        color: None,
                    };
                    self.circuit.components.push(new_comp.clone());
                    self.push_undo_command(crate::editor::state::UndoCommand::AddComponent {
                        comp: new_comp,
                    });
                    self.canvas.selected_comp_id = Some(new_id);
                    self.canvas.selected_comp_ids.clear();
                    self.canvas.selected_comp_ids.insert(new_id);
                    self.circuit.next_component_id += 1;
                    self.compile();
                }
                ActiveTool::PlaceAnnotation => {
                    self.push_history_snapshot();
                    self.circuit.annotations.push(TextAnnotation {
                        text: "Text Note".to_string(),
                        pos: mouse_pos_world,
                    });
                    self.canvas.selected_annotation_idx = Some(self.circuit.annotations.len() - 1);
                    self.canvas.selected_comp_id = None;
                }
            }
        }
    }
}
