use crate::editor::math::Color;

#[inline(always)]
pub(crate) fn draw_rect(painter: &egui::Painter, x: f32, y: f32, w: f32, h: f32, color: Color) {
    let rect = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
    painter.rect_filled(rect, 0.0, color.to_egui());
}

#[inline(always)]
pub(crate) fn draw_rect_lines(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    thickness: f32,
    color: Color,
) {
    let rect = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(thickness, color.to_egui()),
        egui::StrokeKind::Middle,
    );
}

#[inline(always)]
pub(crate) fn draw_rounded_rect(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    color: Color,
) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let rect = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
    painter.rect_filled(rect, r, color.to_egui());
}

#[inline(always)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_rounded_rect_lines(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    thickness: f32,
    color: Color,
) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let rect = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
    painter.rect_stroke(
        rect,
        r,
        egui::Stroke::new(thickness, color.to_egui()),
        egui::StrokeKind::Middle,
    );
}

#[inline(always)]
pub(crate) fn draw_line_seg(
    painter: &egui::Painter,
    x1: f32,
    y1: f32,
    x2: f32,
    y2: f32,
    thickness: f32,
    color: Color,
) {
    painter.line_segment(
        [egui::pos2(x1, y1), egui::pos2(x2, y2)],
        egui::Stroke::new(thickness, color.to_egui()),
    );
}

#[inline(always)]
pub(crate) fn draw_polyline(
    painter: &egui::Painter,
    points: Vec<egui::Pos2>,
    thickness: f32,
    color: Color,
) {
    if points.len() >= 2 {
        painter.add(egui::Shape::line(
            points,
            egui::Stroke::new(thickness, color.to_egui()),
        ));
    }
}

#[inline(always)]
pub(crate) fn draw_circle_filled(painter: &egui::Painter, x: f32, y: f32, r: f32, color: Color) {
    painter.circle_filled(egui::pos2(x, y), r.max(0.0), color.to_egui());
}

#[inline(always)]
pub(crate) fn draw_circle_lines(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    r: f32,
    thickness: f32,
    color: Color,
) {
    painter.circle_stroke(
        egui::pos2(x, y),
        r.max(0.0),
        egui::Stroke::new(thickness, color.to_egui()),
    );
}

#[inline(always)]
pub(crate) fn draw_text_label(
    painter: &egui::Painter,
    text: &str,
    x: f32,
    y_baseline: f32,
    font_size: f32,
    color: Color,
) {
    painter.text(
        egui::pos2(x, y_baseline - font_size * 0.85),
        egui::Align2::LEFT_TOP,
        text,
        egui::FontId::proportional(font_size.max(4.0)),
        color.to_egui(),
    );
}

#[inline(always)]
pub(crate) fn draw_text_centered(
    painter: &egui::Painter,
    text: &str,
    center_x: f32,
    center_y: f32,
    font_size: f32,
    color: Color,
) {
    painter.text(
        egui::pos2(center_x, center_y),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(font_size.max(4.0)),
        color.to_egui(),
    );
}

#[inline(always)]
pub(crate) fn draw_text_left_center(
    painter: &egui::Painter,
    text: &str,
    x: f32,
    center_y: f32,
    font_size: f32,
    color: Color,
) {
    painter.text(
        egui::pos2(x, center_y),
        egui::Align2::LEFT_CENTER,
        text,
        egui::FontId::proportional(font_size.max(4.0)),
        color.to_egui(),
    );
}

#[inline(always)]
pub(crate) fn draw_text_right_center(
    painter: &egui::Painter,
    text: &str,
    x: f32,
    center_y: f32,
    font_size: f32,
    color: Color,
) {
    painter.text(
        egui::pos2(x, center_y),
        egui::Align2::RIGHT_CENTER,
        text,
        egui::FontId::proportional(font_size.max(4.0)),
        color.to_egui(),
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_nand_gate_shape(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    zoom: f32,
    fill: Color,
    stroke_color: Color,
) {
    let bubble_r = (4.2 * zoom).min(w * 0.10).max(2.0);
    let body_w = (w - bubble_r * 2.1).max(w * 0.72);
    let mid_x = x + body_w * 0.48;
    let cy = y + h * 0.5;
    let right_x = x + body_w;

    let mut pts = Vec::with_capacity(18);
    pts.push(egui::pos2(x, y));
    pts.push(egui::pos2(mid_x, y));
    // Semicircular IEEE D-curve on right front
    for step in 0..=12 {
        let angle = -std::f32::consts::FRAC_PI_2 + (step as f32 / 12.0) * std::f32::consts::PI;
        let rx = (right_x - mid_x).max(4.0);
        let ry = h * 0.5;
        pts.push(egui::pos2(mid_x + angle.cos() * rx, cy + angle.sin() * ry));
    }
    pts.push(egui::pos2(mid_x, y + h));
    pts.push(egui::pos2(x, y + h));

    painter.add(egui::Shape::convex_polygon(
        pts,
        fill.to_egui(),
        egui::Stroke::new((1.8 * zoom).max(1.0), stroke_color.to_egui()),
    ));

    // Output inversion bubble
    let bx = right_x + bubble_r * 0.9;
    painter.circle(
        egui::pos2(bx, cy),
        bubble_r,
        fill.to_egui(),
        egui::Stroke::new((1.8 * zoom).max(1.0), stroke_color.to_egui()),
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tristate_shape(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    zoom: f32,
    fill: Color,
    stroke_color: Color,
) {
    let pts = vec![
        egui::pos2(x + 2.0 * zoom, y + 3.0 * zoom),
        egui::pos2(x + w - 2.0 * zoom, y + h * 0.5),
        egui::pos2(x + 2.0 * zoom, y + h - 3.0 * zoom),
    ];
    painter.add(egui::Shape::convex_polygon(
        pts,
        fill.to_egui(),
        egui::Stroke::new((1.8 * zoom).max(1.0), stroke_color.to_egui()),
    ));
    // Enable pin stem at top
    draw_line_seg(
        painter,
        x + w * 0.45,
        y,
        x + w * 0.45,
        y + h * 0.27,
        (1.6 * zoom).max(1.0),
        stroke_color,
    );
}

pub(crate) fn draw_clock_waveform(
    painter: &egui::Painter,
    cx: f32,
    cy: f32,
    w: f32,
    h: f32,
    thickness: f32,
    color: Color,
) {
    let hw = w * 0.5;
    let hh = h * 0.5;
    let pts = vec![
        egui::pos2(cx - hw, cy + hh),
        egui::pos2(cx - hw * 0.45, cy + hh),
        egui::pos2(cx - hw * 0.45, cy - hh),
        egui::pos2(cx + hw * 0.15, cy - hh),
        egui::pos2(cx + hw * 0.15, cy + hh),
        egui::pos2(cx + hw, cy + hh),
    ];
    draw_polyline(painter, pts, thickness.max(1.0), color);
}

pub(crate) fn draw_signal_pin(
    painter: &egui::Painter,
    pos_x: f32,
    pos_y: f32,
    zoom: f32,
    raw_state: u8,
    cavity_fill: Color,
) {
    let port_radius = 4.0 * zoom;
    let port_color = crate::editor::theme::signal_color_for_state(raw_state).mq();
    if raw_state == 0b10 || raw_state == 0b11 {
        draw_circle_filled(
            painter,
            pos_x,
            pos_y,
            port_radius + 2.2 * zoom,
            Color::new(port_color.r, port_color.g, port_color.b, 0.25),
        );
    }
    draw_circle_filled(painter, pos_x, pos_y, port_radius, port_color);
    draw_circle_filled(painter, pos_x, pos_y, 1.9 * zoom, cavity_fill);
}
