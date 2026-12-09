use super::Editor;
use crate::editor::math::Vec2;

impl Editor {
    pub fn focus_bounds_smooth(&mut self, world_min: Vec2, world_max: Vec2) {
        let width = (world_max.x - world_min.x).max(80.0);
        let height = (world_max.y - world_min.y).max(80.0);
        let padded_width = width + 180.0;
        let padded_height = height + 180.0;

        let (view_x, view_y, view_w, view_h) = self.ui.canvas_viewport.unwrap_or((
            0.0,
            0.0,
            self.screen_width(),
            self.screen_height(),
        ));
        let zoom_x = view_w / padded_width;
        let zoom_y = view_h / padded_height;
        let target_zoom = zoom_x.min(zoom_y).clamp(0.05, 3.0);

        let scx = view_x + view_w * 0.5;
        let scy = view_y + view_h * 0.5;
        let cx = (world_min.x + world_max.x) * 0.5;
        let cy = (world_min.y + world_max.y) * 0.5;
        let target_pan = Vec2::new(scx - cx * target_zoom, scy - cy * target_zoom);

        self.canvas.target_zoom = Some(target_zoom);
        self.canvas.target_pan = Some(target_pan);
    }

    pub fn animate_camera_step(&mut self, dt: f32) {
        if !self.ui.smooth_camera {
            if let Some(tz) = self.canvas.target_zoom.take() {
                self.canvas.zoom = tz;
            }
            if let Some(tp) = self.canvas.target_pan.take() {
                self.canvas.pan = tp;
            }
            return;
        }
        let alpha = (1.0 - (-14.0 * dt.clamp(1e-4, 0.1)).exp()).clamp(0.0, 1.0);
        if let Some(tz) = self.canvas.target_zoom {
            if (tz - self.canvas.zoom).abs() < 0.0005 {
                self.canvas.zoom = tz;
                self.canvas.target_zoom = None;
            } else {
                self.canvas.zoom += (tz - self.canvas.zoom) * alpha;
            }
        }
        if let Some(tp) = self.canvas.target_pan {
            if tp.distance(self.canvas.pan) < 0.25 {
                self.canvas.pan = tp;
                self.canvas.target_pan = None;
            } else {
                self.canvas.pan += (tp - self.canvas.pan) * alpha;
            }
        }
    }

    pub fn handle_touch_input(&mut self, egui_wants_pointer: bool) {
        let touch_points = &self.canvas.frame_input.touch_points;
        let is_multi_touch = touch_points.len() >= 2;

        if !egui_wants_pointer && is_multi_touch {
            let t1 = touch_points[0];
            let t2 = touch_points[1];

            let current_dist = t1.distance(t2);
            let current_center = (t1 + t2) * 0.5;

            if let Some(last_dist) = self.canvas.last_touch_dist
                && last_dist > 0.0
            {
                let prev_zoom = self.canvas.zoom;
                self.canvas.zoom *= current_dist / last_dist;
                self.canvas.zoom = self.canvas.zoom.clamp(0.15, 4.0);
                self.canvas.pan = current_center
                    - (current_center - self.canvas.pan) * (self.canvas.zoom / prev_zoom);
            }

            if let Some(last_center) = self.canvas.last_touch_center {
                let delta = current_center - last_center;
                self.canvas.pan += delta;
            }

            self.canvas.last_touch_dist = Some(current_dist);
            self.canvas.last_touch_center = Some(current_center);

            self.canvas.dragging_comp_id = None;
            self.canvas.active_wire_drag = None;
            self.canvas.selection_box_start = None;
        } else {
            self.canvas.last_touch_dist = None;
            self.canvas.last_touch_center = None;
        }
    }

    pub fn handle_mouse_zoom(&mut self, mouse_pos_screen: Vec2, egui_wants_pointer: bool) {
        if !egui_wants_pointer {
            let scroll = self.canvas.frame_input.scroll_delta_y;
            if scroll != 0.0 {
                let factor = if scroll > 0.0 { 1.15 } else { 1.0 / 1.15 };
                if self.ui.smooth_camera {
                    let base_zoom = self.canvas.target_zoom.unwrap_or(self.canvas.zoom);
                    let base_pan = self.canvas.target_pan.unwrap_or(self.canvas.pan);
                    let new_zoom = (base_zoom * factor).clamp(0.01, 4.0);
                    let new_pan =
                        mouse_pos_screen - (mouse_pos_screen - base_pan) * (new_zoom / base_zoom);
                    self.canvas.target_zoom = Some(new_zoom);
                    self.canvas.target_pan = Some(new_pan);
                } else {
                    self.canvas.target_pan = None;
                    self.canvas.target_zoom = None;
                    let prev_zoom = self.canvas.zoom;
                    self.canvas.zoom = (self.canvas.zoom * factor).clamp(0.01, 4.0);
                    self.canvas.pan = mouse_pos_screen
                        - (mouse_pos_screen - self.canvas.pan) * (self.canvas.zoom / prev_zoom);
                }
            }
        }
    }

    pub fn handle_right_drag_pan(&mut self, mouse_delta: Vec2, egui_wants_pointer: bool) {
        if !egui_wants_pointer && self.canvas.frame_input.right_down {
            if mouse_delta.length_squared() > 0.0 {
                self.canvas.target_pan = None;
                self.canvas.target_zoom = None;
            }
            self.canvas.pan += mouse_delta;
            self.canvas.selected_tool = None;
            self.canvas.right_drag_dist += mouse_delta.length();
        }
        if !egui_wants_pointer && self.canvas.frame_input.right_pressed {
            self.canvas.right_drag_dist = 0.0;
        }
    }
}
