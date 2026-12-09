use crate::editor::math::Color;
use crate::editor::theme;
use crate::engine::{ChipBlueprint, ComponentType};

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

#[inline]
pub(crate) fn draw_polyline_ref(
    painter: &egui::Painter,
    points: &[egui::Pos2],
    thickness: f32,
    color: Color,
) {
    if points.len() >= 2 {
        painter.add(egui::Shape::line(
            points.to_vec(),
            egui::Stroke::new(thickness, color.to_egui()),
        ));
    }
}

#[inline]
pub(crate) fn draw_dashed_polyline(
    painter: &egui::Painter,
    points: &[egui::Pos2],
    thickness: f32,
    color: Color,
    dash_len: f32,
    gap_len: f32,
    scratch_shapes: &mut Vec<egui::Shape>,
) {
    if points.len() >= 2 {
        scratch_shapes.clear();
        egui::Shape::dashed_line_many(
            points,
            egui::Stroke::new(thickness, color.to_egui()),
            dash_len,
            gap_len,
            scratch_shapes,
        );
        painter.extend(scratch_shapes.drain(..));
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
#[inline]
pub(crate) fn draw_drop_shadow_rect(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    corner_radius: f32,
    zoom: f32,
) {
    if zoom < 0.4 {
        return;
    }
    draw_rounded_rect(
        painter,
        x - 1.5 * zoom,
        y + 3.5 * zoom,
        w + 3.0 * zoom,
        h + 2.5 * zoom,
        corner_radius + 2.0 * zoom,
        Color::new(0.0, 0.0, 0.0, 0.14),
    );
    draw_rounded_rect(
        painter,
        x,
        y + 2.2 * zoom,
        w,
        h,
        corner_radius,
        Color::new(0.0, 0.0, 0.0, 0.24),
    );
}

#[inline]
pub(crate) fn hover_brighten(color: Color, is_hovered: bool) -> Color {
    if !is_hovered {
        return color;
    }
    Color::new(
        (color.r + 0.16).min(1.0),
        (color.g + 0.16).min(1.0),
        (color.b + 0.16).min(1.0),
        color.a,
    )
}

pub(crate) fn component_accent_color(
    comp_type: ComponentType,
    is_active: bool,
    library: &[ChipBlueprint],
    custom_color: Option<Color>,
) -> Color {
    if let Some(custom) = custom_color {
        return custom;
    }
    match comp_type {
        ComponentType::Nand => theme::COMP_NAND.mq(),
        ComponentType::Clock => theme::COMP_CLOCK.mq(),
        ComponentType::Input => {
            if is_active {
                theme::ACCENT_ACTIVE.mq()
            } else {
                theme::SIGNAL_FLOATING.mq()
            }
        }
        ComponentType::Output => {
            if is_active {
                theme::SIGNAL_HIGH.mq()
            } else {
                theme::SIGNAL_FLOATING.mq()
            }
        }
        ComponentType::SubChip(idx) => library
            .get(idx)
            .map(|bp| theme::subchip_accent_color(&bp.name).mq())
            .unwrap_or_else(|| theme::COMP_SUBCHIP.mq()),
        ComponentType::SevenSegment => theme::COMP_SEVENSEG.mq(),
        ComponentType::TriStateBuffer => theme::COMP_TRISTATE.mq(),
        ComponentType::Junction | ComponentType::BusJoiner | ComponentType::BusSplitter => {
            theme::SIGNAL_FLOATING.mq()
        }
        ComponentType::Rom => theme::COMP_ROM.mq(),
        ComponentType::Ram => theme::COMP_RAM.mq(),
        ComponentType::Display => theme::COMP_DISPLAY.mq(),
        ComponentType::Keyboard => theme::COMP_KEYBOARD.mq(),
        ComponentType::Uart => theme::COMP_UART.mq(),
    }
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
    output_raw_state: u8,
    is_hovered: bool,
) {
    let bubble_r = (4.2 * zoom).min(w * 0.10).max(2.0);
    let body_w = (w - bubble_r * 2.1).max(w * 0.72);
    let mid_x = x + body_w * 0.48;
    let cy = y + h * 0.5;
    let right_x = x + body_w;
    let bx = right_x + bubble_r * 0.9;
    let stroke_c = hover_brighten(stroke_color, is_hovered);
    let stub_stroke = (1.6 * zoom).max(1.0);
    let stub_c = theme::BORDER.mq();

    // Soft 2-pass drop shadow behind gate body
    draw_drop_shadow_rect(painter, x, y, body_w, h, 4.0 * zoom, zoom);

    // Metallic input & output stubs
    if zoom >= 0.35 {
        for py in [y + h * 0.25, y + h * 0.75] {
            draw_line_seg(
                painter,
                x - 3.0 * zoom,
                py,
                x + 1.0 * zoom,
                py,
                stub_stroke,
                stub_c,
            );
        }
        let out_c = if output_raw_state == 0b00 {
            stub_c
        } else {
            theme::signal_color_for_state(output_raw_state).mq()
        };
        draw_line_seg(
            painter,
            bx + bubble_r,
            cy,
            x + w + 2.0 * zoom,
            cy,
            stub_stroke,
            out_c,
        );
    }

    let build_d_poly = |inset: f32| -> Vec<egui::Pos2> {
        let px0 = x + inset;
        let py0 = y + inset;
        let py1 = y + h - inset;
        let p_mid = (mid_x - inset * 0.3).max(px0 + 2.0);
        let rx = (right_x - inset - p_mid).max(3.0);
        let ry = ((py1 - py0) * 0.5).max(3.0);
        let mut pts = Vec::with_capacity(18);
        pts.push(egui::pos2(px0, py0));
        pts.push(egui::pos2(p_mid, py0));
        for step in 0..=12 {
            let angle = -std::f32::consts::FRAC_PI_2 + (step as f32 / 12.0) * std::f32::consts::PI;
            pts.push(egui::pos2(p_mid + angle.cos() * rx, cy + angle.sin() * ry));
        }
        pts.push(egui::pos2(p_mid, py1));
        pts.push(egui::pos2(px0, py1));
        pts
    };

    painter.add(egui::Shape::convex_polygon(
        build_d_poly(0.0),
        fill.to_egui(),
        egui::Stroke::new((1.8 * zoom).max(1.0), stroke_c.to_egui()),
    ));

    // Inner recessed silicon core
    if zoom >= 0.45 && w * 0.2 > 4.0 * zoom {
        painter.add(egui::Shape::convex_polygon(
            build_d_poly(3.0 * zoom),
            theme::BG_PANEL.mq().to_egui(),
            egui::Stroke::new((0.8 * zoom).max(0.5), theme::BORDER_SUBTLE.egui()),
        ));
    }

    // Live state-reactive inversion bubble
    let (bubble_fill, bubble_stroke) = match output_raw_state {
        0b10 => {
            let hi = theme::SIGNAL_HIGH.mq();
            draw_circle_filled(
                painter,
                bx,
                cy,
                bubble_r + 2.6 * zoom,
                Color::new(hi.r, hi.g, hi.b, 0.26),
            );
            (hi, hi)
        }
        0b11 => {
            let err = theme::SIGNAL_CONTENTION.mq();
            draw_circle_filled(
                painter,
                bx,
                cy,
                bubble_r + 2.6 * zoom,
                Color::new(err.r, err.g, err.b, 0.28),
            );
            (err, err)
        }
        0b01 => (theme::SIGNAL_LOW.mq(), stroke_c),
        _ => (theme::BG_CANVAS.mq(), stroke_c),
    };
    painter.circle(
        egui::pos2(bx, cy),
        bubble_r,
        bubble_fill.to_egui(),
        egui::Stroke::new((1.8 * zoom).max(1.0), bubble_stroke.to_egui()),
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
    is_hovered: bool,
) {
    draw_drop_shadow_rect(
        painter,
        x + 2.0 * zoom,
        y + 3.0 * zoom,
        (w - 4.0 * zoom).max(8.0),
        (h - 6.0 * zoom).max(8.0),
        3.0 * zoom,
        zoom,
    );
    let stroke_c = hover_brighten(stroke_color, is_hovered);
    let pts = vec![
        egui::pos2(x + 2.0 * zoom, y + 3.0 * zoom),
        egui::pos2(x + w - 2.0 * zoom, y + h * 0.5),
        egui::pos2(x + 2.0 * zoom, y + h - 3.0 * zoom),
    ];
    painter.add(egui::Shape::convex_polygon(
        pts,
        fill.to_egui(),
        egui::Stroke::new((1.8 * zoom).max(1.0), stroke_c.to_egui()),
    ));
    if zoom >= 0.45 && h > 16.0 * zoom {
        let inset = 3.2 * zoom;
        let inner = vec![
            egui::pos2(x + 2.0 * zoom + inset, y + 3.0 * zoom + inset),
            egui::pos2(x + w - 2.0 * zoom - inset * 1.4, y + h * 0.5),
            egui::pos2(x + 2.0 * zoom + inset, y + h - 3.0 * zoom - inset),
        ];
        painter.add(egui::Shape::convex_polygon(
            inner,
            theme::BG_PANEL.mq().to_egui(),
            egui::Stroke::NONE,
        ));
    }
    // Enable pin stem at top
    draw_line_seg(
        painter,
        x + w * 0.45,
        y,
        x + w * 0.45,
        y + h * 0.27,
        (1.6 * zoom).max(1.0),
        stroke_c,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_input_switch_body(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    zoom: f32,
    accent_color: Color,
    is_active: bool,
    is_hovered: bool,
) {
    let corner_radius = (6.0 * zoom).min(h * 0.4);
    let cy = y + h * 0.5;
    draw_drop_shadow_rect(painter, x, y, w, h, corner_radius, zoom);

    let bg = if is_hovered {
        Color::new(0.135, 0.165, 0.230, 1.0)
    } else {
        theme::BG_SURFACE.mq()
    };
    let border = hover_brighten(accent_color, is_hovered);
    draw_rounded_rect(painter, x, y, w, h, corner_radius, bg);
    draw_rounded_rect_lines(
        painter,
        x,
        y,
        w,
        h,
        corner_radius,
        (1.8 * zoom).max(1.0),
        border,
    );

    // Tactile hardware toggle switch (pill track + sliding thumb)
    let track_w = (20.0 * zoom).min(w * 0.36);
    let track_h = (11.5 * zoom).min(h * 0.55);
    let track_x = x + 6.5 * zoom;
    let track_y = cy - track_h * 0.5;
    let track_cr = track_h * 0.5;
    let (track_fill, track_stroke, thumb_x, thumb_col) = if is_active {
        (
            theme::ACCENT_ACTIVE.mq_with_alpha(0.26),
            theme::ACCENT_ACTIVE.mq(),
            track_x + track_w - track_h * 0.5,
            theme::ACCENT_ACTIVE.mq(),
        )
    } else {
        (
            theme::BG_CANVAS.mq(),
            theme::BORDER.mq(),
            track_x + track_h * 0.5,
            theme::SIGNAL_LOW.mq(),
        )
    };
    draw_rounded_rect(
        painter, track_x, track_y, track_w, track_h, track_cr, track_fill,
    );
    draw_rounded_rect_lines(
        painter,
        track_x,
        track_y,
        track_w,
        track_h,
        track_cr,
        (1.1 * zoom).max(0.8),
        track_stroke,
    );
    let thumb_r = (track_h * 0.36).max(2.0);
    if is_active {
        draw_circle_filled(
            painter,
            thumb_x,
            cy,
            thumb_r + 2.4 * zoom,
            theme::ACCENT_ACTIVE.mq_with_alpha(0.24),
        );
    }
    draw_circle_filled(painter, thumb_x, cy, thumb_r, thumb_col);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_output_led_body(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    zoom: f32,
    in_raw: u8,
    is_high: bool,
    is_hovered: bool,
) {
    let corner_radius = h * 0.35;
    let cy = y + h * 0.5;
    draw_drop_shadow_rect(painter, x, y, w, h, corner_radius, zoom);

    let border_base = if in_raw == 0b11 {
        theme::SIGNAL_CONTENTION.mq()
    } else if is_high {
        theme::SIGNAL_HIGH.mq()
    } else {
        theme::BORDER.mq()
    };
    let border = hover_brighten(border_base, is_hovered);
    let bg = if is_hovered {
        Color::new(0.135, 0.165, 0.230, 1.0)
    } else {
        theme::BG_SURFACE.mq()
    };
    draw_rounded_rect(painter, x, y, w, h, corner_radius, bg);
    draw_rounded_rect_lines(
        painter,
        x,
        y,
        w,
        h,
        corner_radius,
        (1.8 * zoom).max(1.0),
        border,
    );

    // Recessed circular LED bezel
    let led_r = (6.0 * zoom).max(2.5);
    let led_x = x + w - 13.0 * zoom;
    draw_circle_filled(
        painter,
        led_x,
        cy,
        led_r + 1.5 * zoom,
        theme::BG_CANVAS.mq(),
    );
    draw_circle_lines(
        painter,
        led_x,
        cy,
        led_r + 1.5 * zoom,
        (1.0 * zoom).max(0.75),
        theme::BORDER_SUBTLE.mq(),
    );

    if in_raw == 0b11 {
        let err = theme::SIGNAL_CONTENTION.mq();
        draw_circle_filled(
            painter,
            led_x,
            cy,
            led_r + 4.5 * zoom,
            Color::new(err.r, err.g, err.b, 0.16),
        );
        draw_circle_filled(
            painter,
            led_x,
            cy,
            led_r + 2.2 * zoom,
            Color::new(err.r, err.g, err.b, 0.34),
        );
        draw_circle_filled(painter, led_x, cy, led_r, err);
        let xr = led_r * 0.45;
        let xw = (1.5 * zoom).max(1.0);
        draw_line_seg(
            painter,
            led_x - xr,
            cy - xr,
            led_x + xr,
            cy + xr,
            xw,
            theme::TEXT_PRIMARY.mq(),
        );
        draw_line_seg(
            painter,
            led_x + xr,
            cy - xr,
            led_x - xr,
            cy + xr,
            xw,
            theme::TEXT_PRIMARY.mq(),
        );
    } else if is_high {
        let hi = theme::SIGNAL_HIGH.mq();
        draw_circle_filled(
            painter,
            led_x,
            cy,
            led_r + 5.0 * zoom,
            Color::new(hi.r, hi.g, hi.b, 0.14),
        );
        draw_circle_filled(
            painter,
            led_x,
            cy,
            led_r + 2.5 * zoom,
            Color::new(hi.r, hi.g, hi.b, 0.30),
        );
        draw_circle_filled(painter, led_x, cy, led_r, hi);
        draw_circle_filled(
            painter,
            led_x - led_r * 0.32,
            cy - led_r * 0.32,
            (led_r * 0.28).max(1.0),
            Color::new(1.0, 1.0, 1.0, 0.78),
        );
    } else {
        draw_circle_filled(painter, led_x, cy, led_r, theme::BG_CANVAS.mq());
        draw_circle_lines(
            painter,
            led_x,
            cy,
            led_r,
            (1.2 * zoom).max(0.8),
            theme::BORDER.mq(),
        );
        draw_circle_filled(
            painter,
            led_x - led_r * 0.32,
            cy - led_r * 0.32,
            (led_r * 0.24).max(0.8),
            Color::new(1.0, 1.0, 1.0, 0.16),
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_clock_body(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    zoom: f32,
    accent_color: Color,
    clk_high: bool,
    is_hovered: bool,
) {
    let corner_radius = (6.0 * zoom).min(h * 0.4);
    let cy = y + h * 0.5;
    draw_drop_shadow_rect(painter, x, y, w, h, corner_radius, zoom);

    let clk_border = hover_brighten(
        if clk_high {
            theme::SIGNAL_HIGH.mq()
        } else {
            accent_color
        },
        is_hovered,
    );
    draw_rounded_rect(painter, x, y, w, h, corner_radius, theme::BG_SURFACE.mq());
    draw_rounded_rect_lines(
        painter,
        x,
        y,
        w,
        h,
        corner_radius,
        (1.8 * zoom).max(1.0),
        clk_border,
    );
    if zoom >= 0.4 {
        draw_clock_waveform(
            painter,
            x + 15.0 * zoom,
            cy,
            14.0 * zoom,
            10.0 * zoom,
            1.5 * zoom,
            clk_border,
        );
    }
}

fn draw_hex_segment_bar(
    painter: &egui::Painter,
    cx: f32,
    cy: f32,
    len: f32,
    half_thick: f32,
    horizontal: bool,
    lit: bool,
) {
    let (fill, bloom) = if lit {
        let c = theme::COMP_SEVENSEG.mq();
        (c, Some(Color::new(c.r, c.g, c.b, 0.22)))
    } else {
        (Color::new(0.18, 0.05, 0.08, 0.40), None)
    };
    let make_pts = |extra: f32| -> Vec<egui::Pos2> {
        let hl = (len * 0.5 + extra).max(2.0);
        let ht = (half_thick + extra).max(1.0);
        if horizontal {
            let tip = ht.min(hl * 0.45);
            vec![
                egui::pos2(cx - hl, cy),
                egui::pos2(cx - hl + tip, cy - ht),
                egui::pos2(cx + hl - tip, cy - ht),
                egui::pos2(cx + hl, cy),
                egui::pos2(cx + hl - tip, cy + ht),
                egui::pos2(cx - hl + tip, cy + ht),
            ]
        } else {
            let tip = ht.min(hl * 0.45);
            vec![
                egui::pos2(cx, cy - hl),
                egui::pos2(cx + ht, cy - hl + tip),
                egui::pos2(cx + ht, cy + hl - tip),
                egui::pos2(cx, cy + hl),
                egui::pos2(cx - ht, cy + hl - tip),
                egui::pos2(cx - ht, cy - hl + tip),
            ]
        }
    };
    if let Some(bloom_col) = bloom {
        painter.add(egui::Shape::convex_polygon(
            make_pts(half_thick * 0.55),
            bloom_col.to_egui(),
            egui::Stroke::NONE,
        ));
    }
    painter.add(egui::Shape::convex_polygon(
        make_pts(0.0),
        fill.to_egui(),
        egui::Stroke::NONE,
    ));
}

pub(crate) fn draw_hex_seven_segment_digits(
    painter: &egui::Painter,
    cx: f32,
    cy: f32,
    zoom: f32,
    seg_states: &[bool; 8],
) {
    // Dark recessed LED glass bezel inside the 7-segment chassis
    let bezel_w = 64.0 * zoom;
    let bezel_h = 80.0 * zoom;
    draw_rounded_rect(
        painter,
        cx - bezel_w * 0.5,
        cy - bezel_h * 0.5,
        bezel_w,
        bezel_h,
        (4.0 * zoom).max(1.5),
        theme::BG_CANVAS.mq(),
    );
    draw_rounded_rect_lines(
        painter,
        cx - bezel_w * 0.5,
        cy - bezel_h * 0.5,
        bezel_w,
        bezel_h,
        (4.0 * zoom).max(1.5),
        (1.0 * zoom).max(0.6),
        theme::BORDER_SUBTLE.mq(),
    );

    let span_x = 14.5 * zoom;
    let span_y = 14.5 * zoom;
    let gap = 2.6 * zoom;
    let h_len = (span_x * 2.0 - gap * 2.0).max(4.0);
    let v_len = (span_y * 2.0 - gap * 2.0).max(4.0);
    let ht = (2.4 * zoom).max(1.1);

    let dcx = cx + 4.0 * zoom;
    // A (top), B (top right), C (bottom right), D (bottom), E (bottom left), F (top left), G (mid)
    draw_hex_segment_bar(
        painter,
        dcx,
        cy - 2.0 * span_y,
        h_len,
        ht,
        true,
        seg_states[0],
    );
    draw_hex_segment_bar(
        painter,
        dcx + span_x,
        cy - span_y,
        v_len,
        ht,
        false,
        seg_states[1],
    );
    draw_hex_segment_bar(
        painter,
        dcx + span_x,
        cy + span_y,
        v_len,
        ht,
        false,
        seg_states[2],
    );
    draw_hex_segment_bar(
        painter,
        dcx,
        cy + 2.0 * span_y,
        h_len,
        ht,
        true,
        seg_states[3],
    );
    draw_hex_segment_bar(
        painter,
        dcx - span_x,
        cy + span_y,
        v_len,
        ht,
        false,
        seg_states[4],
    );
    draw_hex_segment_bar(
        painter,
        dcx - span_x,
        cy - span_y,
        v_len,
        ht,
        false,
        seg_states[5],
    );
    draw_hex_segment_bar(painter, dcx, cy, h_len, ht, true, seg_states[6]);
    // Minus / Sign bar (port 7)
    draw_hex_segment_bar(
        painter,
        dcx - span_x - 10.5 * zoom,
        cy,
        (10.0 * zoom).max(3.0),
        ht,
        true,
        seg_states[7],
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
