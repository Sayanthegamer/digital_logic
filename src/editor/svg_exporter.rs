use super::Editor;
use crate::editor::theme;
use crate::engine::ComponentType;

#[cfg(target_os = "android")]
use super::persistence::{get_android_external_files_dir, get_android_internal_files_dir};

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn draw_seg(svg_str: &mut String, x1: f32, y1: f32, x2: f32, y2: f32, active: bool, thick: f32) {
    let seg_color = if active {
        theme::COMP_SEVENSEG.to_hex()
    } else {
        format!("{}1A", theme::COMP_SEVENSEG.to_hex())
    };
    svg_str.push_str(&format!(
        r#"  <line x1="{}" y1="{}" x2="{}" y2="{}" stroke="{}" stroke-width="{}" stroke-linecap="round" />
"#,
        x1, y1, x2, y2, seg_color, thick
    ));
}

impl Editor {
    pub fn export_svg_to_path<P: AsRef<std::path::Path>>(
        &self,
        path: P,
    ) -> Result<(), Box<dyn std::error::Error>> {
        use std::io::Write;

        if self.circuit.components.is_empty() {
            return Err("No components to export".into());
        }

        // 1. Find bounding box of all components and annotations
        let mut min_x = f32::MAX;
        let mut min_y = f32::MAX;
        let mut max_x = f32::MIN;
        let mut max_y = f32::MIN;

        for comp in &self.circuit.components {
            min_x = min_x.min(comp.pos.x);
            min_y = min_y.min(comp.pos.y);
            max_x = max_x.max(comp.pos.x + comp.width);
            max_y = max_y.max(comp.pos.y + comp.height);
        }

        for ann in &self.circuit.annotations {
            min_x = min_x.min(ann.pos.x);
            min_y = min_y.min(ann.pos.y);
            max_x = max_x.max(ann.pos.x + 150.0);
            max_y = max_y.max(ann.pos.y + 20.0);
        }

        let padding = 40.0;
        min_x -= padding;
        min_y -= padding;
        max_x += padding;
        max_y += padding;

        let svg_width = max_x - min_x;
        let svg_height = max_y - min_y;

        let mut svg = String::new();
        svg.push_str(&format!(
            r#"<svg width="{}" height="{}" viewBox="0 0 {} {}" xmlns="http://www.w3.org/2000/svg">
"#,
            svg_width, svg_height, svg_width, svg_height
        ));

        // Add CSS style block
        svg.push_str(&format!(
            r#"  <style>
    rect.bg {{ fill: {}; }}
    rect.component {{ fill: {}; stroke: {}; stroke-width: 1.5px; rx: 6px; }}
    path.gate-shape {{ fill: {}; stroke-width: 1.8px; stroke-linejoin: round; }}
    line.pin-lead {{ stroke-width: 1.8px; stroke-linecap: round; }}
    circle.port {{ fill: {}; }}
    path.wire {{ fill: none; stroke-linecap: round; stroke-linejoin: round; }}
    text {{ font-family: 'Inter', 'Segoe UI', sans-serif; font-size: 12px; fill: {}; font-weight: 500; }}
    text.port-label {{ font-size: 9.5px; fill: {}; }}
    text.annotation {{ font-size: 11.5px; fill: {}; }}
  </style>
  <rect class="bg" width="100%" height="100%"/>
"#,
            theme::BG_CANVAS.to_hex(),
            theme::BG_PANEL.to_hex(),
            theme::BORDER.to_hex(),
            theme::BG_SURFACE.to_hex(),
            theme::ACCENT_GENERIC.to_hex(),
            theme::TEXT_PRIMARY.to_hex(),
            theme::TEXT_SECONDARY.to_hex(),
            theme::TEXT_SECONDARY.to_hex()
        ));

        // 2. Draw connections (so they render behind components)
        for wire in &self.circuit.connections {
            let src_comp = self.get_component(wire.src_comp_id);
            let tgt_comp = self.get_component(wire.tgt_comp_id);

            if let (Some(src), Some(tgt)) = (src_comp, tgt_comp) {
                let (src_pos, tgt_pos) = self.get_connection_ports(wire, src, tgt);

                let offset = self.get_connection_routing_offset(wire);
                let detour_y = self.get_connection_detour_y(wire);
                let segments = Self::compute_wire_segments_screen_with_detour(
                    src_pos,
                    tgt_pos,
                    offset,
                    detour_y,
                    wire.tgt_port,
                    1.0,
                );
                let is_bus = self.is_bus_connection(wire);

                let wire_state = self.get_raw_wire_state(wire.src_comp_id, wire.src_port);

                let wire_color = theme::signal_color_for_state(wire_state);
                let thickness = match wire_state {
                    0b00 => 1.3,
                    0b01 => 1.6,
                    0b10 => 2.2,
                    _ => 2.8,
                };

                let wire_color_hex = wire_color.to_hex();
                let final_thickness = if is_bus { thickness * 2.2 } else { thickness };

                let mut d_attr = String::new();
                for (i, &(a, b)) in segments.iter().enumerate() {
                    let ax = a.x - min_x;
                    let ay = a.y - min_y;
                    let bx = b.x - min_x;
                    let by = b.y - min_y;
                    if i == 0 {
                        d_attr.push_str(&format!("M {} {} L {} {}", ax, ay, bx, by));
                    } else {
                        d_attr.push_str(&format!(" L {} {}", bx, by));
                    }
                }

                svg.push_str(&format!(
                    r#"  <path class="wire" d="{}" stroke="{}" stroke-width="{}" />
"#,
                    d_attr, wire_color_hex, final_thickness
                ));
            }
        }

        // 3. Draw components
        for comp in &self.circuit.components {
            let cx = comp.pos.x - min_x;
            let cy = comp.pos.y - min_y;

            let accent_color = if let Some(c) =
                self.circuit.color_overrides.get_component_color(comp.id)
            {
                theme::ThemeColor::new(c.r, c.g, c.b, c.a).to_hex()
            } else {
                let theme_color = match comp.comp_type {
                    ComponentType::Nand => theme::COMP_NAND,
                    ComponentType::Clock => theme::ACCENT_PRIMARY,
                    ComponentType::Input | ComponentType::Output => {
                        let is_active =
                            if let Some(&gate_idx) = self.engine.visual_to_sim_map.get(&comp.id) {
                                self.read_gate_state(gate_idx)
                            } else {
                                false
                            };
                        if is_active {
                            theme::ACCENT_ACTIVE
                        } else {
                            theme::ACCENT_GENERIC
                        }
                    }
                    ComponentType::SubChip(_) => theme::COMP_SUBCHIP,
                    ComponentType::SevenSegment => theme::COMP_SEVENSEG,
                    ComponentType::TriStateBuffer => theme::COMP_TRISTATE,
                    _ => theme::ACCENT_GENERIC,
                };
                theme_color.to_hex()
            };

            let (inputs_count, outputs_count) =
                self.get_component_ports_count_with_width(comp.comp_type, Some(comp.bus_width()));

            match comp.comp_type {
                ComponentType::Nand => {
                    let bubble_r = (4.2_f32).min(comp.width * 0.10).max(2.0);
                    let body_w = (comp.width - bubble_r * 2.1).max(comp.width * 0.72);
                    let mid_x = cx + body_w * 0.48;
                    let right_x = cx + body_w;
                    let rx = (right_x - mid_x).max(4.0);
                    let ry = comp.height * 0.5;
                    let mid_y = cy + ry;
                    svg.push_str(&format!(
                        r#"  <g class="component">
  <path class="gate-shape" d="M {cx} {cy} L {mid_x} {cy} A {rx} {ry} 0 0 1 {mid_x} {bot} L {cx} {bot} Z" stroke="{accent_color}" />
  <circle class="gate-shape" cx="{bx}" cy="{mid_y}" r="{bubble_r}" stroke="{accent_color}" fill="{bg}" />
  </g>
"#,
                        bot = cy + comp.height,
                        bx = right_x + bubble_r * 0.9,
                        bg = theme::BG_SURFACE.to_hex(),
                    ));
                }
                ComponentType::TriStateBuffer => {
                    let bubble_r = (3.5_f32).min(comp.width * 0.08);
                    let right_x = cx + comp.width - bubble_r;
                    let mid_y = cy + comp.height * 0.5;
                    svg.push_str(&format!(
                        r#"  <g class="component">
  <path class="gate-shape" d="M {cx} {cy} L {right_x} {mid_y} L {cx} {bot} Z" stroke="{accent_color}" />
  </g>
"#,
                        bot = cy + comp.height,
                    ));
                }
                ComponentType::SubChip(_) => {
                    let lead = crate::editor::types::SUBCHIP_PIN_LEAD;
                    let bx = cx + lead;
                    let bw = (comp.width - lead * 2.0).max(20.0);
                    let hdr_h = crate::editor::types::SUBCHIP_HEADER_H.min(comp.height * 0.42);
                    // Chassis + header band
                    svg.push_str(&format!(
                        r#"  <rect class="component" x="{bx}" y="{cy}" width="{bw}" height="{h}" stroke="{accent_color}" />
  <rect class="subchip-header" x="{hx}" y="{hy}" width="{hw}" height="{hdr_h}" rx="4" fill="{accent_color}" fill-opacity="0.22" />
  <line x1="{hx}" y1="{div_y}" x2="{hx_end}" y2="{div_y}" stroke="{accent_color}" stroke-opacity="0.35" stroke-width="1" />
  <text x="{tx}" y="{ty}" text-anchor="middle">{lbl}</text>
"#,
                        h = comp.height,
                        hx = bx + 1.0,
                        hy = cy + 1.0,
                        hw = (bw - 2.0).max(1.0),
                        div_y = cy + hdr_h,
                        hx_end = bx + bw - 1.0,
                        tx = bx + bw * 0.5,
                        ty = cy + hdr_h * 0.52 + 4.0,
                        lbl = escape_xml(&comp.label),
                    ));
                }
                _ => {
                    svg.push_str(&format!(
                        r#"  <rect x="{}" y="{}" width="{}" height="{}" fill="rgba(0,0,0,0.25)" rx="6" />
  <rect class="component" x="{}" y="{}" width="{}" height="{}" />
"#,
                        cx + 3.0,
                        cy + 3.0,
                        comp.width,
                        comp.height,
                        cx,
                        cy,
                        comp.width,
                        comp.height
                    ));
                    let stripe_height = 4.0;
                    svg.push_str(&format!(
                        r#"  <path d="M {cx} {cy_stripe} a 6 6 0 0 1 6 -6 h {w_accent} a 6 6 0 0 1 6 6 v 2 h -{w_full} z" fill="{color}" />
"#,
                        cx = cx,
                        cy_stripe = cy + stripe_height,
                        w_accent = comp.width - 12.0,
                        w_full = comp.width,
                        color = accent_color
                    ));
                }
            }

            // Component label for non-SubChip / non-SevenSeg
            if !matches!(
                comp.comp_type,
                ComponentType::SevenSegment | ComponentType::SubChip(_)
            ) {
                let lx = cx + comp.width / 2.0;
                let ly = cy + comp.height / 2.0 + 4.0;
                let label_text = escape_xml(&comp.label);
                svg.push_str(&format!(
                    r#"  <text x="{}" y="{}" text-anchor="middle">{}</text>
"#,
                    lx, ly, label_text
                ));
            }

            // Port circles & SubChip metallic pin leads
            let is_subchip = matches!(comp.comp_type, ComponentType::SubChip(_));
            let body_left = cx
                + if is_subchip {
                    crate::editor::types::SUBCHIP_PIN_LEAD
                } else {
                    0.0
                };
            let body_right = cx + comp.width
                - if is_subchip {
                    crate::editor::types::SUBCHIP_PIN_LEAD
                } else {
                    0.0
                };

            for i in 0..inputs_count {
                let p = comp.input_port_pos(i, inputs_count);
                let px = p.x - min_x;
                let py = p.y - min_y;
                if is_subchip {
                    svg.push_str(&format!(
                        r#"  <line class="pin-lead" x1="{px}" y1="{py}" x2="{body_left}" y2="{py}" stroke="{}" />
"#,
                        theme::BORDER.to_hex(),
                    ));
                }
                svg.push_str(&format!(
                    r#"  <circle class="port" cx="{px}" cy="{py}" r="4" />
"#
                ));
            }
            for o in 0..outputs_count {
                let p = comp.output_port_pos(o, outputs_count);
                let px = p.x - min_x;
                let py = p.y - min_y;
                if is_subchip {
                    svg.push_str(&format!(
                        r#"  <line class="pin-lead" x1="{body_right}" y1="{py}" x2="{px}" y2="{py}" stroke="{}" />
"#,
                        theme::BORDER.to_hex(),
                    ));
                }
                svg.push_str(&format!(
                    r#"  <circle class="port" cx="{px}" cy="{py}" r="4" />
"#
                ));
            }

            // Custom SubChip Port Names inside inset IC chassis
            if let ComponentType::SubChip(idx) = comp.comp_type
                && let Some(bp) = self.engine.library.get(idx)
            {
                for i in 0..inputs_count {
                    let p = comp.input_port_pos(i, inputs_count);
                    let name = bp
                        .input_names
                        .get(i)
                        .cloned()
                        .unwrap_or_else(|| format!("{}", i));
                    svg.push_str(&format!(
                        r#"  <text class="port-label" x="{}" y="{}">{}</text>
"#,
                        body_left + 5.0,
                        p.y - min_y + 3.0,
                        escape_xml(&name)
                    ));
                }
                for o in 0..outputs_count {
                    let p = comp.output_port_pos(o, outputs_count);
                    let name = bp
                        .output_names
                        .get(o)
                        .cloned()
                        .unwrap_or_else(|| format!("{}", o));
                    svg.push_str(&format!(
                        r#"  <text class="port-label" x="{}" y="{}" text-anchor="end">{}</text>
"#,
                        body_right - 5.0,
                        p.y - min_y + 3.0,
                        escape_xml(&name)
                    ));
                }
            }

            // SevenSegment display segments
            if comp.comp_type == ComponentType::SevenSegment {
                let mut seg_states = [false; 8];
                for (i, seg) in seg_states.iter_mut().enumerate().take(inputs_count) {
                    let mut input_active = false;
                    for wire in &self.circuit.connections {
                        if wire.tgt_comp_id == comp.id && wire.tgt_port == i {
                            input_active = self.get_wire_state(wire.src_comp_id, wire.src_port);
                        }
                    }
                    *seg = input_active;
                }

                let cx_seg = cx + comp.width / 2.0;
                let cy_seg = cy + comp.height / 2.0;
                let w = 15.0;
                let h = 15.0;
                let thick = 4.0;

                draw_seg(
                    &mut svg,
                    cx_seg - w,
                    cy_seg - 2.0 * h,
                    cx_seg + w,
                    cy_seg - 2.0 * h,
                    seg_states[0],
                    thick,
                );
                draw_seg(
                    &mut svg,
                    cx_seg + w,
                    cy_seg - 2.0 * h,
                    cx_seg + w,
                    cy_seg,
                    seg_states[1],
                    thick,
                );
                draw_seg(
                    &mut svg,
                    cx_seg + w,
                    cy_seg,
                    cx_seg + w,
                    cy_seg + 2.0 * h,
                    seg_states[2],
                    thick,
                );
                draw_seg(
                    &mut svg,
                    cx_seg - w,
                    cy_seg + 2.0 * h,
                    cx_seg + w,
                    cy_seg + 2.0 * h,
                    seg_states[3],
                    thick,
                );
                draw_seg(
                    &mut svg,
                    cx_seg - w,
                    cy_seg,
                    cx_seg - w,
                    cy_seg + 2.0 * h,
                    seg_states[4],
                    thick,
                );
                draw_seg(
                    &mut svg,
                    cx_seg - w,
                    cy_seg - 2.0 * h,
                    cx_seg - w,
                    cy_seg,
                    seg_states[5],
                    thick,
                );
                draw_seg(
                    &mut svg,
                    cx_seg - w,
                    cy_seg,
                    cx_seg + w,
                    cy_seg,
                    seg_states[6],
                    thick,
                );
                draw_seg(
                    &mut svg,
                    cx_seg - w - 20.0,
                    cy_seg,
                    cx_seg - w - 10.0,
                    cy_seg,
                    seg_states[7],
                    thick,
                );
            }
        }

        // 4. Draw Multi-line Wrapped Annotations as Comment Cards
        for ann in &self.circuit.annotations {
            let ax = ann.pos.x - min_x;
            let ay = ann.pos.y - min_y;
            let (raw_w, raw_h) = self.measure_text_dims(&ann.text, 11.5);
            let card_w = (raw_w.clamp(80.0, 440.0)) + 20.0;
            let card_h = raw_h + 12.0;
            svg.push_str(&format!(
                r#"  <rect x="{rx}" y="{ry}" width="{card_w}" height="{card_h}" rx="4" fill="{bg}" fill-opacity="0.76" stroke="{border}" stroke-width="1" />
  <rect x="{bx}" y="{by}" width="2.5" height="{bh}" fill="{accent}" />
  <text class="annotation" x="{ax}" y="{ay}">
"#,
                rx = ax - 10.0,
                ry = ay - 12.0,
                bx = ax - 9.0,
                by = ay - 10.0,
                bh = (card_h - 4.0).max(2.0),
                bg = theme::BG_PANEL.to_hex(),
                border = theme::BORDER_SUBTLE.to_hex(),
                accent = theme::SIGNAL_HIGH.to_hex(),
            ));
            for (li, line) in ann.text.split('\n').enumerate() {
                let dy = if li == 0 { "0" } else { "1.32em" };
                svg.push_str(&format!(
                    r#"    <tspan x="{ax}" dy="{dy}">{}</tspan>
"#,
                    escape_xml(line)
                ));
            }
            svg.push_str("  </text>\n");
        }

        svg.push_str("</svg>\n");

        let mut file = std::fs::File::create(path)?;
        file.write_all(svg.as_bytes())?;
        Ok(())
    }

    pub fn export_to_svg(&self) {
        #[cfg(not(target_os = "android"))]
        {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter("SVG Vector Graphics", &["svg"])
                .set_directory(".")
                .save_file()
                && let Err(err) = self.export_svg_to_path(path)
            {
                eprintln!("Failed to export SVG: {err}");
            }
        }

        #[cfg(target_os = "android")]
        {
            if let Ok(dir) =
                get_android_external_files_dir().or_else(|_| get_android_internal_files_dir())
            {
                let mut path = dir;
                path.push("project_export.svg");
                if let Err(err) = self.export_svg_to_path(path) {
                    eprintln!("Failed to export SVG: {err}");
                }
            }
        }
    }
}
