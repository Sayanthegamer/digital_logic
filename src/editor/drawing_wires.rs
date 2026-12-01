use crate::editor::drawing_shapes::*;
use crate::editor::math::{Color, Vec2};
use crate::editor::theme;

use super::Editor;

impl Editor {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_manhattan_wire(
        &self,
        painter: &egui::Painter,
        src_pos: Vec2,
        tgt_pos: Vec2,
        routing_offset: f32,
        tgt_port: usize,
        wire_state: u8,
        is_selected: bool,
        color_override: Option<Color>,
        is_bus: bool,
        gaps: &[(Vec2, f32)],
    ) {
        let base_color = theme::signal_color_for_state(wire_state).mq();
        let (mut thickness, is_active) = match wire_state {
            0b00 => (1.3 * self.canvas.zoom, false),
            0b01 => (1.6 * self.canvas.zoom, false),
            0b10 => (2.2 * self.canvas.zoom, true),
            _ => (2.8 * self.canvas.zoom, true),
        };
        if is_bus {
            thickness *= 2.2;
        }
        thickness = thickness.max(0.9);

        let color = color_override.unwrap_or(base_color);

        let segments = Self::compute_wire_segments_screen_with_detour(
            src_pos,
            tgt_pos,
            routing_offset,
            self.canvas.current_wire_detour_screen.get(),
            tgt_port,
            self.canvas.zoom,
        );

        // Fast Path: When zoomed out (< 0.38) or when the wire has no crossing bridge-arc gaps,
        // emit a single batched `egui::Shape::line` polyline instead of tessellating per-segment circles.
        if self.canvas.zoom < 0.38 || gaps.is_empty() {
            let mut raw_points = Vec::with_capacity(segments.len() + 1);
            for (idx, &(a, b)) in segments.iter().enumerate() {
                if idx == 0 {
                    raw_points.push(a);
                }
                if a.distance(b) > 0.25 {
                    raw_points.push(b);
                }
            }
            let poly_points: Vec<egui::Pos2> = if self.canvas.zoom >= 0.38 && raw_points.len() >= 3
            {
                let chamfer = 3.0 * self.canvas.zoom;
                let mut out = Vec::with_capacity(raw_points.len() * 2);
                out.push(egui::pos2(raw_points[0].x, raw_points[0].y));
                for i in 1..(raw_points.len() - 1) {
                    let prev = raw_points[i - 1];
                    let curr = raw_points[i];
                    let next = raw_points[i + 1];
                    let d_in = curr.distance(prev);
                    let d_out = next.distance(curr);
                    let c = chamfer.min(d_in * 0.35).min(d_out * 0.35);
                    if c >= 1.2 {
                        let p_before = curr + (prev - curr) / d_in * c;
                        let p_after = curr + (next - curr) / d_out * c;
                        out.push(egui::pos2(p_before.x, p_before.y));
                        out.push(egui::pos2(p_after.x, p_after.y));
                    } else {
                        out.push(egui::pos2(curr.x, curr.y));
                    }
                }
                let last = *raw_points.last().unwrap();
                out.push(egui::pos2(last.x, last.y));
                out
            } else {
                raw_points
                    .into_iter()
                    .map(|p| egui::pos2(p.x, p.y))
                    .collect()
            };

            if (is_active || is_selected) && self.canvas.zoom >= 0.35 {
                let glow_base = if is_selected {
                    theme::ACCENT_PRIMARY.mq_with_alpha(0.4)
                } else {
                    color
                };
                let glow_color = Color::new(glow_base.r, glow_base.g, glow_base.b, 0.2);
                let glow_thickness =
                    thickness + (if is_selected { 6.0 } else { 4.0 }) * self.canvas.zoom;
                draw_polyline(painter, poly_points.clone(), glow_thickness, glow_color);
            }

            draw_polyline(painter, poly_points, thickness, color);

            if self.canvas.zoom >= 0.35 {
                let port_radius = 4.0 * self.canvas.zoom;
                if is_active {
                    draw_circle_filled(
                        painter,
                        tgt_pos.x,
                        tgt_pos.y,
                        port_radius + 2.0 * self.canvas.zoom,
                        theme::ACCENT_PRIMARY.mq_with_alpha(0.2),
                    );
                }
                draw_circle_filled(painter, tgt_pos.x, tgt_pos.y, port_radius, color);
                draw_circle_filled(
                    painter,
                    tgt_pos.x,
                    tgt_pos.y,
                    2.0 * self.canvas.zoom,
                    theme::BG_CANVAS.mq(),
                );
            }
            return;
        }

        let mut scratch_borrow = self.canvas.render_scratch.borrow_mut();
        scratch_borrow.clear();
        let scratch = &mut *scratch_borrow;

        for &(a, b) in &segments {
            let line_vec = b - a;
            let len = line_vec.length();
            if len == 0.0 {
                continue;
            }
            let dir = line_vec / len;
            let is_horiz_seg = (a.y - b.y).abs() < 0.5;

            scratch.holes.clear();
            if is_horiz_seg {
                for &(gap, lower_thickness) in gaps {
                    if (gap.y - a.y).abs() > 1.5 * self.canvas.zoom {
                        continue;
                    }
                    let t = (gap - a).dot(dir);
                    let gap_radius = lower_thickness / 2.0 + 3.0 * self.canvas.zoom;
                    let end_clearance = gap_radius + 1.5 * self.canvas.zoom;

                    if t >= end_clearance && t <= len - end_clearance {
                        scratch.holes.push((t - gap_radius, t + gap_radius));
                    }
                }
            }

            scratch
                .holes
                .sort_by(|h1, h2| h1.0.partial_cmp(&h2.0).unwrap_or(std::cmp::Ordering::Equal));
            scratch.merged_holes.clear();
            for h in &scratch.holes {
                if let Some(last) = scratch.merged_holes.last_mut()
                    && h.0 <= last.1 + 1.5 * self.canvas.zoom
                {
                    last.1 = last.1.max(h.1);
                    continue;
                }
                scratch.merged_holes.push(*h);
            }

            let mut current_t: f32 = 0.0;
            scratch.visible_intervals.clear();
            for h in &scratch.merged_holes {
                let h0 = h.0.max(1.0);
                let h1 = h.1.min(len - 1.0);
                if h1 <= h0 {
                    continue;
                }
                if h0 > current_t {
                    scratch.visible_intervals.push((current_t, h0.min(len)));
                }
                current_t = current_t.max(h1);

                let center_t = (h0 + h1) / 2.0;
                let radius = ((h1 - h0) / 2.0).min(8.0 * self.canvas.zoom);
                let center = a + dir * center_t;
                scratch.bridge_arcs.push((center, radius, dir));
            }
            if current_t < len {
                scratch.visible_intervals.push((current_t, len));
            }

            for &(t1, t2) in &scratch.visible_intervals {
                if t2 > t1 {
                    let draw_start = t1 == 0.0;
                    let draw_end = t2 == len;
                    scratch
                        .final_segments
                        .push((a + dir * t1, a + dir * t2, draw_start, draw_end));
                }
            }
        }

        // Active glow bloom effect under active wires
        if is_active || is_selected {
            let glow_color = if is_selected {
                theme::ACCENT_PRIMARY.mq_with_alpha(0.4)
            } else {
                color
            };
            let glow_color = Color::new(glow_color.r, glow_color.g, glow_color.b, 0.2);
            let glow_thickness =
                thickness + (if is_selected { 6.0 } else { 4.0 }) * self.canvas.zoom;
            for &(p1, p2, draw_start, draw_end) in &scratch.final_segments {
                if draw_start {
                    draw_circle_filled(painter, p1.x, p1.y, glow_thickness / 2.0, glow_color);
                }
                if draw_end {
                    draw_circle_filled(painter, p2.x, p2.y, glow_thickness / 2.0, glow_color);
                }
                draw_line_seg(painter, p1.x, p1.y, p2.x, p2.y, glow_thickness, glow_color);
            }
            for &(center, radius, dir) in &scratch.bridge_arcs {
                Self::draw_bridge_arc(painter, center, radius, dir, glow_thickness, glow_color);
            }
        }

        for &(p1, p2, draw_start, draw_end) in &scratch.final_segments {
            if draw_start {
                draw_circle_filled(painter, p1.x, p1.y, thickness / 2.0, color);
            }
            if draw_end {
                draw_circle_filled(painter, p2.x, p2.y, thickness / 2.0, color);
            }
            draw_line_seg(painter, p1.x, p1.y, p2.x, p2.y, thickness, color);
        }
        for &(center, radius, dir) in &scratch.bridge_arcs {
            Self::draw_bridge_arc(painter, center, radius, dir, thickness, color);
        }

        // Draw concentric terminal circle/indicator at target
        let port_radius = 4.0 * self.canvas.zoom;
        if is_active {
            draw_circle_filled(
                painter,
                tgt_pos.x,
                tgt_pos.y,
                port_radius + 2.0 * self.canvas.zoom,
                theme::ACCENT_PRIMARY.mq_with_alpha(0.2),
            );
        }
        draw_circle_filled(painter, tgt_pos.x, tgt_pos.y, port_radius, color);
        draw_circle_filled(
            painter,
            tgt_pos.x,
            tgt_pos.y,
            2.0 * self.canvas.zoom,
            theme::BG_CANVAS.mq(),
        );
    }

    fn draw_bridge_arc(
        painter: &egui::Painter,
        center: Vec2,
        radius: f32,
        dir: Vec2,
        thickness: f32,
        wire_color: Color,
    ) {
        let segments = 12 + (radius / 5.0) as usize;

        let mut normal = Vec2::new(dir.y, -dir.x);
        if normal.y > 0.0 || (normal.y == 0.0 && normal.x < 0.0) {
            normal = -normal;
        }

        for i in 0..segments {
            let t0 = std::f32::consts::PI * (i as f32 / segments as f32);
            let t1 = std::f32::consts::PI * ((i + 1) as f32 / segments as f32);

            let p0 = center - dir * (radius * t0.cos()) + normal * (radius * t0.sin());
            let p1 = center - dir * (radius * t1.cos()) + normal * (radius * t1.sin());

            draw_line_seg(painter, p0.x, p0.y, p1.x, p1.y, thickness, wire_color);
        }
    }

    pub(crate) fn hit_test_manhattan_wire(
        &self,
        src_pos: Vec2,
        tgt_pos: Vec2,
        routing_offset: f32,
        tgt_port: usize,
        point: Vec2,
        threshold: f32,
    ) -> bool {
        let segments = Self::compute_wire_segments_screen_with_detour(
            src_pos,
            tgt_pos,
            routing_offset,
            self.canvas.current_wire_detour_screen.get(),
            tgt_port,
            1.0,
        );

        for (a, b) in segments {
            let line_vec = b - a;
            let p_vec = point - a;

            let line_len_sq = line_vec.length_squared();
            let t = if line_len_sq == 0.0 {
                0.0
            } else {
                (p_vec.dot(line_vec) / line_len_sq).clamp(0.0, 1.0)
            };

            let projection = a + line_vec * t;
            if point.distance(projection) <= threshold {
                return true;
            }
        }
        false
    }
}
