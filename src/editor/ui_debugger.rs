use super::Editor;
use super::theme;
use crate::engine::{
    BreakpointCondition, ComponentType, DebuggerState, SimCommand, disassemble_word,
};

impl Editor {
    pub(crate) fn resolve_watchpoint_gates(&self, comp_id: usize) -> Vec<usize> {
        let mut gates = Vec::new();
        if let Some((_ins, outs)) = self.engine.component_ports.get(&comp_id) {
            for out in outs {
                if let crate::engine::OutputSource::DrivenByGate(g) = *out {
                    gates.push(g);
                }
            }
        }
        if gates.is_empty()
            && let Some(&g) = self.engine.visual_to_sim_map.get(&comp_id)
        {
            gates.push(g);
        }
        gates
    }

    pub fn draw_debugger_drawer_contents(&mut self, ui: &mut egui::Ui) {
        let mut sync_breakpoints = false;
        let mut step_once = false;
        let mut step_clock = false;
        let mut step_n: Option<usize> = None;
        let mut run_to_break = false;

        let debug_stop = self
            .engine
            .latest_snapshot
            .as_ref()
            .and_then(|s| s.debug_stop.clone());

        // Top control strip
        ui.horizontal_wrapped(|ui| {
            if ui.small_button("Step Tick").clicked() {
                step_once = true;
            }
            if ui.small_button("Step Clock Edge").clicked() {
                step_clock = true;
            }
            ui.add(
                egui::DragValue::new(&mut self.ui.debugger_step_n_input)
                    .range(1..=100_000)
                    .prefix("N="),
            );
            if ui.small_button("Step N").clicked() {
                step_n = Some(self.ui.debugger_step_n_input.max(1));
            }
            if ui
                .small_button(
                    egui::RichText::new("Run to Breakpoint").color(theme::SIGNAL_HIGH.egui()),
                )
                .clicked()
            {
                run_to_break = true;
            }
            if let Some(ref stop) = debug_stop {
                ui.separator();
                ui.label(
                    egui::RichText::new(&stop.reason)
                        .small()
                        .color(theme::COMP_NAND.egui()),
                );
            }
        });

        ui.add_space(4.0);

        let roms: Vec<(usize, String)> = self
            .circuit
            .components
            .iter()
            .filter(|c| matches!(c.comp_type, ComponentType::Rom | ComponentType::Ram))
            .map(|c| (c.id, format!("{} (#{})", c.label, c.id)))
            .collect();

        ui.columns(3, |cols| {
            // Column 1: Watchpoints
            cols[0].label(
                egui::RichText::new("Watchpoints")
                    .small()
                    .color(theme::TEXT_SECONDARY.egui()),
            );
            if cols[0].small_button("+ Watch Selected").clicked()
                && let Some(&sel_id) = self.canvas.selected_comp_ids.iter().next()
                && let Some(comp) = self.get_component(sel_id).cloned()
            {
                let gates = self.resolve_watchpoint_gates(sel_id);
                if !gates.is_empty() {
                    self.engine.debugger.add_watchpoint(
                        format!("{} (#{})", comp.label, sel_id),
                        sel_id,
                        gates,
                    );
                }
            }

            let states_slice: Vec<u8> = self
                .engine
                .latest_snapshot
                .as_ref()
                .map(|s| s.states.clone())
                .unwrap_or_else(|| self.engine.simulator.nodes.states.clone());

            let mut remove_wp = None;
            egui::ScrollArea::vertical()
                .id_salt("dbg_watch_scroll")
                .max_height(95.0)
                .show(&mut cols[0], |ui| {
                    if self.engine.debugger.watchpoints.is_empty() {
                        ui.label(
                            egui::RichText::new("Select a component & click '+ Watch Selected'")
                                .small()
                                .color(theme::TEXT_SECONDARY.egui()),
                        );
                    }
                    for wp in &self.engine.debugger.watchpoints {
                        let (val, width, unk) =
                            DebuggerState::eval_watchpoint_states(&states_slice, &wp.gates);
                        let hex_w = width.div_ceil(4).max(1);
                        let unk_tag = if unk { "?" } else { "" };
                        ui.horizontal(|ui| {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{}: 0x{:0hex_w$X} ({}) [{}b{}]",
                                    wp.label, val, val, width, unk_tag
                                ))
                                .monospace()
                                .small(),
                            );
                            if ui.small_button(theme::ICON_CLOSE).clicked() {
                                remove_wp = Some(wp.id);
                            }
                        });
                    }
                });
            if let Some(id) = remove_wp {
                self.engine.debugger.remove_watchpoint(id);
            }

            // Column 2: Breakpoints
            cols[1].label(
                egui::RichText::new("Breakpoints")
                    .small()
                    .color(theme::TEXT_SECONDARY.egui()),
            );
            cols[1].horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut self.ui.debugger_bp_addr_input)
                        .hint_text("0x04")
                        .desired_width(52.0)
                        .font(egui::TextStyle::Monospace),
                );
                if ui.small_button("+ ROM/RAM Addr").clicked()
                    && let Some((cid, _)) = roms.first()
                {
                    let raw = self.ui.debugger_bp_addr_input.trim();
                    let parsed = if let Some(h) =
                        raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X"))
                    {
                        usize::from_str_radix(h, 16).ok()
                    } else {
                        raw.parse::<usize>().ok()
                    };
                    if let Some(addr) = parsed {
                        self.engine.debugger.add_breakpoint(
                            format!("Addr 0x{addr:X} (#{cid})"),
                            BreakpointCondition::PeripheralAddress { comp_id: *cid, addr },
                        );
                        sync_breakpoints = true;
                    }
                }
                ui.add(
                    egui::TextEdit::singleline(&mut self.ui.debugger_bp_tick_input)
                        .hint_text("tick")
                        .desired_width(48.0)
                        .font(egui::TextStyle::Monospace),
                );
                if ui.small_button("+ Tick").clicked()
                    && let Ok(t) = self.ui.debugger_bp_tick_input.trim().parse::<u64>()
                {
                    self.engine
                        .debugger
                        .add_breakpoint(format!("Tick {t}"), BreakpointCondition::TickCount(t));
                    sync_breakpoints = true;
                }
            });

            let mut remove_bp = None;
            egui::ScrollArea::vertical()
                .id_salt("dbg_bp_scroll")
                .max_height(95.0)
                .show(&mut cols[1], |ui| {
                    for bp in &mut self.engine.debugger.breakpoints {
                        ui.horizontal(|ui| {
                            if ui.checkbox(&mut bp.enabled, "").changed() {
                                sync_breakpoints = true;
                            }
                            ui.label(
                                egui::RichText::new(format!("{} (hits:{})", bp.label, bp.hit_count))
                                    .monospace()
                                    .small(),
                            );
                            if ui.small_button(theme::ICON_CLOSE).clicked() {
                                remove_bp = Some(bp.id);
                            }
                        });
                    }
                });
            if let Some(id) = remove_bp {
                self.engine.debugger.remove_breakpoint(id);
                sync_breakpoints = true;
            }

            // Column 3: Live PC / Disassembly Trace
            cols[2].label(
                egui::RichText::new("PC & Disassembly")
                    .small()
                    .color(theme::TEXT_SECONDARY.egui()),
            );
            let active_pc: Option<usize> = roms.first().and_then(|(cid, _)| {
                self.engine
                    .latest_snapshot
                    .as_ref()
                    .and_then(|s| s.peripheral_last_addrs.get(cid).copied().flatten())
            });
            egui::ScrollArea::vertical()
                .id_salt("dbg_disasm_scroll")
                .max_height(105.0)
                .show(&mut cols[2], |ui| {
                    if let Some(ref prog) = self.engine.last_assembled_program {
                        for (addr, &word) in prog.words.iter().take(64).enumerate() {
                            let is_pc = active_pc == Some(addr);
                            let line_txt = prog
                                .source_map
                                .get(&addr)
                                .map(|info| info.source_text.clone())
                                .unwrap_or_else(|| disassemble_word(word, &self.engine.active_isa));
                            let marker = if is_pc { theme::ICON_PLAY } else { " " };
                            let col = if is_pc {
                                theme::SIGNAL_HIGH.egui()
                            } else {
                                theme::TEXT_PRIMARY.egui()
                            };
                            ui.label(
                                egui::RichText::new(format!("{marker} {addr:02X}: {line_txt}"))
                                    .monospace()
                                    .small()
                                    .color(col),
                            );
                        }
                    } else {
                        ui.label(
                            egui::RichText::new(
                                "Assemble a program in Assembler Studio to see live PC source mapping.",
                            )
                            .small()
                            .color(theme::TEXT_SECONDARY.egui()),
                        );
                    }
                });
        });

        // Dispatch worker commands
        if sync_breakpoints && let Some(ref worker) = self.engine.worker {
            worker.send(SimCommand::SetBreakpoints(
                self.engine.debugger.breakpoints.clone(),
            ));
        }
        if step_once {
            self.engine.is_playing = false;
            if let Some(ref worker) = self.engine.worker {
                worker.send(SimCommand::StepOnce);
            }
        }
        if step_clock {
            self.engine.is_playing = false;
            if let Some(ref worker) = self.engine.worker {
                worker.send(SimCommand::StepClockEdge);
            }
        }
        if let Some(n) = step_n {
            self.engine.is_playing = false;
            if let Some(ref worker) = self.engine.worker {
                worker.send(SimCommand::StepN(n));
            }
        }
        if run_to_break {
            self.engine.is_playing = false;
            if let Some(ref worker) = self.engine.worker {
                worker.send(SimCommand::SetBreakpoints(
                    self.engine.debugger.breakpoints.clone(),
                ));
                worker.send(SimCommand::RunUntilBreak { max_ticks: 250_000 });
            }
        }
    }
}
