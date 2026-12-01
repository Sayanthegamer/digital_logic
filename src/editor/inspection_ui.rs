use crate::editor::drawing::{render_subchip_chassis, render_subchip_pin_lead};
use crate::editor::drawing_shapes::*;
use crate::editor::math::{Color, RED, Vec2};
use crate::editor::theme;
use crate::editor::types::{SUBCHIP_PIN_LEAD, VisualComponent};
use crate::engine::{ComponentType, TraceNode};

use super::Editor;

impl Editor {
    pub(crate) fn draw_inspection_view(&self, painter: &egui::Painter) {
        let needs_rebuild = {
            let guard = self.canvas.inspection_cache.borrow();
            match &*guard {
                Some(c) => c.path != self.canvas.inspection_path,
                None => true,
            }
        };
        if needs_rebuild {
            let built = self.build_inspection_cache();
            *self.canvas.inspection_cache.borrow_mut() = built;
        }

        let cache_borrow = self.canvas.inspection_cache.borrow();
        let Some(cache) = cache_borrow.as_ref() else {
            draw_text_label(
                painter,
                "Failed to load inspection blueprint!",
                self.screen_width() / 2.0 - 150.0,
                self.screen_height() / 2.0,
                20.0,
                RED,
            );
            return;
        };

        let mut comp_lookup: std::collections::HashMap<usize, &VisualComponent> =
            std::collections::HashMap::with_capacity(cache.internal_comps.len());
        for vc in &cache.internal_comps {
            comp_lookup.insert(vc.id, vc);
        }

        let get_synth_endpoint = |comp_id: usize, port: usize, is_input: bool| -> Vec2 {
            if comp_id < 10_000 {
                cache
                    .input_positions
                    .get(comp_id)
                    .copied()
                    .unwrap_or(Vec2::ZERO)
            } else if comp_id >= 20_000 {
                cache
                    .output_positions
                    .get(comp_id - 20_000)
                    .copied()
                    .unwrap_or(Vec2::ZERO)
            } else if let Some(&vc) = comp_lookup.get(&comp_id) {
                let (in_c, out_c) =
                    self.get_component_ports_count_with_width(vc.comp_type, vc.bus_width);
                if is_input {
                    vc.input_port_pos(port, in_c)
                } else {
                    vc.output_port_pos(port, out_c)
                }
            } else {
                Vec2::ZERO
            }
        };

        // 1. Draw outer chip boundary IO pins + labels
        for (i, &world_pos) in cache.input_positions.iter().enumerate() {
            let screen_pos = self.to_screen_space(world_pos);
            let state = self.read_cached_node_raw_state(&TraceNode::ChipInput(i), cache);
            draw_signal_pin(
                painter,
                screen_pos.x,
                screen_pos.y,
                self.canvas.zoom * 1.15,
                state,
                theme::BG_CANVAS.mq(),
            );
            let label = cache.input_names.get(i).map(String::as_str).unwrap_or("IN");
            draw_text_right_center(
                painter,
                label,
                screen_pos.x - 10.0 * self.canvas.zoom,
                screen_pos.y,
                (11.5 * self.canvas.zoom).max(6.0),
                theme::TEXT_SECONDARY.mq(),
            );
        }

        for (o, &world_pos) in cache.output_positions.iter().enumerate() {
            let screen_pos = self.to_screen_space(world_pos);
            let state = self.read_cached_node_raw_state(&TraceNode::ChipOutput(o), cache);
            draw_signal_pin(
                painter,
                screen_pos.x,
                screen_pos.y,
                self.canvas.zoom * 1.15,
                state,
                theme::BG_CANVAS.mq(),
            );
            let label = cache
                .output_names
                .get(o)
                .map(String::as_str)
                .unwrap_or("OUT");
            draw_text_left_center(
                painter,
                label,
                screen_pos.x + 10.0 * self.canvas.zoom,
                screen_pos.y,
                (11.5 * self.canvas.zoom).max(6.0),
                theme::TEXT_SECONDARY.mq(),
            );
        }

        // 2. Draw routed orthogonal wires with cached bridge arcs & detours
        let mut gaps_buf: Vec<(Vec2, f32)> = Vec::new();
        for &(synth_conn, src_node, is_bus) in &cache.connections {
            let src_pos = self.to_screen_space(get_synth_endpoint(
                synth_conn.src_comp_id,
                synth_conn.src_port,
                false,
            ));
            let tgt_pos = self.to_screen_space(get_synth_endpoint(
                synth_conn.tgt_comp_id,
                synth_conn.tgt_port,
                true,
            ));

            let offset = cache.wire_offsets.get(&synth_conn).copied().unwrap_or(0.0);
            let detour_screen = cache
                .wire_detours
                .get(&synth_conn)
                .copied()
                .map(|dy| self.to_screen_space(Vec2::new(0.0, dy)).y);
            self.canvas.current_wire_detour_screen.set(detour_screen);

            let wire_state = self.read_cached_node_raw_state(&src_node, cache);

            gaps_buf.clear();
            if self.canvas.zoom >= 0.38
                && let Some(w_gaps) = cache.upper_gaps.get(&synth_conn)
            {
                for wg in w_gaps {
                    gaps_buf.push((self.to_screen_space(wg.point_world), 1.8 * self.canvas.zoom));
                }
            }

            self.draw_manhattan_wire(
                painter,
                src_pos,
                tgt_pos,
                offset,
                synth_conn.tgt_port,
                wire_state,
                false,
                None,
                is_bus,
                &gaps_buf,
            );
        }
        self.canvas.current_wire_detour_screen.set(None);

        // Draw T-junction solder dots inside Look Inside
        if self.canvas.zoom >= 0.38 {
            let tj_r = (2.8 * self.canvas.zoom).max(1.8);
            for (pt, conn) in &cache.t_junctions {
                let src_node = if conn.src_comp_id < 10_000 {
                    TraceNode::ChipInput(conn.src_comp_id)
                } else {
                    TraceNode::CompOutput {
                        component_idx: conn.src_comp_id - 10_000,
                        port_idx: conn.src_port,
                    }
                };
                let st = self.read_cached_node_raw_state(&src_node, cache);
                let col = theme::signal_color_for_state(st).mq();
                let sp = self.to_screen_space(*pt);
                draw_circle_filled(painter, sp.x, sp.y, tj_r, col);
            }
        }

        // 3. Draw internal components with visual parity (NAND/TriState/SubChip header + pin leads + labels)
        for (comp_idx, comp) in cache.internal_comps.iter().enumerate() {
            let (inputs_count, outputs_count) =
                self.get_component_ports_count_with_width(comp.comp_type, comp.bus_width);
            let screen_pos = self.to_screen_space(comp.pos);
            let screen_width = comp.width * self.canvas.zoom;
            let screen_height = comp.height * self.canvas.zoom;
            let corner_radius = 6.0 * self.canvas.zoom;

            let out_state = self.read_cached_node_raw_state(
                &TraceNode::CompOutput {
                    component_idx: comp_idx,
                    port_idx: 0,
                },
                cache,
            );
            let is_active = out_state == 0b10;

            let accent_color = match comp.comp_type {
                ComponentType::Nand => theme::COMP_NAND.mq(),
                ComponentType::Clock => theme::ACCENT_PRIMARY.mq(),
                ComponentType::Input | ComponentType::Output => {
                    if is_active {
                        theme::ACCENT_ACTIVE.mq()
                    } else {
                        theme::SIGNAL_FLOATING.mq()
                    }
                }
                ComponentType::SubChip(_) => theme::COMP_SUBCHIP.mq(),
                ComponentType::SevenSegment => theme::COMP_SEVENSEG.mq(),
                ComponentType::TriStateBuffer => theme::COMP_TRISTATE.mq(),
                ComponentType::Junction | ComponentType::BusJoiner | ComponentType::BusSplitter => {
                    theme::SIGNAL_FLOATING.mq()
                }
            };

            match comp.comp_type {
                ComponentType::Nand => {
                    draw_nand_gate_shape(
                        painter,
                        screen_pos.x,
                        screen_pos.y,
                        screen_width,
                        screen_height,
                        self.canvas.zoom,
                        theme::BG_SURFACE.mq(),
                        accent_color,
                    );
                }
                ComponentType::TriStateBuffer => {
                    draw_tristate_shape(
                        painter,
                        screen_pos.x,
                        screen_pos.y,
                        screen_width,
                        screen_height,
                        self.canvas.zoom,
                        theme::BG_SURFACE.mq(),
                        accent_color,
                    );
                }
                ComponentType::SubChip(_) => {
                    render_subchip_chassis(
                        painter,
                        screen_pos,
                        screen_width,
                        screen_height,
                        self.canvas.zoom,
                        accent_color,
                        &comp.label,
                        inputs_count,
                        outputs_count,
                    );
                }
                _ => {
                    draw_rounded_rect(
                        painter,
                        screen_pos.x,
                        screen_pos.y,
                        screen_width,
                        screen_height,
                        corner_radius,
                        theme::BG_PANEL.mq(),
                    );
                    draw_rounded_rect_lines(
                        painter,
                        screen_pos.x,
                        screen_pos.y,
                        screen_width,
                        screen_height,
                        corner_radius,
                        (1.8 * self.canvas.zoom).max(1.0),
                        accent_color,
                    );
                }
            }

            if !matches!(
                comp.comp_type,
                ComponentType::SevenSegment | ComponentType::SubChip(_)
            ) && self.canvas.zoom >= 0.35
            {
                let font_size = (12.0 * self.canvas.zoom).clamp(6.5, 22.0);
                let text = if comp.comp_type == ComponentType::Nand {
                    "&".to_string()
                } else {
                    comp.label.clone()
                };
                draw_text_centered(
                    painter,
                    &text,
                    screen_pos.x + screen_width * 0.5,
                    screen_pos.y + screen_height * 0.5,
                    font_size,
                    theme::TEXT_PRIMARY.mq(),
                );
            }

            if self.canvas.zoom < 0.25 {
                continue;
            }

            let is_subchip = matches!(comp.comp_type, ComponentType::SubChip(_));
            let lead = if is_subchip {
                SUBCHIP_PIN_LEAD * self.canvas.zoom
            } else {
                0.0
            };
            let body_left_x = screen_pos.x + lead;
            let body_right_x = screen_pos.x + screen_width - lead;
            let mut seg_states = [false; 8];

            #[allow(clippy::needless_range_loop)]
            for i in 0..inputs_count {
                let port_pos = self.to_screen_space(comp.input_port_pos(i, inputs_count));
                let st = self.read_cached_node_raw_state(
                    &TraceNode::CompInput {
                        component_idx: comp_idx,
                        port_idx: i,
                    },
                    cache,
                );
                if comp.comp_type == ComponentType::SevenSegment && i < 8 {
                    seg_states[i] = (st & 0b10) != 0;
                }
                if is_subchip {
                    render_subchip_pin_lead(
                        painter,
                        port_pos.x,
                        port_pos.y,
                        body_left_x,
                        self.canvas.zoom,
                        st,
                    );
                }
                draw_signal_pin(
                    painter,
                    port_pos.x,
                    port_pos.y,
                    self.canvas.zoom,
                    st,
                    theme::BG_PANEL.mq(),
                );
            }

            for o in 0..outputs_count {
                let port_pos = self.to_screen_space(comp.output_port_pos(o, outputs_count));
                let st = self.read_cached_node_raw_state(
                    &TraceNode::CompOutput {
                        component_idx: comp_idx,
                        port_idx: o,
                    },
                    cache,
                );
                if is_subchip {
                    render_subchip_pin_lead(
                        painter,
                        port_pos.x,
                        port_pos.y,
                        body_right_x,
                        self.canvas.zoom,
                        st,
                    );
                }
                draw_signal_pin(
                    painter,
                    port_pos.x,
                    port_pos.y,
                    self.canvas.zoom,
                    st,
                    theme::BG_PANEL.mq(),
                );
            }

            if let ComponentType::SubChip(sub_bp_idx) = comp.comp_type
                && let Some(sub_bp) = self.engine.library.get(sub_bp_idx)
                && self.canvas.zoom >= 0.35
            {
                let pin_font = (9.5 * self.canvas.zoom).max(5.0);
                for i in 0..inputs_count {
                    let port_pos = self.to_screen_space(comp.input_port_pos(i, inputs_count));
                    let name = sub_bp
                        .input_names
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| format!("{i}"));
                    draw_text_left_center(
                        painter,
                        &name,
                        body_left_x + 5.0 * self.canvas.zoom,
                        port_pos.y,
                        pin_font,
                        theme::TEXT_SECONDARY.mq(),
                    );
                }
                for o in 0..outputs_count {
                    let port_pos = self.to_screen_space(comp.output_port_pos(o, outputs_count));
                    let name = sub_bp
                        .output_names
                        .get(o)
                        .cloned()
                        .unwrap_or_else(|| format!("{o}"));
                    draw_text_right_center(
                        painter,
                        &name,
                        body_right_x - 5.0 * self.canvas.zoom,
                        port_pos.y,
                        pin_font,
                        theme::TEXT_SECONDARY.mq(),
                    );
                }
            }

            if comp.comp_type == ComponentType::SevenSegment {
                Self::draw_seven_segment_digits(
                    painter,
                    screen_pos.x + screen_width * 0.5,
                    screen_pos.y + screen_height * 0.5,
                    self.canvas.zoom,
                    &seg_states,
                );
            }
        }

        // 4. Compact translucent HUD badge inside visible canvas viewport
        let (vp_x, vp_y) = self
            .ui
            .canvas_viewport
            .map(|(x, y, _, _)| (x, y))
            .unwrap_or((0.0, 44.0));
        let title = format!("LOOK INSIDE: {}", cache.bp_name);
        let subtitle = "Read-Only Probe | Drag right-click to pan | Scroll to zoom";
        let badge_w = (title.len() as f32 * 9.0).max(subtitle.len() as f32 * 6.5) + 28.0;
        let badge_x = vp_x + 14.0;
        let badge_y = vp_y + 12.0;
        draw_rounded_rect(
            painter,
            badge_x,
            badge_y,
            badge_w,
            46.0,
            6.0,
            theme::BG_PANEL.mq_with_alpha(0.88),
        );
        draw_rounded_rect_lines(
            painter,
            badge_x,
            badge_y,
            badge_w,
            46.0,
            6.0,
            1.0,
            Color::new(
                theme::ACCENT_PRIMARY.r,
                theme::ACCENT_PRIMARY.g,
                theme::ACCENT_PRIMARY.b,
                0.45,
            ),
        );
        draw_text_left_center(
            painter,
            &title,
            badge_x + 12.0,
            badge_y + 16.0,
            13.5,
            theme::ACCENT_PRIMARY.mq(),
        );
        draw_text_left_center(
            painter,
            subtitle,
            badge_x + 12.0,
            badge_y + 34.0,
            11.0,
            theme::TEXT_SECONDARY.mq(),
        );
    }
}
