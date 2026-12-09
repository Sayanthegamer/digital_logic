use crate::editor::drawing_shapes::*;
use crate::editor::math::{Color, GRAY, GREEN, RED, Rect, Vec2, vec2};
use crate::editor::theme;
use crate::editor::types::VisualConnection;
use crate::engine::ComponentType;

use super::Editor;

/// Shared PCB/IC chassis painter for `SubChip` and peripheral blocks across Main Canvas and Look Inside.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_subchip_chassis(
    painter: &egui::Painter,
    screen_pos: Vec2,
    comp_width: f32,
    comp_height: f32,
    zoom: f32,
    accent_color: Color,
    label: &str,
    inputs_count: usize,
    outputs_count: usize,
    is_hovered: bool,
) {
    let lead = crate::editor::types::SUBCHIP_PIN_LEAD * zoom;
    let body_x = screen_pos.x + lead;
    let body_w = (comp_width - lead * 2.0).max(20.0);
    let corner_radius = (5.5 * zoom).clamp(2.0, 9.0);
    let header_h = (crate::editor::types::SUBCHIP_HEADER_H * zoom).min(comp_height * 0.42);
    let cx = body_x + body_w * 0.5;
    let stroke_c = hover_brighten(accent_color, is_hovered);

    // Soft 2-pass drop shadow behind IC package
    draw_drop_shadow_rect(
        painter,
        body_x,
        screen_pos.y,
        body_w,
        comp_height,
        corner_radius,
        zoom,
    );

    // True dark silicon chassis (#151923)
    draw_rounded_rect(
        painter,
        body_x,
        screen_pos.y,
        body_w,
        comp_height,
        corner_radius,
        Color::new(0.082, 0.098, 0.137, 1.0),
    );

    // Top-clipped header strip (exact top corner radii, flat bottom edge)
    let top_cr = corner_radius.round().clamp(1.0, 255.0) as u8;
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(body_x, screen_pos.y),
            egui::vec2(body_w, header_h),
        ),
        egui::CornerRadius {
            nw: top_cr,
            ne: top_cr,
            sw: 0,
            se: 0,
        },
        Color::new(accent_color.r, accent_color.g, accent_color.b, 0.22).to_egui(),
    );
    draw_line_seg(
        painter,
        body_x + 1.0,
        screen_pos.y + header_h,
        body_x + body_w - 1.0,
        screen_pos.y + header_h,
        (1.0 * zoom).clamp(0.8, 1.5),
        Color::new(accent_color.r, accent_color.g, accent_color.b, 0.45),
    );

    // Top-left IC Pin-1 alignment dot (clears centered titles)
    if zoom >= 0.4 {
        let dot_r = (2.2 * zoom).clamp(1.2, 3.0).min(header_h * 0.22);
        let dot_x = body_x + 7.5 * zoom;
        let dot_y = screen_pos.y + header_h * 0.52;
        draw_circle_filled(
            painter,
            dot_x,
            dot_y,
            dot_r,
            Color::new(accent_color.r, accent_color.g, accent_color.b, 0.85),
        );
    }

    // Outer chassis outline
    draw_rounded_rect_lines(
        painter,
        body_x,
        screen_pos.y,
        body_w,
        comp_height,
        corner_radius,
        (1.6 * zoom).max(1.0),
        stroke_c,
    );

    // Header title + compact IO count pill
    if zoom >= 0.35 {
        let title_size = (11.5 * zoom).clamp(7.0, 22.0);
        let badge = format!("{inputs_count}·{outputs_count}");
        let badge_w = if body_w >= 130.0 * zoom {
            (badge.len() as f32) * (9.5 * zoom) * 0.58 + 12.0 * zoom
        } else {
            0.0
        };
        if badge_w > 0.0 {
            painter.text(
                egui::pos2(body_x + 14.0 * zoom, screen_pos.y + header_h * 0.52),
                egui::Align2::LEFT_CENTER,
                label,
                theme::font_semibold_for_ctx(painter.ctx(), title_size),
                theme::TEXT_PRIMARY.egui(),
            );
            painter.text(
                egui::pos2(body_x + body_w - 7.0 * zoom, screen_pos.y + header_h * 0.52),
                egui::Align2::RIGHT_CENTER,
                badge,
                egui::FontId::monospace((9.5 * zoom).max(6.5)),
                theme::TEXT_SECONDARY.egui_with_alpha(0.75),
            );
        } else {
            painter.text(
                egui::pos2(cx, screen_pos.y + header_h * 0.52),
                egui::Align2::CENTER_CENTER,
                label,
                theme::font_semibold_for_ctx(painter.ctx(), title_size),
                theme::TEXT_PRIMARY.egui(),
            );
        }
    }
}

/// Shared primitive & label renderer for both Main Canvas and Look Inside inspection view.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_shared_primitive_component(
    painter: &egui::Painter,
    comp: &crate::editor::types::VisualComponent,
    screen_pos: Vec2,
    comp_width: f32,
    comp_height: f32,
    zoom: f32,
    accent_color: Color,
    inputs_count: usize,
    outputs_count: usize,
    is_input_active: bool,
    in_raw_0: u8,
    out_raw_0: u8,
    clk_high: bool,
    bus_val: Option<u64>,
    is_hovered: bool,
) {
    let corner_radius = 6.0 * zoom;
    let cx = screen_pos.x + comp_width * 0.5;
    let cy = screen_pos.y + comp_height * 0.5;

    match comp.comp_type {
        ComponentType::Nand => {
            draw_nand_gate_shape(
                painter,
                screen_pos.x,
                screen_pos.y,
                comp_width,
                comp_height,
                zoom,
                theme::BG_SURFACE.mq(),
                accent_color,
                out_raw_0,
                is_hovered,
            );
        }
        ComponentType::TriStateBuffer => {
            draw_tristate_shape(
                painter,
                screen_pos.x,
                screen_pos.y,
                comp_width,
                comp_height,
                zoom,
                theme::BG_SURFACE.mq(),
                accent_color,
                is_hovered,
            );
        }
        ComponentType::Input => {
            draw_input_switch_body(
                painter,
                screen_pos.x,
                screen_pos.y,
                comp_width,
                comp_height,
                zoom,
                accent_color,
                is_input_active,
                is_hovered,
            );
        }
        ComponentType::Output => {
            draw_output_led_body(
                painter,
                screen_pos.x,
                screen_pos.y,
                comp_width,
                comp_height,
                zoom,
                in_raw_0,
                is_input_active,
                is_hovered,
            );
        }
        ComponentType::Clock => {
            draw_clock_body(
                painter,
                screen_pos.x,
                screen_pos.y,
                comp_width,
                comp_height,
                zoom,
                accent_color,
                clk_high,
                is_hovered,
            );
        }
        ComponentType::SubChip(_) => {
            render_subchip_chassis(
                painter,
                screen_pos,
                comp_width,
                comp_height,
                zoom,
                accent_color,
                &comp.label,
                inputs_count,
                outputs_count,
                is_hovered,
            );
        }
        _ if comp.comp_type.is_peripheral() => {
            render_subchip_chassis(
                painter,
                screen_pos,
                comp_width,
                comp_height,
                zoom,
                accent_color,
                &comp.label,
                inputs_count,
                outputs_count,
                is_hovered,
            );
        }
        _ => {
            draw_drop_shadow_rect(
                painter,
                screen_pos.x,
                screen_pos.y,
                comp_width,
                comp_height,
                corner_radius,
                zoom,
            );
            draw_rounded_rect(
                painter,
                screen_pos.x,
                screen_pos.y,
                comp_width,
                comp_height,
                corner_radius,
                theme::BG_PANEL.mq(),
            );
            draw_rounded_rect_lines(
                painter,
                screen_pos.x,
                screen_pos.y,
                comp_width,
                comp_height,
                corner_radius,
                (1.8 * zoom).max(1.0),
                hover_brighten(accent_color, is_hovered),
            );
        }
    }

    if !matches!(
        comp.comp_type,
        ComponentType::SevenSegment | ComponentType::SubChip(_)
    ) && !comp.comp_type.is_peripheral()
        && zoom >= 0.35
    {
        let font_size = (11.5 * zoom).max(6.0);
        match comp.comp_type {
            ComponentType::Input => {
                let txt = format!(
                    "{} [{}]",
                    comp.label,
                    if is_input_active { "1" } else { "0" }
                );
                draw_text_left_center(
                    painter,
                    &txt,
                    screen_pos.x + 30.0 * zoom,
                    cy,
                    font_size,
                    theme::TEXT_PRIMARY.mq(),
                );
            }
            ComponentType::Output => {
                let txt = format!(
                    "{} [{}]",
                    comp.label,
                    if is_input_active { "1" } else { "0" }
                );
                draw_text_right_center(
                    painter,
                    &txt,
                    screen_pos.x + comp_width - 23.0 * zoom,
                    cy,
                    font_size,
                    theme::TEXT_PRIMARY.mq(),
                );
            }
            ComponentType::Clock => {
                draw_text_centered(
                    painter,
                    &comp.label,
                    cx + 7.0 * zoom,
                    cy,
                    font_size,
                    theme::TEXT_PRIMARY.mq(),
                );
            }
            ComponentType::Nand => {
                draw_text_centered(
                    painter,
                    "&",
                    cx - 4.0 * zoom,
                    cy,
                    font_size,
                    theme::TEXT_PRIMARY.mq(),
                );
            }
            ComponentType::BusJoiner | ComponentType::BusSplitter => {
                let bw = comp.bus_width();
                let hex_digits = bw.div_ceil(4).max(1);
                let val = bus_val.unwrap_or(0);
                draw_text_centered(
                    painter,
                    &format!("0x{:0width$X}", val, width = hex_digits),
                    cx,
                    cy,
                    font_size,
                    theme::TEXT_PRIMARY.mq(),
                );
            }
            _ => {
                draw_text_centered(
                    painter,
                    &comp.label,
                    cx,
                    cy,
                    font_size,
                    theme::TEXT_PRIMARY.mq(),
                );
            }
        }
    }
}

/// Draw metallic external IC pin lead connecting terminal pad to inset IC chassis edge.
#[inline]
pub(crate) fn render_subchip_pin_lead(
    painter: &egui::Painter,
    port_x: f32,
    port_y: f32,
    body_edge_x: f32,
    zoom: f32,
    raw_state: u8,
) {
    let lead_col = if raw_state == 0b00 {
        theme::BORDER.mq()
    } else {
        theme::signal_color_for_state(raw_state).mq()
    };
    draw_line_seg(
        painter,
        port_x,
        port_y,
        body_edge_x,
        port_y,
        (1.8 * zoom).max(1.0),
        lead_col,
    );
}

impl Editor {
    pub fn is_bus_connection(&self, conn: &VisualConnection) -> bool {
        let src_comp = self.get_component(conn.src_comp_id);
        let tgt_comp = self.get_component(conn.tgt_comp_id);
        src_comp.is_some_and(|c| c.comp_type == ComponentType::BusJoiner && conn.src_port == 0)
            || tgt_comp
                .is_some_and(|c| c.comp_type == ComponentType::BusSplitter && conn.tgt_port == 0)
    }

    /// Draws only the deep-obsidian canvas background and 2-tier precision dot/crosshair grid.
    pub fn draw_background_grid(&self, painter: &egui::Painter) {
        let sw = self.screen_width();
        let sh = self.screen_height();

        // Clear background with deep obsidian canvas color
        draw_rect(painter, 0.0, 0.0, sw, sh, theme::BG_CANVAS.mq());

        // Adaptive 2-tier precision grid (minor dots + major crosshairs every 5 cells)
        if self.ui.show_grid && self.canvas.zoom >= 0.20 {
            let cell_size = (40.0 * self.canvas.zoom).max(6.0);
            let major_period = 5i32;

            let start_col = ((-self.canvas.pan.x) / cell_size).floor() as i32 - 1;
            let end_col = ((sw - self.canvas.pan.x) / cell_size).ceil() as i32 + 1;
            let start_row = ((-self.canvas.pan.y) / cell_size).floor() as i32 - 1;
            let end_row = ((sh - self.canvas.pan.y) / cell_size).ceil() as i32 + 1;

            let minor_alpha = ((self.canvas.zoom - 0.55) / 0.30).clamp(0.0, 1.0) * 0.26;
            let major_alpha = ((self.canvas.zoom - 0.20) / 0.25).clamp(0.0, 1.0) * 0.34;
            let minor_color = theme::TEXT_SECONDARY.mq_with_alpha(minor_alpha).to_egui();
            let major_color = theme::BORDER.mq_with_alpha(major_alpha + 0.08);
            let cross_arm = (3.0 * self.canvas.zoom).clamp(2.0, 4.5);
            let dot_size = (1.5 * self.canvas.zoom.min(1.1)).max(1.25);

            if minor_alpha <= 0.01 {
                let first_major_col = start_col.div_euclid(major_period) * major_period;
                let first_major_row = start_row.div_euclid(major_period) * major_period;
                let mut col = first_major_col;
                while col <= end_col {
                    let x = col as f32 * cell_size + self.canvas.pan.x;
                    let mut row = first_major_row;
                    while row <= end_row {
                        let y = row as f32 * cell_size + self.canvas.pan.y;
                        draw_line_seg(
                            painter,
                            x - cross_arm,
                            y,
                            x + cross_arm,
                            y,
                            1.0,
                            major_color,
                        );
                        draw_line_seg(
                            painter,
                            x,
                            y - cross_arm,
                            x,
                            y + cross_arm,
                            1.0,
                            major_color,
                        );
                        row += major_period;
                    }
                    col += major_period;
                }
            } else {
                for col in start_col..=end_col {
                    let x = col as f32 * cell_size + self.canvas.pan.x;
                    let is_major_col = col.rem_euclid(major_period) == 0;
                    for row in start_row..=end_row {
                        let is_major = is_major_col && row.rem_euclid(major_period) == 0;
                        let y = row as f32 * cell_size + self.canvas.pan.y;
                        if is_major {
                            draw_line_seg(
                                painter,
                                x - cross_arm,
                                y,
                                x + cross_arm,
                                y,
                                1.0,
                                major_color,
                            );
                            draw_line_seg(
                                painter,
                                x,
                                y - cross_arm,
                                x,
                                y + cross_arm,
                                1.0,
                                major_color,
                            );
                        } else {
                            painter.rect_filled(
                                egui::Rect::from_center_size(
                                    egui::pos2(x, y),
                                    egui::vec2(dot_size, dot_size),
                                ),
                                0.0,
                                minor_color,
                            );
                        }
                    }
                }
            }
        }
    }

    pub fn draw_on_painter(&mut self, painter: &egui::Painter) {
        let sw = self.screen_width();
        let sh = self.screen_height();

        self.draw_background_grid(painter);

        if !self.canvas.inspection_path.is_empty() {
            self.draw_inspection_view(painter);
            return;
        }

        if self.canvas.spatial_grid.item_cells.len() != self.circuit.components.len()
            || self.canvas.wire_spatial_grid.item_cells.len() != self.circuit.connections.len()
        {
            self.rebuild_comp_map();
            self.rebuild_spatial_grid();
        }

        let top_left = self.to_world_space(vec2(0.0, 0.0));
        let bottom_right = self.to_world_space(vec2(sw.max(1.0), sh.max(1.0)));
        let screen_world = Rect::new(
            top_left.x,
            top_left.y,
            (bottom_right.x - top_left.x).max(1.0),
            (bottom_right.y - top_left.y).max(1.0),
        );
        let viewport_pad = 500.0;
        let zoom_bridge_enabled = self.ui.show_wire_bridges
            && self.canvas.zoom >= 0.38
            && self.circuit.connections.len() <= 2_500;

        let needs_cache_rebuild = {
            let cache = self.canvas.render_cache.borrow();
            cache.rebuilds == 0
                || cache.topology_epoch != self.canvas.topology_epoch
                || cache.zoom_bridge_enabled != zoom_bridge_enabled
                || cache.covered_world_rect.w <= 0.0
                || cache.covered_world_rect.h <= 0.0
                || screen_world.x < cache.covered_world_rect.x
                || screen_world.y < cache.covered_world_rect.y
                || screen_world.x + screen_world.w > cache.covered_world_rect.right()
                || screen_world.y + screen_world.h > cache.covered_world_rect.bottom()
        };

        if needs_cache_rebuild {
            let covered_rect = Rect::new(
                screen_world.x - viewport_pad,
                screen_world.y - viewport_pad,
                screen_world.w + viewport_pad * 2.0,
                screen_world.h + viewport_pad * 2.0,
            );
            let visible_wires_set = self.canvas.wire_spatial_grid.query_rect(covered_rect);
            let mut sorted_visible_wires: Vec<VisualConnection> =
                visible_wires_set.into_iter().collect();
            sorted_visible_wires
                .sort_unstable_by_key(|w| (w.src_comp_id, w.src_port, w.tgt_comp_id, w.tgt_port));

            let intersections = if zoom_bridge_enabled && sorted_visible_wires.len() <= 2_500 {
                let refs: Vec<&VisualConnection> = sorted_visible_wires.iter().collect();
                self.find_wire_intersections_world(&refs, covered_rect)
            } else {
                Vec::new()
            };

            let mut upper_gaps: std::collections::HashMap<
                VisualConnection,
                Vec<crate::editor::state::WorldGap>,
            > = std::collections::HashMap::new();
            for int in &intersections {
                if int.junction_type == crate::editor::wire_junctions::JunctionType::Crossing
                    && let Some(upper) = int.upper_conn
                    && let Some(lower) = int.lower_conn
                {
                    upper_gaps
                        .entry(upper)
                        .or_default()
                        .push(crate::editor::state::WorldGap {
                            point_world: int.point,
                            lower_conn: lower,
                        });
                }
            }

            let mut visible_comp_ids: Vec<usize> = self
                .canvas
                .spatial_grid
                .query_rect(covered_rect)
                .into_iter()
                .collect();
            visible_comp_ids.sort_unstable();

            let mut cache = self.canvas.render_cache.borrow_mut();
            cache.topology_epoch = self.canvas.topology_epoch;
            cache.covered_world_rect = covered_rect;
            cache.zoom_bridge_enabled = zoom_bridge_enabled;
            cache.sorted_visible_wires = sorted_visible_wires;
            cache.intersections = intersections;
            cache.upper_gaps = upper_gaps;
            cache.visible_comp_ids = visible_comp_ids;
            cache.label_galleys.clear();
            cache.rebuilds += 1;
        }

        let drawn_count = self.canvas.render_cache.borrow().visible_comp_ids.len();
        self.ui.drawn_components = drawn_count;

        // 1.0 Draw Wrapped Schematic Comment Cards (cached galleys per annotation/zoom)
        if !self.circuit.annotations.is_empty() && self.canvas.zoom >= 0.25 {
            use std::hash::{Hash, Hasher};
            let zoom_q = (self.canvas.zoom * 100.0).round() as u32;
            let target_font_size = (11.5 * self.canvas.zoom).clamp(7.5, 28.0);
            let wrap_w = (440.0 * self.canvas.zoom).max(90.0);
            let pad_x = 10.0 * self.canvas.zoom;
            let pad_y = 6.0 * self.canvas.zoom;
            let mut cache_mut = self.canvas.render_cache.borrow_mut();

            for (idx, ann) in self.circuit.annotations.iter().enumerate() {
                let screen_pos = self.to_screen_space(ann.pos);
                let top_left = egui::pos2(screen_pos.x, screen_pos.y - 10.0 * self.canvas.zoom);
                let is_selected = self.canvas.selected_annotation_idx == Some(idx);

                let mut hasher = std::collections::hash_map::DefaultHasher::new();
                ann.text.hash(&mut hasher);
                is_selected.hash(&mut hasher);
                let text_hash = hasher.finish();

                let needs_galley = match cache_mut.annotation_galleys.get(&idx) {
                    Some((h, zq, _)) => *h != text_hash || *zq != zoom_q,
                    None => true,
                };
                if needs_galley {
                    let text_col = if is_selected {
                        theme::ACCENT_PRIMARY.egui()
                    } else {
                        theme::TEXT_SECONDARY.egui_with_alpha(0.92)
                    };
                    let galley = painter.layout(
                        ann.text.clone(),
                        egui::FontId::proportional(target_font_size),
                        text_col,
                        wrap_w,
                    );
                    cache_mut
                        .annotation_galleys
                        .insert(idx, (text_hash, zoom_q, galley));
                }

                if let Some((_, _, galley)) = cache_mut.annotation_galleys.get(&idx) {
                    let gsize = galley.size();
                    let card_x = top_left.x - pad_x;
                    let card_y = top_left.y - pad_y;
                    let card_w = gsize.x + pad_x * 2.0;
                    let card_h = gsize.y + pad_y * 2.0;

                    if card_x + card_w < 0.0 || card_x > sw || card_y + card_h < 0.0 || card_y > sh
                    {
                        continue;
                    }

                    let r = 4.0 * self.canvas.zoom;
                    draw_rounded_rect(
                        painter,
                        card_x,
                        card_y,
                        card_w,
                        card_h,
                        r,
                        theme::BG_PANEL.mq_with_alpha(0.76),
                    );
                    draw_rounded_rect_lines(
                        painter,
                        card_x,
                        card_y,
                        card_w,
                        card_h,
                        r,
                        if is_selected { 1.5 } else { 1.0 },
                        if is_selected {
                            theme::ACCENT_PRIMARY.mq_with_alpha(0.85)
                        } else {
                            theme::BORDER_SUBTLE.mq_with_alpha(0.75)
                        },
                    );
                    // Left schematic note accent bar
                    let bar_w = (2.5 * self.canvas.zoom).max(1.5);
                    draw_rect(
                        painter,
                        card_x + 1.0,
                        card_y + 2.0,
                        bar_w,
                        (card_h - 4.0).max(2.0),
                        if is_selected {
                            theme::ACCENT_PRIMARY.mq()
                        } else {
                            theme::SIGNAL_HIGH.mq_with_alpha(0.45)
                        },
                    );

                    painter.galley(top_left, galley.clone(), theme::TEXT_SECONDARY.egui());
                }
            }
        }

        let cache = self.canvas.render_cache.borrow();
        let viewport_rect = cache.covered_world_rect;
        let mut gaps_screen_buf: Vec<(Vec2, f32)> = Vec::new();

        for wire in &cache.sorted_visible_wires {
            let src_comp = self.get_component(wire.src_comp_id);
            let tgt_comp = self.get_component(wire.tgt_comp_id);

            if let (Some(src), Some(tgt)) = (src_comp, tgt_comp) {
                let (src_p, tgt_p) = self.get_connection_ports(wire, src, tgt);
                let src_pos = self.to_screen_space(src_p);
                let tgt_pos = self.to_screen_space(tgt_p);

                let wire_state = if let Some(&gate_idx) = self
                    .engine
                    .port_to_sim_gate_map
                    .get(&(wire.src_comp_id, wire.src_port))
                {
                    self.read_gate_raw_state(gate_idx)
                } else if src.comp_type == ComponentType::Input {
                    if let Some(&gate_idx) = self.engine.visual_to_sim_map.get(&src.id) {
                        self.read_gate_raw_state(gate_idx)
                    } else {
                        0b00
                    }
                } else {
                    0b00
                };

                let is_selected = self.canvas.selected_connections.contains(wire);
                let wire_color_override = self.circuit.color_overrides.get_wire_color(wire);
                let offset = self.get_connection_routing_offset(wire);
                let detour_screen = self
                    .get_connection_detour_y(wire)
                    .map(|dy| self.to_screen_space(Vec2::new(0.0, dy)).y);
                self.canvas.current_wire_detour_screen.set(detour_screen);
                let is_bus = self.is_bus_connection(wire);

                gaps_screen_buf.clear();
                if let Some(world_gaps) = cache.upper_gaps.get(wire) {
                    for wg in world_gaps {
                        let (_, lower_thickness) = self.get_connection_style(&wg.lower_conn);
                        gaps_screen_buf
                            .push((self.to_screen_space(wg.point_world), lower_thickness));
                    }
                }

                self.draw_manhattan_wire(
                    painter,
                    src_pos,
                    tgt_pos,
                    offset,
                    wire.tgt_port,
                    wire_state,
                    is_selected,
                    wire_color_override,
                    is_bus,
                    &gaps_screen_buf,
                );
                self.canvas.current_wire_detour_screen.set(None);
            }
        }

        // 1.1 Draw cached world-space Wire Junction/Crossing Indicators with live 4-state colors
        self.draw_wire_junctions_world(painter, &cache.intersections);

        // Draw active wire drag preview (live Manhattan trace + magnetic target snap)
        if let Some((src_id, src_port, src_is_input)) = self.canvas.active_wire_drag
            && let Some(src) = self.get_component(src_id)
        {
            let (src_inputs, src_outputs) = self.get_component_ports_count_for(src);
            let start_pos = if src_is_input {
                self.to_screen_space(src.input_port_pos(src_port, src_inputs))
            } else {
                self.to_screen_space(src.output_port_pos(src_port, src_outputs))
            };
            let mut end_pos: Vec2 = self.canvas.frame_input.mouse_pos_screen;
            let mut snapped_port: Option<usize> = None;

            // Magnetic Snapping
            if let Some((tgt_id, tgt_port, tgt_is_input)) = self.canvas.hovered_port
                && tgt_is_input != src_is_input
                && tgt_id != src_id
                && let Some(tgt_comp) = self.get_component(tgt_id)
            {
                let (tgt_inputs, tgt_outputs) = self.get_component_ports_count_for(tgt_comp);
                end_pos = if tgt_is_input {
                    self.to_screen_space(tgt_comp.input_port_pos(tgt_port, tgt_inputs))
                } else {
                    self.to_screen_space(tgt_comp.output_port_pos(tgt_port, tgt_outputs))
                };
                snapped_port = Some(tgt_port);
            }

            let is_snapped = snapped_port.is_some();
            let (wire_src, wire_tgt, tgt_port_idx) = if src_is_input {
                (end_pos, start_pos, src_port)
            } else {
                (start_pos, end_pos, snapped_port.unwrap_or(0))
            };
            let preview_segments = Self::compute_wire_segments_screen(
                wire_src,
                wire_tgt,
                0.0,
                tgt_port_idx,
                self.canvas.zoom,
            );
            let preview_color = if is_snapped {
                theme::SIGNAL_HIGH.mq()
            } else {
                theme::ACCENT_PRIMARY.mq_with_alpha(0.75)
            };
            let thickness = (2.4 * self.canvas.zoom).max(1.2);
            let mut scratch = self.canvas.render_scratch.borrow_mut();
            let scratch_ref = &mut *scratch;
            Self::build_chamfered_polyline_from_segments(
                &preview_segments,
                self.canvas.zoom,
                &mut scratch_ref.raw_points,
                &mut scratch_ref.poly_points,
            );
            let pts = &scratch_ref.poly_points;
            if is_snapped {
                draw_polyline_ref(
                    painter,
                    pts,
                    thickness + 5.0 * self.canvas.zoom,
                    Color::new(preview_color.r, preview_color.g, preview_color.b, 0.16),
                );
            }
            draw_polyline_ref(painter, pts, thickness, preview_color);
            drop(scratch);

            if is_snapped {
                let snap_r = 7.5 * self.canvas.zoom;
                draw_circle_filled(
                    painter,
                    end_pos.x,
                    end_pos.y,
                    snap_r + 3.0 * self.canvas.zoom,
                    Color::new(preview_color.r, preview_color.g, preview_color.b, 0.22),
                );
                draw_circle_lines(
                    painter,
                    end_pos.x,
                    end_pos.y,
                    snap_r,
                    1.8 * self.canvas.zoom,
                    preview_color,
                );
            }
            draw_circle_filled(
                painter,
                end_pos.x,
                end_pos.y,
                3.8 * self.canvas.zoom,
                preview_color,
            );
        }

        // 1.9 Pre-calculate 4-state input port signals for cached visible wires (preserving 0b11 Contention & 0b00 Floating)
        let mut input_port_raw_states: std::collections::HashMap<(usize, usize), u8> =
            std::collections::HashMap::with_capacity(cache.sorted_visible_wires.len());
        for wire in &cache.sorted_visible_wires {
            let sig = self.get_raw_wire_state(wire.src_comp_id, wire.src_port);
            input_port_raw_states
                .entry((wire.tgt_comp_id, wire.tgt_port))
                .and_modify(|prev| {
                    *prev = match (*prev, sig) {
                        (0b00, s) | (s, 0b00) => s,
                        (a, b) if a == b => a,
                        _ => 0b11,
                    };
                })
                .or_insert(sig);
        }

        // 2. Draw Cached Visible Components
        let visible_comp_ids = &cache.visible_comp_ids;

        if self.ui.debug_cull_bounds {
            let r = viewport_rect;
            let vp_screen_pos = self.to_screen_space(Vec2::new(r.x, r.y));
            let vp_screen_end = self.to_screen_space(Vec2::new(r.x + r.w, r.y + r.h));
            draw_rect_lines(
                painter,
                vp_screen_pos.x,
                vp_screen_pos.y,
                vp_screen_end.x - vp_screen_pos.x,
                vp_screen_end.y - vp_screen_pos.y,
                4.0,
                RED,
            );

            for comp in &self.circuit.components {
                let screen_pos = self.to_screen_space(comp.pos);
                let comp_width = comp.width * self.canvas.zoom;
                let comp_height = comp.height * self.canvas.zoom;
                if visible_comp_ids.contains(&comp.id) {
                    draw_rect_lines(
                        painter,
                        screen_pos.x,
                        screen_pos.y,
                        comp_width,
                        comp_height,
                        2.0,
                        GREEN,
                    );
                } else {
                    draw_rect_lines(
                        painter,
                        screen_pos.x,
                        screen_pos.y,
                        comp_width,
                        comp_height,
                        2.0,
                        GRAY,
                    );
                }
            }
        }

        for &comp_id in visible_comp_ids {
            let Some(comp) = self.get_component(comp_id) else {
                continue;
            };

            let screen_pos = self.to_screen_space(comp.pos);
            let comp_width = comp.width * self.canvas.zoom;
            let comp_height = comp.height * self.canvas.zoom;

            let can_hover = !self.ui.egui_wants_pointer
                && self.canvas.hovered_port.is_none()
                && self.canvas.active_wire_drag.is_none()
                && self.canvas.selection_box_start.is_none();
            let mouse_world = self.to_world_space(self.canvas.frame_input.mouse_pos_screen);
            let is_comp_hovered = can_hover
                && mouse_world.x >= comp.pos.x
                && mouse_world.x <= comp.pos.x + comp.width
                && mouse_world.y >= comp.pos.y
                && mouse_world.y <= comp.pos.y + comp.height;

            let in_raw_0 = if comp.comp_type == ComponentType::Output {
                input_port_raw_states
                    .get(&(comp.id, 0))
                    .copied()
                    .unwrap_or(0b00)
            } else {
                0b00
            };
            let out_raw_0 = if let Some(&gate_idx) = self.engine.visual_to_sim_map.get(&comp.id) {
                self.read_gate_raw_state(gate_idx)
            } else {
                0b00
            };
            let is_input_active = match comp.comp_type {
                ComponentType::Input => out_raw_0 == 0b10,
                ComponentType::Output => in_raw_0 == 0b10,
                _ => false,
            };

            if comp.comp_type == ComponentType::Junction {
                let center_x = screen_pos.x + comp_width / 2.0;
                let center_y = screen_pos.y + comp_height / 2.0;

                let corner_radius = 6.0 * self.canvas.zoom;
                let thickness = 1.5 * self.canvas.zoom;

                draw_rounded_rect(
                    painter,
                    screen_pos.x,
                    screen_pos.y,
                    comp_width,
                    comp_height,
                    corner_radius,
                    theme::TEXT_PRIMARY.mq_with_alpha(0.25),
                );
                draw_rounded_rect_lines(
                    painter,
                    screen_pos.x,
                    screen_pos.y,
                    comp_width,
                    comp_height,
                    corner_radius,
                    thickness,
                    theme::BORDER.mq(),
                );

                let radius = 4.5 * self.canvas.zoom;
                draw_circle_filled(
                    painter,
                    center_x,
                    center_y,
                    radius,
                    theme::TEXT_PRIMARY.mq(),
                );

                if self.canvas.selected_comp_id == Some(comp.id)
                    || self.canvas.selected_comp_ids.contains(&comp.id)
                {
                    let offset = 3.0 * self.canvas.zoom;
                    draw_rounded_rect_lines(
                        painter,
                        screen_pos.x - offset,
                        screen_pos.y - offset,
                        comp_width + offset * 2.0,
                        comp_height + offset * 2.0,
                        corner_radius + offset,
                        thickness,
                        theme::ACCENT_PRIMARY.mq_with_alpha(0.8),
                    );
                }

                continue;
            }

            let custom_col = comp
                .color
                .map(|c| Color::new(c[0], c[1], c[2], c[3]))
                .or_else(|| self.circuit.color_overrides.get_component_color(comp.id));
            let accent_color = component_accent_color(
                comp.comp_type,
                is_input_active,
                &self.engine.library,
                custom_col,
            );

            let corner_radius = 6.0 * self.canvas.zoom;
            let is_comp_selected = self.canvas.selected_comp_id == Some(comp.id)
                || self.canvas.selected_comp_ids.contains(&comp.id);

            if self.canvas.zoom < 0.1 {
                draw_rect(
                    painter,
                    screen_pos.x,
                    screen_pos.y,
                    comp_width,
                    comp_height,
                    accent_color,
                );
                continue;
            }

            let (in_c, out_c) = self.get_component_ports_count_for(comp);
            let bus_val = if matches!(
                comp.comp_type,
                ComponentType::BusJoiner | ComponentType::BusSplitter
            ) && self.canvas.zoom >= 0.35
            {
                let bw = comp.bus_width();
                let mut val = 0u64;
                for b in 0..bw.min(64) {
                    let bit_high = if comp.comp_type == ComponentType::BusJoiner {
                        input_port_raw_states
                            .get(&(comp.id, b))
                            .copied()
                            .unwrap_or(0b00)
                            == 0b10
                    } else {
                        self.get_wire_state(comp.id, b)
                    };
                    if bit_high {
                        val |= 1u64 << b;
                    }
                }
                Some(val)
            } else {
                None
            };
            let clk_high = comp.comp_type == ComponentType::Clock && out_raw_0 == 0b10;

            render_shared_primitive_component(
                painter,
                comp,
                screen_pos,
                comp_width,
                comp_height,
                self.canvas.zoom,
                accent_color,
                in_c,
                out_c,
                is_input_active,
                in_raw_0,
                out_raw_0,
                clk_high,
                bus_val,
                is_comp_hovered,
            );

            match comp.comp_type {
                ComponentType::SubChip(_) => {
                    // Alt X-Ray Peek: render translucent mini blueprint gates inside SubChip silicon cavity
                    if self.canvas.xray_peek
                        && let ComponentType::SubChip(bp_idx) = comp.comp_type
                        && let Some(bp) = self.engine.library.get(bp_idx)
                        && !bp.components.is_empty()
                    {
                        let lead = crate::editor::types::SUBCHIP_PIN_LEAD * self.canvas.zoom;
                        let header_h = (crate::editor::types::SUBCHIP_HEADER_H * self.canvas.zoom)
                            .min(comp_height * 0.42);
                        let body_x = screen_pos.x + lead;
                        let body_w = (comp_width - lead * 2.0).max(20.0);
                        let (mut bmin_x, mut bmin_y) = (f32::MAX, f32::MAX);
                        let (mut bmax_x, mut bmax_y) = (f32::MIN, f32::MIN);
                        for ic in &bp.components {
                            bmin_x = bmin_x.min(ic.pos.0);
                            bmin_y = bmin_y.min(ic.pos.1);
                            bmax_x = bmax_x.max(ic.pos.0 + 40.0);
                            bmax_y = bmax_y.max(ic.pos.1 + 30.0);
                        }
                        let bw = (bmax_x - bmin_x).max(40.0);
                        let bh = (bmax_y - bmin_y).max(30.0);
                        let pad = 10.0 * self.canvas.zoom;
                        let iw = (body_w - pad * 2.0).max(10.0);
                        let ih = (comp_height - header_h - pad * 1.5).max(10.0);
                        for ic in bp.components.iter().take(64) {
                            let nx = (ic.pos.0 - bmin_x) / bw;
                            let ny = (ic.pos.1 - bmin_y) / bh;
                            draw_rounded_rect(
                                painter,
                                body_x + pad + nx * (iw - 8.0),
                                screen_pos.y + header_h + pad * 0.5 + ny * (ih - 6.0),
                                7.0 * self.canvas.zoom.max(0.4),
                                5.0 * self.canvas.zoom.max(0.4),
                                1.5,
                                theme::SIGNAL_HIGH.mq_with_alpha(0.35),
                            );
                        }
                    }
                }
                ComponentType::Rom
                | ComponentType::Ram
                | ComponentType::Display
                | ComponentType::Keyboard
                | ComponentType::Uart
                    if self.canvas.zoom >= 0.35 =>
                {
                    let lead = crate::editor::types::SUBCHIP_PIN_LEAD * self.canvas.zoom;
                    let body_x = screen_pos.x + lead;
                    let body_w = (comp_width - lead * 2.0).max(20.0);
                    let header_h = (crate::editor::types::SUBCHIP_HEADER_H * self.canvas.zoom)
                        .min(comp_height * 0.42);
                    let inner_top = screen_pos.y + header_h + 6.0 * self.canvas.zoom;
                    let inner_h = (comp_height - header_h - 12.0 * self.canvas.zoom).max(16.0);
                    let cfg = comp.peripheral_cfg.clone().unwrap_or_else(|| {
                        crate::engine::PeripheralConfig::default_for(comp.comp_type)
                            .expect("peripheral cfg")
                    });

                    match comp.comp_type {
                        ComponentType::Rom | ComponentType::Ram => {
                            let badge = cfg.capacity_label();
                            painter.text(
                                egui::pos2(body_x + body_w * 0.5, inner_top + inner_h * 0.42),
                                egui::Align2::CENTER_CENTER,
                                badge,
                                egui::FontId::monospace((10.5 * self.canvas.zoom).clamp(6.0, 18.0)),
                                theme::TEXT_PRIMARY.egui(),
                            );
                            let addr_txt = match self.read_peripheral_last_addr(comp.id) {
                                Some(a) => format!("@ 0x{:04X}", a),
                                None => "@ ----".to_string(),
                            };
                            painter.text(
                                egui::pos2(body_x + body_w * 0.5, inner_top + inner_h * 0.62),
                                egui::Align2::CENTER_CENTER,
                                addr_txt,
                                egui::FontId::monospace((9.5 * self.canvas.zoom).clamp(5.5, 16.0)),
                                theme::SIGNAL_HIGH.egui_with_alpha(0.9),
                            );
                        }
                        ComponentType::Display => {
                            // Subtle pop-out icon in header right
                            painter.text(
                                egui::pos2(
                                    body_x + body_w - 6.0 * self.canvas.zoom,
                                    screen_pos.y + header_h * 0.52,
                                ),
                                egui::Align2::RIGHT_CENTER,
                                theme::ICON_POPOUT,
                                egui::FontId::proportional((11.0 * self.canvas.zoom).max(6.0)),
                                theme::TEXT_PRIMARY.egui(),
                            );
                            let bezel_left = body_x + 40.0 * self.canvas.zoom;
                            let bezel_right = body_x + body_w - 10.0 * self.canvas.zoom;
                            let bezel_w = (bezel_right - bezel_left).max(20.0);
                            let bezel_h = (inner_h - 16.0 * self.canvas.zoom).max(20.0);
                            let side = bezel_w.min(bezel_h);
                            let bezel_rect = egui::Rect::from_center_size(
                                egui::pos2(
                                    (bezel_left + bezel_right) * 0.5,
                                    inner_top + inner_h * 0.46,
                                ),
                                egui::vec2(side, side),
                            );
                            painter.rect_filled(bezel_rect, 3.0, egui::Color32::BLACK);
                            painter.rect_stroke(
                                bezel_rect,
                                3.0,
                                egui::Stroke::new(1.0, theme::BORDER.egui()),
                                egui::StrokeKind::Middle,
                            );
                            if let Some(frame) = self.read_display_frame(comp.id) {
                                let tex_id = self.get_or_update_display_texture(
                                    painter.ctx(),
                                    comp.id,
                                    &frame,
                                );
                                painter.image(
                                    tex_id,
                                    bezel_rect.shrink(2.0),
                                    egui::Rect::from_min_max(
                                        egui::pos2(0.0, 0.0),
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    egui::Color32::WHITE,
                                );
                            }
                            painter.text(
                                egui::pos2(
                                    bezel_rect.center().x,
                                    bezel_rect.bottom() + 9.0 * self.canvas.zoom,
                                ),
                                egui::Align2::CENTER_CENTER,
                                cfg.capacity_label(),
                                egui::FontId::monospace((8.5 * self.canvas.zoom).max(5.5)),
                                theme::TEXT_SECONDARY.egui(),
                            );
                        }
                        ComponentType::Keyboard => {
                            let mask = self.read_keyboard_mask(comp.id);
                            let keys = [
                                ("W", 0),
                                ("A", 1),
                                ("S", 2),
                                ("D", 3),
                                ("↑", 4),
                                ("↓", 5),
                                ("←", 6),
                                ("→", 7),
                                ("SP", 8),
                                ("EN", 9),
                                ("SH", 10),
                                ("ES", 11),
                            ];
                            let cols = 4usize;
                            let grid_w = (body_w - 48.0 * self.canvas.zoom).max(40.0);
                            let cell_w = grid_w / cols as f32;
                            let cell_h = (18.0 * self.canvas.zoom).min(inner_h * 0.22);
                            let start_x = body_x + 12.0 * self.canvas.zoom;
                            let start_y = inner_top + (inner_h - cell_h * 3.0) * 0.45;
                            for (k_idx, &(lbl, bit)) in keys.iter().enumerate() {
                                let r = k_idx / cols;
                                let c = k_idx % cols;
                                let kr = egui::Rect::from_min_size(
                                    egui::pos2(
                                        start_x + c as f32 * cell_w + 1.5,
                                        start_y + r as f32 * (cell_h + 2.0),
                                    ),
                                    egui::vec2((cell_w - 3.0).max(6.0), cell_h),
                                );
                                let pressed = (mask >> bit) & 1 != 0;
                                let fill = if pressed {
                                    theme::SIGNAL_HIGH.egui_with_alpha(0.35)
                                } else {
                                    theme::BG_SURFACE.egui()
                                };
                                let stroke_c = if pressed {
                                    theme::SIGNAL_HIGH.egui()
                                } else {
                                    theme::BORDER.egui()
                                };
                                painter.rect_filled(kr, 2.5, fill);
                                painter.rect_stroke(
                                    kr,
                                    2.5,
                                    egui::Stroke::new(1.0, stroke_c),
                                    egui::StrokeKind::Middle,
                                );
                                painter.text(
                                    kr.center(),
                                    egui::Align2::CENTER_CENTER,
                                    lbl,
                                    egui::FontId::monospace((8.0 * self.canvas.zoom).max(5.0)),
                                    if pressed {
                                        theme::SIGNAL_HIGH.egui()
                                    } else {
                                        theme::TEXT_SECONDARY.egui()
                                    },
                                );
                            }
                        }
                        ComponentType::Uart => {
                            let log = self.read_uart_log(comp.id);
                            let term_rect = egui::Rect::from_min_max(
                                egui::pos2(
                                    body_x + 38.0 * self.canvas.zoom,
                                    inner_top + 6.0 * self.canvas.zoom,
                                ),
                                egui::pos2(
                                    body_x + body_w - 10.0 * self.canvas.zoom,
                                    screen_pos.y + comp_height - 10.0 * self.canvas.zoom,
                                ),
                            );
                            painter.rect_filled(term_rect, 3.0, theme::BG_CANVAS.egui());
                            painter.rect_stroke(
                                term_rect,
                                3.0,
                                egui::Stroke::new(1.0, theme::BORDER.egui()),
                                egui::StrokeKind::Middle,
                            );
                            let lines: Vec<&str> = log.lines().rev().take(2).collect();
                            let line1 = lines.get(1).copied().unwrap_or("");
                            let line2 = lines.first().copied().unwrap_or(if log.is_empty() {
                                "ready_"
                            } else {
                                ""
                            });
                            let font =
                                egui::FontId::monospace((9.0 * self.canvas.zoom).clamp(5.5, 14.0));
                            let max_chars = 16usize;
                            let clip_str = |s: &str| -> String {
                                let clean: String = s
                                    .chars()
                                    .map(|ch| if ch.is_control() { ' ' } else { ch })
                                    .collect();
                                if clean.chars().count() > max_chars {
                                    clean
                                        .chars()
                                        .skip(clean.chars().count() - max_chars)
                                        .collect()
                                } else {
                                    clean
                                }
                            };
                            painter.text(
                                egui::pos2(
                                    term_rect.left() + 5.0 * self.canvas.zoom,
                                    term_rect.center().y - 7.0 * self.canvas.zoom,
                                ),
                                egui::Align2::LEFT_CENTER,
                                clip_str(line1),
                                font.clone(),
                                theme::TEXT_SECONDARY.egui(),
                            );
                            painter.text(
                                egui::pos2(
                                    term_rect.left() + 5.0 * self.canvas.zoom,
                                    term_rect.center().y + 7.0 * self.canvas.zoom,
                                ),
                                egui::Align2::LEFT_CENTER,
                                clip_str(line2),
                                font,
                                theme::ACCENT_ACTIVE.egui(),
                            );
                        }
                        _ => {}
                    }
                }
                _ => {}
            }

            if is_comp_selected {
                let offset = 3.0 * self.canvas.zoom;
                draw_rounded_rect_lines(
                    painter,
                    screen_pos.x - offset,
                    screen_pos.y - offset,
                    comp_width + offset * 2.0,
                    comp_height + offset * 2.0,
                    corner_radius + offset,
                    1.5 * self.canvas.zoom,
                    theme::ACCENT_PRIMARY.mq_with_alpha(0.85),
                );
            } else if is_comp_hovered
                && !matches!(
                    comp.comp_type,
                    ComponentType::Nand | ComponentType::TriStateBuffer
                )
            {
                let inset = if matches!(comp.comp_type, ComponentType::SubChip(_))
                    || comp.comp_type.is_peripheral()
                {
                    crate::editor::types::SUBCHIP_PIN_LEAD * self.canvas.zoom
                } else {
                    0.0
                };
                draw_rounded_rect_lines(
                    painter,
                    screen_pos.x + inset - 1.5 * self.canvas.zoom,
                    screen_pos.y - 1.5 * self.canvas.zoom,
                    (comp_width - inset * 2.0).max(10.0) + 3.0 * self.canvas.zoom,
                    comp_height + 3.0 * self.canvas.zoom,
                    corner_radius + 1.5 * self.canvas.zoom,
                    (1.0 * self.canvas.zoom).max(0.8),
                    Color::new(1.0, 1.0, 1.0, 0.22),
                );
            }

            if self.canvas.zoom < 0.25 {
                continue;
            }

            let (inputs_count, outputs_count) = self.get_component_ports_count_for(comp);

            let mut seg_states = [false; 8];

            let is_subchip = matches!(comp.comp_type, ComponentType::SubChip(_))
                || comp.comp_type.is_peripheral();
            let lead = if is_subchip {
                crate::editor::types::SUBCHIP_PIN_LEAD * self.canvas.zoom
            } else {
                0.0
            };
            let body_left_x = screen_pos.x + lead;
            let body_right_x = screen_pos.x + comp_width - lead;

            #[allow(clippy::needless_range_loop)]
            for i in 0..inputs_count {
                let port_pos = self.to_screen_space(comp.input_port_pos(i, inputs_count));

                let raw_in = input_port_raw_states
                    .get(&(comp.id, i))
                    .copied()
                    .unwrap_or(0b00);

                if comp.comp_type == ComponentType::SevenSegment && i < 8 {
                    seg_states[i] = raw_in == 0b10;
                }

                if is_subchip {
                    render_subchip_pin_lead(
                        painter,
                        port_pos.x,
                        port_pos.y,
                        body_left_x,
                        self.canvas.zoom,
                        raw_in,
                    );
                }

                draw_signal_pin(
                    painter,
                    port_pos.x,
                    port_pos.y,
                    self.canvas.zoom,
                    raw_in,
                    theme::BG_PANEL.mq(),
                );
            }

            for o in 0..outputs_count {
                let port_pos = self.to_screen_space(comp.output_port_pos(o, outputs_count));

                let raw_out =
                    if let Some(&gate_idx) = self.engine.port_to_sim_gate_map.get(&(comp.id, o)) {
                        self.read_gate_raw_state(gate_idx)
                    } else if comp.comp_type == ComponentType::Input {
                        if is_input_active { 0b10 } else { 0b01 }
                    } else {
                        0b00
                    };

                if is_subchip {
                    render_subchip_pin_lead(
                        painter,
                        port_pos.x,
                        port_pos.y,
                        body_right_x,
                        self.canvas.zoom,
                        raw_out,
                    );
                }

                draw_signal_pin(
                    painter,
                    port_pos.x,
                    port_pos.y,
                    self.canvas.zoom,
                    raw_out,
                    theme::BG_PANEL.mq(),
                );
            }

            // Draw custom port names inside sub-chip chassis boundary
            if let ComponentType::SubChip(idx) = comp.comp_type
                && let Some(bp) = self.engine.library.get(idx)
                && self.canvas.zoom >= 0.35
            {
                let target_text_size_px = (9.5 * self.canvas.zoom).max(5.0);

                for i in 0..inputs_count {
                    let port_pos = self.to_screen_space(comp.input_port_pos(i, inputs_count));
                    let name = bp
                        .input_names
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| format!("{}", i));
                    draw_text_left_center(
                        painter,
                        &name,
                        body_left_x + 5.0 * self.canvas.zoom,
                        port_pos.y,
                        target_text_size_px,
                        theme::TEXT_SECONDARY.mq(),
                    );
                }
                for o in 0..outputs_count {
                    let port_pos = self.to_screen_space(comp.output_port_pos(o, outputs_count));
                    let name = bp
                        .output_names
                        .get(o)
                        .cloned()
                        .unwrap_or_else(|| format!("{}", o));
                    draw_text_right_center(
                        painter,
                        &name,
                        body_right_x - 5.0 * self.canvas.zoom,
                        port_pos.y,
                        target_text_size_px,
                        theme::TEXT_SECONDARY.mq(),
                    );
                }
            } else if comp.comp_type.is_peripheral() && self.canvas.zoom >= 0.35 {
                let cfg = comp.peripheral_cfg.clone().unwrap_or_else(|| {
                    crate::engine::PeripheralConfig::default_for(comp.comp_type)
                        .expect("peripheral cfg")
                });
                let in_names = cfg.input_pin_names();
                let out_names = cfg.output_pin_names();
                let target_text_size_px = (8.5 * self.canvas.zoom).max(5.0);
                for i in 0..inputs_count {
                    let port_pos = self.to_screen_space(comp.input_port_pos(i, inputs_count));
                    let name = in_names.get(i).map(|s| s.as_str()).unwrap_or("");
                    draw_text_left_center(
                        painter,
                        name,
                        body_left_x + 5.0 * self.canvas.zoom,
                        port_pos.y,
                        target_text_size_px,
                        theme::TEXT_SECONDARY.mq(),
                    );
                }
                for o in 0..outputs_count {
                    let port_pos = self.to_screen_space(comp.output_port_pos(o, outputs_count));
                    let name = out_names.get(o).map(|s| s.as_str()).unwrap_or("");
                    draw_text_right_center(
                        painter,
                        name,
                        body_right_x - 5.0 * self.canvas.zoom,
                        port_pos.y,
                        target_text_size_px,
                        theme::TEXT_SECONDARY.mq(),
                    );
                }
            }

            if comp.comp_type == ComponentType::SevenSegment {
                Self::draw_seven_segment_digits(
                    painter,
                    screen_pos.x + comp_width / 2.0,
                    screen_pos.y + comp_height / 2.0,
                    self.canvas.zoom,
                    &seg_states,
                );
            }
        }

        // Draw selection box
        if let Some(start) = self.canvas.selection_box_start {
            let start_screen = self.to_screen_space(start);
            let end_screen = self.canvas.frame_input.mouse_pos_screen;

            let x_min = start_screen.x.min(end_screen.x);
            let x_max = start_screen.x.max(end_screen.x);
            let y_min = start_screen.y.min(end_screen.y);
            let y_max = start_screen.y.max(end_screen.y);

            let w = x_max - x_min;
            let h = y_max - y_min;

            draw_rect(
                painter,
                x_min,
                y_min,
                w,
                h,
                theme::ACCENT_PRIMARY.mq_with_alpha(0.15),
            );
            draw_rect_lines(
                painter,
                x_min,
                y_min,
                w,
                h,
                1.5,
                theme::ACCENT_PRIMARY.mq_with_alpha(0.6),
            );
        }

        // Draw alignment guides
        for &(start, end) in &self.canvas.alignment_guides {
            let p1 = self.to_screen_space(start);
            let p2 = self.to_screen_space(end);
            draw_line_seg(
                painter,
                p1.x,
                p1.y,
                p2.x,
                p2.y,
                1.5,
                theme::ACCENT_PRIMARY.mq_with_alpha(0.8),
            );
        }

        // Draw magnetic hover ring
        if let Some((comp_id, port_idx, is_input)) = self.canvas.hovered_port
            && let Some(comp) = self.get_component(comp_id)
        {
            let (inputs_count, outputs_count) = self.get_component_ports_count_for(comp);
            let pos = if is_input {
                self.to_screen_space(comp.input_port_pos(port_idx, inputs_count))
            } else {
                self.to_screen_space(comp.output_port_pos(port_idx, outputs_count))
            };

            let t = self.ui.elapsed_time as f32;
            let pulse = (t * 8.0).sin() * 0.5 + 0.5;
            let radius = 6.0 * self.canvas.zoom + pulse * 4.0 * self.canvas.zoom;

            draw_circle_lines(
                painter,
                pos.x,
                pos.y,
                radius,
                2.0 * self.canvas.zoom,
                theme::ACCENT_PRIMARY.mq_with_alpha(0.8 - pulse * 0.4),
            );
            draw_circle_filled(
                painter,
                pos.x,
                pos.y,
                radius,
                theme::ACCENT_PRIMARY.mq_with_alpha(0.2 - pulse * 0.1),
            );

            // Live Signal Probe Value Pill next to hovered pin
            let sig_state = if is_input {
                input_port_raw_states
                    .get(&(comp_id, port_idx))
                    .copied()
                    .unwrap_or(0b00)
            } else if let Some(&gate_idx) =
                self.engine.port_to_sim_gate_map.get(&(comp_id, port_idx))
            {
                self.read_gate_raw_state(gate_idx)
            } else if comp.comp_type == ComponentType::Input
                && let Some(&g) = self.engine.visual_to_sim_map.get(&comp_id)
            {
                self.read_gate_raw_state(g)
            } else {
                0b00
            };
            let sig_text = match sig_state {
                0b10 => "HIGH 1",
                0b01 => "LOW 0",
                0b11 => "CONTENTION!",
                _ => "HI-Z",
            };
            let sig_col = theme::signal_color_for_state(sig_state).mq();
            let galley = painter.layout_no_wrap(
                sig_text.to_string(),
                egui::FontId::monospace(10.5),
                sig_col.to_egui(),
            );
            let pill_w = (galley.size().x + 16.0).max(56.0);
            let pill_h = 20.0;
            let (vx, vy, vw, vh) = self.ui.canvas_viewport.unwrap_or((0.0, 0.0, sw, sh));
            let px = (pos.x + 12.0).clamp(vx + 6.0, (vx + vw - pill_w - 6.0).max(vx + 6.0));
            let py = (pos.y - 24.0).clamp(vy + 6.0, (vy + vh - pill_h - 6.0).max(vy + 6.0));
            draw_rounded_rect(
                painter,
                px,
                py,
                pill_w,
                pill_h,
                5.0,
                theme::BG_SURFACE.mq_with_alpha(0.96),
            );
            draw_rounded_rect_lines(painter, px, py, pill_w, pill_h, 5.0, 1.0, sig_col);
            painter.galley(
                egui::pos2(
                    px + (pill_w - galley.size().x) * 0.5,
                    py + (pill_h - galley.size().y) * 0.5,
                ),
                galley,
                sig_col.to_egui(),
            );
        }

        // Floating Corner Minimap for large schematics
        if self.ui.show_minimap && self.circuit.components.len() >= 12 {
            let (vx, vy, vw, vh) = self.ui.canvas_viewport.unwrap_or((0.0, 0.0, sw, sh));
            if vw > 360.0 && vh > 240.0 {
                let (mut wmin_x, mut wmin_y) = (f32::MAX, f32::MAX);
                let (mut wmax_x, mut wmax_y) = (f32::MIN, f32::MIN);
                for c in &self.circuit.components {
                    wmin_x = wmin_x.min(c.pos.x);
                    wmin_y = wmin_y.min(c.pos.y);
                    wmax_x = wmax_x.max(c.pos.x + c.width);
                    wmax_y = wmax_y.max(c.pos.y + c.height);
                }
                let map_w = 136.0;
                let map_h = 88.0;
                let mx = vx + vw - map_w - 14.0;
                let my = vy + vh - map_h - 14.0;
                draw_rounded_rect(
                    painter,
                    mx,
                    my,
                    map_w,
                    map_h,
                    6.0,
                    theme::BG_PANEL.mq_with_alpha(0.88),
                );
                draw_rounded_rect_lines(
                    painter,
                    mx,
                    my,
                    map_w,
                    map_h,
                    6.0,
                    1.0,
                    theme::BORDER.mq(),
                );
                let span_x = (wmax_x - wmin_x).max(100.0);
                let span_y = (wmax_y - wmin_y).max(100.0);
                let scale = ((map_w - 12.0) / span_x).min((map_h - 12.0) / span_y);
                for c in self.circuit.components.iter().take(400) {
                    let cx = mx + 6.0 + (c.pos.x - wmin_x) * scale;
                    let cy = my + 6.0 + (c.pos.y - wmin_y) * scale;
                    let mini_col = match c.comp_type {
                        ComponentType::SubChip(idx) => self
                            .engine
                            .library
                            .get(idx)
                            .map(|bp| theme::subchip_accent_color(&bp.name).mq_with_alpha(0.85))
                            .unwrap_or_else(|| theme::COMP_SUBCHIP.mq_with_alpha(0.85)),
                        ComponentType::Nand => theme::COMP_NAND.mq_with_alpha(0.8),
                        ComponentType::Input | ComponentType::Output => {
                            let active = self
                                .engine
                                .visual_to_sim_map
                                .get(&c.id)
                                .is_some_and(|&g| self.read_gate_state(g));
                            if active {
                                theme::ACCENT_ACTIVE.mq_with_alpha(0.95)
                            } else {
                                theme::TEXT_SECONDARY.mq_with_alpha(0.6)
                            }
                        }
                        ComponentType::SevenSegment => theme::COMP_SEVENSEG.mq_with_alpha(0.85),
                        ComponentType::TriStateBuffer => theme::COMP_TRISTATE.mq_with_alpha(0.85),
                        ComponentType::Rom => theme::COMP_ROM.mq_with_alpha(0.85),
                        ComponentType::Ram => theme::COMP_RAM.mq_with_alpha(0.85),
                        ComponentType::Display => theme::COMP_DISPLAY.mq_with_alpha(0.85),
                        ComponentType::Keyboard => theme::COMP_KEYBOARD.mq_with_alpha(0.85),
                        ComponentType::Uart => theme::COMP_UART.mq_with_alpha(0.85),
                        _ => theme::TEXT_SECONDARY.mq_with_alpha(0.65),
                    };
                    draw_rect(
                        painter,
                        cx,
                        cy,
                        (c.width * scale).max(2.0),
                        (c.height * scale).max(2.0),
                        mini_col,
                    );
                }
                let tl_w = self.to_world_space(vec2(vx, vy));
                let br_w = self.to_world_space(vec2(vx + vw, vy + vh));
                let fx0 = (mx + 6.0 + (tl_w.x - wmin_x) * scale).clamp(mx, mx + map_w);
                let fy0 = (my + 6.0 + (tl_w.y - wmin_y) * scale).clamp(my, my + map_h);
                let fx1 = (mx + 6.0 + (br_w.x - wmin_x) * scale).clamp(mx, mx + map_w);
                let fy1 = (my + 6.0 + (br_w.y - wmin_y) * scale).clamp(my, my + map_h);
                draw_rect_lines(
                    painter,
                    fx0,
                    fy0,
                    (fx1 - fx0).max(4.0),
                    (fy1 - fy0).max(4.0),
                    1.2,
                    theme::SIGNAL_HIGH.mq(),
                );
            }
        }

        // Draw Keyboard Tab Focus Ring
        if let Some((comp_id, port_opt)) = self.canvas.tab_focus
            && let Some(comp) = self.get_component(comp_id)
        {
            if let Some((port_idx, is_input)) = port_opt {
                let (in_count, out_count) = self.get_component_ports_count_for(comp);
                let pos = if is_input {
                    self.to_screen_space(comp.input_port_pos(port_idx, in_count))
                } else {
                    self.to_screen_space(comp.output_port_pos(port_idx, out_count))
                };
                draw_circle_lines(
                    painter,
                    pos.x,
                    pos.y,
                    8.0 * self.canvas.zoom,
                    2.5 * self.canvas.zoom,
                    theme::ACCENT_ACTIVE.mq(),
                );
            } else {
                let screen_pos = self.to_screen_space(comp.pos);
                let pad = 6.0 * self.canvas.zoom;
                draw_rounded_rect_lines(
                    painter,
                    screen_pos.x - pad,
                    screen_pos.y - pad,
                    comp.width * self.canvas.zoom + pad * 2.0,
                    comp.height * self.canvas.zoom + pad * 2.0,
                    8.0 * self.canvas.zoom,
                    2.0 * self.canvas.zoom,
                    theme::ACCENT_ACTIVE.mq(),
                );
            }
        }

        // Bottom-left compact viewport status HUD pill (editor mode only)
        let (vx, vy, vw, vh) = self.ui.canvas_viewport.unwrap_or((0.0, 0.0, sw, sh));
        if self.ui.mode == crate::editor::state::AppMode::Editor && vw >= 420.0 && vh >= 240.0 {
            let snap_label = if self.ui.snap_to_grid {
                "snap 20px"
            } else {
                "free move"
            };
            let status_txt = format!(
                "{}%  •  {}  •  {} blocks",
                (self.canvas.zoom * 100.0).round() as i32,
                snap_label,
                self.circuit.components.len()
            );
            let pill_w = (status_txt.chars().count() as f32 * 6.4) + 20.0;
            let px = vx + 14.0;
            let py = vy + vh - 34.0;
            draw_rounded_rect(
                painter,
                px,
                py,
                pill_w,
                22.0,
                5.0,
                theme::BG_PANEL.mq_with_alpha(0.84),
            );
            draw_rounded_rect_lines(
                painter,
                px,
                py,
                pill_w,
                22.0,
                5.0,
                1.0,
                theme::BORDER_SUBTLE.mq_with_alpha(0.75),
            );
            painter.text(
                egui::pos2(px + 10.0, py + 11.0),
                egui::Align2::LEFT_CENTER,
                status_txt,
                egui::FontId::monospace(10.5),
                theme::TEXT_SECONDARY.egui(),
            );
        }
    }

    pub(crate) fn get_or_update_display_texture(
        &self,
        ctx: &egui::Context,
        comp_id: usize,
        frame: &crate::engine::DisplayFrame,
    ) -> egui::TextureId {
        let mut textures = self.ui.display_textures.borrow_mut();
        let needs_upload = match textures.get(&comp_id) {
            Some((gen_val, handle)) => {
                *gen_val != frame.generation
                    || handle.size() != [frame.width as usize, frame.height as usize]
            }
            None => true,
        };
        if needs_upload {
            let mut rgba_bytes = Vec::with_capacity(frame.pixels.len() * 4);
            for &px in &frame.pixels {
                rgba_bytes.extend_from_slice(&crate::engine::unpack_rgba8888(px));
            }
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [frame.width as usize, frame.height as usize],
                &rgba_bytes,
            );
            if let Some((gen_val, handle)) = textures.get_mut(&comp_id) {
                handle.set(image, egui::TextureOptions::NEAREST);
                *gen_val = frame.generation;
            } else {
                let handle = ctx.load_texture(
                    format!("display_{comp_id}"),
                    image,
                    egui::TextureOptions::NEAREST,
                );
                textures.insert(comp_id, (frame.generation, handle));
            }
        }
        textures.get(&comp_id).unwrap().1.id()
    }

    pub(crate) fn draw_seven_segment_digits(
        painter: &egui::Painter,
        cx: f32,
        cy: f32,
        zoom: f32,
        seg_states: &[bool; 8],
    ) {
        draw_hex_seven_segment_digits(painter, cx, cy, zoom, seg_states);
    }
}
