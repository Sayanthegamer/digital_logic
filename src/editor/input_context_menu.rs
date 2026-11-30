use super::Editor;
use crate::editor::math::Vec2;

impl Editor {
    pub fn handle_right_click_context_menu(
        &mut self,
        mouse_pos_world: Vec2,
        egui_wants_pointer: bool,
    ) {
        if egui_wants_pointer || !self.canvas.inspection_path.is_empty() {
            return;
        }

        if self.canvas.frame_input.right_released && self.canvas.right_drag_dist < 5.0 {
            if self.canvas.spatial_grid.item_cells.len() != self.circuit.components.len()
                || self.canvas.wire_spatial_grid.item_cells.len() != self.circuit.connections.len()
            {
                self.rebuild_comp_map();
                self.rebuild_spatial_grid();
            }

            // Short right-click — check if over a component via spatial hash grid
            let probe = crate::editor::math::Rect::new(
                mouse_pos_world.x - 4.0,
                mouse_pos_world.y - 4.0,
                8.0,
                8.0,
            );
            let comp_cands = self.canvas.spatial_grid.query_rect(probe);
            for cid in comp_cands {
                if let Some(comp) = self.get_component(cid)
                    && mouse_pos_world.x >= comp.pos.x
                    && mouse_pos_world.x <= comp.pos.x + comp.width
                    && mouse_pos_world.y >= comp.pos.y
                    && mouse_pos_world.y <= comp.pos.y + comp.height
                {
                    let comp_id = comp.id;
                    let screen_pos = self.to_screen_space(mouse_pos_world);
                    self.ui.context_menu_pos = (screen_pos.x, screen_pos.y);
                    self.ui.context_menu_color = self
                        .circuit
                        .color_overrides
                        .get_component_color(comp_id)
                        .map(|c| [c.r, c.g, c.b, c.a])
                        .unwrap_or([0.4, 0.45, 0.85, 1.0]);
                    self.ui.show_context_menu = Some(
                        crate::editor::color_coding::ContextMenuTarget::Component(comp_id),
                    );
                    return;
                }
            }

            // Check if over a wire via wire spatial hash grid
            let tol = 10.0 / self.canvas.zoom.max(0.1);
            let wire_probe = crate::editor::math::Rect::new(
                mouse_pos_world.x - tol - 24.0,
                mouse_pos_world.y - tol - 24.0,
                (tol + 24.0) * 2.0,
                (tol + 24.0) * 2.0,
            );
            let wire_cands = self.canvas.wire_spatial_grid.query_rect(wire_probe);
            for conn in &wire_cands {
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
                        let screen_pos = self.to_screen_space(mouse_pos_world);
                        self.ui.context_menu_pos = (screen_pos.x, screen_pos.y);
                        self.ui.context_menu_color = self
                            .circuit
                            .color_overrides
                            .get_wire_color(conn)
                            .map(|c| [c.r, c.g, c.b, c.a])
                            .unwrap_or([0.4, 0.45, 0.85, 1.0]);
                        self.ui.show_context_menu =
                            Some(crate::editor::color_coding::ContextMenuTarget::Wire(*conn));
                        return;
                    }
                }
            }
        }
    }
}
