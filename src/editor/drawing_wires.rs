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

        let mut scratch_borrow = self.canvas.render_scratch.borrow_mut();
        scratch_borrow.clear();
        let scratch = &mut *scratch_borrow;

        // Fast Path: When zoomed out (< 0.38) or when the wire has no crossing bridge-arc gaps,
        // emit a single batched polyline (or dashed polyline for Floating 0b00) without alloc churn.
        if self.canvas.zoom < 0.38 || gaps.is_empty() {
            Self::build_chamfered_polyline_from_segments(
                &segments,
                self.canvas.zoom,
                &mut scratch.raw_points,
                &mut scratch.poly_points,
            );

            Self::emit_wire_stroke_polyline(
                painter,
                &scratch.poly_points,
                thickness,
                color,
                wire_state,
                self.canvas.zoom,
                is_active,
                is_selected,
                &mut scratch.dashed_shapes,
            );

            if self.canvas.zoom >= 0.35 {
                let port_radius = 4.0 * self.canvas.zoom;
                if is_active {
                    draw_circle_filled(
                        painter,
                        tgt_pos.x,
                        tgt_pos.y,
                        port_radius + 2.0 * self.canvas.zoom,
                        Color::new(color.r, color.g, color.b, 0.25),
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
                let half_span = (h1 - h0) / 2.0;
                let radius = half_span.min(8.0 * self.canvas.zoom);
                let center = a + dir * center_t;
                scratch.bridge_arcs.push((center, radius, dir, half_span));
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

        // Emit contiguous wire chains using identical chamfered polylines as the fast path.
        let seg_count = scratch.final_segments.len();
        let mut idx = 0;
        while idx < seg_count {
            scratch.raw_points.clear();
            let first = scratch.final_segments[idx];
            scratch.raw_points.push(first.0);
            if first.0.distance(first.1) > 0.25 {
                scratch.raw_points.push(first.1);
            }
            let mut prev_end = first.1;
            idx += 1;
            while idx < seg_count {
                let next = scratch.final_segments[idx];
                if prev_end.distance(next.0) > 0.25 {
                    break;
                }
                if prev_end.distance(next.1) > 0.25 {
                    scratch.raw_points.push(next.1);
                }
                prev_end = next.1;
                idx += 1;
            }
            Self::chamfer_raw_points(
                &scratch.raw_points,
                self.canvas.zoom,
                &mut scratch.poly_points,
            );
            Self::emit_wire_stroke_polyline(
                painter,
                &scratch.poly_points,
                thickness,
                color,
                wire_state,
                self.canvas.zoom,
                is_active,
                is_selected,
                &mut scratch.dashed_shapes,
            );
        }

        // Render crossing bridge arcs as single smooth polylines with a dark knockout behind each hop.
        for &(center, radius, dir, half_span) in &scratch.bridge_arcs {
            Self::draw_bridge_arc(
                painter,
                center,
                radius,
                dir,
                half_span,
                thickness,
                color,
                wire_state,
                self.canvas.zoom,
                is_active,
                is_selected,
                &mut scratch.poly_points,
                &mut scratch.dashed_shapes,
            );
        }

        // Draw concentric terminal circle/indicator at target
        let port_radius = 4.0 * self.canvas.zoom;
        if is_active {
            draw_circle_filled(
                painter,
                tgt_pos.x,
                tgt_pos.y,
                port_radius + 2.0 * self.canvas.zoom,
                Color::new(color.r, color.g, color.b, 0.25),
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

    pub(crate) fn build_chamfered_polyline_from_segments(
        segments: &[(Vec2, Vec2)],
        zoom: f32,
        raw_points: &mut Vec<Vec2>,
        out_points: &mut Vec<egui::Pos2>,
    ) {
        raw_points.clear();
        for (idx, &(a, b)) in segments.iter().enumerate() {
            if idx == 0 {
                raw_points.push(a);
            }
            if a.distance(b) > 0.25 {
                raw_points.push(b);
            }
        }
        if raw_points.len() == 1
            && let Some(&(_, b)) = segments.last()
            && raw_points[0].distance(b) > 0.01
        {
            raw_points.push(b);
        }
        Self::chamfer_raw_points(raw_points, zoom, out_points);
    }

    fn chamfer_raw_points(raw_points: &[Vec2], zoom: f32, out: &mut Vec<egui::Pos2>) {
        out.clear();
        if raw_points.is_empty() {
            return;
        }
        if zoom >= 0.38 && raw_points.len() >= 3 {
            let chamfer = 3.0 * zoom;
            out.reserve(raw_points.len() * 2);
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
        } else {
            out.extend(raw_points.iter().map(|p| egui::pos2(p.x, p.y)));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_wire_stroke_polyline(
        painter: &egui::Painter,
        points: &[egui::Pos2],
        thickness: f32,
        color: Color,
        wire_state: u8,
        zoom: f32,
        is_active: bool,
        is_selected: bool,
        dashed_shapes: &mut Vec<egui::Shape>,
    ) {
        if points.len() < 2 {
            return;
        }
        if (is_active || is_selected) && zoom >= 0.35 {
            let glow_base = if is_selected && wire_state != 0b11 {
                theme::ACCENT_PRIMARY.mq()
            } else {
                color
            };
            let outer_color = Color::new(glow_base.r, glow_base.g, glow_base.b, 0.14);
            let outer_thickness = thickness + (if is_selected { 7.5 } else { 5.5 }) * zoom;
            draw_polyline_ref(painter, points, outer_thickness, outer_color);
            if is_selected {
                let sel_color = Color::new(glow_base.r, glow_base.g, glow_base.b, 0.28);
                draw_polyline_ref(painter, points, thickness + 2.6 * zoom, sel_color);
            }
        }

        if wire_state == 0b00 && zoom >= 0.45 {
            let dash = (5.5 * zoom).max(2.5);
            let gap = (4.0 * zoom).max(2.0);
            draw_dashed_polyline(painter, points, thickness, color, dash, gap, dashed_shapes);
        } else {
            draw_polyline_ref(painter, points, thickness, color);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_bridge_arc(
        painter: &egui::Painter,
        center: Vec2,
        radius: f32,
        dir: Vec2,
        half_span: f32,
        thickness: f32,
        wire_color: Color,
        wire_state: u8,
        zoom: f32,
        is_active: bool,
        is_selected: bool,
        poly_points: &mut Vec<egui::Pos2>,
        dashed_shapes: &mut Vec<egui::Shape>,
    ) {
        let segments = 12 + (radius / 5.0) as usize;

        let mut normal = Vec2::new(dir.y, -dir.x);
        if normal.y > 0.0 || (normal.y == 0.0 && normal.x < 0.0) {
            normal = -normal;
        }

        poly_points.clear();
        poly_points.reserve(segments + 3);
        if half_span > radius + 0.25 {
            let p_start = center - dir * half_span;
            poly_points.push(egui::pos2(p_start.x, p_start.y));
        }
        for i in 0..=segments {
            let t = std::f32::consts::PI * (i as f32 / segments as f32);
            let p = center - dir * (radius * t.cos()) + normal * (radius * t.sin());
            poly_points.push(egui::pos2(p.x, p.y));
        }
        if half_span > radius + 0.25 {
            let p_end = center + dir * half_span;
            poly_points.push(egui::pos2(p_end.x, p_end.y));
        }

        // 2px dark knockout stroke underneath the arc so crossings separate crisply.
        let knockout_thickness = thickness + (4.0 * zoom).max(2.0);
        draw_polyline_ref(
            painter,
            poly_points,
            knockout_thickness,
            theme::BG_CANVAS.mq(),
        );
        Self::emit_wire_stroke_polyline(
            painter,
            poly_points,
            thickness,
            wire_color,
            wire_state,
            zoom,
            is_active,
            is_selected,
            dashed_shapes,
        );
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
