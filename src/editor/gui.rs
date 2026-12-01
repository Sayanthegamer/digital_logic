use super::Editor;
use crate::editor::math::Vec2;
use crate::editor::theme;

pub fn apply_editor_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.dark_mode = true;
    style.visuals.panel_fill = theme::BG_PANEL.egui();
    style.visuals.window_fill = theme::BG_SURFACE.egui();
    style.visuals.extreme_bg_color = theme::BG_CANVAS.egui();
    style.visuals.faint_bg_color = theme::BG_SURFACE.egui();
    style.visuals.selection.bg_fill = theme::SIGNAL_HIGH.egui_with_alpha(0.28);
    style.visuals.selection.stroke = egui::Stroke::new(1.0, theme::SIGNAL_HIGH.egui());
    style.visuals.widgets.active.bg_fill = theme::ACCENT_ACTIVE.egui();
    style.visuals.widgets.hovered.bg_fill = theme::BORDER.egui();
    style.visuals.widgets.hovered.bg_stroke =
        egui::Stroke::new(1.0, theme::SIGNAL_HIGH.egui_with_alpha(0.5));
    style.visuals.widgets.inactive.bg_fill = theme::BG_SURFACE.egui();
    style.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, theme::BORDER_SUBTLE.egui());
    style.visuals.widgets.noninteractive.bg_fill = theme::BG_PANEL.egui();
    style.visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, theme::BORDER.egui());
    style.visuals.window_stroke = egui::Stroke::new(1.0_f32, theme::BORDER.egui());
    style.visuals.window_corner_radius = egui::CornerRadius::same(10);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    ctx.set_style(style);
}

pub fn setup_egui_context(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // NOTE: assets/Inter-Regular.ttf contains Hack Regular (fixed-width). Keep it in
    // FontFamily::Monospace so proportional UI headings/annotations use egui's clean sans font.
    fonts.font_data.insert(
        "hack_mono".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/Inter-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "material_icons".to_owned(),
        egui::FontData::from_static(include_bytes!("../../assets/MaterialIcons-Regular.ttf"))
            .into(),
    );
    if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        prop.push("material_icons".to_owned());
    }
    if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        mono.insert(0, "hack_mono".to_owned());
        mono.push("material_icons".to_owned());
    }
    ctx.set_fonts(fonts);
    apply_editor_style(ctx);
}

impl Editor {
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

        if !self.ui.style_initialized {
            apply_editor_style(ctx);
            self.ui.style_initialized = true;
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
                            egui::Color32::from_rgb(255, 80, 80),
                            "⚠️ Simulation Error:",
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
        }

        self.draw_settings_dialog(ctx);
        #[cfg(target_os = "android")]
        self.draw_android_file_dialog(ctx);
        self.draw_context_menu(ctx);
        if self.ui.show_command_palette {
            self.draw_command_palette(ctx);
        }

        self.ui.egui_wants_pointer =
            ctx.wants_pointer_input() || ctx.wants_keyboard_input() || ctx.is_pointer_over_area();
        self.ui.egui_wants_keyboard = ctx.wants_keyboard_input();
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
            ui.horizontal(|ui| {
                if ui.button("Generate Stress Test!").clicked() {
                    self.generate_stress_test(self.ui.stress_test_size);
                }
                if ui.button("Generate Oscillation Crash Test").clicked() {
                    self.generate_oscillation_test();
                }
            });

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

        let pos = egui::pos2(self.ui.context_menu_pos.0, self.ui.context_menu_pos.1);

        egui::Window::new("Context Menu")
            .fixed_pos(pos)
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
                                }
                            }
                        });

                        ui.add_space(4.0);
                        if ui
                            .button(format!("{} Reset Color", theme::ICON_CLEAR))
                            .clicked()
                        {
                            self.circuit.color_overrides.set_wire_color(&conn, None);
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
        egui::Window::new("Mobile Top Bar")
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, top_inset + 6.0))
            .collapsible(false)
            .title_bar(false)
            .resizable(false)
            .frame(glass_frame)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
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
                                ui.horizontal(|ui| {
                                    if ui.button(format!("{} Save", theme::ICON_SAVE)).clicked() {
                                        #[cfg(target_os = "android")]
                                        {
                                            self.ui.show_android_file_dialog = Some(
                                                crate::editor::state::AndroidFileDialogMode::Save,
                                            );
                                            self.ui.android_file_dialog_status.clear();
                                        }
                                        #[cfg(not(target_os = "android"))]
                                        self.save_project();
                                    }
                                    if ui.button(format!("{} Load", theme::ICON_FOLDER)).clicked() {
                                        #[cfg(target_os = "android")]
                                        {
                                            self.ui.show_android_file_dialog = Some(
                                                crate::editor::state::AndroidFileDialogMode::Load,
                                            );
                                            self.ui.android_file_dialog_status.clear();
                                        }
                                        #[cfg(not(target_os = "android"))]
                                        self.load_project();
                                    }
                                    if ui
                                        .button(format!("{} Settings", theme::ICON_SETTINGS))
                                        .clicked()
                                    {
                                        self.ui.show_settings = !self.ui.show_settings;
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
                                    ui.add(
                                        egui::Slider::new(
                                            &mut self.engine.ticks_per_frame,
                                            1..=500,
                                        )
                                        .show_value(true),
                                    );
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
    }

    fn draw_desktop_editor_ui(&mut self, ctx: &egui::Context) {
        let (screen_w, screen_h) = (self.screen_width(), self.screen_height());

        let panel_frame = egui::Frame::side_top_panel(&ctx.style())
            .fill(theme::BG_PANEL.egui_with_alpha(0.94))
            .stroke(egui::Stroke::new(1.0, theme::BORDER.egui()));

        // 1. Top Command & Transport Bar
        egui::TopBottomPanel::top("controls_panel")
            .frame(panel_frame.inner_margin(egui::Margin::symmetric(10, 6)))
            .show(ctx, |ui| {
                let mut scroll_by = self.ui.controls_scroll_request.take();

                if ui.ui_contains_pointer() {
                    let scroll_delta = ui.input(|i| i.raw_scroll_delta);
                    if scroll_delta.y != 0.0 {
                        scroll_by = Some(scroll_delta.y * 3.0);
                    }
                }

                ui.horizontal(|ui| {
                    egui::ScrollArea::horizontal().show(ui, |ui| {
                        if let Some(delta) = scroll_by {
                            ui.scroll_with_delta(egui::vec2(delta, 0.0));
                        }
                        ui.horizontal(|ui| {
                            let left_lbl = if self.ui.show_left_rail {
                                "◧ Hide Parts"
                            } else {
                                "◧ Parts"
                            };
                            if ui
                                .selectable_label(self.ui.show_left_rail, left_lbl)
                                .clicked()
                            {
                                self.ui.show_left_rail = !self.ui.show_left_rail;
                            }
                            ui.separator();
                            if ui
                                .button(format!("{} Clear Tool", crate::editor::theme::ICON_CLEAR))
                                .clicked()
                            {
                                self.canvas.selected_tool = None;
                            }
                            ui.separator();

                            if ui
                                .button(format!("{} Undo", crate::editor::theme::ICON_UNDO))
                                .on_hover_text("Undo (Ctrl+Z)")
                                .clicked()
                            {
                                self.undo();
                            }
                            if ui
                                .button(format!("{} Redo", crate::editor::theme::ICON_REDO))
                                .on_hover_text("Redo (Ctrl+Y)")
                                .clicked()
                            {
                                self.redo();
                            }
                            ui.separator();
                            if !self.canvas.inspection_path.is_empty() {
                                if ui.button("← Exit Inspection").clicked() {
                                    self.exit_inspection_step();
                                }
                                ui.separator();
                            }

                            if ui
                                .button(if self.engine.is_playing {
                                    format!("{} Pause", theme::ICON_PAUSE)
                                } else {
                                    format!("{} Play", theme::ICON_PLAY)
                                })
                                .clicked()
                            {
                                self.engine.is_playing = !self.engine.is_playing;
                            }
                            if ui.button(format!("{} Step", theme::ICON_STOP)).clicked() {
                                if let Some(ref worker) = self.engine.worker {
                                    worker.send(crate::engine::worker::SimCommand::StepOnce);
                                } else {
                                    let budget_multiplier = 100;
                                    match self.engine.simulator.propagate_events(budget_multiplier)
                                    {
                                        Ok(_) => self.engine.propagation_error = None,
                                        Err(e) => self.engine.propagation_error = Some(e),
                                    }
                                }
                            }

                            ui.separator();

                            if ui
                                .button(format!(
                                    "{} Auto Arrange",
                                    crate::editor::theme::ICON_REFRESH
                                ))
                                .on_hover_text(
                                    "Automatically arrange components based on connections",
                                )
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

                                if any_outside_viewport {
                                    if ui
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
                                            max_x =
                                                max_x.max(ann.pos.x + aw.clamp(80.0, 440.0) + 20.0);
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
                                    }
                                    ui.separator();
                                }
                            }

                            ui.label("Speed:");
                            ui.add(
                                egui::Slider::new(&mut self.engine.ticks_per_frame, 1..=500)
                                    .show_value(false),
                            );
                            ui.label(
                                egui::RichText::new(format!("{}t/f", self.engine.ticks_per_frame))
                                    .monospace()
                                    .small()
                                    .color(theme::TEXT_SECONDARY.egui()),
                            );

                            ui.separator();
                            if ui
                                .button(theme::ICON_SAVE)
                                .on_hover_text("Save Project")
                                .clicked()
                            {
                                #[cfg(target_os = "android")]
                                {
                                    self.ui.show_android_file_dialog =
                                        Some(crate::editor::state::AndroidFileDialogMode::Save);
                                    self.ui.android_file_dialog_status.clear();
                                }
                                #[cfg(not(target_os = "android"))]
                                self.save_project();
                            }
                            if ui
                                .button(theme::ICON_FOLDER)
                                .on_hover_text("Load Project")
                                .clicked()
                            {
                                #[cfg(target_os = "android")]
                                {
                                    self.ui.show_android_file_dialog =
                                        Some(crate::editor::state::AndroidFileDialogMode::Load);
                                    self.ui.android_file_dialog_status.clear();
                                }
                                #[cfg(not(target_os = "android"))]
                                self.load_project();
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
                                .selectable_label(self.ui.show_logic_analyzer, "〰 Waves")
                                .on_hover_text("Toggle Logic Analyzer Waveform Drawer")
                                .clicked()
                            {
                                self.ui.show_logic_analyzer = !self.ui.show_logic_analyzer;
                            }
                            if ui
                                .button("⌘ Cmds")
                                .on_hover_text("Command Palette (Ctrl+K)")
                                .clicked()
                            {
                                self.ui.show_command_palette = !self.ui.show_command_palette;
                                self.ui.command_palette_query.clear();
                            }
                            let right_lbl = if self.ui.show_right_rail {
                                "◨ Hide Inspector"
                            } else {
                                "◨ Inspector"
                            };
                            if ui
                                .selectable_label(self.ui.show_right_rail, right_lbl)
                                .clicked()
                            {
                                self.ui.show_right_rail = !self.ui.show_right_rail;
                            }
                        });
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
                                ui.label("›");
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
                self.cancel_and_return();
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
        let mut unpin_idx = None;
        let samples = self.recorded_probe_samples();
        egui::TopBottomPanel::bottom("logic_analyzer_drawer")
            .frame(panel_frame.inner_margin(egui::Margin::symmetric(12, 8)))
            .resizable(true)
            .default_height(150.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(
                        egui::RichText::new("〰 Logic Analyzer")
                            .size(14.0)
                            .color(theme::SIGNAL_HIGH.egui()),
                    );
                    ui.label(
                        egui::RichText::new(format!(
                            "({} probes • {} samples)",
                            self.engine.pinned_probes.len(),
                            samples.len()
                        ))
                        .small()
                        .color(theme::TEXT_SECONDARY.egui()),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(theme::ICON_CLOSE).clicked() {
                            self.ui.show_logic_analyzer = false;
                        }
                    });
                });
                ui.separator();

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
            });
        if let Some(idx) = unpin_idx {
            self.unpin_signal_probe(idx);
        }
    }

    fn draw_command_palette(&mut self, ctx: &egui::Context) {
        let mut open = self.ui.show_command_palette;
        let mut exec_id: Option<String> = None;
        egui::Window::new("Command Palette [Ctrl+K]")
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 72.0))
            .fixed_size(egui::vec2(440.0, 320.0))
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
        if self.ui.show_settings {
            let mut show_settings = self.ui.show_settings;
            egui::Window::new("Settings")
                .open(&mut show_settings)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .show(ctx, |ui| {
                    if let Some(timer) = self.ui.resolution_revert_timer {
                        ui.heading("Confirm Resolution Change");
                        ui.add_space(10.0);
                        ui.label(format!("Reverting in {:.1}s...", timer));
                        ui.horizontal(|ui| {
                            if ui.button("Keep Changes").clicked() {
                                self.ui.resolution_revert_timer = None;
                            }
                            if ui.button("Revert Now").clicked() {
                                self.ui.resolution_revert_timer = Some(0.0);
                            }
                        });
                    } else {
                        ui.heading("Graphics Settings");
                        let mut temp_fs = self.ui.temp_is_fullscreen;
                        ui.checkbox(&mut temp_fs, "Fullscreen");
                        self.ui.temp_is_fullscreen = temp_fs;

                        ui.label("Resolution:");
                        let resolutions = &[
                            (800, 600, "800 x 600"),
                            (1024, 768, "1024 x 768"),
                            (1280, 720, "1280 x 720 (Default)"),
                            (1600, 900, "1600 x 900"),
                            (1920, 1080, "1920 x 1080"),
                        ];
                        let mut temp_res = self.ui.temp_resolution_idx;
                        egui::ComboBox::from_label("")
                            .selected_text(resolutions[temp_res].2)
                            .show_ui(ui, |ui| {
                                for (idx, r) in resolutions.iter().enumerate() {
                                    ui.selectable_value(&mut temp_res, idx, r.2);
                                }
                            });
                        self.ui.temp_resolution_idx = temp_res;

                        let mut temp_scale = self.ui.temp_ui_scale;
                        ui.add(egui::Slider::new(&mut temp_scale, 0.5..=3.0).text("UI Scale"));
                        self.ui.temp_ui_scale = temp_scale;

                        ui.add_space(10.0);
                        if ui.button("Apply Settings").clicked() {
                            self.ui.prev_is_fullscreen = self.ui.is_fullscreen;
                            self.ui.prev_resolution_idx = self.ui.resolution_idx;

                            let size_changed = self.ui.temp_resolution_idx
                                != self.ui.resolution_idx
                                || self.ui.temp_is_fullscreen != self.ui.is_fullscreen;

                            self.ui.is_fullscreen = self.ui.temp_is_fullscreen;
                            self.ui.resolution_idx = self.ui.temp_resolution_idx;
                            self.ui.ui_scale = self.ui.temp_ui_scale;

                            let r = resolutions[self.ui.resolution_idx];
                            self.ui
                                .pending_viewport_commands
                                .push(egui::ViewportCommand::Fullscreen(self.ui.is_fullscreen));
                            self.ui.pending_viewport_commands.push(
                                egui::ViewportCommand::InnerSize(egui::vec2(
                                    r.0 as f32, r.1 as f32,
                                )),
                            );

                            if size_changed {
                                self.ui.resolution_revert_timer = Some(10.0);
                            }
                        }
                    }
                });
            self.ui.show_settings = show_settings;
        }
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
                .resizable(true)
                .default_width(320.0)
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
            }
        }
    }
}
