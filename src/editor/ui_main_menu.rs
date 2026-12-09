#![allow(clippy::collapsible_if)]
use super::Editor;
use super::state::AppMode;
use crate::editor::theme;

impl Editor {
    pub(crate) fn draw_main_menu(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.screen_rect();

        egui::Area::new(egui::Id::new("main_menu_area"))
            .fixed_pos(screen_rect.min)
            .default_size(screen_rect.size())
            .fade_in(false)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(screen_rect.width());
                ui.set_height(screen_rect.height());

                // Dark obsidian frosted studio backdrop over the background grid
                ui.painter()
                    .rect_filled(screen_rect, 0.0, theme::BG_CANVAS.egui_with_alpha(0.92));

                // Subtle schematic silicon bus & via backdrop atmosphere
                {
                    let p = ui.painter();
                    let grid_step = 48.0;
                    let trace_col = theme::BORDER.egui_with_alpha(0.28);
                    let via_col = theme::SIGNAL_HIGH.egui_with_alpha(0.16);
                    let mut x = screen_rect.left() + grid_step;
                    while x < screen_rect.right() {
                        let mut y = screen_rect.top() + grid_step;
                        while y < screen_rect.bottom() {
                            p.rect_filled(
                                egui::Rect::from_center_size(
                                    egui::pos2(x, y),
                                    egui::vec2(1.5, 1.5),
                                ),
                                0.0,
                                trace_col,
                            );
                            y += grid_step;
                        }
                        x += grid_step;
                    }
                    // Left & right ambient circuit rails framing the central hero column
                    let lx = screen_rect.left() + screen_rect.width() * 0.14;
                    let rx = screen_rect.right() - screen_rect.width() * 0.14;
                    let cy = screen_rect.center().y;
                    if screen_rect.width() > 860.0 {
                        for (i, offset) in [-90.0f32, -30.0, 30.0, 90.0].iter().enumerate() {
                            let y0 = cy + *offset;
                            let dx = 44.0 + (i as f32) * 18.0;
                            let pts_l = vec![
                                egui::pos2(screen_rect.left(), y0),
                                egui::pos2(lx, y0),
                                egui::pos2(lx + 24.0, y0 + 24.0),
                                egui::pos2(lx + dx, y0 + 24.0),
                            ];
                            p.add(egui::Shape::line(pts_l, egui::Stroke::new(1.0, trace_col)));
                            p.circle_stroke(
                                egui::pos2(lx + dx + 3.0, y0 + 24.0),
                                3.0,
                                egui::Stroke::new(1.0, via_col),
                            );

                            let pts_r = vec![
                                egui::pos2(screen_rect.right(), y0),
                                egui::pos2(rx, y0),
                                egui::pos2(rx - 24.0, y0 - 24.0),
                                egui::pos2(rx - dx, y0 - 24.0),
                            ];
                            p.add(egui::Shape::line(pts_r, egui::Stroke::new(1.0, trace_col)));
                            p.circle_stroke(
                                egui::pos2(rx - dx - 3.0, y0 - 24.0),
                                3.0,
                                egui::Stroke::new(1.0, via_col),
                            );
                        }
                    }
                }

                let mut clicked_resume = false;
                let mut clicked_new = false;
                let mut clicked_open = false;
                let mut clicked_manage = false;
                let mut clicked_settings = false;
                let mut clicked_credits = false;
                #[cfg(not(target_os = "android"))]
                let mut clicked_exit = false;

                let is_compact = screen_rect.width() < 760.0;
                let has_workspace = self.has_open_workspace();
                let has_unsaved = self.has_unsaved_changes();
                let hero_w = (screen_rect.width() - 32.0).clamp(260.0, 560.0);

                egui::ScrollArea::vertical()
                    .id_salt("main_menu_scroll")
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            let top_pad = if has_workspace {
                                (screen_rect.height() * 0.10).max(24.0)
                            } else {
                                (screen_rect.height() * 0.16).max(28.0)
                            };
                            ui.add_space(top_pad);

                            ui.heading(
                                egui::RichText::new("Digital Logic Simulator")
                                    .size(if is_compact { 32.0 } else { 52.0 })
                                    .family(theme::semibold_family_for_ctx(ui.ctx()))
                                    .color(theme::TEXT_PRIMARY.egui()),
                            );
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(
                                        "Compose custom silicon from pure NAND primitives up to CPUs",
                                    )
                                    .size(if is_compact { 13.5 } else { 18.0 })
                                    .color(theme::TEXT_SECONDARY.egui()),
                                )
                                .wrap(),
                            );

                            ui.add_space((screen_rect.height() * 0.06).max(20.0));

                            let card_w = (hero_w * 0.85).clamp(250.0, 420.0);
                            let action_card = |ui: &mut egui::Ui,
                                               title: &str,
                                               subtitle: &str,
                                               icon: &str,
                                               accent: egui::Color32|
                             -> bool {
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(card_w, 52.0),
                                    egui::Sense::click(),
                                );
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
                                    theme::font_semibold_for_ctx(ui.ctx(), 16.0),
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

                            if has_workspace {
                                let resume_sub = if has_unsaved {
                                    "Return to your active schematic (unsaved changes)"
                                } else {
                                    "Return to your active schematic"
                                };
                                if action_card(
                                    ui,
                                    "Resume Workspace",
                                    resume_sub,
                                    theme::ICON_PLAY,
                                    theme::ACCENT_PRIMARY.egui(),
                                ) {
                                    clicked_resume = true;
                                }
                                ui.add_space(10.0);
                            }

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
                                    #[cfg(not(target_os = "android"))]
                                    {
                                        let third = (card_w - spacing * 2.0) / 3.0;
                                        if ui
                                            .add_sized(
                                                [third, 36.0],
                                                egui::Button::new(format!(
                                                    "{} Settings",
                                                    theme::ICON_SETTINGS
                                                )),
                                            )
                                            .clicked()
                                        {
                                            clicked_settings = true;
                                        }
                                        if ui
                                            .add_sized(
                                                [third, 36.0],
                                                egui::Button::new(format!(
                                                    "{} Credits",
                                                    theme::ICON_INFO
                                                )),
                                            )
                                            .clicked()
                                        {
                                            clicked_credits = true;
                                        }
                                        if ui
                                            .add_sized(
                                                [third, 36.0],
                                                egui::Button::new(format!(
                                                    "{} Exit",
                                                    theme::ICON_EXIT
                                                )),
                                            )
                                            .clicked()
                                        {
                                            clicked_exit = true;
                                        }
                                    }
                                    #[cfg(target_os = "android")]
                                    {
                                        let half = (card_w - spacing) * 0.5;
                                        if ui
                                            .add_sized(
                                                [half, 36.0],
                                                egui::Button::new(format!(
                                                    "{} Settings",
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
                                                egui::Button::new(format!(
                                                    "{} Credits",
                                                    theme::ICON_INFO
                                                )),
                                            )
                                            .clicked()
                                        {
                                            clicked_credits = true;
                                        }
                                    }
                                },
                            );
                            ui.add_space(24.0);
                        });
                    });

                if clicked_resume {
                    self.ui.mode = AppMode::Editor;
                } else if clicked_new {
                    self.request_new_workspace();
                } else if clicked_open {
                    self.request_load_project(true);
                } else if clicked_manage {
                    self.ui.global_lib_return_mode = AppMode::MainMenu;
                    self.ui.global_lib_status.clear();
                    self.ui.mode = AppMode::GlobalLibraryManager;
                } else if clicked_settings {
                    self.ui.show_settings = true;
                    self.ui.temp_is_fullscreen = self.ui.is_fullscreen;
                    self.ui.temp_resolution_idx = self.ui.resolution_idx;
                    self.ui.temp_ui_scale = self.ui.ui_scale;
                } else if clicked_credits {
                    self.ui.mode = AppMode::Credits;
                }
                #[cfg(not(target_os = "android"))]
                if clicked_exit {
                    self.request_exit_app();
                }
            });
    }

    pub(crate) fn draw_credits(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.screen_rect();
        let is_compact = screen_rect.width() < 760.0;
        let content_w = (screen_rect.width() - 32.0).clamp(260.0, 560.0);

        egui::Area::new(egui::Id::new("credits_area"))
            .fixed_pos(screen_rect.min)
            .default_size(screen_rect.size())
            .fade_in(false)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(screen_rect.width());
                ui.set_height(screen_rect.height());

                ui.painter()
                    .rect_filled(screen_rect, 0.0, theme::BG_CANVAS.egui_with_alpha(0.94));

                egui::ScrollArea::vertical()
                    .id_salt("credits_scroll")
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space((screen_rect.height() * 0.08).max(20.0));

                            ui.heading(
                                egui::RichText::new("Credits")
                                    .size(if is_compact { 34.0 } else { 48.0 })
                                    .color(theme::ACCENT_PRIMARY.egui())
                                    .strong(),
                            );

                            ui.add_space(28.0);
                            let credit = |ui: &mut egui::Ui, title: &str, name: &str| {
                                ui.label(
                                    egui::RichText::new(title)
                                        .size(if is_compact { 16.0 } else { 20.0 })
                                        .color(theme::TEXT_SECONDARY.egui()),
                                );
                                ui.label(
                                    egui::RichText::new(name)
                                        .size(if is_compact { 22.0 } else { 28.0 })
                                        .color(theme::TEXT_PRIMARY.egui())
                                        .strong(),
                                );
                                ui.add_space(16.0);
                            };

                            credit(ui, "Creator & Founder", "Sayan Das");
                            ui.allocate_ui(egui::vec2(content_w, 0.0), |ui| {
                                ui.vertical_centered(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            egui::RichText::new(
                                                "(i am everything, i did everything by myself so i am the founder of the whole thing (for now))",
                                            )
                                            .size(13.5)
                                            .color(theme::TEXT_SECONDARY.egui()),
                                        )
                                        .wrap(),
                                    );
                                });
                            });
                            ui.add_space(24.0);

                            credit(ui, "AI Pair Programming", "Google GenAI");
                            credit(ui, "AI Agent", "Jules");
                            credit(ui, "Code Review", "Qodo");

                            ui.add_space(24.0);

                            if ui
                                .add_sized(
                                    [200.0, 44.0],
                                    egui::Button::new(
                                        egui::RichText::new(format!("{} Back", theme::ICON_BACK))
                                            .size(18.0)
                                            .color(theme::TEXT_PRIMARY.egui()),
                                    ),
                                )
                                .clicked()
                            {
                                self.ui.mode = AppMode::MainMenu;
                            }
                            ui.add_space(24.0);
                        });
                    });
            });
    }

    pub(crate) fn draw_manage_chips(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.screen_rect();
        let card_w = (screen_rect.width() - 32.0).clamp(260.0, 520.0);

        egui::Area::new(egui::Id::new("manage_chips_area"))
            .fixed_pos(screen_rect.min)
            .default_size(screen_rect.size())
            .fade_in(false)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(screen_rect.width());
                ui.set_height(screen_rect.height());

                ui.painter()
                    .rect_filled(screen_rect, 0.0, theme::BG_CANVAS.egui_with_alpha(0.94));

                egui::ScrollArea::vertical()
                    .id_salt("manage_chips_scroll")
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space((screen_rect.height() * 0.08).max(20.0));

                            ui.heading(
                                egui::RichText::new("Manage Saved Chips")
                                    .size(36.0)
                                    .color(theme::ACCENT_PRIMARY.egui())
                                    .strong(),
                            );

                            ui.add_space(24.0);

                            ui.allocate_ui(egui::vec2(card_w, 0.0), |ui| {
                                ui.set_width(card_w);
                                egui::ScrollArea::vertical()
                                    .id_salt("manage_chips_list")
                                    .max_height((screen_rect.height() * 0.5).clamp(160.0, 420.0))
                                    .show(ui, |ui| {
                                        let mut to_delete = None;

                                        for (idx, bp) in self.engine.library.iter().enumerate() {
                                            ui.horizontal(|ui| {
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if ui
                                                            .button(
                                                                egui::RichText::new(
                                                                    theme::ICON_DELETE,
                                                                )
                                                                .color(theme::ACCENT_ERROR.egui()),
                                                            )
                                                            .clicked()
                                                        {
                                                            to_delete = Some(idx);
                                                        }

                                                        ui.with_layout(
                                                            egui::Layout::left_to_right(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                ui.label(
                                                                    egui::RichText::new(&bp.name)
                                                                        .size(18.0)
                                                                        .color(
                                                                            theme::TEXT_PRIMARY
                                                                                .egui(),
                                                                        ),
                                                                );
                                                            },
                                                        );
                                                    },
                                                );
                                            });
                                            ui.add_space(8.0);
                                        }

                                        if let Some(idx) = to_delete {
                                            self.delete_library_chip(idx);
                                        }

                                        if self.engine.library.is_empty() {
                                            ui.label(
                                                egui::RichText::new("No custom chips saved yet.")
                                                    .size(18.0)
                                                    .color(theme::TEXT_SECONDARY.egui()),
                                            );
                                        }
                                    });
                            });

                            ui.add_space(24.0);

                            if ui
                                .add_sized(
                                    [200.0, 44.0],
                                    egui::Button::new(
                                        egui::RichText::new(format!("{} Back", theme::ICON_BACK))
                                            .size(18.0)
                                            .color(theme::TEXT_PRIMARY.egui()),
                                    ),
                                )
                                .clicked()
                            {
                                self.ui.mode = AppMode::MainMenu;
                            }
                            ui.add_space(24.0);
                        });
                    });
            });
    }
}
