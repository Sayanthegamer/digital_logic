use crate::editor::theme;
use crate::engine::ComponentType;

use super::Editor;

impl Editor {
    // Helper to draw the unified properties window
    pub(crate) fn draw_properties_ui(&mut self, ui: &mut egui::Ui) {
        if !self.canvas.inspection_path.is_empty() {
            let exit_clicked = if let Some(bp_idx) =
                self.get_blueprint_idx_for_path(&self.canvas.inspection_path)
                && let Some(blueprint) = self.engine.library.get(bp_idx)
            {
                let prim_gates = self.count_blueprint_primitive_gates(bp_idx);
                ui.heading(format!("{} Inspecting Block", theme::ICON_SETTINGS));
                ui.colored_label(egui::Color32::from_rgb(0, 180, 255), &blueprint.name);
                ui.separator();

                egui::Grid::new("inspection_grid")
                    .num_columns(2)
                    .spacing([10.0, 10.0])
                    .show(ui, |ui| {
                        ui.label("Inputs:");
                        ui.label(format!("{}", blueprint.inputs));
                        ui.end_row();
                        ui.label("Outputs:");
                        ui.label(format!("{}", blueprint.outputs));
                        ui.end_row();
                        ui.label("Internal Blocks:");
                        ui.label(format!("{}", blueprint.components.len()));
                        ui.end_row();
                        ui.label("Primitive NANDs:");
                        ui.label(format!("{prim_gates}"));
                        ui.end_row();
                    });

                ui.add_space(10.0);
                ui.button("← Exit Inspection").clicked()
            } else {
                false
            };
            if exit_clicked {
                self.exit_inspection_step();
            }
        } else {
            // Delete Selected Button (Touch / UI alternative to Delete key)
            if !self.canvas.selected_comp_ids.is_empty()
                || !self.canvas.selected_connections.is_empty()
            {
                if ui
                    .button(format!(
                        "{} Delete Selected",
                        crate::editor::theme::ICON_DELETE
                    ))
                    .clicked()
                {
                    self.push_history_snapshot();
                    self.circuit
                        .components
                        .retain(|c| !self.canvas.selected_comp_ids.contains(&c.id));
                    self.circuit.connections.retain(|c| {
                        !self.canvas.selected_comp_ids.contains(&c.src_comp_id)
                            && !self.canvas.selected_comp_ids.contains(&c.tgt_comp_id)
                            && !self.canvas.selected_connections.contains(c)
                    });
                    self.canvas.selected_comp_ids.clear();
                    self.canvas.selected_connections.clear();
                    self.canvas.selected_comp_id = None;
                    self.compile();
                }
                ui.separator();
            }

            // If a component is selected, allow inspecting & editing properties
            let mut has_selection = false;

            let mut trigger_history = false;
            let mut new_label: Option<String> = None;
            let mut new_period: Option<usize> = None;
            let mut new_bus_width: Option<usize> = None;
            let mut do_inspection = false;

            if let Some(sel_id) = self.canvas.selected_comp_id {
                let comp_clone = self.get_component(sel_id).cloned();

                if let Some(comp) = comp_clone {
                    has_selection = true;
                    ui.heading(format!("{} Component", theme::ICON_SETTINGS));
                    ui.add_space(5.0);

                    egui::CollapsingHeader::new("General")
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::Grid::new("comp_general_grid")
                                .num_columns(2)
                                .spacing([10.0, 10.0])
                                .show(ui, |ui| {
                                    ui.label("Type:");
                                    ui.label(format!("{:?}", comp.comp_type));
                                    ui.end_row();

                                    ui.label("Label:");
                                    let mut label = comp.label.clone();
                                    if ui.text_edit_singleline(&mut label).changed() {
                                        new_label = Some(label);
                                    }
                                    ui.end_row();
                                });
                        });

                    if let ComponentType::Clock = comp.comp_type {
                        ui.add_space(5.0);
                        egui::CollapsingHeader::new("Simulation")
                            .default_open(true)
                            .show(ui, |ui| {
                                egui::Grid::new("comp_sim_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 10.0])
                                    .show(ui, |ui| {
                                        ui.label("Period:");
                                        let mut period = comp.clock_period.unwrap_or(20);
                                        let response = ui.add(
                                            egui::Slider::new(&mut period, 2..=1000).text("ticks"),
                                        );
                                        if response.drag_started() {
                                            trigger_history = true;
                                        }
                                        if response.changed() {
                                            new_period = Some(period);
                                        }
                                        ui.end_row();
                                    });
                            });
                    }

                    if let ComponentType::BusJoiner | ComponentType::BusSplitter = comp.comp_type {
                        ui.add_space(5.0);
                        egui::CollapsingHeader::new("Bus Properties")
                            .default_open(true)
                            .show(ui, |ui| {
                                egui::Grid::new("comp_bus_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 10.0])
                                    .show(ui, |ui| {
                                        ui.label("Width (bits):");
                                        let mut width = comp.bus_width();
                                        let response = ui.add(
                                            egui::Slider::new(&mut width, 2..=64).text("bits"),
                                        );
                                        if response.drag_started() {
                                            trigger_history = true;
                                        }
                                        if response.changed() {
                                            new_bus_width = Some(width);
                                        }
                                        ui.end_row();
                                    });
                            });
                    }

                    let mut pin_probe_req: Option<(usize, String)> = None;
                    let mut swap_pins_req: Option<(usize, bool, usize, usize)> = None;
                    if matches!(
                        comp.comp_type,
                        ComponentType::Input
                            | ComponentType::Output
                            | ComponentType::Clock
                            | ComponentType::Nand
                            | ComponentType::TriStateBuffer
                    ) && ui.button("〰 Pin Signal Probe").clicked()
                    {
                        pin_probe_req = Some((comp.id, comp.label.clone()));
                    }

                    if let ComponentType::SubChip(bp_idx) = comp.comp_type {
                        ui.add_space(5.0);
                        egui::CollapsingHeader::new("Actions")
                            .default_open(true)
                            .show(ui, |ui| {
                                if ui
                                    .button(format!("{} Look Inside", theme::ICON_FOLDER))
                                    .clicked()
                                {
                                    do_inspection = true;
                                }
                                if ui
                                    .button(format!("{} Edit Blueprint", theme::ICON_EDIT))
                                    .clicked()
                                {
                                    self.open_blueprint_tab(bp_idx);
                                }
                            });

                        if let Some(bp) = self.engine.library.get(bp_idx)
                            && (bp.inputs > 1 || bp.outputs > 1)
                        {
                            ui.add_space(4.0);
                            egui::CollapsingHeader::new("IC Pin Order")
                                .default_open(false)
                                .show(ui, |ui| {
                                    if bp.inputs > 1 {
                                        ui.label("Inputs:");
                                        for i in 0..bp.inputs {
                                            let pname = bp
                                                .input_names
                                                .get(i)
                                                .map(|s| s.as_str())
                                                .unwrap_or("IN");
                                            ui.horizontal(|ui| {
                                                ui.label(format!("{i}: {pname}"));
                                                if i > 0 && ui.small_button("↑").clicked() {
                                                    swap_pins_req = Some((bp_idx, true, i, i - 1));
                                                }
                                                if i + 1 < bp.inputs
                                                    && ui.small_button("↓").clicked()
                                                {
                                                    swap_pins_req = Some((bp_idx, true, i, i + 1));
                                                }
                                            });
                                        }
                                    }
                                    if bp.outputs > 1 {
                                        ui.label("Outputs:");
                                        for o in 0..bp.outputs {
                                            let pname = bp
                                                .output_names
                                                .get(o)
                                                .map(|s| s.as_str())
                                                .unwrap_or("OUT");
                                            ui.horizontal(|ui| {
                                                ui.label(format!("{o}: {pname}"));
                                                if o > 0 && ui.small_button("↑").clicked() {
                                                    swap_pins_req = Some((bp_idx, false, o, o - 1));
                                                }
                                                if o + 1 < bp.outputs
                                                    && ui.small_button("↓").clicked()
                                                {
                                                    swap_pins_req = Some((bp_idx, false, o, o + 1));
                                                }
                                            });
                                        }
                                    }
                                });
                        }
                    }

                    if let Some((cid, lbl)) = pin_probe_req {
                        self.pin_signal_probe(cid, 0, lbl);
                    }
                    if let Some((bp_idx, is_in, a, b)) = swap_pins_req {
                        self.swap_blueprint_ports(bp_idx, is_in, a, b);
                    }

                    ui.add_space(5.0);
                    ui.separator();
                }
            }

            if trigger_history {
                self.push_history_snapshot();
            }

            if do_inspection && let Some(sel_id) = self.canvas.selected_comp_id {
                self.enter_inspection_for(sel_id);
            }

            if (new_label.is_some() || new_period.is_some() || new_bus_width.is_some())
                && let Some(sel_id) = self.canvas.selected_comp_id
            {
                let mut size_changed = false;
                if let Some(ref l) = new_label
                    && let Some(c) = self.get_component_mut(sel_id)
                {
                    c.label = l.clone();
                    if matches!(c.comp_type, ComponentType::Input | ComponentType::Output) {
                        c.width = crate::editor::Editor::io_capsule_width(&c.label);
                        size_changed = true;
                    }
                }
                if let Some(p) = new_period {
                    if let Some(c) = self.get_component_mut(sel_id) {
                        c.clock_period = Some(p);
                    }
                    if let Some(active_clk) = self
                        .engine
                        .active_clocks
                        .iter_mut()
                        .find(|ac| ac.visual_id == Some(sel_id))
                    {
                        active_clk.period = p;
                    }
                }
                if let Some(w) = new_bus_width {
                    if let Some(c) = self.get_component_mut(sel_id) {
                        c.bus_width = Some(w);
                        c.width = 50.0;
                        c.height = 40.0 + (w as f32 * 16.0);
                    }
                    size_changed = true;
                }

                if size_changed {
                    let (ins, outs) = if let Some(comp) = self.get_component(sel_id) {
                        self.get_component_ports_count_with_width(
                            comp.comp_type,
                            Some(comp.bus_width()),
                        )
                    } else {
                        (0, 0)
                    };

                    self.circuit.connections.retain(|conn| {
                        let src_ok = if conn.src_comp_id == sel_id {
                            conn.src_port < outs
                        } else {
                            true
                        };
                        let tgt_ok = if conn.tgt_comp_id == sel_id {
                            conn.tgt_port < ins
                        } else {
                            true
                        };
                        src_ok && tgt_ok
                    });
                }

                self.compile();
            }

            let mut delete_annotation_idx = None;
            if let Some(idx) = self.canvas.selected_annotation_idx
                && let Some(ann) = self.circuit.annotations.get_mut(idx)
            {
                has_selection = true;
                egui::CollapsingHeader::new(format!("{} Text Note", theme::ICON_SETTINGS))
                    .default_open(true)
                    .show(ui, |ui| {
                        let response = ui.text_edit_multiline(&mut ann.text);
                        if self.canvas.focus_annotation_text {
                            response.request_focus();
                            self.canvas.focus_annotation_text = false;
                        }
                    });
                ui.add_space(5.0);
                if ui
                    .button(format!("{} Delete Note", crate::editor::theme::ICON_DELETE))
                    .clicked()
                {
                    self.push_history_snapshot();
                    delete_annotation_idx = Some(idx);
                }
                ui.separator();
            }

            if let Some(idx) = delete_annotation_idx {
                self.circuit.annotations.remove(idx);
                self.canvas.selected_annotation_idx = None;
            }

            if !has_selection {
                egui::CollapsingHeader::new("Silicon Telemetry")
                    .default_open(true)
                    .show(ui, |ui| {
                        let gate_count = self.engine.simulator.nodes.len();
                        let wire_count = self.circuit.connections.len();
                        let domains = self.engine.simulator.sleep_domains.len();
                        let ticks = self
                            .engine
                            .latest_snapshot
                            .as_ref()
                            .map(|s| s.sim_tick_counter)
                            .unwrap_or(self.engine.sim_tick_counter as u64);
                        egui::Grid::new("silicon_telemetry_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label("Blocks:");
                                ui.monospace(format!("{}", self.circuit.components.len()));
                                ui.end_row();
                                ui.label("Wires:");
                                ui.monospace(format!("{wire_count}"));
                                ui.end_row();
                                ui.label("Compiled Nodes:");
                                ui.monospace(format!("{gate_count}"));
                                ui.end_row();
                                ui.label("Sleep Domains:");
                                ui.monospace(format!("{domains}"));
                                ui.end_row();
                                ui.label("Sim Ticks:");
                                ui.monospace(format!("{ticks}"));
                                ui.end_row();
                            });
                    });

                ui.add_space(5.0);
                if matches!(
                    self.canvas.editing_target,
                    crate::editor::state::EditingTarget::MainCanvas
                ) {
                    egui::CollapsingHeader::new("Canvas Settings")
                        .default_open(true)
                        .show(ui, |ui| {
                            egui::Grid::new("canvas_settings_grid")
                                .num_columns(2)
                                .spacing([10.0, 10.0])
                                .show(ui, |ui| {
                                    ui.label("Chip Name:");
                                    ui.text_edit_singleline(&mut self.ui.chip_name_input);
                                    ui.end_row();
                                });

                            ui.add_space(5.0);
                            if ui
                                .button(format!("{} Compile Chip", theme::ICON_SAVE))
                                .clicked()
                            {
                                if self.ui.chip_name_input.trim().is_empty() {
                                    self.ui.chip_name_input = "CUSTOM_CHIP".to_string();
                                }
                                if let Some(new_bp) = self.package_current_canvas() {
                                    self.push_history_snapshot();
                                    // Add to global library and sync
                                    self.global_library.ungrouped.push(new_bp);
                                    crate::editor::global_library::save_global_library(
                                        &self.global_library,
                                    );
                                    self.engine.library = self.global_library.to_flat_list();
                                    self.circuit.components.clear();
                                    self.circuit.connections.clear();
                                    self.circuit.annotations.clear();
                                    self.circuit.wire_nudges.clear();
                                    self.circuit.wire_offsets.clear();
                                    self.canvas.selected_comp_id = None;
                                    self.canvas.selected_comp_ids.clear();
                                    self.canvas.selected_connections.clear();
                                    self.compile();
                                }
                            }
                        });
                } else {
                    egui::CollapsingHeader::new("Chip Tab Actions")
                        .default_open(true)
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui
                                    .button(format!("{} Save & Return", theme::ICON_SAVE))
                                    .clicked()
                                {
                                    self.save_and_repack_blueprint();
                                }
                                if ui.button(format!("{} Cancel", theme::ICON_CLOSE)).clicked() {
                                    self.request_cancel_blueprint_tab();
                                }
                            });
                        });
                }

                ui.add_space(5.0);
                egui::CollapsingHeader::new("Actions")
                    .default_open(true)
                    .show(ui, |ui| {
                        if ui
                            .button(format!(
                                "{} Clear Canvas",
                                crate::editor::theme::ICON_DELETE
                            ))
                            .clicked()
                        {
                            self.push_history_snapshot();
                            self.circuit.components.clear();
                            self.circuit.connections.clear();
                            self.circuit.annotations.clear();
                            self.circuit.wire_nudges.clear();
                            self.circuit.wire_offsets.clear();
                            self.canvas.selected_comp_id = None;
                            self.canvas.selected_comp_ids.clear();
                            self.canvas.selected_connections.clear();
                            self.canvas.selected_annotation_idx = None;
                            self.compile();
                        }
                        if ui
                            .button(format!(
                                "{} Recompile Graph",
                                crate::editor::theme::ICON_REFRESH
                            ))
                            .clicked()
                        {
                            self.compile();
                        }
                    });
            }
        }
    }
}
