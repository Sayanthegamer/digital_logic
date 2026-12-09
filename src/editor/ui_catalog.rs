#![allow(clippy::collapsible_if)]
use crate::editor::theme;
use crate::engine::ComponentType;

use super::Editor;

#[derive(Clone, Copy)]
enum ToolGlyph {
    Nand,
    Clock,
    Junction,
    BusJoiner,
    BusSplitter,
    TriState,
    Input,
    Output,
    SevenSeg,
    TextNote,
    Chip,
    Rom,
    Ram,
    Display,
    Keyboard,
    Uart,
}

fn paint_tool_glyph(
    painter: &egui::Painter,
    rect: egui::Rect,
    glyph: ToolGlyph,
    accent: egui::Color32,
) {
    let cx = rect.center().x;
    let cy = rect.center().y;
    let stroke = egui::Stroke::new(1.4, accent);
    match glyph {
        ToolGlyph::Nand => {
            let l = rect.left() + 2.0;
            let r = rect.right() - 5.0;
            let t = rect.top() + 3.0;
            let b = rect.bottom() - 3.0;
            painter.line_segment([egui::pos2(l, t), egui::pos2(l, b)], stroke);
            painter.line_segment([egui::pos2(l, t), egui::pos2(cx, t)], stroke);
            painter.line_segment([egui::pos2(l, b), egui::pos2(cx, b)], stroke);
            painter.line_segment([egui::pos2(cx, t), egui::pos2(r, cy)], stroke);
            painter.line_segment([egui::pos2(cx, b), egui::pos2(r, cy)], stroke);
            painter.circle_stroke(egui::pos2(r + 2.5, cy), 2.0, stroke);
        }
        ToolGlyph::Clock => {
            let l = rect.left() + 2.0;
            let r = rect.right() - 2.0;
            let t = rect.top() + 4.0;
            let b = rect.bottom() - 4.0;
            painter.add(egui::Shape::line(
                vec![
                    egui::pos2(l, b),
                    egui::pos2(l + 3.0, b),
                    egui::pos2(l + 3.0, t),
                    egui::pos2(cx + 1.0, t),
                    egui::pos2(cx + 1.0, b),
                    egui::pos2(r, b),
                ],
                stroke,
            ));
        }
        ToolGlyph::Junction => {
            painter.line_segment(
                [
                    egui::pos2(rect.left() + 2.0, cy),
                    egui::pos2(rect.right() - 2.0, cy),
                ],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(cx, cy), egui::pos2(cx, rect.bottom() - 2.0)],
                stroke,
            );
            painter.circle_filled(egui::pos2(cx, cy), 2.8, accent);
        }
        ToolGlyph::BusJoiner | ToolGlyph::BusSplitter => {
            let x0 = rect.left() + 3.0;
            let x1 = rect.right() - 3.0;
            if matches!(glyph, ToolGlyph::BusJoiner) {
                painter.line_segment(
                    [
                        egui::pos2(x0, rect.top() + 3.0),
                        egui::pos2(x0, rect.bottom() - 3.0),
                    ],
                    stroke,
                );
                painter.line_segment(
                    [egui::pos2(x0, cy), egui::pos2(x1, cy)],
                    egui::Stroke::new(2.2, accent),
                );
            } else {
                painter.line_segment(
                    [egui::pos2(x0, cy), egui::pos2(x1, cy)],
                    egui::Stroke::new(2.2, accent),
                );
                painter.line_segment(
                    [
                        egui::pos2(x1, rect.top() + 3.0),
                        egui::pos2(x1, rect.bottom() - 3.0),
                    ],
                    stroke,
                );
            }
        }
        ToolGlyph::TriState => {
            painter.add(egui::Shape::closed_line(
                vec![
                    egui::pos2(rect.left() + 3.0, rect.top() + 3.0),
                    egui::pos2(rect.right() - 3.0, cy),
                    egui::pos2(rect.left() + 3.0, rect.bottom() - 3.0),
                ],
                stroke,
            ));
        }
        ToolGlyph::Input => {
            painter.rect_stroke(rect.shrink(3.0), 4.0, stroke, egui::StrokeKind::Middle);
            painter.circle_filled(egui::pos2(cx, cy), 3.0, accent);
        }
        ToolGlyph::Output => {
            painter.circle_stroke(egui::pos2(cx, cy), 5.5, stroke);
            painter.circle_filled(egui::pos2(cx, cy), 2.5, accent);
        }
        ToolGlyph::SevenSeg => {
            painter.rect_stroke(
                egui::Rect::from_center_size(egui::pos2(cx, cy), egui::vec2(9.0, 13.0)),
                1.5,
                stroke,
                egui::StrokeKind::Middle,
            );
            painter.line_segment([egui::pos2(cx - 3.0, cy), egui::pos2(cx + 3.0, cy)], stroke);
        }
        ToolGlyph::TextNote => {
            painter.rect_stroke(rect.shrink(3.0), 2.0, stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    egui::pos2(rect.left() + 6.0, cy - 2.5),
                    egui::pos2(rect.right() - 6.0, cy - 2.5),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(rect.left() + 6.0, cy + 2.0),
                    egui::pos2(rect.right() - 8.0, cy + 2.0),
                ],
                stroke,
            );
        }
        ToolGlyph::Chip => {
            painter.rect_stroke(rect.shrink(2.5), 2.5, stroke, egui::StrokeKind::Middle);
            painter.circle_filled(egui::pos2(cx, rect.top() + 3.0), 1.6, accent);
        }
        ToolGlyph::Rom => {
            let body = rect.shrink2(egui::vec2(3.0, 2.0));
            painter.rect_stroke(body, 2.0, stroke, egui::StrokeKind::Middle);
            for i in 0..3 {
                let y = body.top() + 3.5 + i as f32 * 3.5;
                painter.line_segment(
                    [
                        egui::pos2(body.left() + 3.0, y),
                        egui::pos2(body.right() - 3.0, y),
                    ],
                    egui::Stroke::new(1.1, accent),
                );
            }
        }
        ToolGlyph::Ram => {
            let body = rect.shrink2(egui::vec2(2.5, 2.5));
            painter.rect_stroke(body, 2.0, stroke, egui::StrokeKind::Middle);
            for i in 0..3 {
                let x = body.left() + 3.0 + i as f32 * 3.5;
                painter.line_segment(
                    [
                        egui::pos2(x, body.top() + 2.5),
                        egui::pos2(x, body.bottom() - 2.5),
                    ],
                    egui::Stroke::new(1.2, accent),
                );
            }
        }
        ToolGlyph::Display => {
            let screen = rect.shrink2(egui::vec2(2.0, 3.0));
            painter.rect_stroke(screen, 2.0, stroke, egui::StrokeKind::Middle);
            painter.rect_filled(screen.shrink(3.0), 1.0, accent.gamma_multiply(0.35));
            painter.line_segment(
                [
                    egui::pos2(cx - 3.5, rect.bottom() - 1.5),
                    egui::pos2(cx + 3.5, rect.bottom() - 1.5),
                ],
                stroke,
            );
        }
        ToolGlyph::Keyboard => {
            let kb = rect.shrink2(egui::vec2(1.5, 4.0));
            painter.rect_stroke(kb, 2.0, stroke, egui::StrokeKind::Middle);
            for r in 0..2 {
                for c in 0..3 {
                    let kx = kb.left() + 3.0 + c as f32 * 3.5;
                    let ky = kb.top() + 3.0 + r as f32 * 3.5;
                    painter.rect_filled(
                        egui::Rect::from_min_size(egui::pos2(kx, ky), egui::vec2(2.2, 2.2)),
                        0.5,
                        accent,
                    );
                }
            }
        }
        ToolGlyph::Uart => {
            let term = rect.shrink2(egui::vec2(2.0, 3.0));
            painter.rect_stroke(term, 2.0, stroke, egui::StrokeKind::Middle);
            painter.line_segment(
                [
                    egui::pos2(term.left() + 3.0, cy - 2.0),
                    egui::pos2(cx - 1.0, cy),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(cx - 1.0, cy),
                    egui::pos2(term.left() + 3.0, cy + 2.0),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    egui::pos2(cx + 1.0, cy + 2.0),
                    egui::pos2(term.right() - 3.0, cy + 2.0),
                ],
                stroke,
            );
        }
    }
}

fn draw_tool_card(
    ui: &mut egui::Ui,
    selected: bool,
    label: &str,
    glyph: ToolGlyph,
    accent: egui::Color32,
) -> egui::Response {
    let desired = egui::vec2(ui.available_width().max(120.0), 28.0);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    let bg = if selected {
        accent.gamma_multiply(0.18)
    } else if resp.hovered() {
        theme::BG_SURFACE.egui()
    } else {
        theme::BG_PANEL.egui()
    };
    let border = if selected {
        accent
    } else if resp.hovered() {
        theme::BORDER.egui()
    } else {
        theme::BORDER_SUBTLE.egui()
    };
    ui.painter().rect_filled(rect, 6.0, bg);
    ui.painter().rect_stroke(
        rect,
        6.0,
        egui::Stroke::new(1.0, border),
        egui::StrokeKind::Middle,
    );
    if selected || resp.hovered() {
        let strip = egui::Rect::from_min_size(
            egui::pos2(rect.left() + 1.5, rect.top() + 5.0),
            egui::vec2(2.5, (rect.height() - 10.0).max(4.0)),
        );
        ui.painter().rect_filled(
            strip,
            1.2,
            if selected {
                accent
            } else {
                accent.gamma_multiply(0.75)
            },
        );
    }

    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 6.0, rect.top() + 5.0),
        egui::vec2(18.0, 18.0),
    );
    paint_tool_glyph(ui.painter(), icon_rect, glyph, accent);
    ui.painter().text(
        egui::pos2(rect.left() + 30.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::proportional(13.0),
        if selected {
            theme::TEXT_PRIMARY.egui()
        } else {
            theme::TEXT_PRIMARY.egui_with_alpha(0.92)
        },
    );
    resp
}

impl Editor {
    // Helper to draw the categorized vertical catalog (IDE Toolbox style)
    pub(crate) fn draw_catalog_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading(
            egui::RichText::new("Parts Toolbox")
                .size(16.0)
                .color(theme::TEXT_PRIMARY.egui()),
        );
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label(crate::editor::theme::ICON_SEARCH);
            ui.add(
                egui::TextEdit::singleline(&mut self.ui.catalog_search_text)
                    .hint_text("Filter parts..."),
            );
        });
        ui.add_space(6.0);
        let search = self.ui.catalog_search_text.to_lowercase();

        let place = |this: &mut Self, ct: ComponentType| {
            this.canvas.selected_tool = Some(super::types::ActiveTool::PlaceComponent(ct));
        };

        egui::CollapsingHeader::new("Primitives")
            .default_open(true)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if (search.is_empty() || "nand gate".contains(&search))
                        && draw_tool_card(
                            ui,
                            self.canvas.selected_tool
                                == Some(super::types::ActiveTool::PlaceComponent(
                                    ComponentType::Nand,
                                )),
                            "NAND Gate",
                            ToolGlyph::Nand,
                            theme::COMP_NAND.egui(),
                        )
                        .clicked()
                    {
                        place(self, ComponentType::Nand);
                    }
                    if (search.is_empty() || "clock".contains(&search))
                        && draw_tool_card(
                            ui,
                            self.canvas.selected_tool
                                == Some(super::types::ActiveTool::PlaceComponent(
                                    ComponentType::Clock,
                                )),
                            "Clock",
                            ToolGlyph::Clock,
                            theme::COMP_CLOCK.egui(),
                        )
                        .clicked()
                    {
                        place(self, ComponentType::Clock);
                    }
                });
            });

        ui.add_space(4.0);

        egui::CollapsingHeader::new("Bus & Routing")
            .default_open(true)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let bus_items = [
                        (
                            "Bus Junction",
                            ComponentType::Junction,
                            ToolGlyph::Junction,
                            theme::TEXT_SECONDARY.egui(),
                        ),
                        (
                            "Bus Joiner",
                            ComponentType::BusJoiner,
                            ToolGlyph::BusJoiner,
                            theme::SIGNAL_HIGH.egui(),
                        ),
                        (
                            "Bus Splitter",
                            ComponentType::BusSplitter,
                            ToolGlyph::BusSplitter,
                            theme::SIGNAL_HIGH.egui(),
                        ),
                        (
                            "Tri-State Buffer",
                            ComponentType::TriStateBuffer,
                            ToolGlyph::TriState,
                            theme::COMP_TRISTATE.egui(),
                        ),
                    ];
                    for (name, ct, glyph, accent) in bus_items {
                        if (search.is_empty() || name.to_lowercase().contains(&search))
                            && draw_tool_card(
                                ui,
                                self.canvas.selected_tool
                                    == Some(super::types::ActiveTool::PlaceComponent(ct)),
                                name,
                                glyph,
                                accent,
                            )
                            .clicked()
                        {
                            place(self, ct);
                        }
                    }
                });
            });

        ui.add_space(4.0);

        egui::CollapsingHeader::new("Input / Output")
            .default_open(true)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let io_items = [
                        (
                            "Switch Input",
                            ComponentType::Input,
                            ToolGlyph::Input,
                            theme::ACCENT_ACTIVE.egui(),
                        ),
                        (
                            "Light Output",
                            ComponentType::Output,
                            ToolGlyph::Output,
                            theme::ACCENT_ACTIVE.egui(),
                        ),
                        (
                            "7-Segment",
                            ComponentType::SevenSegment,
                            ToolGlyph::SevenSeg,
                            theme::COMP_SEVENSEG.egui(),
                        ),
                    ];
                    for (name, ct, glyph, accent) in io_items {
                        if (search.is_empty() || name.to_lowercase().contains(&search))
                            && draw_tool_card(
                                ui,
                                self.canvas.selected_tool
                                    == Some(super::types::ActiveTool::PlaceComponent(ct)),
                                name,
                                glyph,
                                accent,
                            )
                            .clicked()
                        {
                            place(self, ct);
                        }
                    }
                    if (search.is_empty() || "text note annotation comment".contains(&search))
                        && draw_tool_card(
                            ui,
                            self.canvas.selected_tool
                                == Some(super::types::ActiveTool::PlaceAnnotation),
                            "Text Note",
                            ToolGlyph::TextNote,
                            theme::ACCENT_PRIMARY.egui(),
                        )
                        .clicked()
                    {
                        self.canvas.selected_tool = Some(super::types::ActiveTool::PlaceAnnotation);
                    }
                });
            });

        ui.add_space(4.0);

        egui::CollapsingHeader::new("Peripherals & Memory")
            .default_open(true)
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let periph_items = [
                        (
                            "ROM",
                            ComponentType::Rom,
                            ToolGlyph::Rom,
                            theme::COMP_ROM.egui(),
                        ),
                        (
                            "RAM",
                            ComponentType::Ram,
                            ToolGlyph::Ram,
                            theme::COMP_RAM.egui(),
                        ),
                        (
                            "Pixel Display",
                            ComponentType::Display,
                            ToolGlyph::Display,
                            theme::COMP_DISPLAY.egui(),
                        ),
                        (
                            "Keyboard",
                            ComponentType::Keyboard,
                            ToolGlyph::Keyboard,
                            theme::COMP_KEYBOARD.egui(),
                        ),
                        (
                            "UART Console",
                            ComponentType::Uart,
                            ToolGlyph::Uart,
                            theme::COMP_UART.egui(),
                        ),
                    ];
                    for (name, ct, glyph, accent) in periph_items {
                        if (search.is_empty() || name.to_lowercase().contains(&search))
                            && draw_tool_card(
                                ui,
                                self.canvas.selected_tool
                                    == Some(super::types::ActiveTool::PlaceComponent(ct)),
                                name,
                                glyph,
                                accent,
                            )
                            .clicked()
                        {
                            place(self, ct);
                        }
                    }
                });
            });

        ui.add_space(5.0);

        // Show ungrouped chips
        let ungrouped_count = self.global_library.ungrouped.len();
        if ungrouped_count > 0 || !self.global_library.folders.is_empty() {
            egui::CollapsingHeader::new("Custom Chips")
                .default_open(true)
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        let total_chips = self.engine.library.len();
                        if total_chips > 0 {
                            let mut move_operation = None;

                            // Show ungrouped chips first
                            if ungrouped_count > 0 {
                                for (ug_idx, bp) in self.global_library.ungrouped.iter().enumerate()
                                {
                                    if !search.is_empty()
                                        && !bp.name.to_lowercase().contains(&search)
                                    {
                                        continue;
                                    }
                                    // Find the flat engine library index for this chip
                                    let flat_idx = ug_idx; // ungrouped are first in flat list
                                    let is_sel = self.canvas.selected_tool
                                        == Some(super::types::ActiveTool::PlaceComponent(
                                            ComponentType::SubChip(flat_idx),
                                        ));
                                    let mut response = draw_tool_card(
                                        ui,
                                        is_sel,
                                        &bp.name,
                                        ToolGlyph::Chip,
                                        theme::subchip_accent_color(&bp.name).egui(),
                                    );

                                    response = response.interact(egui::Sense::drag());

                                    if response.drag_started() {
                                        self.ui.dragging_catalog_idx = Some(flat_idx);
                                    }

                                    if let Some(dragged_idx) = self.ui.dragging_catalog_idx {
                                        if dragged_idx == flat_idx {
                                            ui.painter().rect_filled(
                                                response.rect,
                                                2.0,
                                                egui::Color32::from_black_alpha(150),
                                            );
                                        }
                                        if ui.rect_contains_pointer(response.rect) {
                                            self.ui.drag_hovered_idx = Some(flat_idx);
                                        }
                                        if self.ui.drag_hovered_idx == Some(flat_idx)
                                            && dragged_idx != flat_idx
                                        {
                                            let rect = response.rect;
                                            let y = if flat_idx > dragged_idx {
                                                rect.max.y
                                            } else {
                                                rect.min.y
                                            };
                                            let gap_rect = egui::Rect::from_min_size(
                                                egui::pos2(rect.min.x, y - rect.height() / 2.0),
                                                egui::vec2(rect.width(), rect.height()),
                                            );
                                            ui.painter().rect_filled(
                                                gap_rect,
                                                2.0,
                                                egui::Color32::from_white_alpha(30),
                                            );
                                            ui.painter().hline(
                                                rect.min.x..=rect.max.x,
                                                y,
                                                (2.0, egui::Color32::WHITE),
                                            );
                                        }
                                    }

                                    if response.clicked() {
                                        self.canvas.selected_tool =
                                            Some(super::types::ActiveTool::PlaceComponent(
                                                ComponentType::SubChip(flat_idx),
                                            ));
                                    }
                                }
                            }

                            // Show folder-grouped chips
                            let mut folder_offset = ungrouped_count;
                            for folder in self.global_library.folders.iter() {
                                if folder.chips.is_empty() && !search.is_empty() {
                                    folder_offset += folder.chips.len();
                                    continue;
                                }

                                // Folder header with color swatch
                                ui.horizontal(|ui| {
                                    if let Some(col) = folder.color {
                                        let c = egui::Color32::from_rgba_unmultiplied(
                                            (col[0] * 255.0) as u8,
                                            (col[1] * 255.0) as u8,
                                            (col[2] * 255.0) as u8,
                                            (col[3] * 255.0) as u8,
                                        );
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(8.0, 8.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(rect, 2.0, c);
                                    }
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} {}",
                                            theme::ICON_FOLDER,
                                            folder.name
                                        ))
                                        .small()
                                        .color(theme::TEXT_SECONDARY.egui()),
                                    );
                                });

                                for (ci, bp) in folder.chips.iter().enumerate() {
                                    if !search.is_empty()
                                        && !bp.name.to_lowercase().contains(&search)
                                    {
                                        continue;
                                    }
                                    let flat_idx = folder_offset + ci;
                                    let is_sel = self.canvas.selected_tool
                                        == Some(super::types::ActiveTool::PlaceComponent(
                                            ComponentType::SubChip(flat_idx),
                                        ));
                                    let mut response = draw_tool_card(
                                        ui,
                                        is_sel,
                                        &bp.name,
                                        ToolGlyph::Chip,
                                        theme::subchip_accent_color(&bp.name).egui(),
                                    );

                                    response = response.interact(egui::Sense::drag());

                                    if response.drag_started() {
                                        self.ui.dragging_catalog_idx = Some(flat_idx);
                                    }

                                    if let Some(dragged_idx) = self.ui.dragging_catalog_idx {
                                        if dragged_idx == flat_idx {
                                            ui.painter().rect_filled(
                                                response.rect,
                                                2.0,
                                                egui::Color32::from_black_alpha(150),
                                            );
                                        }
                                        if ui.rect_contains_pointer(response.rect) {
                                            self.ui.drag_hovered_idx = Some(flat_idx);
                                        }
                                        if self.ui.drag_hovered_idx == Some(flat_idx)
                                            && dragged_idx != flat_idx
                                        {
                                            let rect = response.rect;
                                            let y = if flat_idx > dragged_idx {
                                                rect.max.y
                                            } else {
                                                rect.min.y
                                            };
                                            let gap_rect = egui::Rect::from_min_size(
                                                egui::pos2(rect.min.x, y - rect.height() / 2.0),
                                                egui::vec2(rect.width(), rect.height()),
                                            );
                                            ui.painter().rect_filled(
                                                gap_rect,
                                                2.0,
                                                egui::Color32::from_white_alpha(30),
                                            );
                                            ui.painter().hline(
                                                rect.min.x..=rect.max.x,
                                                y,
                                                (2.0, egui::Color32::WHITE),
                                            );
                                        }
                                    }

                                    if response.clicked() {
                                        self.canvas.selected_tool =
                                            Some(super::types::ActiveTool::PlaceComponent(
                                                ComponentType::SubChip(flat_idx),
                                            ));
                                    }
                                }

                                folder_offset += folder.chips.len();
                            }

                            // DnD ghost tooltip
                            if let Some(dragged_idx) = self.ui.dragging_catalog_idx {
                                if let Some(pointer_pos) = ui.ctx().pointer_interact_pos() {
                                    if dragged_idx < self.engine.library.len() {
                                        let bp = &self.engine.library[dragged_idx];
                                        #[allow(clippy::needless_pass_by_value)]
                                        let tooltip_layer = egui::LayerId::new(
                                            egui::Order::Tooltip,
                                            egui::Id::new("dnd_ghost"),
                                        );
                                        let painter = ui.ctx().layer_painter(tooltip_layer);
                                        let rect = egui::Rect::from_min_size(
                                            pointer_pos + egui::vec2(12.0, 12.0),
                                            egui::vec2(180.0, 24.0),
                                        );
                                        painter.rect(
                                            rect,
                                            4.0,
                                            ui.visuals().window_fill().linear_multiply(0.9),
                                            ui.visuals().window_stroke(),
                                            egui::StrokeKind::Middle,
                                        );
                                        let text = format!("{} {}", theme::ICON_FOLDER, bp.name);
                                        painter.text(
                                            rect.min + egui::vec2(8.0, 4.0),
                                            egui::Align2::LEFT_TOP,
                                            text,
                                            egui::FontId::proportional(14.0),
                                            ui.visuals().text_color(),
                                        );
                                    }
                                }
                            }

                            if ui.input(|i| i.pointer.any_released()) {
                                if let (Some(from), Some(to)) =
                                    (self.ui.dragging_catalog_idx, self.ui.drag_hovered_idx)
                                {
                                    if from != to {
                                        move_operation = Some((from, to));
                                    }
                                }
                                self.ui.dragging_catalog_idx = None;
                                self.ui.drag_hovered_idx = None;
                            }

                            if let Some((from, to)) = move_operation {
                                self.remap_library_chip(from, to);
                            }
                        } else {
                            self.draw_empty_custom_chips_section(ui);
                        }
                    });
                });
        } else {
            egui::CollapsingHeader::new("Custom Chips")
                .default_open(true)
                .show(ui, |ui| {
                    self.draw_empty_custom_chips_section(ui);
                });
        }
    }

    fn draw_empty_custom_chips_section(&mut self, ui: &mut egui::Ui) {
        ui.weak("No custom chips yet (Pure-NAND mode).");
        ui.add_space(4.0);
        if ui
            .button("Import Starter Gates (NAND-built)")
            .on_hover_text("Load AND, OR, XOR, NOT, NOR, and XNOR built from pure NAND gates")
            .clicked()
        {
            self.import_starter_gates();
        }
    }
}
