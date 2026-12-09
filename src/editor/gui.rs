use super::Editor;
use crate::editor::math::Vec2;
use crate::editor::theme;

pub fn apply_editor_style(ctx: &egui::Context) {
    apply_editor_style_with_semibold(ctx, true);
}

fn apply_editor_style_with_semibold(ctx: &egui::Context, use_semibold_heading: bool) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = theme::BG_PANEL.egui();
    style.visuals.window_fill = theme::BG_SURFACE.egui();
    style.visuals.extreme_bg_color = theme::BG_CANVAS.egui();
    style.visuals.faint_bg_color = theme::BG_SURFACE.egui();
    style.visuals.selection.bg_fill = theme::SIGNAL_HIGH.egui_with_alpha(0.24);
    style.visuals.selection.stroke = egui::Stroke::new(1.0, theme::SIGNAL_HIGH.egui());
    style.visuals.widgets.active.bg_fill = theme::SIGNAL_HIGH.egui_with_alpha(0.22);
    style.visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0, theme::SIGNAL_HIGH.egui());
    style.visuals.widgets.active.corner_radius = egui::CornerRadius::same(6);
    style.visuals.widgets.hovered.bg_fill = theme::BORDER.egui();
    style.visuals.widgets.hovered.bg_stroke =
        egui::Stroke::new(1.0, theme::SIGNAL_HIGH.egui_with_alpha(0.5));
    style.visuals.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
    style.visuals.widgets.inactive.bg_fill = theme::BG_SURFACE.egui();
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, theme::BORDER_SUBTLE.egui());
    style.visuals.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
    style.visuals.widgets.noninteractive.bg_fill = theme::BG_PANEL.egui();
    style.visuals.widgets.noninteractive.bg_stroke =
        egui::Stroke::new(1.0, theme::BORDER_SUBTLE.egui());
    style.visuals.widgets.noninteractive.corner_radius = egui::CornerRadius::same(6);
    style.visuals.widgets.open.bg_fill = theme::BG_SURFACE.egui();
    style.visuals.widgets.open.bg_stroke = egui::Stroke::new(1.0, theme::BORDER.egui());
    style.visuals.widgets.open.corner_radius = egui::CornerRadius::same(6);
    style.visuals.window_stroke = egui::Stroke::new(1.0_f32, theme::BORDER.egui());
    style.visuals.window_corner_radius = egui::CornerRadius::same(10);
    style.visuals.menu_corner_radius = egui::CornerRadius::same(10);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    if use_semibold_heading {
        style
            .text_styles
            .insert(egui::TextStyle::Heading, theme::font_semibold(18.0));
    } else {
        style
            .text_styles
            .insert(egui::TextStyle::Heading, egui::FontId::proportional(18.0));
    }
    ctx.set_style(style);
}

pub fn setup_egui_context(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "inter_regular".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/Inter-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "inter_semibold".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/Inter-SemiBold.ttf")).into(),
    );
    fonts.font_data.insert(
        "hack_mono".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/Hack-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "material_icons".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/MaterialIcons-Regular.ttf"))
            .into(),
    );
    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.insert(0, "inter_regular".to_owned());
        prop.push("material_icons".to_owned());
    }
    fonts.families.insert(
        egui::FontFamily::Name("semibold".into()),
        vec![
            "inter_semibold".to_owned(),
            "inter_regular".to_owned(),
            "material_icons".to_owned(),
        ],
    );
    if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        mono.insert(0, "hack_mono".to_owned());
        mono.push("material_icons".to_owned());
    }
    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("logic_sim_fonts_ready"), true));
    apply_editor_style(ctx);
}

impl Editor {
    fn format_sim_speed_label(&self) -> String {
        let tps = self.engine.sim_speed_tps;
        if tps >= 2_500_000.0 {
            "MAX".to_string()
        } else if tps >= 1_000_000.0 {
            format!("{:.1}M/s", tps / 1_000_000.0)
        } else if tps >= 1_000.0 {
            format!("{:.0}k/s", tps / 1_000.0)
        } else {
            format!("{:.0} Hz", tps.max(1.0))
        }
    }

    fn apply_sim_speed_tps(&mut self, tps: f32) {
        let clamped = tps.clamp(1.0, 3_000_000.0);
        self.engine.sim_speed_tps = clamped;
        self.engine.ticks_per_frame = if clamped >= 2_500_000.0 {
            65_536
        } else {
            (clamped / 60.0).round().clamp(1.0, 120_000.0) as usize
        };
    }

    pub fn set_mobile_mode_for_test(&mut self, mobile: bool) {
        self.ui.force_mobile_for_test = Some(mobile);
    }

    pub fn draw_gui(&mut self, ctx: &egui::Context) {
        let is_mobile = self
            .ui
            .force_mobile_for_test
            .unwrap_or_else(|| self.screen_width() < 720.0);

        self.ui.ui_scale = self.ui.ui_scale.clamp(0.5, 3.0);
        if (ctx.pixels_per_point() - self.ui.ui_scale).abs() > 1e-4 {
            ctx.set_pixels_per_point(self.ui.ui_scale);
        }

        let fonts_ready = ctx.data(|d| {
            d.get_temp::<bool>(egui::Id::new("logic_sim_fonts_ready"))
                .unwrap_or(false)
        });
        if !fonts_ready {
            setup_egui_context(ctx);
        }
        let semibold_live = ctx.fonts(|f| {
            f.families()
                .contains(&egui::FontFamily::Name("semibold".into()))
        });
        if !self.ui.style_initialized || self.ui.semibold_heading_bound != semibold_live {
            apply_editor_style_with_semibold(ctx, semibold_live);
            self.ui.style_initialized = true;
            self.ui.semibold_heading_bound = semibold_live;
        }

        use crate::editor::state::AppMode;
        let is_editor = self.ui.mode == AppMode::Editor;

        match self.ui.mode {
            AppMode::MainMenu => {
                self.draw_main_menu(ctx);
            }
            AppMode::Credits => {
                self.draw_credits(ctx);
            }
            AppMode::ManageChips => {
                self.draw_manage_chips(ctx);
            }
            AppMode::GlobalLibraryManager => {
                self.draw_global_library_manager(ctx);
            }
            AppMode::Editor => {}
        }

        if is_editor {
            // Error panel if simulation has oscillated/errored
            if let Some(ref err) = self.engine.propagation_error {
                egui::TopBottomPanel::top("error_panel").show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.colored_label(
                            theme::SIGNAL_CONTENTION.egui(),
                            format!("{} Simulation Error:", theme::ICON_WARNING),
                        );
                        ui.label(err);
                    });
                });
            }

            if is_mobile {
                self.draw_mobile_editor_ui(ctx);
            } else {
                self.draw_desktop_editor_ui(ctx);
            }

            if self.ui.show_debug_suite {
                self.draw_debug_suite(ctx);
            }
            if self.ui.show_hardware_monitor {
                self.draw_hardware_monitor_window(ctx);
            }
            if self.ui.show_assembler_studio {
                self.draw_assembler_studio_window(ctx);
            }
        }

        self.draw_settings_dialog(ctx);
        #[cfg(target_os = "android")]
        self.draw_android_file_dialog(ctx);
        self.draw_context_menu(ctx);
        if self.ui.show_command_palette {
            self.draw_command_palette(ctx);
        }
        self.draw_unsaved_warning_modal(ctx);

        let modal_open = self.ui.pending_unsaved_action.is_some()
            || self.ui.show_settings
            || self.ui.show_command_palette
            || self.ui.show_android_file_dialog.is_some();

        let monitor_capturing = is_editor
            && self.ui.show_hardware_monitor
            && self.ui.monitor_capture_keys
            && self
                .circuit
                .components
                .iter()
                .any(|c| c.comp_type == crate::engine::ComponentType::Keyboard);

        self.ui.egui_wants_pointer = modal_open
            || ctx.wants_pointer_input()
            || ctx.wants_keyboard_input()
            || ctx.is_pointer_over_area();
        self.ui.egui_wants_keyboard = modal_open || ctx.wants_keyboard_input() || monitor_capturing;
    }

    fn draw_debug_suite(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.show_debug_suite;
        egui::Window::new(format!(
            "{} Debug Suite [F6]",
            crate::editor::theme::ICON_SETTINGS
        ))
        .open(&mut open)
        .resizable(true)
        .show(ctx, |ui| {
            ui.heading("Performance Limits");
            let fps = self.ui.fps;
            ui.label(format!("FPS: {}", fps));
            ui.label(format!("Ticks per Frame: {}", self.engine.ticks_per_frame));
            ui.label(format!(
                "Total Gates: {}",
                self.engine.simulator.nodes.len()
            ));
            ui.label(format!(
                "Total Active Clocks: {}",
                self.engine.active_clocks.len()
            ));

            ui.separator();
            ui.heading("Threading");
            let mut single = self.ui.debug_single_thread;
            if ui
                .checkbox(&mut single, "Force Single-Threaded Mode")
                .changed()
            {
                self.ui.debug_single_thread = single;
                self.engine.simulator.set_single_threaded(single);
            }

            ui.separator();
            ui.heading("Culling Visualiser");
            ui.checkbox(
                &mut self.ui.debug_cull_bounds,
                "Show Culling Bounds (Red=Frustum, Green=Drawn, Gray=Culled)",
            );
            ui.label(format!(
                "Components Drawn: {} / {}",
                self.ui.drawn_components,
                self.circuit.components.len()
            ));

            ui.separator();
            ui.heading("Software Limits Test");
            ui.horizontal(|ui| {
                ui.label("Stress Test Recursion Depth:");
                ui.add(
                    egui::DragValue::new(&mut self.ui.stress_test_size)
                        .speed(0.1)
                        .range(1..=8),
                );
            });
            let stress_size = self.ui.stress_test_size;
            let mut req_stress = false;
            let mut req_osc = false;
            ui.horizontal(|ui| {
                if ui.button("Generate Stress Test!").clicked() {
                    req_stress = true;
                }
                if ui.button("Generate Oscillation Crash Test").clicked() {
                    req_osc = true;
                }
            });
            if req_stress {
                self.request_unsaved_guard_or_run(
                    crate::editor::state::PendingUnsavedAction::GenerateStressTest(stress_size),
                );
            }
            if req_osc {
                self.request_unsaved_guard_or_run(
                    crate::editor::state::PendingUnsavedAction::GenerateOscillationTest,
                );
            }

            ui.separator();
            ui.heading("Logging");
            ui.checkbox(
                &mut self.ui.debug_continuous_log,
                "Continuous Logging to debug_suite.log",
            );
            if ui.button("Export Snapshot to Log").clicked() {
                self.export_debug_log();
            }
        });
        self.ui.show_debug_suite = open;

        if self.ui.debug_continuous_log {
            let current_time = self.ui.elapsed_time;
            if current_time - self.ui.last_debug_log_time >= 1.0 {
                self.export_debug_log();
                self.ui.last_debug_log_time = current_time;
            }
        }
    }

    fn export_debug_log(&self) {
        use std::io::Write;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open("debug_suite.log")
        {
            let fps = self.ui.fps;
            let time = self.ui.elapsed_time;
            let _ = writeln!(
                file,
                "[{:.2}s] FPS: {}, Ticks/Frame: {}, Total Gates: {}, Drawn/Total Comps: {}/{}, Threading: {}",
                time,
                fps,
                self.engine.ticks_per_frame,
                self.engine.simulator.nodes.len(),
                self.ui.drawn_components,
                self.circuit.components.len(),
                if self.ui.debug_single_thread {
                    "Single"
                } else {
                    "Multi"
                }
            );
        }
    }

    fn draw_context_menu(&mut self, ctx: &egui::Context) {
        if self.ui.show_context_menu.is_none() {
            return;
        }

        let target = self.ui.show_context_menu.clone().unwrap();
        let mut keep_open = true;

        let sw = self.screen_width();
        let sh = self.screen_height();
        let pos = egui::pos2(
            self.ui.context_menu_pos.0.clamp(8.0, (sw - 250.0).max(8.0)),
            self.ui.context_menu_pos.1.clamp(8.0, (sh - 180.0).max(8.0)),
        );

        egui::Window::new("Context Menu")
            .fixed_pos(pos)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .title_bar(false)
            .resizable(false)
            .auto_sized()
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(egui::Color32::from_rgba_unmultiplied(25, 28, 32, 240)),
            )
            .show(ctx, |ui| {
                match &target {
                    crate::editor::color_coding::ContextMenuTarget::Component(comp_id) => {
                        let comp_id = *comp_id;
                        ui.label(
                            egui::RichText::new(format!("{} Component Color", theme::ICON_EDIT))
                                .strong()
                                .color(theme::TEXT_PRIMARY.egui()),
                        );
                        ui.add_space(4.0);

                        if ui
                            .color_edit_button_rgba_unmultiplied(&mut self.ui.context_menu_color)
                            .changed()
                        {
                            self.circuit
                                .color_overrides
                                .set_component_color(comp_id, Some(self.ui.context_menu_color));
                            self.bump_circuit_revision();
                        }

                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            let presets: &[[f32; 4]] = &[
                                [1.0, 0.55, 0.15, 1.0],
                                [0.00, 0.70, 1.00, 1.0],
                                [0.15, 0.85, 0.40, 1.0],
                                [0.90, 0.22, 0.27, 1.0],
                                [0.40, 0.45, 0.85, 1.0],
                                [0.85, 0.60, 0.90, 1.0],
                                [1.0, 0.85, 0.20, 1.0],
                                [0.95, 0.50, 0.60, 1.0],
                            ];
                            for preset in presets {
                                let c = egui::Color32::from_rgba_unmultiplied(
                                    (preset[0] * 255.0) as u8,
                                    (preset[1] * 255.0) as u8,
                                    (preset[2] * 255.0) as u8,
                                    255,
                                );
                                if ui.add(egui::Button::new("  ").fill(c)).clicked() {
                                    self.ui.context_menu_color = *preset;
                                    self.circuit
                                        .color_overrides
                                        .set_component_color(comp_id, Some(*preset));
                                    self.bump_circuit_revision();
                                }
                            }
                        });

                        ui.add_space(4.0);
                        if ui
                            .button(format!("{} Reset Color", theme::ICON_CLEAR))
                            .clicked()
                        {
                            self.circuit
                                .color_overrides
                                .set_component_color(comp_id, None);
                            self.bump_circuit_revision();
                            keep_open = false;
                        }
                    }
                    crate::editor::color_coding::ContextMenuTarget::Wire(conn) => {
                        let conn = *conn;
                        ui.label(
                            egui::RichText::new(format!("{} Wire Color", theme::ICON_EDIT))
                                .strong()
                                .color(theme::TEXT_PRIMARY.egui()),
                        );
                        ui.add_space(4.0);

                        if ui
                            .color_edit_button_rgba_unmultiplied(&mut self.ui.context_menu_color)
                            .changed()
                        {
                            self.circuit
                                .color_overrides
                                .set_wire_color(&conn, Some(self.ui.context_menu_color));
                            self.bump_circuit_revision();
                        }

                        ui.add_space(4.0);

                        ui.horizontal(|ui| {
                            let presets: &[[f32; 4]] = &[
                                [1.0, 0.55, 0.15, 1.0],
                                [0.00, 0.70, 1.00, 1.0],
                                [0.15, 0.85, 0.40, 1.0],
                                [0.90, 0.22, 0.27, 1.0],
                                [0.40, 0.45, 0.85, 1.0],
                                [0.85, 0.60, 0.90, 1.0],
                                [1.0, 0.85, 0.20, 1.0],
                                [0.95, 0.50, 0.60, 1.0],
                            ];
                            for preset in presets {
                                let c = egui::Color32::from_rgba_unmultiplied(
                                    (preset[0] * 255.0) as u8,
                                    (preset[1] * 255.0) as u8,
                                    (preset[2] * 255.0) as u8,
                                    255,
                                );
                                if ui.add(egui::Button::new("  ").fill(c)).clicked() {
                                    self.ui.context_menu_color = *preset;
                                    self.circuit
                                        .color_overrides
                                        .set_wire_color(&conn, Some(*preset));
                                    self.bump_circuit_revision();
                                }
                            }
                        });

                        ui.add_space(4.0);
                        if ui
                            .button(format!("{} Reset Color", theme::ICON_CLEAR))
                            .clicked()
                        {
                            self.circuit.color_overrides.set_wire_color(&conn, None);
                            self.bump_circuit_revision();
                            keep_open = false;
                        }
                    }
                }

                ui.add_space(4.0);
                if ui.button(format!("{} Close", theme::ICON_CLOSE)).clicked() {
                    keep_open = false;
                }
            });

        if !keep_open {
            self.ui.show_context_menu = None;
        }
    }

    fn draw_mobile_editor_ui(&mut self, ctx: &egui::Context) {
        let sw = self.screen_width();
        let sh = self.screen_height();
        #[cfg(target_os = "android")]
        let default_insets = (36.0_f32, 28.0_f32);
        #[cfg(not(target_os = "android"))]
        let default_insets = (0.0_f32, 0.0_f32);
        let top_inset = if self.ui.safe_area_insets.0 > 0.0 {
            self.ui.safe_area_insets.0
        } else {
            default_insets.0
        };
        let bottom_inset = if self.ui.safe_area_insets.1 > 0.0 {
            self.ui.safe_area_insets.1
        } else {
            default_insets.1
        };

        let glass_frame = egui::Frame::window(&ctx.style())
            .fill(theme::BG_PANEL.egui_with_alpha(0.92))
            .stroke(egui::Stroke::new(1.0, theme::BORDER.egui()))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::symmetric(10, 6));

        // Top safe-area transport header
        let mut req_main_menu = false;
        let mut req_load = false;
        let mut req_save = false;
        egui::Window::new("Mobile Top Bar")
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, top_inset + 6.0))
            .collapsible(false)
            .title_bar(false)
            .resizable(false)
            .frame(glass_frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let menu_label = if self.has_unsaved_changes() {
                        format!("{}•", theme::ICON_HOME)
                    } else {
                        theme::ICON_HOME.to_string()
                    };
                    if ui.button(menu_label).on_hover_text("Main Menu").clicked() {
                        req_main_menu = true;
                    }
                    if !self.canvas.inspection_path.is_empty() && ui.button("← Exit").clicked() {
                        self.exit_inspection_step();
                    }
                    if ui
                        .button(if self.engine.is_playing {
                            format!("{} Pause", theme::ICON_PAUSE)
                        } else {
                            format!("{} Run", theme::ICON_PLAY)
                        })
                        .clicked()
                    {
                        self.engine.is_playing = !self.engine.is_playing;
                    }
                    if ui.button(theme::ICON_STOP).clicked() {
                        if let Some(ref worker) = self.engine.worker {
                            worker.send(crate::engine::worker::SimCommand::StepOnce);
                        } else {
                            let _ = self.engine.simulator.propagate_events(100);
                        }
                    }
                    if ui
                        .button(theme::ICON_REFRESH)
                        .on_hover_text("Reset Simulation to Start")
                        .clicked()
                    {
                        self.reset_simulation();
                    }
                    ui.separator();
                    ui.label(format!("{} G", self.engine.simulator.nodes.len()));
                });
            });

        // Bottom thumb-first action rail above gesture bar safe area
        egui::Window::new("Mobile Bottom Rail")
            .anchor(
                egui::Align2::CENTER_BOTTOM,
                egui::vec2(0.0, -(bottom_inset + 8.0)),
            )
            .collapsible(false)
            .title_bar(false)
            .resizable(false)
            .frame(glass_frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(format!("{} Parts", theme::ICON_ADD)).clicked() {
                        self.ui.show_menu_mobile = !self.ui.show_menu_mobile;
                    }
                    if ui.button(theme::ICON_UNDO).clicked() {
                        self.undo();
                    }
                    if ui.button(theme::ICON_REDO).clicked() {
                        self.redo();
                    }
                    if ui.button(theme::ICON_CLEAR).clicked() {
                        self.canvas.selected_tool = None;
                    }
                });
            });

        let top_clear = top_inset + 48.0;
        let bottom_clear = bottom_inset + 52.0;
        self.ui.canvas_viewport = Some((
            0.0,
            top_clear,
            sw,
            (sh - top_clear - bottom_clear).max(80.0),
        ));

        if self.ui.show_menu_mobile {
            egui::Window::new("Parts & Inspector")
                .anchor(
                    egui::Align2::CENTER_BOTTOM,
                    egui::vec2(0.0, -(bottom_inset + 60.0)),
                )
                .collapsible(false)
                .title_bar(true)
                .resizable(false)
                .default_width((sw - 24.0).clamp(260.0, 360.0))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(sh * 0.7)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                if !self.canvas.inspection_path.is_empty() {
                                    if ui.button("← Exit Inspection").clicked() {
                                        self.exit_inspection_step();
                                    }
                                    ui.separator();
                                }

                                ui.heading("Options");
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .button(format!("{} Main Menu", theme::ICON_HOME))
                                        .clicked()
                                    {
                                        self.ui.show_menu_mobile = false;
                                        req_main_menu = true;
                                    }
                                    if ui.button(format!("{} Save", theme::ICON_SAVE)).clicked() {
                                        self.ui.show_menu_mobile = false;
                                        req_save = true;
                                    }
                                    if ui.button(format!("{} Load", theme::ICON_FOLDER)).clicked() {
                                        self.ui.show_menu_mobile = false;
                                        req_load = true;
                                    }
                                    if ui
                                        .button(format!("{} Settings", theme::ICON_SETTINGS))
                                        .clicked()
                                    {
                                        self.ui.show_settings = !self.ui.show_settings;
                                        if self.ui.show_settings {
                                            self.ui.temp_is_fullscreen = self.ui.is_fullscreen;
                                            self.ui.temp_resolution_idx = self.ui.resolution_idx;
                                            self.ui.temp_ui_scale = self.ui.ui_scale;
                                        }
                                    }
                                });

                                ui.add_space(5.0);
                                if ui
                                    .button(format!("{} Auto Arrange", theme::ICON_REFRESH))
                                    .clicked()
                                {
                                    self.auto_arrange_components();
                                }

                                ui.horizontal(|ui| {
                                    ui.label("Speed:");
                                    if ui
                                        .add(
                                            egui::Slider::new(
                                                &mut self.engine.ticks_per_frame,
                                                1..=120_000,
                                            )
                                            .logarithmic(true)
                                            .show_value(true),
                                        )
                                        .changed()
                                    {
                                        self.engine.sim_speed_tps =
                                            if self.engine.ticks_per_frame <= 1 {
                                                60.0
                                            } else {
                                                ((self.engine.ticks_per_frame as f32) * 60.0)
                                                    .clamp(60.0, 3_000_000.0)
                                            };
                                    }
                                });

                                ui.separator();

                                if self.canvas.inspection_path.is_empty() {
                                    ui.heading("Parts Catalog");
                                    self.draw_catalog_ui(ui);
                                    ui.separator();
                                }

                                self.draw_properties_ui(ui);

                                ui.add_space(10.0);
                                if ui
                                    .button(format!(
                                        "{} Close Menu",
                                        crate::editor::theme::ICON_CLOSE
                                    ))
                                    .clicked()
                                {
                                    self.ui.show_menu_mobile = false;
                                }
                            });
                        });
                });
        }

        if req_main_menu {
            self.request_go_to_main_menu();
        } else if req_load {
            self.request_load_project(true);
        } else if req_save {
            #[cfg(target_os = "android")]
            {
                self.ui.show_android_file_dialog =
                    Some(crate::editor::state::AndroidFileDialogMode::Save);
                self.ui.android_file_dialog_status.clear();
            }
            #[cfg(not(target_os = "android"))]
            {
                let _ = self.save_project();
            }
        }
    }

    fn draw_desktop_editor_ui(&mut self, ctx: &egui::Context) {
        let (screen_w, screen_h) = (self.screen_width(), self.screen_height());

        let panel_frame = egui::Frame::side_top_panel(&ctx.style())
            .fill(theme::BG_PANEL.egui_with_alpha(0.96))
            .stroke(egui::Stroke::new(1.0, theme::BORDER.egui()));

        let has_unsaved = self.has_unsaved_changes();

        // 1. Top Command & Transport Studio Bar (3 Horizontal Zones)
        egui::TopBottomPanel::top("controls_panel")
            .frame(panel_frame.inner_margin(egui::Margin::symmetric(12, 6)))
            .show(ctx, |ui| {
                let mut scroll_by = self.ui.controls_scroll_request.take();

                if ui.ui_contains_pointer() {
                    let scroll_delta = ui.input(|i| i.raw_scroll_delta);
                    if scroll_delta.y != 0.0 {
                        scroll_by = Some(scroll_delta.y * 3.0);
                    }
                }

                let avail_w = ui.available_width();
                let flex_gap = ((avail_w - 1100.0) * 0.5).clamp(8.0, 140.0);

                egui::ScrollArea::horizontal()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if let Some(delta) = scroll_by {
                            ui.scroll_with_delta(egui::vec2(delta, 0.0));
                        }
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;

                            // ── LEFT ZONE: Navigation, Title & Dirty Dot, History, Left Rail ──
                            if ui
                                .button(format!("{} Main Menu", theme::ICON_HOME))
                                .on_hover_text("Return to Main Menu")
                                .clicked()
                            {
                                self.request_go_to_main_menu();
                            }

                            egui::Frame::new()
                                .fill(theme::BG_SURFACE.egui())
                                .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE.egui()))
                                .corner_radius(egui::CornerRadius::same(6))
                                .inner_margin(egui::Margin::symmetric(8, 3))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 5.0;
                                        ui.label(
                                            egui::RichText::new(&self.ui.chip_name_input)
                                                .size(12.5)
                                                .strong()
                                                .color(theme::TEXT_PRIMARY.egui()),
                                        );
                                        if has_unsaved {
                                            let (dot_rect, dot_resp) = ui.allocate_exact_size(
                                                egui::vec2(8.0, 8.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().circle_filled(
                                                dot_rect.center(),
                                                3.5,
                                                theme::COMP_NAND.egui(),
                                            );
                                            dot_resp.on_hover_text("Unsaved changes");
                                        }
                                    });
                                });

                            if ui
                                .button(theme::ICON_UNDO)
                                .on_hover_text("Undo (Ctrl+Z)")
                                .clicked()
                            {
                                self.undo();
                            }
                            if ui
                                .button(theme::ICON_REDO)
                                .on_hover_text("Redo (Ctrl+Y)")
                                .clicked()
                            {
                                self.redo();
                            }
                            if ui
                                .selectable_label(
                                    self.ui.show_left_rail,
                                    format!("{} Parts", theme::ICON_SIDEBAR),
                                )
                                .on_hover_text("Toggle Parts Catalog")
                                .clicked()
                            {
                                self.ui.show_left_rail = !self.ui.show_left_rail;
                            }
                            if self.canvas.selected_tool.is_some()
                                && ui
                                    .button(theme::ICON_CLEAR)
                                    .on_hover_text("Clear Active Tool (Esc)")
                                    .clicked()
                            {
                                self.canvas.selected_tool = None;
                            }
                            if !self.canvas.inspection_path.is_empty()
                                && ui
                                    .button(format!("{} Exit Inspect", theme::ICON_BACK))
                                    .on_hover_text("Step Up Out of SubChip Inspection")
                                    .clicked()
                            {
                                self.exit_inspection_step();
                            }

                            ui.add_space(flex_gap);
                            // ── CENTER ZONE: Primary Simulation Transport Pill ──
                            egui::Frame::new()
                                .fill(theme::BG_SURFACE.egui())
                                .stroke(egui::Stroke::new(1.0, theme::BORDER.egui()))
                                .corner_radius(egui::CornerRadius::same(8))
                                .inner_margin(egui::Margin::symmetric(6, 2))
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let play_btn = if self.engine.is_playing {
                                        egui::Button::new(
                                            egui::RichText::new(format!(
                                                "{} Pause",
                                                theme::ICON_PAUSE
                                            ))
                                            .color(theme::SIGNAL_HIGH.egui()),
                                        )
                                        .fill(theme::SIGNAL_HIGH.egui_with_alpha(0.18))
                                        .stroke(egui::Stroke::new(1.0, theme::SIGNAL_HIGH.egui()))
                                    } else {
                                        egui::Button::new(format!("{} Play", theme::ICON_PLAY))
                                    };
                                    if ui
                                        .add(play_btn)
                                        .on_hover_text("Play / Pause Simulation")
                                        .clicked()
                                    {
                                        self.engine.is_playing = !self.engine.is_playing;
                                    }

                                    if ui
                                        .button(format!("{} Step", theme::ICON_STEP))
                                        .on_hover_text("Advance One Simulation Tick")
                                        .clicked()
                                    {
                                        if let Some(ref worker) = self.engine.worker {
                                            worker
                                                .send(crate::engine::worker::SimCommand::StepOnce);
                                        } else {
                                            let budget_multiplier = 100;
                                            match self
                                                .engine
                                                .simulator
                                                .propagate_events(budget_multiplier)
                                            {
                                                Ok(_) => self.engine.propagation_error = None,
                                                Err(e) => self.engine.propagation_error = Some(e),
                                            }
                                        }
                                    }

                                    if ui
                                        .button(format!("{} Reset", theme::ICON_REFRESH))
                                        .on_hover_text(
                                            "Reset Simulation to Start (t=0: resets counters, displays & RAM; keeps ROM & wiring)",
                                        )
                                        .clicked()
                                    {
                                        self.reset_simulation();
                                    }

                                    let speed_label = format!(
                                        "{} {}",
                                        theme::ICON_SPEED,
                                        self.format_sim_speed_label()
                                    );
                                    ui.menu_button(speed_label, |ui| {
                                        ui.set_min_width(210.0);
                                        ui.label(
                                            egui::RichText::new("Simulation Speed")
                                                .small()
                                                .color(theme::TEXT_SECONDARY.egui()),
                                        );
                                        ui.horizontal_wrapped(|ui| {
                                            for (lbl, tps) in [
                                                ("1 Hz", 1.0f32),
                                                ("10 Hz", 10.0),
                                                ("60 Hz", 60.0),
                                                ("1k/s", 1_000.0),
                                                ("10k/s", 10_000.0),
                                                ("1M/s", 1_000_000.0),
                                                ("MAX", 3_000_000.0),
                                            ] {
                                                let active = (self.engine.sim_speed_tps - tps)
                                                    .abs()
                                                    < tps * 0.15;
                                                if ui.selectable_label(active, lbl).clicked() {
                                                    self.apply_sim_speed_tps(tps);
                                                }
                                            }
                                        });
                                        ui.add_space(4.0);
                                        let mut tps = self.engine.sim_speed_tps;
                                        if ui
                                            .add(
                                                egui::Slider::new(&mut tps, 1.0..=3_000_000.0)
                                                    .logarithmic(true)
                                                    .show_value(false),
                                            )
                                            .changed()
                                        {
                                            self.apply_sim_speed_tps(tps);
                                        }
                                        ui.label(
                                            egui::RichText::new(format!(
                                                "{} ({} t/f)",
                                                self.format_sim_speed_label(),
                                                self.engine.ticks_per_frame
                                            ))
                                            .monospace()
                                            .small()
                                            .color(theme::TEXT_SECONDARY.egui()),
                                        );
                                    });
                                });

                            ui.add_space(flex_gap);

                            // ── RIGHT ZONE: Layout, Drawers, Cmd Palette, File I/O, Inspector ──
                            if ui
                                .button(theme::ICON_ARRANGE)
                                .on_hover_text("Auto-Arrange Components Based on Connections")
                                .clicked()
                            {
                                self.auto_arrange_components();
                            }

                            // RECENTER BUTTON CALCULATION
                            if !self.circuit.components.is_empty() {
                                let (vx, vy, vw, vh) = self
                                    .ui
                                    .canvas_viewport
                                    .unwrap_or((0.0, 0.0, screen_w, screen_h));
                                let view_w = vw.max(50.0);
                                let view_h = vh.max(50.0);
                                let view_min_x = vx;
                                let view_min_y = vy;
                                let view_max_x = vx + view_w;
                                let view_max_y = vy + view_h;

                                let mut any_outside_viewport = false;
                                for comp in &self.circuit.components {
                                    let p1 = (comp.pos * self.canvas.zoom) + self.canvas.pan;
                                    let p2 =
                                        p1 + Vec2::new(comp.width, comp.height) * self.canvas.zoom;

                                    if p1.x < view_min_x
                                        || p2.x > view_max_x
                                        || p1.y < view_min_y
                                        || p2.y > view_max_y
                                    {
                                        any_outside_viewport = true;
                                        break;
                                    }
                                }

                                if any_outside_viewport
                                    && ui
                                        .button(format!(
                                            "{} Recenter",
                                            crate::editor::theme::ICON_RECENTER
                                        ))
                                        .on_hover_text("Focus camera on elements")
                                        .clicked()
                                {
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
                                        let (aw, ah) = self.measure_text_dims(&ann.text, 11.5);
                                        min_x = min_x.min(ann.pos.x - 10.0);
                                        min_y = min_y.min(ann.pos.y - 12.0);
                                        max_x = max_x.max(ann.pos.x + aw.clamp(80.0, 440.0) + 20.0);
                                        max_y = max_y.max(ann.pos.y + ah + 12.0);
                                    }

                                    let padding = 100.0;
                                    let w = (max_x - min_x).max(100.0);
                                    let h = (max_y - min_y).max(100.0);

                                    let zoom_x = view_w / (w + padding * 2.0);
                                    let zoom_y = view_h / (h + padding * 2.0);
                                    self.canvas.zoom = zoom_x.min(zoom_y).clamp(0.01, 5.0);

                                    let center_x = (min_x + max_x) / 2.0;
                                    let center_y = (min_y + max_y) / 2.0;
                                    self.canvas.pan = Vec2::new(
                                        view_min_x + view_w / 2.0,
                                        view_min_y + view_h / 2.0,
                                    ) - Vec2::new(center_x, center_y)
                                        * self.canvas.zoom;
                                    self.canvas.target_pan = None;
                                    self.canvas.target_zoom = None;
                                }
                            }

                            ui.separator();
                            let waves_active = self.ui.show_logic_analyzer
                                && self.ui.bottom_drawer_tab
                                    == crate::editor::state::BottomDrawerTab::Waves;
                            if ui
                                .selectable_label(
                                    waves_active,
                                    format!("{} Waves", theme::ICON_WAVES),
                                )
                                .on_hover_text("Toggle Logic Analyzer Waveform Drawer")
                                .clicked()
                            {
                                if waves_active {
                                    self.ui.show_logic_analyzer = false;
                                } else {
                                    self.ui.bottom_drawer_tab =
                                        crate::editor::state::BottomDrawerTab::Waves;
                                    self.ui.show_logic_analyzer = true;
                                }
                            }
                            let console_active = self.ui.show_logic_analyzer
                                && self.ui.bottom_drawer_tab
                                    == crate::editor::state::BottomDrawerTab::Console;
                            if ui
                                .selectable_label(
                                    console_active,
                                    format!("{} Console", theme::ICON_TERMINAL),
                                )
                                .on_hover_text("Toggle UART Serial Console Drawer")
                                .clicked()
                            {
                                if console_active {
                                    self.ui.show_logic_analyzer = false;
                                } else {
                                    self.ui.bottom_drawer_tab =
                                        crate::editor::state::BottomDrawerTab::Console;
                                    self.ui.show_logic_analyzer = true;
                                }
                            }
                            if ui
                                .selectable_label(
                                    self.ui.show_hardware_monitor,
                                    format!("{} Monitor", theme::ICON_MONITOR),
                                )
                                .on_hover_text(
                                    "Toggle Pop-Out Hardware Monitor (Display & Keyboard)",
                                )
                                .clicked()
                            {
                                self.ui.show_hardware_monitor = !self.ui.show_hardware_monitor;
                            }
                            let dbg_active = self.ui.show_logic_analyzer
                                && self.ui.bottom_drawer_tab
                                    == crate::editor::state::BottomDrawerTab::Debugger;
                            if ui
                                .selectable_label(dbg_active, format!("{} Debug", theme::ICON_STEP))
                                .on_hover_text("Toggle Hardware Debugger Drawer (Watchpoints, Breakpoints, PC)")
                                .clicked()
                            {
                                if dbg_active {
                                    self.ui.show_logic_analyzer = false;
                                } else {
                                    self.ui.bottom_drawer_tab =
                                        crate::editor::state::BottomDrawerTab::Debugger;
                                    self.ui.show_logic_analyzer = true;
                                }
                            }
                            if ui
                                .selectable_label(
                                    self.ui.show_assembler_studio,
                                    format!("{} Asm", theme::ICON_TERMINAL),
                                )
                                .on_hover_text("Toggle Custom ISA Assembler Studio")
                                .clicked()
                            {
                                self.ui.show_assembler_studio = !self.ui.show_assembler_studio;
                            }
                            ui.separator();
                            let turbo_status = self
                                .engine
                                .latest_snapshot
                                .as_ref()
                                .map(|s| s.turbo_status.clone())
                                .unwrap_or_default();
                            let mode_label = match self.engine.execution_mode {
                                crate::engine::ExecutionMode::Standard => {
                                    "Turbo: Off".to_string()
                                }
                                crate::engine::ExecutionMode::TurboFastPath => {
                                    if turbo_status.parity_verified {
                                        format!("Turbo: Fast {}", theme::ICON_CHECK)
                                    } else {
                                        "Turbo: Fast".to_string()
                                    }
                                }
                                crate::engine::ExecutionMode::TurboJit => {
                                    if turbo_status.active_mode
                                        == crate::engine::ExecutionMode::TurboJit
                                        && turbo_status.parity_verified
                                    {
                                        format!("Turbo: JIT {}", theme::ICON_CHECK)
                                    } else if let Some(ref reason) = turbo_status.fallback_reason {
                                        let _ = reason;
                                        "Turbo: JIT (!)".to_string()
                                    } else {
                                        "Turbo: JIT".to_string()
                                    }
                                }
                            };
                            let turbo_tip = if let Some(ref reason) = turbo_status.fallback_reason {
                                format!(
                                    "Simulation Engine ({}) — fallback: {}",
                                    turbo_status.active_mode.label(),
                                    reason
                                )
                            } else {
                                "Select Execution Engine: Pure-NAND, Turbo Fast-Path, or Cranelift Turbo JIT"
                                    .to_string()
                            };
                            egui::ComboBox::from_id_salt("turbo_mode_selector")
                                .width(114.0)
                                .selected_text(mode_label)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut self.engine.execution_mode,
                                        crate::engine::ExecutionMode::Standard,
                                        "Pure-NAND (Reference)",
                                    );
                                    ui.selectable_value(
                                        &mut self.engine.execution_mode,
                                        crate::engine::ExecutionMode::TurboFastPath,
                                        "Turbo Fast-Path",
                                    );
                                    ui.selectable_value(
                                        &mut self.engine.execution_mode,
                                        crate::engine::ExecutionMode::TurboJit,
                                        "Turbo JIT (Cranelift)",
                                    );
                                })
                                .response
                                .on_hover_text(turbo_tip);
                            if ui
                                .button(format!("{} Ctrl+K", theme::ICON_CMD))
                                .on_hover_text("Command Palette (Ctrl+K)")
                                .clicked()
                            {
                                self.ui.show_command_palette = !self.ui.show_command_palette;
                                self.ui.command_palette_query.clear();
                            }

                            ui.separator();
                            let save_btn = if has_unsaved {
                                egui::Button::new(
                                    egui::RichText::new(format!("{}*", theme::ICON_SAVE))
                                        .color(theme::COMP_NAND.egui()),
                                )
                                .stroke(egui::Stroke::new(
                                    1.0,
                                    theme::COMP_NAND.egui_with_alpha(0.65),
                                ))
                            } else {
                                egui::Button::new(theme::ICON_SAVE)
                            };
                            if ui
                                .add(save_btn)
                                .on_hover_text(if has_unsaved {
                                    "Save Project (Unsaved changes — Ctrl+S)"
                                } else {
                                    "Save Project (Ctrl+S)"
                                })
                                .clicked()
                            {
                                #[cfg(target_os = "android")]
                                {
                                    self.ui.show_android_file_dialog =
                                        Some(crate::editor::state::AndroidFileDialogMode::Save);
                                    self.ui.android_file_dialog_status.clear();
                                }
                                #[cfg(not(target_os = "android"))]
                                {
                                    let _ = self.save_project();
                                }
                            }
                            if ui
                                .button(theme::ICON_FOLDER)
                                .on_hover_text("Load Project (Ctrl+L)")
                                .clicked()
                            {
                                self.request_load_project(true);
                            }
                            if ui
                                .button(theme::ICON_IMAGE)
                                .on_hover_text("Export SVG Picture")
                                .clicked()
                            {
                                self.export_to_svg();
                            }
                            if ui
                                .button(theme::ICON_SETTINGS)
                                .on_hover_text("Settings")
                                .clicked()
                            {
                                self.ui.show_settings = !self.ui.show_settings;
                                if self.ui.show_settings {
                                    self.ui.temp_is_fullscreen = self.ui.is_fullscreen;
                                    self.ui.temp_resolution_idx = self.ui.resolution_idx;
                                    self.ui.temp_ui_scale = self.ui.ui_scale;
                                }
                            }
                            ui.separator();
                            if ui
                                .selectable_label(
                                    self.ui.show_right_rail,
                                    format!("{} Inspector", theme::ICON_INSPECTOR),
                                )
                                .on_hover_text("Toggle Properties Inspector")
                                .clicked()
                            {
                                self.ui.show_right_rail = !self.ui.show_right_rail;
                            }
                        });
                    });
            });

        // Optional Document Tabs, Blueprint Actions & Inspection Breadcrumbs Strip
        if self.canvas.open_tabs.len() > 1
            || !self.canvas.inspection_path.is_empty()
            || matches!(
                self.canvas.editing_target,
                crate::editor::state::EditingTarget::LibraryChip(_)
            )
        {
            let mut switch_target = None;
            let mut close_tab_idx = None;
            let mut jump_depth = None;
            let mut requested_repack = false;
            let mut requested_cancel = false;
            egui::TopBottomPanel::top("workspace_tabs_panel")
                .frame(panel_frame.inner_margin(egui::Margin::symmetric(10, 4)))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        let tabs = self.canvas.open_tabs.clone();
                        for tab in tabs {
                            let active = self.canvas.editing_target == tab;
                            match tab {
                                crate::editor::state::EditingTarget::MainCanvas => {
                                    if ui.selectable_label(active, "Main Canvas").clicked() {
                                        switch_target = Some(tab);
                                    }
                                }
                                crate::editor::state::EditingTarget::LibraryChip(bp_idx) => {
                                    let name = self
                                        .engine
                                        .library
                                        .get(bp_idx)
                                        .map(|b| b.name.as_str())
                                        .unwrap_or("Chip");
                                    if ui
                                        .selectable_label(active, format!("Chip: {name}"))
                                        .clicked()
                                    {
                                        switch_target = Some(tab);
                                    }
                                    if ui.small_button("×").clicked() {
                                        close_tab_idx = Some(bp_idx);
                                    }
                                }
                            }
                        }

                        if matches!(
                            self.canvas.editing_target,
                            crate::editor::state::EditingTarget::LibraryChip(_)
                        ) {
                            ui.separator();
                            if ui
                                .button(format!("{} Save & Return", theme::ICON_SAVE))
                                .clicked()
                            {
                                requested_repack = true;
                            }
                            if ui.button(format!("{} Cancel", theme::ICON_CLOSE)).clicked() {
                                requested_cancel = true;
                            }
                        }

                        if !self.canvas.inspection_path.is_empty() {
                            ui.separator();
                            if ui.button("Root").clicked() {
                                jump_depth = Some(0);
                            }
                            for (depth, &comp_id) in self.canvas.inspection_path.iter().enumerate()
                            {
                                ui.label(theme::ICON_CHEVRON_RIGHT);
                                let label = self
                                    .get_component(comp_id)
                                    .map(|c| c.label.clone())
                                    .unwrap_or_else(|| format!("IC#{comp_id}"));
                                if ui.button(label).clicked() {
                                    jump_depth = Some(depth + 1);
                                }
                            }
                        }
                    });
                });
            if requested_repack {
                self.save_and_repack_blueprint();
            } else if requested_cancel {
                self.request_cancel_blueprint_tab();
            } else if let Some(d) = jump_depth {
                self.jump_to_inspection_depth(d);
            } else if let Some(t) = switch_target {
                self.switch_to_tab(t);
            } else if let Some(idx) = close_tab_idx {
                self.close_blueprint_tab(idx);
            }
        }

        // 2. Left Collapsible Toolbox Rail
        if self.ui.show_left_rail && self.canvas.inspection_path.is_empty() {
            egui::SidePanel::left("catalog_panel")
                .frame(panel_frame.inner_margin(10.0))
                .min_width(190.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.draw_catalog_ui(ui);
                    });
                });
        }

        // 3. Right Collapsible Properties Inspector Rail
        if self.ui.show_right_rail {
            egui::SidePanel::right("properties_panel")
                .frame(panel_frame.inner_margin(10.0))
                .min_width(240.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        self.draw_properties_ui(ui);
                    });
                });
        }

        // 4. Collapsible Bottom Logic Analyzer Waveform Drawer
        if self.ui.show_logic_analyzer {
            self.draw_logic_analyzer_drawer(ctx, panel_frame);
        }

        // Cache the actual canvas viewport (remaining area) in logical pixels.
        let r = ctx.available_rect();
        self.ui
            .canvas_viewport
            .replace((r.min.x, r.min.y, r.width(), r.height()));
    }

    fn draw_logic_analyzer_drawer(&mut self, ctx: &egui::Context, panel_frame: egui::Frame) {
        use crate::editor::state::BottomDrawerTab;
        use crate::engine::ComponentType;

        let mut unpin_idx = None;
        let samples = self.recorded_probe_samples();
        let uarts: Vec<(usize, String)> = self
            .circuit
            .components
            .iter()
            .filter(|c| c.comp_type == ComponentType::Uart)
            .map(|c| (c.id, format!("{} (#{})", c.label, c.id)))
            .collect();
        if let Some(id) = self.ui.active_uart_comp_id {
            if !uarts.iter().any(|(uid, _)| *uid == id) {
                self.ui.active_uart_comp_id = uarts.first().map(|(uid, _)| *uid);
            }
        } else {
            self.ui.active_uart_comp_id = uarts.first().map(|(uid, _)| *uid);
        }

        let mut clear_uart_id: Option<usize> = None;

        egui::TopBottomPanel::bottom("logic_analyzer_drawer")
            .frame(panel_frame.inner_margin(egui::Margin::symmetric(12, 8)))
            .resizable(true)
            .default_height(165.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            self.ui.bottom_drawer_tab == BottomDrawerTab::Waves,
                            format!("{} Waves", theme::ICON_WAVES),
                        )
                        .clicked()
                    {
                        self.ui.bottom_drawer_tab = BottomDrawerTab::Waves;
                    }
                    if ui
                        .selectable_label(
                            self.ui.bottom_drawer_tab == BottomDrawerTab::Console,
                            format!("{} Console", theme::ICON_TERMINAL),
                        )
                        .clicked()
                    {
                        self.ui.bottom_drawer_tab = BottomDrawerTab::Console;
                    }
                    if ui
                        .selectable_label(
                            self.ui.bottom_drawer_tab == BottomDrawerTab::Debugger,
                            format!("{} Debugger", theme::ICON_STEP),
                        )
                        .clicked()
                    {
                        self.ui.bottom_drawer_tab = BottomDrawerTab::Debugger;
                    }
                    ui.separator();
                    match self.ui.bottom_drawer_tab {
                        BottomDrawerTab::Waves => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "{} probes • {} samples",
                                    self.engine.pinned_probes.len(),
                                    samples.len()
                                ))
                                .small()
                                .color(theme::TEXT_SECONDARY.egui()),
                            );
                        }
                        BottomDrawerTab::Console => {
                            if let Some(active_id) = self.ui.active_uart_comp_id {
                                if uarts.len() > 1 {
                                    let active_name = uarts
                                        .iter()
                                        .find(|(id, _)| *id == active_id)
                                        .map(|(_, n)| n.as_str())
                                        .unwrap_or("UART");
                                    egui::ComboBox::from_id_salt("uart_selector")
                                        .selected_text(active_name)
                                        .show_ui(ui, |ui| {
                                            for (uid, uname) in &uarts {
                                                ui.selectable_value(
                                                    &mut self.ui.active_uart_comp_id,
                                                    Some(*uid),
                                                    uname,
                                                );
                                            }
                                        });
                                }
                                let log_text = self.read_uart_log(active_id);
                                ui.label(
                                    egui::RichText::new(format!("{} bytes", log_text.len()))
                                        .small()
                                        .color(theme::TEXT_SECONDARY.egui()),
                                );
                                if ui.small_button("Clear").clicked() {
                                    clear_uart_id = Some(active_id);
                                }
                                if ui.small_button("Copy").clicked() {
                                    ctx.copy_text(log_text);
                                }
                            } else {
                                ui.label(
                                    egui::RichText::new("No UART component on canvas")
                                        .small()
                                        .color(theme::TEXT_SECONDARY.egui()),
                                );
                            }
                        }
                        BottomDrawerTab::Debugger => {
                            ui.label(
                                egui::RichText::new(format!(
                                    "Tick {} • {} watchpoints • {} breakpoints",
                                    self.engine.sim_tick_counter,
                                    self.engine.debugger.watchpoints.len(),
                                    self.engine.debugger.breakpoints.len(),
                                ))
                                .small()
                                .color(theme::TEXT_SECONDARY.egui()),
                            );
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(theme::ICON_CLOSE).clicked() {
                            self.ui.show_logic_analyzer = false;
                        }
                    });
                });
                ui.separator();

                match self.ui.bottom_drawer_tab {
                    BottomDrawerTab::Waves => {
                        if self.engine.pinned_probes.is_empty() {
                            ui.label(
                                egui::RichText::new(
                                    "Select an Input/Output/Clock in Inspector and click 'Pin Signal Probe' to capture live waveforms.",
                                )
                                .color(theme::TEXT_SECONDARY.egui()),
                            );
                        } else {
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                for (p_idx, probe) in self.engine.pinned_probes.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        if ui.small_button("×").clicked() {
                                            unpin_idx = Some(p_idx);
                                        }
                                        ui.add_sized(
                                            [84.0, 22.0],
                                            egui::Label::new(
                                                egui::RichText::new(&probe.label)
                                                    .monospace()
                                                    .size(12.0)
                                                    .color(theme::TEXT_PRIMARY.egui()),
                                            ),
                                        );
                                        let wave_w = ui.available_width().max(120.0);
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(wave_w, 22.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter()
                                            .rect_filled(rect, 3.0, theme::BG_CANVAS.egui());
                                        ui.painter().rect_stroke(
                                            rect,
                                            3.0,
                                            egui::Stroke::new(1.0, theme::BORDER_SUBTLE.egui()),
                                            egui::StrokeKind::Middle,
                                        );

                                        if !samples.is_empty() {
                                            let count = samples.len();
                                            let step_x = rect.width() / count as f32;
                                            let y_hi = rect.top() + 4.0;
                                            let y_mid = rect.center().y;
                                            let y_lo = rect.bottom() - 4.0;
                                            let state_y = |s: u8| match s {
                                                0b10 => y_hi,
                                                0b01 => y_lo,
                                                _ => y_mid,
                                            };
                                            for (s_i, (_, vals)) in samples.iter().enumerate() {
                                                let sig = vals.get(p_idx).copied().unwrap_or(0b00);
                                                let col = theme::signal_color_for_state(sig).egui();
                                                let x0 = rect.left() + s_i as f32 * step_x;
                                                let x1 = x0 + step_x;
                                                let y = state_y(sig);
                                                ui.painter().line_segment(
                                                    [egui::pos2(x0, y), egui::pos2(x1, y)],
                                                    egui::Stroke::new(1.8, col),
                                                );
                                                if s_i > 0 {
                                                    let prev_sig = samples[s_i - 1]
                                                        .1
                                                        .get(p_idx)
                                                        .copied()
                                                        .unwrap_or(0b00);
                                                    if prev_sig != sig {
                                                        ui.painter().line_segment(
                                                            [
                                                                egui::pos2(x0, state_y(prev_sig)),
                                                                egui::pos2(x0, y),
                                                            ],
                                                            egui::Stroke::new(1.4, col),
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                    });
                                }
                            });
                        }
                    }
                    BottomDrawerTab::Console => {
                        if let Some(active_id) = self.ui.active_uart_comp_id {
                            let log_text = self.read_uart_log(active_id);
                            let display_text = if log_text.is_empty() {
                                "(UART TX buffer empty — strobe D0..D7 + CLK to print ASCII)"
                                    .to_string()
                            } else {
                                log_text
                            };
                            egui::Frame::NONE
                                .fill(theme::BG_CANVAS.egui())
                                .stroke(egui::Stroke::new(1.0, theme::BORDER_SUBTLE.egui()))
                                .corner_radius(4.0)
                                .inner_margin(egui::Margin::same(8))
                                .show(ui, |ui| {
                                    egui::ScrollArea::vertical()
                                        .id_salt("uart_console_scroll")
                                        .stick_to_bottom(true)
                                        .show(ui, |ui| {
                                            ui.add(
                                                egui::Label::new(
                                                    egui::RichText::new(&display_text)
                                                        .monospace()
                                                        .size(12.5)
                                                        .color(theme::ACCENT_ACTIVE.egui()),
                                                )
                                                .wrap(),
                                            );
                                        });
                                });
                        } else {
                            ui.label(
                                egui::RichText::new(
                                    "Place a UART Console from Peripherals & Memory to capture serial ASCII output.",
                                )
                                .color(theme::TEXT_SECONDARY.egui()),
                            );
                        }
                    }
                    BottomDrawerTab::Debugger => {
                        self.draw_debugger_drawer_contents(ui);
                    }
                }
            });
        if let Some(idx) = unpin_idx {
            self.unpin_signal_probe(idx);
        }
        if let Some(uid) = clear_uart_id {
            self.clear_uart(uid);
        }
    }

    fn draw_hardware_monitor_window(&mut self, ctx: &egui::Context) {
        use crate::engine::{
            ComponentType, KEYBOARD_BIT_A, KEYBOARD_BIT_D, KEYBOARD_BIT_DOWN, KEYBOARD_BIT_ENTER,
            KEYBOARD_BIT_ESC, KEYBOARD_BIT_LEFT, KEYBOARD_BIT_RIGHT, KEYBOARD_BIT_S,
            KEYBOARD_BIT_SHIFT, KEYBOARD_BIT_SPACE, KEYBOARD_BIT_SPARE0, KEYBOARD_BIT_SPARE1,
            KEYBOARD_BIT_SPARE2, KEYBOARD_BIT_SPARE3, KEYBOARD_BIT_UP, KEYBOARD_BIT_W,
        };

        let displays: Vec<(usize, String)> = self
            .circuit
            .components
            .iter()
            .filter(|c| c.comp_type == ComponentType::Display)
            .map(|c| (c.id, format!("{} (#{})", c.label, c.id)))
            .collect();
        let keyboards: Vec<usize> = self
            .circuit
            .components
            .iter()
            .filter(|c| c.comp_type == ComponentType::Keyboard)
            .map(|c| c.id)
            .collect();

        if let Some(active_id) = self.ui.active_monitor_display_id {
            if !displays.iter().any(|(id, _)| *id == active_id) {
                self.ui.active_monitor_display_id = displays.first().map(|(id, _)| *id);
            }
        } else {
            self.ui.active_monitor_display_id = displays.first().map(|(id, _)| *id);
        }

        let mut open = self.ui.show_hardware_monitor;
        let mut clear_disp_id: Option<usize> = None;
        let mut new_kb_mask: Option<u16> = None;

        // Capture live keyboard keys when Monitor is open & capture enabled
        if self.ui.monitor_capture_keys && !keyboards.is_empty() && !ctx.wants_keyboard_input() {
            let mask = ctx.input(|i| {
                let mut m = 0u16;
                if i.key_down(egui::Key::W) {
                    m |= KEYBOARD_BIT_W;
                }
                if i.key_down(egui::Key::A) {
                    m |= KEYBOARD_BIT_A;
                }
                if i.key_down(egui::Key::S) {
                    m |= KEYBOARD_BIT_S;
                }
                if i.key_down(egui::Key::D) {
                    m |= KEYBOARD_BIT_D;
                }
                if i.key_down(egui::Key::ArrowUp) {
                    m |= KEYBOARD_BIT_UP;
                }
                if i.key_down(egui::Key::ArrowDown) {
                    m |= KEYBOARD_BIT_DOWN;
                }
                if i.key_down(egui::Key::ArrowLeft) {
                    m |= KEYBOARD_BIT_LEFT;
                }
                if i.key_down(egui::Key::ArrowRight) {
                    m |= KEYBOARD_BIT_RIGHT;
                }
                if i.key_down(egui::Key::Space) {
                    m |= KEYBOARD_BIT_SPACE;
                }
                if i.key_down(egui::Key::Enter) {
                    m |= KEYBOARD_BIT_ENTER;
                }
                if i.modifiers.shift {
                    m |= KEYBOARD_BIT_SHIFT;
                }
                if i.key_down(egui::Key::Escape) {
                    m |= KEYBOARD_BIT_ESC;
                }
                if i.key_down(egui::Key::Num1) {
                    m |= KEYBOARD_BIT_SPARE0;
                }
                if i.key_down(egui::Key::Num2) {
                    m |= KEYBOARD_BIT_SPARE1;
                }
                if i.key_down(egui::Key::Num3) {
                    m |= KEYBOARD_BIT_SPARE2;
                }
                if i.key_down(egui::Key::Num4) {
                    m |= KEYBOARD_BIT_SPARE3;
                }
                m
            });
            if mask != self.ui.last_keyboard_mask {
                new_kb_mask = Some(mask);
            }
        }

        egui::Window::new(format!("{} Hardware Monitor", theme::ICON_MONITOR))
            .open(&mut open)
            .resizable(true)
            .default_size([360.0, 380.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if displays.len() > 1 {
                        let cur_name = self
                            .ui
                            .active_monitor_display_id
                            .and_then(|aid| displays.iter().find(|(id, _)| *id == aid))
                            .map(|(_, n)| n.as_str())
                            .unwrap_or("Display");
                        egui::ComboBox::from_id_salt("monitor_disp_select")
                            .selected_text(cur_name)
                            .show_ui(ui, |ui| {
                                for (did, dname) in &displays {
                                    ui.selectable_value(
                                        &mut self.ui.active_monitor_display_id,
                                        Some(*did),
                                        dname,
                                    );
                                }
                            });
                    }
                    ui.label("Zoom:");
                    for (z_val, z_lbl) in
                        [(0u8, "Auto"), (1, "1×"), (2, "2×"), (3, "3×"), (4, "4×")]
                    {
                        if ui
                            .selectable_label(self.ui.monitor_zoom == z_val, z_lbl)
                            .clicked()
                        {
                            self.ui.monitor_zoom = z_val;
                        }
                    }
                    if let Some(did) = self.ui.active_monitor_display_id
                        && ui.small_button("Clear").clicked()
                    {
                        clear_disp_id = Some(did);
                    }
                });

                ui.separator();

                if let Some(did) = self.ui.active_monitor_display_id
                    && let Some(frame) = self.read_display_frame(did)
                {
                    let tex_id = self.get_or_update_display_texture(ctx, did, &frame);
                    let avail = ui.available_size();
                    let target_h =
                        (avail.y - if keyboards.is_empty() { 10.0 } else { 52.0 }).max(64.0);
                    let target_size = if self.ui.monitor_zoom == 0 {
                        let scale = (avail.x / frame.width.max(1) as f32)
                            .min(target_h / frame.height.max(1) as f32)
                            .floor()
                            .max(1.0);
                        egui::vec2(frame.width as f32 * scale, frame.height as f32 * scale)
                    } else {
                        let z = self.ui.monitor_zoom as f32;
                        egui::vec2(frame.width as f32 * z, frame.height as f32 * z)
                    };
                    let (rect, _) = ui.allocate_exact_size(target_size, egui::Sense::hover());
                    ui.painter().rect_filled(rect, 3.0, egui::Color32::BLACK);
                    ui.painter().rect_stroke(
                        rect,
                        3.0,
                        egui::Stroke::new(1.0, theme::BORDER.egui()),
                        egui::StrokeKind::Middle,
                    );
                    ui.painter().image(
                        tex_id,
                        rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                } else {
                    ui.label(
                        egui::RichText::new("No Pixel Display component on canvas.")
                            .color(theme::TEXT_SECONDARY.egui()),
                    );
                }

                if !keyboards.is_empty() {
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.checkbox(&mut self.ui.monitor_capture_keys, "Capture Keys");
                        let cur_mask = new_kb_mask.unwrap_or(self.ui.last_keyboard_mask);
                        let key_pills = [
                            ("W", 0),
                            ("A", 1),
                            ("S", 2),
                            ("D", 3),
                            ("↑", 4),
                            ("↓", 5),
                            ("←", 6),
                            ("→", 7),
                            ("SPC", 8),
                            ("ENT", 9),
                            ("SHF", 10),
                            ("ESC", 11),
                        ];
                        for (lbl, bit) in key_pills {
                            let active = (cur_mask >> bit) & 1 != 0;
                            let resp = ui.add(
                                egui::Button::new(
                                    egui::RichText::new(lbl).monospace().size(10.5).color(
                                        if active {
                                            theme::SIGNAL_HIGH.egui()
                                        } else {
                                            theme::TEXT_SECONDARY.egui()
                                        },
                                    ),
                                )
                                .min_size(egui::vec2(26.0, 20.0)),
                            );
                            if resp.is_pointer_button_down_on() {
                                new_kb_mask = Some(cur_mask | (1 << bit));
                            }
                        }
                    });
                }
            });

        self.ui.show_hardware_monitor = open;
        if !open && self.ui.last_keyboard_mask != 0 {
            new_kb_mask = Some(0);
        }

        if let Some(did) = clear_disp_id {
            self.clear_display(did);
        }
        if let Some(mask) = new_kb_mask {
            self.ui.last_keyboard_mask = mask;
            for kb_id in keyboards {
                self.set_keyboard_mask(kb_id, mask);
            }
        }
    }

    fn draw_command_palette(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.show_command_palette;
        let mut exec_id: Option<String> = None;
        let sw = self.screen_width();
        let sh = self.screen_height();
        let size = egui::vec2(
            (sw - 24.0).clamp(240.0, 440.0),
            (sh - 120.0).clamp(180.0, 320.0),
        );
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
        egui::Window::new("Command Palette [Ctrl+K]")
            .open(&mut open)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 72.0))
            .fixed_size(size)
            .show(ctx, |ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.ui.command_palette_query)
                        .hint_text("Type a command, tool, or custom chip name...")
                        .desired_width(f32::INFINITY),
                );
                edit.request_focus();

                let entries = self.command_palette_entries(&self.ui.command_palette_query);
                if ui.input(|i| i.key_pressed(egui::Key::Enter))
                    && let Some(first) = entries.first()
                {
                    exec_id = Some(first.id.clone());
                }

                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for entry in entries {
                        let row = ui.horizontal(|ui| {
                            let resp = ui.selectable_label(false, &entry.title);
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if let Some(sc) = entry.shortcut {
                                        ui.label(
                                            egui::RichText::new(sc)
                                                .small()
                                                .monospace()
                                                .color(theme::SIGNAL_HIGH.egui()),
                                        );
                                    }
                                    ui.label(
                                        egui::RichText::new(&entry.category)
                                            .small()
                                            .color(theme::TEXT_SECONDARY.egui()),
                                    );
                                },
                            );
                            resp
                        });
                        if row.inner.clicked() {
                            exec_id = Some(entry.id);
                        }
                    }
                });
            });
        self.ui.show_command_palette = open;
        if let Some(id) = exec_id {
            self.execute_command_palette_item(&id);
        }
    }

    fn draw_settings_dialog(&mut self, ctx: &egui::Context) {
        if !self.ui.show_settings {
            return;
        }

        let mut show_settings = self.ui.show_settings;
        let mut close_clicked = false;
        let mut apply_clicked = false;
        if self.ui.resolution_revert_timer.is_none()
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            show_settings = false;
        }
        let sw = self.screen_width();
        let sh = self.screen_height();
        let win_w = (sw - 24.0).clamp(260.0, 460.0);
        let max_scroll_h = (sh - 170.0).clamp(180.0, 460.0);

        egui::Window::new(format!("{} Settings", theme::ICON_SETTINGS))
            .open(&mut show_settings)
            .order(egui::Order::Foreground)
            .resizable(false)
            .default_width(win_w)
            .min_width(win_w)
            .max_width(win_w)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                if let Some(timer) = self.ui.resolution_revert_timer {
                    ui.heading("Confirm Display Change");
                    ui.add_space(10.0);
                    ui.label(format!("Reverting in {:.1}s...", timer));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button("Keep Changes").clicked() {
                            self.ui.resolution_revert_timer = None;
                            self.save_current_settings();
                        }
                        if ui.button("Revert Now").clicked() {
                            self.ui.resolution_revert_timer = Some(0.0);
                        }
                    });
                    return;
                }

                egui::ScrollArea::vertical()
                    .id_salt("settings_dialog_scroll")
                    .max_height(max_scroll_h)
                    .show(ui, |ui| {
                        let mut instant_changed = false;

                        ui.heading(
                            egui::RichText::new("Display")
                                .size(15.0)
                                .color(theme::ACCENT_PRIMARY.egui()),
                        );
                        ui.add_space(4.0);

                        #[cfg(not(target_os = "android"))]
                        {
                            let mut temp_fs = self.ui.temp_is_fullscreen;
                            ui.checkbox(&mut temp_fs, "Fullscreen");
                            self.ui.temp_is_fullscreen = temp_fs;

                            let resolutions = &[
                                (800, 600, "800 x 600"),
                                (1024, 768, "1024 x 768"),
                                (1280, 720, "1280 x 720 (Default)"),
                                (1600, 900, "1600 x 900"),
                                (1920, 1080, "1920 x 1080"),
                            ];
                            let mut temp_res =
                                self.ui.temp_resolution_idx.min(resolutions.len() - 1);
                            ui.horizontal(|ui| {
                                ui.label("Resolution:");
                                ui.add_enabled_ui(!self.ui.temp_is_fullscreen, |ui| {
                                    egui::ComboBox::from_id_salt("settings_resolution_combo")
                                        .selected_text(resolutions[temp_res].2)
                                        .show_ui(ui, |ui| {
                                            for (idx, r) in resolutions.iter().enumerate() {
                                                ui.selectable_value(&mut temp_res, idx, r.2);
                                            }
                                        });
                                });
                            });
                            self.ui.temp_resolution_idx = temp_res;
                        }

                        let mut temp_scale = self.ui.temp_ui_scale.clamp(0.6, 2.5);
                        ui.horizontal(|ui| {
                            ui.label("UI Scale:");
                            ui.add(egui::Slider::new(&mut temp_scale, 0.6..=2.5).step_by(0.05));
                            if ui.small_button("1.0x").clicked() {
                                temp_scale = 1.0;
                            }
                        });
                        self.ui.temp_ui_scale = temp_scale;

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(4.0);

                        ui.heading(
                            egui::RichText::new("Canvas & Routing")
                                .size(15.0)
                                .color(theme::ACCENT_PRIMARY.egui()),
                        );
                        ui.add_space(4.0);
                        if win_w >= 400.0 {
                            egui::Grid::new("settings_canvas_grid")
                                .num_columns(2)
                                .spacing([16.0, 6.0])
                                .show(ui, |ui| {
                                    instant_changed |= ui
                                        .checkbox(&mut self.ui.show_grid, "Show Background Grid")
                                        .changed();
                                    instant_changed |= ui
                                        .checkbox(&mut self.ui.snap_to_grid, "Snap to Grid (20px)")
                                        .changed();
                                    ui.end_row();
                                    instant_changed |= ui
                                        .checkbox(&mut self.ui.show_minimap, "Show Minimap")
                                        .changed();
                                    if ui
                                        .checkbox(
                                            &mut self.ui.show_wire_bridges,
                                            "Wire Jump Bridges",
                                        )
                                        .changed()
                                    {
                                        self.canvas.bump_topology_epoch();
                                        instant_changed = true;
                                    }
                                    ui.end_row();
                                    instant_changed |= ui
                                        .checkbox(&mut self.ui.smooth_camera, "Camera Smoothing")
                                        .changed();
                                    instant_changed |= ui
                                        .checkbox(&mut self.ui.show_left_rail, "Show Parts Toolbox")
                                        .changed();
                                    ui.end_row();
                                    instant_changed |= ui
                                        .checkbox(&mut self.ui.show_right_rail, "Show Inspector")
                                        .changed();
                                    ui.end_row();
                                });
                        } else {
                            instant_changed |= ui
                                .checkbox(&mut self.ui.show_grid, "Show Background Grid")
                                .changed();
                            instant_changed |= ui
                                .checkbox(&mut self.ui.snap_to_grid, "Snap to Grid (20px)")
                                .changed();
                            instant_changed |= ui
                                .checkbox(&mut self.ui.show_minimap, "Show Minimap")
                                .changed();
                            if ui
                                .checkbox(&mut self.ui.show_wire_bridges, "Wire Jump Bridges")
                                .changed()
                            {
                                self.canvas.bump_topology_epoch();
                                instant_changed = true;
                            }
                            instant_changed |= ui
                                .checkbox(&mut self.ui.smooth_camera, "Camera Smoothing")
                                .changed();
                            instant_changed |= ui
                                .checkbox(&mut self.ui.show_left_rail, "Show Parts Toolbox")
                                .changed();
                            instant_changed |= ui
                                .checkbox(&mut self.ui.show_right_rail, "Show Inspector")
                                .changed();
                        }

                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(4.0);

                        ui.heading(
                            egui::RichText::new("Simulation")
                                .size(15.0)
                                .color(theme::ACCENT_PRIMARY.egui()),
                        );
                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            ui.label("Ticks / Frame:");
                            if ui
                                .add(
                                    egui::Slider::new(
                                        &mut self.engine.ticks_per_frame,
                                        1..=120_000,
                                    )
                                    .logarithmic(true),
                                )
                                .changed()
                            {
                                self.engine.sim_speed_tps = if self.engine.ticks_per_frame <= 1 {
                                    60.0
                                } else {
                                    ((self.engine.ticks_per_frame as f32) * 60.0)
                                        .clamp(60.0, 7_200_000.0)
                                };
                                instant_changed = true;
                            }
                        });
                        if ui
                            .checkbox(
                                &mut self.ui.debug_single_thread,
                                "Force Single-Threaded Solver",
                            )
                            .changed()
                        {
                            self.engine
                                .simulator
                                .set_single_threaded(self.ui.debug_single_thread);
                            instant_changed = true;
                        }

                        if instant_changed {
                            self.save_current_settings();
                        }
                    });

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);
                let has_pending_display = self.ui.temp_is_fullscreen != self.ui.is_fullscreen
                    || self.ui.temp_resolution_idx != self.ui.resolution_idx
                    || (self.ui.temp_ui_scale - self.ui.ui_scale).abs() > 1e-4;
                ui.horizontal(|ui| {
                    let apply_btn = if has_pending_display {
                        egui::Button::new(
                            egui::RichText::new("Apply Changes").color(theme::TEXT_PRIMARY.egui()),
                        )
                        .fill(theme::ACCENT_ACTIVE.egui_with_alpha(0.28))
                        .stroke(egui::Stroke::new(1.0, theme::ACCENT_ACTIVE.egui()))
                    } else {
                        egui::Button::new("Apply Changes")
                    };
                    if ui.add(apply_btn).clicked() {
                        apply_clicked = true;
                    }
                    if ui.button("Reset Defaults").clicked() {
                        self.reset_settings_to_defaults();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Close").clicked() {
                            close_clicked = true;
                        }
                    });
                });
            });
        if apply_clicked {
            #[cfg(not(target_os = "android"))]
            {
                let resolutions = &[
                    (800, 600),
                    (1024, 768),
                    (1280, 720),
                    (1600, 900),
                    (1920, 1080),
                ];
                self.ui.prev_is_fullscreen = self.ui.is_fullscreen;
                self.ui.prev_resolution_idx = self.ui.resolution_idx;

                let clamped_res = self.ui.temp_resolution_idx.min(resolutions.len() - 1);
                let size_changed = clamped_res != self.ui.resolution_idx
                    || self.ui.temp_is_fullscreen != self.ui.is_fullscreen;

                self.ui.is_fullscreen = self.ui.temp_is_fullscreen;
                self.ui.resolution_idx = clamped_res;

                if size_changed {
                    self.ui
                        .pending_viewport_commands
                        .push(egui::ViewportCommand::Fullscreen(self.ui.is_fullscreen));
                    if !self.ui.is_fullscreen {
                        let r = resolutions[self.ui.resolution_idx];
                        self.ui
                            .pending_viewport_commands
                            .push(egui::ViewportCommand::InnerSize(egui::vec2(
                                r.0 as f32, r.1 as f32,
                            )));
                    }
                    self.ui.resolution_revert_timer = Some(10.0);
                }
            }
            self.ui.ui_scale = self.ui.temp_ui_scale.clamp(0.6, 2.5);
            self.save_current_settings();
        }
        if close_clicked {
            show_settings = false;
        }
        self.ui.show_settings = show_settings;
    }

    #[cfg(target_os = "android")]
    fn draw_android_file_dialog(&mut self, ctx: &egui::Context) {
        if let Some(mode) = self.ui.show_android_file_dialog {
            let mut open = true;
            let title = match mode {
                crate::editor::state::AndroidFileDialogMode::Save => "Save Project",
                crate::editor::state::AndroidFileDialogMode::Load => "Load Project",
            };

            egui::Window::new(title)
                .open(&mut open)
                .order(egui::Order::Foreground)
                .resizable(true)
                .default_width((self.screen_width() - 24.0).clamp(240.0, 340.0))
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    if !self.ui.android_file_dialog_status.is_empty() {
                        ui.colored_label(
                            egui::Color32::LIGHT_GREEN,
                            &self.ui.android_file_dialog_status,
                        );
                        ui.add_space(5.0);
                    }

                    let dir_res = super::persistence::get_android_external_files_dir()
                        .or_else(|_| super::persistence::get_android_internal_files_dir());

                    let mut files = Vec::new();
                    if let Ok(dir) = dir_res {
                        if let Ok(entries) = std::fs::read_dir(dir) {
                            for entry in entries.flatten() {
                                if let Ok(metadata) = entry.metadata() {
                                    if metadata.is_file() {
                                        let name = entry.file_name().to_string_lossy().into_owned();
                                        if name.ends_with(".logic") || name.ends_with(".json") {
                                            files.push(name);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    files.sort();

                    if mode == crate::editor::state::AndroidFileDialogMode::Save {
                        ui.horizontal(|ui| {
                            ui.label("Name:");
                            ui.text_edit_singleline(&mut self.ui.android_file_dialog_input);
                        });

                        ui.add_space(10.0);
                        if ui.button("Save File").clicked() {
                            let mut filename =
                                self.ui.android_file_dialog_input.trim().to_string();
                            if filename.is_empty() {
                                filename = "project_save.logic".to_string();
                            }
                            if !filename.ends_with(".logic") && !filename.ends_with(".json") {
                                filename.push_str(".logic");
                            }

                            if let Ok(dir) = super::persistence::get_android_external_files_dir()
                                .or_else(|_| super::persistence::get_android_internal_files_dir())
                            {
                                let mut path = dir;
                                path.push(&filename);
                                if let Err(err) = self.save_to_path(path) {
                                    self.ui.android_file_dialog_status =
                                        format!("Save failed: {err}");
                                } else {
                                    self.ui.android_file_dialog_status =
                                        format!("Saved as {filename}");
                                    if let Some(pending) = self.ui.android_pending_after_save.take() {
                                        self.ui.show_android_file_dialog = None;
                                        self.execute_workspace_action(pending);
                                    }
                                }
                            } else {
                                self.ui.android_file_dialog_status =
                                    "Failed to resolve save directory".to_string();
                            }
                        }
                    }

                    ui.add_space(10.0);
                    ui.separator();
                    ui.label("Existing Files (Click to select/load):");

                    egui::ScrollArea::vertical().max_height(200.0).show(ui, |ui| {
                        if files.is_empty() {
                            ui.label("(No projects found)");
                        } else {
                            for file in files {
                                let selected = self.ui.android_file_dialog_input == file;
                                if ui.selectable_label(selected, &file).clicked() {
                                    self.ui.android_file_dialog_input = file.clone();
                                    if mode == crate::editor::state::AndroidFileDialogMode::Load {
                                        if let Ok(dir) =
                                            super::persistence::get_android_external_files_dir()
                                                .or_else(|_| {
                                                    super::persistence::get_android_internal_files_dir()
                                                })
                                        {
                                            let mut path = dir;
                                            path.push(&file);
                                            if self.load_from_path(&path) {
                                                self.ui.android_file_dialog_status =
                                                    format!("Loaded {file}");
                                                self.ui.mode =
                                                    crate::editor::state::AppMode::Editor;
                                                self.ui.show_android_file_dialog = None;
                                            } else {
                                                self.ui.android_file_dialog_status =
                                                    format!("Failed to load {file}");
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    });
                });

            if !open {
                self.ui.show_android_file_dialog = None;
                self.ui.android_pending_after_save = None;
            }
        }
    }

    fn draw_unsaved_warning_modal(&mut self, ctx: &egui::Context) {
        let Some(action) = self.ui.pending_unsaved_action else {
            return;
        };

        let screen_rect = ctx.screen_rect();
        // Blocking dark scrim on Foreground layer so underlying buttons/canvas cannot be clicked
        egui::Area::new(egui::Id::new("unsaved_modal_scrim"))
            .fixed_pos(screen_rect.min)
            .default_size(screen_rect.size())
            .fade_in(false)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (_, resp) = ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
                ui.painter()
                    .rect_filled(screen_rect, 0.0, egui::Color32::from_black_alpha(150));
                let _ = resp;
            });

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.cancel_unsaved_action();
            return;
        }

        let (action_verb, target_desc) = match action {
            crate::editor::state::PendingUnsavedAction::ExitApp => (
                "Exit",
                "You have unsaved work in your workspace. Exiting now without saving will discard your changes.",
            ),
            crate::editor::state::PendingUnsavedAction::GoToMainMenu => (
                "Main Menu",
                "You have unsaved work in your workspace. Returning to the Main Menu without saving will discard your unsaved changes.",
            ),
            crate::editor::state::PendingUnsavedAction::NewWorkspace => (
                "New Workspace",
                "You have unsaved work in your current workspace. Starting a New Workspace will overwrite it.",
            ),
            crate::editor::state::PendingUnsavedAction::LoadProject { .. } => (
                "Open Circuit",
                "You have unsaved work in your current workspace. Loading another circuit will overwrite it.",
            ),
            crate::editor::state::PendingUnsavedAction::CancelBlueprintTab => (
                "Discard Chip Edits",
                "You have unsaved edits in this custom chip tab. Canceling will discard your changes to this chip.",
            ),
            crate::editor::state::PendingUnsavedAction::GenerateStressTest(_)
            | crate::editor::state::PendingUnsavedAction::GenerateOscillationTest => (
                "Replace Workspace",
                "You have unsaved work in your current workspace. Running this test generator will overwrite the canvas and library.",
            ),
        };

        let mut click_save = false;
        let mut click_discard = false;
        let mut click_cancel = false;
        let mut open = true;
        let modal_w = (self.screen_width() - 32.0).clamp(260.0, 440.0);

        egui::Window::new(format!("{} Unsaved Changes", theme::ICON_WARNING))
            .id(egui::Id::new("unsaved_changes_modal"))
            .open(&mut open)
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .fixed_size(egui::vec2(modal_w, 0.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(theme::BG_SURFACE.egui())
                    .stroke(egui::Stroke::new(1.2, theme::COMP_NAND.egui()))
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(target_desc)
                            .size(14.0)
                            .color(theme::TEXT_PRIMARY.egui()),
                    )
                    .wrap(),
                );
                if matches!(
                    self.canvas.editing_target,
                    crate::editor::state::EditingTarget::LibraryChip(_)
                ) && action != crate::editor::state::PendingUnsavedAction::CancelBlueprintTab
                {
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(
                            "Note: Active chip tab edits will also be repacked before saving.",
                        )
                        .size(12.0)
                        .color(theme::SIGNAL_HIGH.egui()),
                    );
                }

                ui.add_space(14.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(format!(
                                    "{} Save & {action_verb}",
                                    theme::ICON_SAVE
                                ))
                                .color(theme::TEXT_PRIMARY.egui()),
                            )
                            .fill(theme::ACCENT_ACTIVE.egui_with_alpha(0.28))
                            .stroke(egui::Stroke::new(1.0, theme::ACCENT_ACTIVE.egui())),
                        )
                        .clicked()
                    {
                        click_save = true;
                    }

                    let discard_label = if action
                        == crate::editor::state::PendingUnsavedAction::CancelBlueprintTab
                    {
                        format!("{} Discard Chip Edits", theme::ICON_DELETE)
                    } else {
                        format!("{} Discard & {action_verb}", theme::ICON_DELETE)
                    };
                    if ui
                        .add(
                            egui::Button::new(
                                egui::RichText::new(discard_label)
                                    .color(theme::TEXT_PRIMARY.egui()),
                            )
                            .fill(theme::ACCENT_ERROR.egui_with_alpha(0.24))
                            .stroke(egui::Stroke::new(1.0, theme::ACCENT_ERROR.egui())),
                        )
                        .clicked()
                    {
                        click_discard = true;
                    }

                    if ui.button("Cancel").clicked() {
                        click_cancel = true;
                    }
                });
            });

        if !open || click_cancel {
            self.cancel_unsaved_action();
        } else if click_discard {
            self.confirm_discard_unsaved_and_execute();
        } else if click_save {
            self.confirm_save_unsaved_and_execute();
        }
    }
}
