#![allow(clippy::collapsible_if)]
use super::Editor;
use super::state::AppMode;
use crate::editor::theme;

impl Editor {
    pub(crate) fn draw_main_menu(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.screen_rect();

        egui::Area::new(egui::Id::new("main_menu_area"))
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_width(screen_rect.width());
                ui.set_height(screen_rect.height());

                // Dark obsidian frosted studio backdrop over the background grid
                ui.painter()
                    .rect_filled(screen_rect, 0.0, theme::BG_CANVAS.egui_with_alpha(0.92));

                let mut clicked_new = false;
                let mut clicked_open = false;
                let mut clicked_manage = false;
                let mut clicked_settings = false;
                let mut clicked_credits = false;

                let is_compact = screen_rect.width() < 760.0;
                let hero_w = (screen_rect.width() - 48.0).clamp(280.0, 560.0);

                ui.vertical_centered(|ui| {
                    ui.add_space((screen_rect.height() * 0.14).max(28.0));

                    // Top pill badge (sized tightly to label content, centered)
                    let badge_text = "SILICON EDA WORKBENCH  •  4-STATE ENGINE";
                    let badge_galley = ui.painter().layout_no_wrap(
                        badge_text.to_string(),
                        egui::FontId::proportional(11.0),
                        theme::SIGNAL_HIGH.egui(),
                    );
                    let pill_w = badge_galley.size().x + 28.0;
                    let (pill_rect, _) =
                        ui.allocate_exact_size(egui::vec2(pill_w, 26.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(pill_rect, 13.0, theme::BG_SURFACE.egui());
                    ui.painter().rect_stroke(
                        pill_rect,
                        13.0,
                        egui::Stroke::new(1.0, theme::SIGNAL_HIGH.egui_with_alpha(0.45)),
                        egui::StrokeKind::Middle,
                    );
                    ui.painter().galley(
                        egui::pos2(
                            pill_rect.center().x - badge_galley.size().x * 0.5,
                            pill_rect.center().y - badge_galley.size().y * 0.5,
                        ),
                        badge_galley,
                        theme::SIGNAL_HIGH.egui(),
                    );

                    ui.add_space(14.0);
                    ui.heading(
                        egui::RichText::new("Digital Logic Simulator")
                            .size(if is_compact { 34.0 } else { 52.0 })
                            .color(theme::TEXT_PRIMARY.egui())
                            .strong(),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(
                            "Compose custom silicon from pure NAND primitives up to CPUs",
                        )
                        .size(if is_compact { 14.0 } else { 18.0 })
                        .color(theme::TEXT_SECONDARY.egui()),
                    );

                    ui.add_space((screen_rect.height() * 0.08).max(24.0));

                    let card_w = (hero_w * 0.85).clamp(260.0, 420.0);
                    let action_card = |ui: &mut egui::Ui,
                                       title: &str,
                                       subtitle: &str,
                                       icon: &str,
                                       accent: egui::Color32|
                     -> bool {
                        let (rect, resp) =
                            ui.allocate_exact_size(egui::vec2(card_w, 52.0), egui::Sense::click());
                        let fill = if resp.hovered() {
                            theme::BG_SURFACE.egui()
                        } else {
                            theme::BG_PANEL.egui()
                        };
                        let border = if resp.hovered() {
                            accent
                        } else {
                            theme::BORDER.egui()
                        };
                        ui.painter().rect_filled(rect, 8.0, fill);
                        ui.painter().rect_stroke(
                            rect,
                            8.0,
                            egui::Stroke::new(1.0, border),
                            egui::StrokeKind::Middle,
                        );
                        ui.painter().text(
                            egui::pos2(rect.left() + 20.0, rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            icon,
                            egui::FontId::proportional(20.0),
                            accent,
                        );
                        ui.painter().text(
                            egui::pos2(rect.left() + 50.0, rect.center().y - 8.0),
                            egui::Align2::LEFT_CENTER,
                            title,
                            egui::FontId::proportional(16.0),
                            theme::TEXT_PRIMARY.egui(),
                        );
                        ui.painter().text(
                            egui::pos2(rect.left() + 50.0, rect.center().y + 10.0),
                            egui::Align2::LEFT_CENTER,
                            subtitle,
                            egui::FontId::proportional(11.5),
                            theme::TEXT_SECONDARY.egui(),
                        );
                        resp.clicked()
                    };

                    if action_card(
                        ui,
                        "New Workspace",
                        "Start a fresh schematic canvas",
                        theme::ICON_ADD,
                        theme::ACCENT_ACTIVE.egui(),
                    ) {
                        clicked_new = true;
                    }
                    ui.add_space(10.0);
                    if action_card(
                        ui,
                        "Open Circuit",
                        "Load a .logic schematic file",
                        theme::ICON_FOLDER,
                        theme::SIGNAL_HIGH.egui(),
                    ) {
                        clicked_open = true;
                    }
                    ui.add_space(10.0);
                    if action_card(
                        ui,
                        "Global Chip Vault",
                        "Organize reusable blueprints across projects",
                        theme::ICON_EDIT,
                        theme::COMP_SUBCHIP.egui(),
                    ) {
                        clicked_manage = true;
                    }
                    ui.add_space(14.0);

                    ui.allocate_ui_with_layout(
                        egui::vec2(card_w, 38.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            let spacing = ui.spacing().item_spacing.x;
                            let half = (card_w - spacing) * 0.5;
                            if ui
                                .add_sized(
                                    [half, 36.0],
                                    egui::Button::new(format!(
                                        "{}  Settings",
                                        theme::ICON_SETTINGS
                                    )),
                                )
                                .clicked()
                            {
                                clicked_settings = true;
                            }
                            if ui
                                .add_sized(
                                    [half, 36.0],
                                    egui::Button::new(format!("{}  Credits", theme::ICON_INFO)),
                                )
                                .clicked()
                            {
                                clicked_credits = true;
                            }
                        },
                    );

                    if clicked_new {
                        *self = Editor::new();
                        self.ui.mode = AppMode::Editor;
                    } else if clicked_open {
                        #[cfg(target_os = "android")]
                        {
                            self.ui.show_android_file_dialog =
                                Some(crate::editor::state::AndroidFileDialogMode::Load);
                            self.ui.android_file_dialog_status.clear();
                            self.ui.mode = AppMode::Editor;
                        }
                        #[cfg(not(target_os = "android"))]
                        if self.load_project() {
                            self.ui.mode = AppMode::Editor;
                        }
                    } else if clicked_manage {
                        self.ui.mode = AppMode::GlobalLibraryManager;
                    } else if clicked_settings {
                        self.ui.show_settings = true;
                        self.ui.temp_is_fullscreen = self.ui.is_fullscreen;
                        self.ui.temp_resolution_idx = self.ui.resolution_idx;
                        self.ui.temp_ui_scale = self.ui.ui_scale;
                    } else if clicked_credits {
                        self.ui.mode = AppMode::Credits;
                    }
                });
            });
    }

    pub(crate) fn draw_credits(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.screen_rect();

        egui::Area::new(egui::Id::new("credits_area"))
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_width(screen_rect.width());
                ui.set_height(screen_rect.height());

                ui.painter().rect_filled(
                    screen_rect,
                    0.0,
                    egui::Color32::from_black_alpha(220),
                );

                ui.vertical_centered(|ui| {
                    ui.add_space(screen_rect.height() * 0.1);

                    ui.heading(
                        egui::RichText::new("Credits")
                            .size(48.0)
                            .color(theme::ACCENT_PRIMARY.egui())
                            .strong()
                    );

                    ui.add_space(40.0);
                    let credit = |ui: &mut egui::Ui, title: &str, name: &str| {
                        ui.label(
                            egui::RichText::new(title)
                                .size(20.0)
                                .color(theme::TEXT_SECONDARY.egui())
                        );
                        ui.label(
                            egui::RichText::new(name)
                                .size(28.0)
                                .color(theme::TEXT_PRIMARY.egui())
                                .strong()
                        );
                        ui.add_space(20.0);
                    };

                    credit(ui, "Creator & Founder", "Sayan Das");
                    ui.label(egui::RichText::new("(i am everything, i did everything by myself so i am the founder of the whole thing (for now))").size(14.0).color(theme::TEXT_SECONDARY.egui()));
                    ui.add_space(30.0);

                    credit(ui, "AI Pair Programming", "Google GenAI");
                    credit(ui, "AI Agent", "Jules");
                    credit(ui, "Code Review", "Qodo");

                    ui.add_space(screen_rect.height() * 0.1);

                    if ui.add_sized(
                        [200.0, 50.0],
                        egui::Button::new(
                            egui::RichText::new("Back")
                                .size(24.0)
                                .color(theme::TEXT_PRIMARY.egui())
                        ).fill(theme::BG_CANVAS.egui())
                    ).clicked() {
                        self.ui.mode = AppMode::MainMenu;
                    }
                });
            });
    }

    pub(crate) fn draw_manage_chips(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.screen_rect();

        egui::Area::new(egui::Id::new("manage_chips_area"))
            .fixed_pos(screen_rect.min)
            .show(ctx, |ui| {
                ui.set_width(screen_rect.width());
                ui.set_height(screen_rect.height());

                ui.painter()
                    .rect_filled(screen_rect, 0.0, egui::Color32::from_black_alpha(220));

                ui.vertical_centered(|ui| {
                    ui.add_space(screen_rect.height() * 0.1);

                    ui.heading(
                        egui::RichText::new("Manage Saved Chips")
                            .size(48.0)
                            .color(theme::ACCENT_PRIMARY.egui())
                            .strong(),
                    );

                    ui.add_space(40.0);

                    // Add a scroll area for chips
                    egui::ScrollArea::vertical()
                        .max_height(screen_rect.height() * 0.5)
                        .show(ui, |ui| {
                            let mut to_delete = None;

                            for (idx, bp) in self.engine.library.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.add_space(screen_rect.width() * 0.3);

                                    ui.label(
                                        egui::RichText::new(&bp.name)
                                            .size(20.0)
                                            .color(theme::TEXT_PRIMARY.egui()),
                                    );

                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.add_space(screen_rect.width() * 0.3);
                                            if ui
                                                .button(
                                                    egui::RichText::new(theme::ICON_DELETE)
                                                        .color(theme::ACCENT_ERROR.egui()),
                                                )
                                                .clicked()
                                            {
                                                to_delete = Some(idx);
                                            }
                                        },
                                    );
                                });
                                ui.add_space(10.0);
                            }

                            if let Some(idx) = to_delete {
                                self.delete_library_chip(idx);
                            }

                            if self.engine.library.is_empty() {
                                ui.label(
                                    egui::RichText::new("No custom chips saved yet.")
                                        .size(20.0)
                                        .color(theme::TEXT_SECONDARY.egui()),
                                );
                            }
                        });

                    ui.add_space(screen_rect.height() * 0.1);

                    if ui
                        .add_sized(
                            [200.0, 50.0],
                            egui::Button::new(
                                egui::RichText::new("Back")
                                    .size(24.0)
                                    .color(theme::TEXT_PRIMARY.egui()),
                            )
                            .fill(theme::BG_CANVAS.egui()),
                        )
                        .clicked()
                    {
                        self.ui.mode = AppMode::MainMenu;
                    }
                });
            });
    }
}
