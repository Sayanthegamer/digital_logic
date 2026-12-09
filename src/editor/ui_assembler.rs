use super::Editor;
use super::theme;
use crate::engine::{ComponentType, IsaDefinition, PeripheralConfig, SimCommand, assemble};

impl Editor {
    pub fn draw_assembler_studio_window(&mut self, ctx: &egui::Context) {
        if !self.ui.show_assembler_studio {
            return;
        }

        let presets = IsaDefinition::builtin_presets();
        let mem_targets: Vec<(usize, String, u8)> = self
            .circuit
            .components
            .iter()
            .filter(|c| matches!(c.comp_type, ComponentType::Rom | ComponentType::Ram))
            .map(|c| {
                let bits = match &c.peripheral_cfg {
                    Some(PeripheralConfig::Rom { data_bits, .. })
                    | Some(PeripheralConfig::Ram { data_bits, .. }) => *data_bits,
                    _ => 8,
                };
                let kind = if c.comp_type == ComponentType::Rom {
                    "ROM"
                } else {
                    "RAM"
                };
                (
                    c.id,
                    format!("{} [{} {}b #{}]", c.label, kind, bits, c.id),
                    bits,
                )
            })
            .collect();

        if let Some(tid) = self.ui.assembler_target_comp_id {
            if !mem_targets.iter().any(|(id, _, _)| *id == tid) {
                self.ui.assembler_target_comp_id = mem_targets.first().map(|(id, _, _)| *id);
            }
        } else {
            self.ui.assembler_target_comp_id = mem_targets.first().map(|(id, _, _)| *id);
        }

        let mut open = self.ui.show_assembler_studio;
        let mut do_assemble = false;
        let mut do_flash = false;
        let mut load_sample = false;
        let mut apply_custom_isa = false;

        egui::Window::new(format!("{} Assembler Studio", theme::ICON_CMD))
            .open(&mut open)
            .resizable(true)
            .default_size([560.0, 440.0])
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(theme::BG_PANEL.egui())
                    .stroke(egui::Stroke::new(1.0_f32, theme::BORDER.egui())),
            )
            .show(ctx, |ui| {
                // Row 1: ISA & Target Memory selection
                ui.horizontal_wrapped(|ui| {
                    ui.label("ISA:");
                    egui::ComboBox::from_id_salt("asm_isa_selector")
                        .selected_text(&self.engine.active_isa.name)
                        .show_ui(ui, |ui| {
                            for (idx, preset) in presets.iter().enumerate() {
                                if ui
                                    .selectable_label(
                                        self.ui.assembler_isa_idx == idx,
                                        &preset.name,
                                    )
                                    .clicked()
                                {
                                    self.ui.assembler_isa_idx = idx;
                                    self.engine.active_isa = preset.clone();
                                    self.ui.assembler_custom_isa_json =
                                        self.engine.active_isa.to_json_pretty();
                                }
                            }
                        });

                    if ui
                        .selectable_label(self.ui.assembler_show_isa_editor, "Custom ISA JSON")
                        .clicked()
                    {
                        self.ui.assembler_show_isa_editor = !self.ui.assembler_show_isa_editor;
                        if self.ui.assembler_custom_isa_json.is_empty() {
                            self.ui.assembler_custom_isa_json =
                                self.engine.active_isa.to_json_pretty();
                        }
                    }

                    ui.separator();
                    ui.label("Target:");
                    if mem_targets.is_empty() {
                        ui.label(
                            egui::RichText::new("No ROM/RAM on canvas")
                                .small()
                                .color(theme::TEXT_SECONDARY.egui()),
                        );
                    } else {
                        let active_label = self
                            .ui
                            .assembler_target_comp_id
                            .and_then(|id| mem_targets.iter().find(|(cid, _, _)| *cid == id))
                            .map(|(_, l, _)| l.as_str())
                            .unwrap_or("Select Memory");
                        egui::ComboBox::from_id_salt("asm_target_mem")
                            .selected_text(active_label)
                            .show_ui(ui, |ui| {
                                for (cid, label, _) in &mem_targets {
                                    ui.selectable_value(
                                        &mut self.ui.assembler_target_comp_id,
                                        Some(*cid),
                                        label,
                                    );
                                }
                            });
                    }
                });

                // Optional Custom ISA JSON Editor
                if self.ui.assembler_show_isa_editor {
                    ui.add_space(4.0);
                    egui::Frame::new()
                        .fill(theme::BG_SURFACE.egui())
                        .corner_radius(6.0)
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    egui::RichText::new(
                                        "Define custom opcodes & word_bits (8/16/32)",
                                    )
                                    .small()
                                    .color(theme::TEXT_SECONDARY.egui()),
                                );
                                if ui.small_button("Apply JSON ISA").clicked() {
                                    apply_custom_isa = true;
                                }
                            });
                            egui::ScrollArea::vertical()
                                .id_salt("asm_isa_json_scroll")
                                .max_height(110.0)
                                .show(ui, |ui| {
                                    ui.add(
                                        egui::TextEdit::multiline(
                                            &mut self.ui.assembler_custom_isa_json,
                                        )
                                        .font(egui::TextStyle::Monospace)
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(5),
                                    );
                                });
                        });
                }

                ui.add_space(6.0);
                // Action Bar
                ui.horizontal(|ui| {
                    if ui.button("Load Sample").clicked() {
                        load_sample = true;
                    }
                    if ui.button("Assemble").clicked() {
                        do_assemble = true;
                    }
                    let can_flash = self.ui.assembler_target_comp_id.is_some();
                    if ui
                        .add_enabled(
                            can_flash,
                            egui::Button::new(
                                egui::RichText::new("Assemble & Flash")
                                    .color(theme::SIGNAL_HIGH.egui()),
                            ),
                        )
                        .clicked()
                    {
                        do_flash = true;
                    }
                    if !self.ui.assembler_status.is_empty() {
                        ui.label(
                            egui::RichText::new(&self.ui.assembler_status)
                                .small()
                                .color(theme::TEXT_SECONDARY.egui()),
                        );
                    }
                });

                ui.add_space(6.0);
                // Monospace Assembly Source Editor
                egui::ScrollArea::vertical()
                    .id_salt("asm_source_scroll")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        ui.add(
                            egui::TextEdit::multiline(&mut self.ui.assembler_source)
                                .font(egui::TextStyle::Monospace)
                                .code_editor()
                                .desired_width(f32::INFINITY)
                                .desired_rows(12),
                        );
                    });

                // Diagnostics or Output Hex Preview
                if !self.ui.assembler_errors.is_empty() {
                    ui.add_space(6.0);
                    egui::Frame::new()
                        .fill(theme::ACCENT_ERROR.egui_with_alpha(0.14))
                        .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT_ERROR.egui()))
                        .corner_radius(6.0)
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            for err in &self.ui.assembler_errors {
                                ui.label(
                                    egui::RichText::new(err)
                                        .monospace()
                                        .small()
                                        .color(theme::ACCENT_ERROR.egui()),
                                );
                            }
                        });
                } else if let Some(ref prog) = self.engine.last_assembled_program {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(format!(
                            "Output: {} words ({}-bit) • {} labels",
                            prog.words.len(),
                            prog.word_bits,
                            prog.symbols.len() / 2
                        ))
                        .small()
                        .color(theme::SIGNAL_HIGH.egui()),
                    );
                    let hex_width = (prog.word_bits as usize / 4).max(2);
                    let preview: String = prog
                        .words
                        .iter()
                        .take(32)
                        .enumerate()
                        .map(|(a, w)| format!("{a:02X}:{w:0hex_width$X}"))
                        .collect::<Vec<_>>()
                        .join("  ");
                    ui.label(
                        egui::RichText::new(preview)
                            .monospace()
                            .small()
                            .color(theme::TEXT_SECONDARY.egui()),
                    );
                }
            });

        self.ui.show_assembler_studio = open;

        if apply_custom_isa {
            match IsaDefinition::from_json(&self.ui.assembler_custom_isa_json) {
                Ok(isa) => {
                    self.ui.assembler_status = format!("Loaded custom ISA '{}'", isa.name);
                    self.ui.assembler_errors.clear();
                    self.engine.active_isa = isa;
                }
                Err(e) => {
                    self.ui.assembler_errors = vec![e];
                }
            }
        }

        if load_sample {
            self.ui.assembler_source = self.engine.active_isa.sample_program().to_string();
            self.ui.assembler_errors.clear();
            self.ui.assembler_status = "Loaded sample program".to_string();
        }

        if do_assemble || do_flash {
            match assemble(&self.ui.assembler_source, &self.engine.active_isa) {
                Ok(prog) => {
                    self.ui.assembler_errors.clear();
                    let word_count = prog.words.len();
                    if do_flash && let Some(target_id) = self.ui.assembler_target_comp_id {
                        self.flash_words_to_peripheral(target_id, &prog.words);
                        self.ui.assembler_status =
                            format!("Flashed {word_count} words to #{target_id}");
                    } else {
                        self.ui.assembler_status = format!("Assembled {word_count} words");
                    }
                    self.engine.last_assembled_program = Some(prog);
                }
                Err(errs) => {
                    self.ui.assembler_errors = errs.into_iter().map(|e| e.to_string()).collect();
                    self.ui.assembler_status = "Assembly failed".to_string();
                }
            }
        }
    }

    pub fn flash_words_to_peripheral(&mut self, comp_id: usize, words: &[u32]) {
        // Persist into ROM initial_data so project saves keep the flashed firmware
        if let Some(comp) = self.circuit.components.iter_mut().find(|c| c.id == comp_id)
            && let Some(PeripheralConfig::Rom {
                addr_bits,
                data_bits,
                data,
            }) = &mut comp.peripheral_cfg
        {
            let cap = 1usize << (*addr_bits as usize);
            let mask = PeripheralConfig::data_mask(*data_bits);
            data.clear();
            data.extend(words.iter().take(cap).map(|w| w & mask));
            self.bump_circuit_revision();
        }

        if let Some(ref worker) = self.engine.worker {
            worker.send(SimCommand::WriteMemory {
                comp_id,
                offset: 0,
                words: words.to_vec(),
            });
        } else {
            self.engine
                .simulator
                .write_peripheral_memory(comp_id, 0, words);
            let _ = self.engine.simulator.propagate_events(100);
        }
    }
}
