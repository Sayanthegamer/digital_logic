#![allow(clippy::collapsible_if)]
use super::Editor;
use crate::editor::global_library;
use crate::editor::theme;

impl Editor {
    pub(crate) fn draw_global_library_manager(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.screen_rect();
        let is_compact = screen_rect.width() < 760.0;
        let content_w = (screen_rect.width() - 32.0).clamp(260.0, 960.0);
        let card_min_h = if is_compact {
            160.0
        } else {
            (screen_rect.height() * 0.56).clamp(240.0, 480.0)
        };
        let list_max_h = (card_min_h - 90.0).max(110.0);

        let card_frame = egui::Frame::NONE
            .fill(theme::BG_PANEL.egui_with_alpha(0.95))
            .stroke(egui::Stroke::new(1.0, theme::BORDER.egui()))
            .corner_radius(egui::CornerRadius::same(10))
            .inner_margin(egui::Margin::same(14));

        egui::Area::new(egui::Id::new("global_library_area"))
            .fixed_pos(screen_rect.min)
            .default_size(screen_rect.size())
            .fade_in(false)
            .order(egui::Order::Middle)
            .show(ctx, |ui| {
                ui.set_width(screen_rect.width());
                ui.set_height(screen_rect.height());

                // Frosted studio backdrop over the background dot grid
                ui.painter()
                    .rect_filled(screen_rect, 0.0, theme::BG_CANVAS.egui_with_alpha(0.94));

                egui::ScrollArea::vertical()
                    .id_salt("global_lib_page_scroll")
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.add_space(24.0);
                            ui.heading(
                                egui::RichText::new(format!(
                                    "{} Global Chip Vault",
                                    theme::ICON_FOLDER
                                ))
                                .size(if is_compact { 28.0 } else { 36.0 })
                                .color(theme::ACCENT_PRIMARY.egui())
                                .strong(),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                egui::RichText::new(
                                    "Organize reusable blueprints shared across all projects",
                                )
                                .size(if is_compact { 13.0 } else { 15.0 })
                                .color(theme::TEXT_SECONDARY.egui()),
                            );
                            if !self.ui.global_lib_status.is_empty() {
                                ui.add_space(8.0);
                                ui.label(
                                    egui::RichText::new(&self.ui.global_lib_status)
                                        .size(13.0)
                                        .color(theme::SIGNAL_HIGH.egui()),
                                );
                            }
                            ui.add_space(16.0);

                            ui.allocate_ui_with_layout(
                                egui::vec2(content_w, 0.0),
                                egui::Layout::top_down(egui::Align::Min),
                                |ui| {
                                    ui.set_width(content_w);

                                    let draw_folders_card = |this: &mut Self, ui: &mut egui::Ui, width: f32| {
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(width, card_min_h),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                card_frame.show(ui, |ui| {
                                                    ui.set_width((width - 28.0).max(180.0));
                                                    ui.set_min_height(card_min_h - 28.0);
                                                    ui.allocate_ui_with_layout(
                                                        egui::vec2(ui.available_width(), 28.0),
                                                        egui::Layout::right_to_left(egui::Align::Center),
                                                        |ui| {
                                                            if ui
                                                                .button(format!(
                                                                    "{} New Folder",
                                                                    theme::ICON_ADD
                                                                ))
                                                                .clicked()
                                                            {
                                                                let new_idx = this.global_library.folders.len();
                                                                this.global_library.folders.push(
                                                                    global_library::ChipFolder {
                                                                        name: format!(
                                                                            "Folder {}",
                                                                            new_idx + 1
                                                                        ),
                                                                        color: None,
                                                                        chips: Vec::new(),
                                                                    },
                                                                );
                                                                this.ui.global_lib_selected_folder =
                                                                    Some(new_idx);
                                                                global_library::save_global_library(
                                                                    &this.global_library,
                                                                );
                                                            }
                                                            ui.with_layout(
                                                                egui::Layout::left_to_right(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.heading(
                                                                        egui::RichText::new(format!(
                                                                            "{} Folders",
                                                                            theme::ICON_FOLDER
                                                                        ))
                                                                        .size(18.0)
                                                                        .color(
                                                                            theme::TEXT_PRIMARY.egui(),
                                                                        ),
                                                                    );
                                                                },
                                                            );
                                                        },
                                                    );
                                                    ui.add_space(6.0);
                                                    ui.separator();
                                                    ui.add_space(6.0);

                                                    egui::ScrollArea::vertical()
                                                        .id_salt("global_lib_folders")
                                                        .max_height(list_max_h)
                                                        .auto_shrink([false, false])
                                                        .show(ui, |ui| {
                                                            let is_ungrouped_selected =
                                                                this.ui.global_lib_selected_folder.is_none();
                                                            if ui
                                                                .selectable_label(
                                                                    is_ungrouped_selected,
                                                                    egui::RichText::new(format!(
                                                                        "{} Ungrouped ({})",
                                                                        theme::ICON_FOLDER,
                                                                        this.global_library.ungrouped.len()
                                                                    ))
                                                                    .color(theme::TEXT_PRIMARY.egui()),
                                                                )
                                                                .clicked()
                                                            {
                                                                this.ui.global_lib_selected_folder = None;
                                                            }

                                                            ui.add_space(4.0);

                                                            let mut folder_to_delete = None;
                                                            for (fi, folder) in
                                                                this.global_library.folders.iter().enumerate()
                                                            {
                                                                ui.allocate_ui_with_layout(
                                                                    egui::vec2(ui.available_width(), 26.0),
                                                                    egui::Layout::right_to_left(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        if ui
                                                                            .small_button(
                                                                                egui::RichText::new(
                                                                                    theme::ICON_DELETE,
                                                                                )
                                                                                .color(
                                                                                    theme::ACCENT_ERROR
                                                                                        .egui(),
                                                                                ),
                                                                            )
                                                                            .on_hover_text(
                                                                                "Delete folder (chips move to Ungrouped)",
                                                                            )
                                                                            .clicked()
                                                                        {
                                                                            folder_to_delete = Some(fi);
                                                                        }

                                                                        ui.with_layout(
                                                                            egui::Layout::left_to_right(
                                                                                egui::Align::Center,
                                                                            ),
                                                                            |ui| {
                                                                                if let Some(col) =
                                                                                    folder.color
                                                                                {
                                                                                    let c = egui::Color32::from_rgba_unmultiplied(
                                                                                        (col[0] * 255.0) as u8,
                                                                                        (col[1] * 255.0) as u8,
                                                                                        (col[2] * 255.0) as u8,
                                                                                        (col[3] * 255.0) as u8,
                                                                                    );
                                                                                    let (rect, _) = ui.allocate_exact_size(
                                                                                        egui::vec2(12.0, 12.0),
                                                                                        egui::Sense::hover(),
                                                                                    );
                                                                                    ui.painter()
                                                                                        .rect_filled(
                                                                                            rect, 3.0, c,
                                                                                        );
                                                                                }
                                                                                let selected = this
                                                                                    .ui
                                                                                    .global_lib_selected_folder
                                                                                    == Some(fi);
                                                                                if ui
                                                                                    .selectable_label(
                                                                                        selected,
                                                                                        egui::RichText::new(format!(
                                                                                            "{} ({})",
                                                                                            folder.name,
                                                                                            folder.chips.len()
                                                                                        ))
                                                                                        .color(theme::TEXT_PRIMARY.egui()),
                                                                                    )
                                                                                    .clicked()
                                                                                {
                                                                                    this.ui
                                                                                        .global_lib_selected_folder =
                                                                                        Some(fi);
                                                                                }
                                                                            },
                                                                        );
                                                                    },
                                                                );
                                                            }

                                                            if let Some(fi) = folder_to_delete {
                                                                this.delete_global_library_folder(fi);
                                                            }
                                                        });
                                                });
                                            },
                                        );
                                    };

                                    let draw_chips_card = |this: &mut Self, ui: &mut egui::Ui, width: f32| {
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(width, card_min_h),
                                            egui::Layout::top_down(egui::Align::Min),
                                            |ui| {
                                                card_frame.show(ui, |ui| {
                                                    ui.set_width((width - 28.0).max(180.0));
                                                    ui.set_min_height(card_min_h - 28.0);

                                                    let (folder_name, chips_ref_len) =
                                                        match this.ui.global_lib_selected_folder {
                                                            Some(fi)
                                                                if fi < this.global_library.folders.len() =>
                                                            {
                                                                (
                                                                    this.global_library.folders[fi]
                                                                        .name
                                                                        .clone(),
                                                                    this.global_library.folders[fi].chips.len(),
                                                                )
                                                            }
                                                            _ => (
                                                                "Ungrouped".to_string(),
                                                                this.global_library.ungrouped.len(),
                                                            ),
                                                        };

                                                    ui.heading(
                                                        egui::RichText::new(format!(
                                                            "{} — {} chips",
                                                            folder_name, chips_ref_len
                                                        ))
                                                        .size(18.0)
                                                        .color(theme::TEXT_PRIMARY.egui()),
                                                    );
                                                    ui.add_space(6.0);

                                                    if let Some(fi) = this.ui.global_lib_selected_folder
                                                        && fi < this.global_library.folders.len()
                                                    {
                                                        ui.horizontal(|ui| {
                                                            ui.label("Rename:");
                                                            let mut name =
                                                                this.global_library.folders[fi].name.clone();
                                                            if ui
                                                                .add(
                                                                    egui::TextEdit::singleline(&mut name)
                                                                        .desired_width(180.0),
                                                                )
                                                                .changed()
                                                            {
                                                                this.global_library.folders[fi].name = name;
                                                                global_library::save_global_library(
                                                                    &this.global_library,
                                                                );
                                                            }
                                                        });

                                                        ui.horizontal(|ui| {
                                                            ui.label("Folder Color:");
                                                            let mut col = this.global_library.folders[fi]
                                                                .color
                                                                .unwrap_or([0.4, 0.45, 0.85, 1.0]);
                                                            if ui
                                                                .color_edit_button_rgba_unmultiplied(&mut col)
                                                                .changed()
                                                            {
                                                                this.global_library.folders[fi].color =
                                                                    Some(col);
                                                                global_library::save_global_library(
                                                                    &this.global_library,
                                                                );
                                                            }
                                                            if ui.small_button("Reset").clicked() {
                                                                this.global_library.folders[fi].color = None;
                                                                global_library::save_global_library(
                                                                    &this.global_library,
                                                                );
                                                            }
                                                        });

                                                        ui.add_space(6.0);
                                                    }

                                                    ui.separator();
                                                    ui.add_space(6.0);

                                                    egui::ScrollArea::vertical()
                                                        .id_salt("global_lib_chips")
                                                        .max_height(list_max_h)
                                                        .auto_shrink([false, false])
                                                        .show(ui, |ui| {
                                                            let chips: Vec<(String, usize, usize)> = match this
                                                                .ui
                                                                .global_lib_selected_folder
                                                            {
                                                                Some(fi)
                                                                    if fi < this.global_library.folders.len() =>
                                                                {
                                                                    this.global_library.folders[fi]
                                                                        .chips
                                                                        .iter()
                                                                        .map(|bp| {
                                                                            (
                                                                                bp.name.clone(),
                                                                                bp.inputs,
                                                                                bp.outputs,
                                                                            )
                                                                        })
                                                                        .collect()
                                                                }
                                                                _ => this
                                                                    .global_library
                                                                    .ungrouped
                                                                    .iter()
                                                                    .map(|bp| {
                                                                        (bp.name.clone(), bp.inputs, bp.outputs)
                                                                    })
                                                                    .collect(),
                                                            };

                                                            if chips.is_empty() {
                                                                ui.label(
                                                                    egui::RichText::new(
                                                                        "No chips in this group",
                                                                    )
                                                                    .color(theme::TEXT_SECONDARY.egui()),
                                                                );
                                                            }

                                                            let mut chip_to_delete = None;
                                                            let mut chip_to_move = None;

                                                            for (ci, (name, inputs, outputs)) in
                                                                chips.iter().enumerate()
                                                            {
                                                                ui.allocate_ui_with_layout(
                                                                    egui::vec2(ui.available_width(), 28.0),
                                                                    egui::Layout::right_to_left(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        if ui
                                                                            .small_button(
                                                                                egui::RichText::new(
                                                                                    theme::ICON_DELETE,
                                                                                )
                                                                                .color(
                                                                                    theme::ACCENT_ERROR
                                                                                        .egui(),
                                                                                ),
                                                                            )
                                                                            .on_hover_text("Delete chip")
                                                                            .clicked()
                                                                        {
                                                                            chip_to_delete = Some(ci);
                                                                        }

                                                                        egui::ComboBox::from_id_salt(
                                                                            format!("move_chip_{}", ci),
                                                                        )
                                                                        .selected_text("Move to...")
                                                                        .width(105.0)
                                                                        .show_ui(ui, |ui| {
                                                                            if this
                                                                                .ui
                                                                                .global_lib_selected_folder
                                                                                .is_some()
                                                                                && ui
                                                                                    .selectable_label(
                                                                                        false,
                                                                                        "Ungrouped",
                                                                                    )
                                                                                    .clicked()
                                                                            {
                                                                                chip_to_move =
                                                                                    Some((ci, None));
                                                                            }
                                                                            for (fi, folder) in this
                                                                                .global_library
                                                                                .folders
                                                                                .iter()
                                                                                .enumerate()
                                                                            {
                                                                                if this
                                                                                    .ui
                                                                                    .global_lib_selected_folder
                                                                                    != Some(fi)
                                                                                    && ui
                                                                                        .selectable_label(
                                                                                            false,
                                                                                            &folder.name,
                                                                                        )
                                                                                        .clicked()
                                                                                {
                                                                                    chip_to_move = Some((
                                                                                        ci,
                                                                                        Some(fi),
                                                                                    ));
                                                                                }
                                                                            }
                                                                        });

                                                                        ui.with_layout(
                                                                            egui::Layout::left_to_right(
                                                                                egui::Align::Center,
                                                                            ),
                                                                            |ui| {
                                                                                ui.add(
                                                                                    egui::Label::new(
                                                                                        egui::RichText::new(
                                                                                            format!(
                                                                                                "{} {} ({}->{})",
                                                                                                theme::ICON_SETTINGS,
                                                                                                name,
                                                                                                inputs,
                                                                                                outputs
                                                                                            ),
                                                                                        )
                                                                                        .color(
                                                                                            theme::TEXT_PRIMARY
                                                                                                .egui(),
                                                                                        ),
                                                                                    )
                                                                                    .truncate(),
                                                                                );
                                                                            },
                                                                        );
                                                                    },
                                                                );
                                                                ui.add_space(3.0);
                                                            }

                                                            if let Some(ci) = chip_to_delete {
                                                                let flat_idx_opt =
                                                                    match this.ui.global_lib_selected_folder {
                                                                        Some(fi)
                                                                            if fi
                                                                                < this
                                                                                    .global_library
                                                                                    .folders
                                                                                    .len() =>
                                                                        {
                                                                            if ci
                                                                                < this.global_library.folders
                                                                                    [fi]
                                                                                    .chips
                                                                                    .len()
                                                                            {
                                                                                let mut offset = this
                                                                                    .global_library
                                                                                    .ungrouped
                                                                                    .len();
                                                                                for f_idx in 0..fi {
                                                                                    offset += this
                                                                                        .global_library
                                                                                        .folders[f_idx]
                                                                                        .chips
                                                                                        .len();
                                                                                }
                                                                                Some(offset + ci)
                                                                            } else {
                                                                                None
                                                                            }
                                                                        }
                                                                        _ => {
                                                                            if ci
                                                                                < this
                                                                                    .global_library
                                                                                    .ungrouped
                                                                                    .len()
                                                                            {
                                                                                Some(ci)
                                                                            } else {
                                                                                None
                                                                            }
                                                                        }
                                                                    };
                                                                if let Some(flat_idx) = flat_idx_opt {
                                                                    this.delete_library_chip(flat_idx);
                                                                }
                                                            }

                                                            if let Some((ci, target_folder)) = chip_to_move {
                                                                let from_loc = match this
                                                                    .ui
                                                                    .global_lib_selected_folder
                                                                {
                                                                    Some(fi)
                                                                        if fi
                                                                            < this
                                                                                .global_library
                                                                                .folders
                                                                                .len() =>
                                                                    {
                                                                        Some(
                                                                            global_library::ChipLocation::InFolder(
                                                                                fi, ci,
                                                                            ),
                                                                        )
                                                                    }
                                                                    _ => Some(
                                                                        global_library::ChipLocation::Ungrouped(
                                                                            ci,
                                                                        ),
                                                                    ),
                                                                };
                                                                if let Some(from) = from_loc {
                                                                    this.move_global_library_chip(
                                                                        from,
                                                                        target_folder,
                                                                    );
                                                                }
                                                            }
                                                        });
                                                });
                                            },
                                        );
                                    };

                                    if is_compact {
                                        draw_folders_card(self, ui, content_w);
                                        ui.add_space(12.0);
                                        draw_chips_card(self, ui, content_w);
                                    } else {
                                        let gap = 14.0;
                                        let left_w = ((content_w - gap) * 0.36).floor();
                                        let right_w = content_w - gap - left_w;
                                        ui.horizontal_top(|ui| {
                                            draw_folders_card(self, ui, left_w);
                                            ui.add_space(gap);
                                            draw_chips_card(self, ui, right_w);
                                        });
                                    }
                                },
                            );

                            ui.add_space(18.0);

                            // Starter gates helper + centered bottom action bar
                            let btn_row_w = if is_compact { content_w } else { 380.0 };
                            ui.allocate_ui_with_layout(
                                egui::vec2(btn_row_w, 36.0),
                                egui::Layout::top_down(egui::Align::Center),
                                |ui| {
                                    if ui
                                        .add_sized(
                                            [btn_row_w, 34.0],
                                            egui::Button::new(
                                                egui::RichText::new(
                                                    "Import Starter Gates (NAND-built)",
                                                )
                                                .size(14.0)
                                                .color(theme::SIGNAL_HIGH.egui()),
                                            ),
                                        )
                                        .on_hover_text(
                                            "Load AND, OR, XOR, NOT, NOR, and XNOR built from pure NAND gates",
                                        )
                                        .clicked()
                                    {
                                        self.import_starter_gates();
                                    }
                                },
                            );
                            ui.add_space(6.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(btn_row_w, 44.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    #[cfg(not(target_os = "android"))]
                                    {
                                        let half = (btn_row_w - ui.spacing().item_spacing.x) * 0.5;
                                        if ui
                                            .add_sized(
                                                [half, 40.0],
                                                egui::Button::new(
                                                    egui::RichText::new(format!(
                                                        "{} Import from Project",
                                                        theme::ICON_FOLDER
                                                    ))
                                                    .size(15.0)
                                                    .color(theme::TEXT_PRIMARY.egui()),
                                                ),
                                            )
                                            .clicked()
                                        {
                                            self.import_project_to_global_library();
                                        }
                                        if ui
                                            .add_sized(
                                                [half, 40.0],
                                                egui::Button::new(
                                                    egui::RichText::new(format!(
                                                        "{} Back",
                                                        theme::ICON_BACK
                                                    ))
                                                    .size(16.0)
                                                    .color(theme::TEXT_PRIMARY.egui()),
                                                ),
                                            )
                                            .clicked()
                                        {
                                            self.ui.global_lib_status.clear();
                                            self.ui.mode = self.ui.global_lib_return_mode;
                                        }
                                    }
                                    #[cfg(target_os = "android")]
                                    {
                                        if ui
                                            .add_sized(
                                                [btn_row_w, 40.0],
                                                egui::Button::new(
                                                    egui::RichText::new(format!(
                                                        "{} Back",
                                                        theme::ICON_BACK
                                                    ))
                                                    .size(16.0)
                                                    .color(theme::TEXT_PRIMARY.egui()),
                                                ),
                                            )
                                            .clicked()
                                        {
                                            self.ui.global_lib_status.clear();
                                            self.ui.mode = self.ui.global_lib_return_mode;
                                        }
                                    }
                                },
                            );

                            ui.add_space(24.0);
                        });
                    });
            });
    }

    /// Delete a folder from the global library, moving its chips into Ungrouped and preserving selection & SubChip indices.
    pub fn delete_global_library_folder(&mut self, fi: usize) {
        if fi >= self.global_library.folders.len() {
            return;
        }
        let old_total = self.global_library.to_flat_list().len();
        let mut tagged_ungrouped: Vec<usize> = (0..self.global_library.ungrouped.len()).collect();
        let mut offset = self.global_library.ungrouped.len();
        let mut tagged_folders: Vec<Vec<usize>> = Vec::new();
        for folder in &self.global_library.folders {
            let len = folder.chips.len();
            tagged_folders.push((offset..offset + len).collect());
            offset += len;
        }
        let moved_indices = tagged_folders.remove(fi);
        tagged_ungrouped.extend(moved_indices);
        let mut new_flat_order = tagged_ungrouped;
        for tf in tagged_folders {
            new_flat_order.extend(tf);
        }
        let mut map = vec![None; old_total];
        for (new_idx, &old_idx) in new_flat_order.iter().enumerate() {
            map[old_idx] = Some(new_idx);
        }

        let chips = self.global_library.folders[fi].chips.clone();
        self.global_library.ungrouped.extend(chips);
        self.global_library.folders.remove(fi);
        if let Some(sel) = self.ui.global_lib_selected_folder {
            if sel == fi {
                self.ui.global_lib_selected_folder = None;
            } else if sel > fi {
                self.ui.global_lib_selected_folder = Some(sel - 1);
            }
        }
        self.sync_engine_library();
        self.apply_library_index_map(&map);
        global_library::save_global_library(&self.global_library);
        self.compile();
    }

    /// Move a chip in the global library and remap all SubChip flat indices across the editor and blueprints.
    pub fn move_global_library_chip(
        &mut self,
        from: global_library::ChipLocation,
        to_folder: Option<usize>,
    ) {
        let old_total = self.global_library.to_flat_list().len();
        let mut tagged_ungrouped: Vec<usize> = (0..self.global_library.ungrouped.len()).collect();
        let mut offset = self.global_library.ungrouped.len();
        let mut tagged_folders: Vec<Vec<usize>> = Vec::new();
        for folder in &self.global_library.folders {
            let len = folder.chips.len();
            tagged_folders.push((offset..offset + len).collect());
            offset += len;
        }

        let moved_old_idx = match from {
            global_library::ChipLocation::Ungrouped(idx) => {
                if idx < tagged_ungrouped.len() {
                    tagged_ungrouped.remove(idx)
                } else {
                    return;
                }
            }
            global_library::ChipLocation::InFolder(fi, ci) => {
                if fi < tagged_folders.len() && ci < tagged_folders[fi].len() {
                    tagged_folders[fi].remove(ci)
                } else {
                    return;
                }
            }
        };

        match to_folder {
            Some(fi) if fi < tagged_folders.len() => {
                tagged_folders[fi].push(moved_old_idx);
            }
            _ => {
                tagged_ungrouped.push(moved_old_idx);
            }
        }

        let mut new_flat_order = tagged_ungrouped;
        for tf in tagged_folders {
            new_flat_order.extend(tf);
        }

        let mut map = vec![None; old_total];
        for (new_idx, &old_idx) in new_flat_order.iter().enumerate() {
            map[old_idx] = Some(new_idx);
        }

        self.global_library.move_chip(from, to_folder);
        self.sync_engine_library();
        self.apply_library_index_map(&map);
        global_library::save_global_library(&self.global_library);
        self.compile();
    }

    /// Import chips from a project file into the global library.
    #[cfg(not(target_os = "android"))]
    fn import_project_to_global_library(&mut self) {
        use crate::editor::persistence::ProjectFile;

        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Logic Simulator Projects", &["logic", "json"])
            .set_directory(".")
            .pick_file()
        {
            const MAX_FILE_SIZE: u64 = 50 * 1024 * 1024;
            if let Ok(file) = std::fs::File::open(&path) {
                let mut contents = String::new();
                use std::io::Read;
                if file
                    .take(MAX_FILE_SIZE)
                    .read_to_string(&mut contents)
                    .is_ok()
                {
                    if let Ok(project) = serde_json::from_str::<ProjectFile>(&contents)
                        && crate::engine::Simulator::validate_library(&project.library).is_ok()
                    {
                        let old_ungrouped_len = self.global_library.ungrouped.len();
                        let old_total = self.global_library.to_flat_list().len();
                        self.global_library.import_from_project(&project.library);
                        let new_ungrouped_len = self.global_library.ungrouped.len();
                        let added = new_ungrouped_len.saturating_sub(old_ungrouped_len);
                        self.sync_engine_library();
                        if added > 0 && old_total > old_ungrouped_len {
                            let mut map = Vec::with_capacity(old_total);
                            for i in 0..old_total {
                                if i < old_ungrouped_len {
                                    map.push(Some(i));
                                } else {
                                    map.push(Some(i + added));
                                }
                            }
                            self.apply_library_index_map(&map);
                        }
                        global_library::save_global_library(&self.global_library);
                        self.compile();
                        self.ui.global_lib_status = if added > 0 {
                            format!("Imported {added} new chip(s) into Ungrouped.")
                        } else {
                            "All chips from that project are already in the vault.".to_string()
                        };
                    } else {
                        self.ui.global_lib_status =
                            "Failed to import: invalid or incompatible project file.".to_string();
                    }
                } else {
                    self.ui.global_lib_status = "Failed to read selected file.".to_string();
                }
            } else {
                self.ui.global_lib_status = "Failed to open selected file.".to_string();
            }
        }
    }

    /// Sync the engine library from the global library (rebuilds the flat list).
    pub(crate) fn sync_engine_library(&mut self) {
        self.engine.library = self.global_library.to_flat_list();
    }
}
