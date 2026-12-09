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
            let mut new_peripheral_cfg: Option<crate::engine::PeripheralConfig> = None;
            let mut req_load_mem_file: Option<(usize, u8)> = None;
            let mut req_clear_mem: Option<usize> = None;
            let mut req_reset_sim = false;
            let mut req_kb_mask: Option<(usize, u16)> = None;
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
                                    let display_type = match comp.comp_type {
                                        ComponentType::Nand => "NAND Gate".to_string(),
                                        ComponentType::Clock => "Clock Source".to_string(),
                                        ComponentType::Input => "Input Switch".to_string(),
                                        ComponentType::Output => "Output LED".to_string(),
                                        ComponentType::TriStateBuffer => {
                                            "Tri-State Buffer".to_string()
                                        }
                                        ComponentType::Junction => "Wire Junction".to_string(),
                                        ComponentType::BusJoiner => "Bus Joiner".to_string(),
                                        ComponentType::BusSplitter => "Bus Splitter".to_string(),
                                        ComponentType::SevenSegment => {
                                            "7-Segment Display".to_string()
                                        }
                                        ComponentType::SubChip(idx) => {
                                            if let Some(bp) = self.engine.library.get(idx) {
                                                format!("Custom IC — {}", bp.name)
                                            } else {
                                                format!("Custom IC #{idx}")
                                            }
                                        }
                                        ComponentType::Rom => "ROM Memory".to_string(),
                                        ComponentType::Ram => "RAM Memory".to_string(),
                                        ComponentType::Display => "Pixel Display".to_string(),
                                        ComponentType::Keyboard => "Keyboard Matrix".to_string(),
                                        ComponentType::Uart => "UART Console TX".to_string(),
                                    };
                                    ui.label(display_type);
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

                    if comp.comp_type.is_peripheral() {
                        use crate::engine::{DisplayColorMode, PeripheralConfig};
                        let mut cfg = comp
                            .peripheral_cfg
                            .clone()
                            .or_else(|| PeripheralConfig::default_for(comp.comp_type))
                            .expect("peripheral cfg");
                        let mut cfg_changed = false;

                        ui.add_space(5.0);
                        let is_rom = matches!(cfg, PeripheralConfig::Rom { .. });
                        match &mut cfg {
                            PeripheralConfig::Rom {
                                addr_bits,
                                data_bits,
                                ..
                            }
                            | PeripheralConfig::Ram {
                                addr_bits,
                                data_bits,
                                ..
                            } => {
                                egui::CollapsingHeader::new(if is_rom {
                                    "ROM Configuration"
                                } else {
                                    "RAM Configuration"
                                })
                                .default_open(true)
                                .show(ui, |ui| {
                                    egui::Grid::new("periph_mem_grid")
                                        .num_columns(2)
                                        .spacing([10.0, 8.0])
                                        .show(ui, |ui| {
                                            ui.label("Addr Bits:");
                                            let mut ab = *addr_bits;
                                            let r = ui.add(
                                                egui::Slider::new(&mut ab, 4..=20).text("bits"),
                                            );
                                            if r.drag_started() {
                                                trigger_history = true;
                                            }
                                            if r.changed() {
                                                *addr_bits = ab;
                                                cfg_changed = true;
                                            }
                                            ui.end_row();

                                            ui.label("Data Width:");
                                            ui.horizontal(|ui| {
                                                for w in [4u8, 8, 16, 32] {
                                                    if ui
                                                        .selectable_label(
                                                            *data_bits == w,
                                                            format!("{w}b"),
                                                        )
                                                        .clicked()
                                                        && *data_bits != w
                                                    {
                                                        trigger_history = true;
                                                        *data_bits = w;
                                                        cfg_changed = true;
                                                    }
                                                }
                                            });
                                            ui.end_row();

                                            ui.label("Capacity:");
                                            let words = 1usize << (*addr_bits).clamp(4, 20);
                                            ui.monospace(format!("{words} × {data_bits}b"));
                                            ui.end_row();
                                        });

                                    ui.add_space(4.0);
                                    ui.horizontal_wrapped(|ui| {
                                        if ui.button("Load .bin / .hex").clicked() {
                                            req_load_mem_file = Some((comp.id, *data_bits));
                                        }
                                        if ui.button("Clear Memory").clicked() {
                                            req_clear_mem = Some(comp.id);
                                        }
                                        if ui
                                            .button(format!("{} Reset to Start", theme::ICON_REFRESH))
                                            .on_hover_text(
                                                "Reset counters & displays back to 0x00000 while keeping ROM contents",
                                            )
                                            .clicked()
                                        {
                                            req_reset_sim = true;
                                        }
                                    });
                                    if !self.ui.peripheral_status_msg.is_empty() {
                                        ui.label(
                                            egui::RichText::new(&self.ui.peripheral_status_msg)
                                                .small()
                                                .color(theme::TEXT_SECONDARY.egui()),
                                        );
                                    }
                                });

                                ui.add_space(4.0);
                                egui::CollapsingHeader::new("Hex Inspector")
                                    .default_open(false)
                                    .show(ui, |ui| {
                                        if self.ui.hex_inspector_comp_id != Some(comp.id) {
                                            self.ui.hex_inspector_comp_id = Some(comp.id);
                                            self.ui.hex_inspector_page = 0;
                                        }
                                        let page_size = 32usize;
                                        let total_words = 1usize << (*addr_bits).clamp(4, 20);
                                        let max_page =
                                            total_words.div_ceil(page_size).saturating_sub(1);
                                        if self.ui.hex_inspector_page > max_page {
                                            self.ui.hex_inspector_page = max_page;
                                        }
                                        let start = self.ui.hex_inspector_page * page_size;
                                        self.request_memory_window(comp.id, start, page_size);
                                        ui.horizontal(|ui| {
                                            if ui
                                                .small_button(format!(
                                                    "{} Prev",
                                                    theme::ICON_CHEVRON_LEFT
                                                ))
                                                .clicked()
                                                && self.ui.hex_inspector_page > 0
                                            {
                                                self.ui.hex_inspector_page -= 1;
                                            }
                                            ui.monospace(format!(
                                                "0x{:04X}..0x{:04X}",
                                                start,
                                                (start + page_size).min(total_words)
                                            ));
                                            if ui
                                                .small_button(format!(
                                                    "Next {}",
                                                    theme::ICON_CHEVRON_RIGHT
                                                ))
                                                .clicked()
                                                && self.ui.hex_inspector_page < max_page
                                            {
                                                self.ui.hex_inspector_page += 1;
                                            }
                                        });
                                        if let Some(win) =
                                            self.read_memory_window(comp.id, start, page_size)
                                        {
                                            let hex_w = (*data_bits as usize).div_ceil(4).max(1);
                                            let cols = if *data_bits <= 8 { 8 } else { 4 };
                                            for (row_i, chunk) in win.words.chunks(cols).enumerate()
                                            {
                                                let row_addr = win.start + row_i * cols;
                                                let mut line = format!("{row_addr:04X}: ");
                                                for w in chunk {
                                                    line.push_str(&format!(
                                                        "{:0width$X} ",
                                                        w,
                                                        width = hex_w
                                                    ));
                                                }
                                                ui.monospace(egui::RichText::new(line).size(11.0));
                                            }
                                        } else {
                                            ui.label("Loading memory window...");
                                        }
                                    });
                            }
                            PeripheralConfig::Display {
                                width,
                                height,
                                color_mode,
                            } => {
                                egui::CollapsingHeader::new("Display Configuration")
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        egui::Grid::new("periph_disp_grid")
                                            .num_columns(2)
                                            .spacing([10.0, 8.0])
                                            .show(ui, |ui| {
                                                ui.label("Width:");
                                                let mut w = *width;
                                                let r = ui.add(
                                                    egui::Slider::new(&mut w, 16..=320).text("px"),
                                                );
                                                if r.drag_started() {
                                                    trigger_history = true;
                                                }
                                                if r.changed() {
                                                    *width = w;
                                                    cfg_changed = true;
                                                }
                                                ui.end_row();

                                                ui.label("Height:");
                                                let mut h = *height;
                                                let r = ui.add(
                                                    egui::Slider::new(&mut h, 16..=240).text("px"),
                                                );
                                                if r.drag_started() {
                                                    trigger_history = true;
                                                }
                                                if r.changed() {
                                                    *height = h;
                                                    cfg_changed = true;
                                                }
                                                ui.end_row();

                                                ui.label("Presets:");
                                                ui.horizontal_wrapped(|ui| {
                                                    for (pw, ph) in [
                                                        (32u16, 32u16),
                                                        (64, 64),
                                                        (128, 64),
                                                        (128, 96),
                                                        (128, 128),
                                                        (160, 120),
                                                        (256, 192),
                                                        (320, 240),
                                                    ] {
                                                        let active = *width == pw && *height == ph;
                                                        if ui
                                                            .selectable_label(
                                                                active,
                                                                format!("{pw}×{ph}"),
                                                            )
                                                            .clicked()
                                                            && !active
                                                        {
                                                            trigger_history = true;
                                                            *width = pw;
                                                            *height = ph;
                                                            cfg_changed = true;
                                                        }
                                                    }
                                                });
                                                ui.end_row();

                                                ui.label("Color Mode:");
                                                egui::ComboBox::from_id_salt("disp_color_mode")
                                                    .selected_text(color_mode.label())
                                                    .show_ui(ui, |ui| {
                                                        for mode in [
                                                            DisplayColorMode::Mono1Bit,
                                                            DisplayColorMode::Rgb332,
                                                            DisplayColorMode::Rgb565,
                                                        ] {
                                                            if ui
                                                                .selectable_value(
                                                                    color_mode,
                                                                    mode,
                                                                    mode.label(),
                                                                )
                                                                .changed()
                                                            {
                                                                trigger_history = true;
                                                                cfg_changed = true;
                                                            }
                                                        }
                                                    });
                                                ui.end_row();
                                            });
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            if ui
                                                .button(format!(
                                                    "{} Open Monitor",
                                                    theme::ICON_MONITOR
                                                ))
                                                .clicked()
                                            {
                                                self.ui.active_monitor_display_id = Some(comp.id);
                                                self.ui.show_hardware_monitor = true;
                                            }
                                            if ui.button("Clear Display").clicked() {
                                                req_clear_mem = Some(comp.id);
                                            }
                                        });
                                    });
                            }
                            PeripheralConfig::Keyboard => {
                                egui::CollapsingHeader::new("Keyboard Matrix")
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        let cur_mask = self.read_keyboard_mask(comp.id);
                                        ui.monospace(format!("Mask: 0x{cur_mask:04X}"));
                                        ui.horizontal_wrapped(|ui| {
                                            for (bit, name) in
                                                crate::engine::KEYBOARD_PIN_NAMES.iter().enumerate()
                                            {
                                                let pressed = (cur_mask >> bit) & 1 != 0;
                                                if ui.selectable_label(pressed, *name).clicked() {
                                                    req_kb_mask =
                                                        Some((comp.id, cur_mask ^ (1 << bit)));
                                                }
                                            }
                                        });
                                        if ui
                                            .button(format!("{} Open Monitor", theme::ICON_MONITOR))
                                            .clicked()
                                        {
                                            self.ui.show_hardware_monitor = true;
                                        }
                                    });
                            }
                            PeripheralConfig::UartTx => {
                                egui::CollapsingHeader::new("UART Console")
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        let len = self.read_uart_log(comp.id).len();
                                        ui.label(format!("Buffered: {len} / 8192 bytes"));
                                        ui.horizontal(|ui| {
                                            if ui.button(">_ Open Console").clicked() {
                                                self.ui.active_uart_comp_id = Some(comp.id);
                                                self.ui.bottom_drawer_tab =
                                                    crate::editor::state::BottomDrawerTab::Console;
                                                self.ui.show_logic_analyzer = true;
                                            }
                                            if ui.button("Clear Buffer").clicked() {
                                                req_clear_mem = Some(comp.id);
                                            }
                                        });
                                    });
                            }
                        }

                        if cfg_changed {
                            new_peripheral_cfg = Some(cfg);
                        }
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
                    ) && ui
                        .button(format!("{} Pin Signal Probe", theme::ICON_WAVES))
                        .clicked()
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

            if (new_label.is_some()
                || new_period.is_some()
                || new_bus_width.is_some()
                || new_peripheral_cfg.is_some())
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
                if let Some(cfg) = new_peripheral_cfg {
                    let dims = if let Some(c) = self.get_component(sel_id) {
                        self.get_component_dimensions_full(c.comp_type, c.bus_width, Some(&cfg))
                    } else {
                        (160.0, 160.0)
                    };
                    if let Some(c) = self.get_component_mut(sel_id) {
                        c.peripheral_cfg = Some(cfg);
                        c.width = dims.0;
                        c.height = dims.1;
                    }
                    size_changed = true;
                }

                if size_changed {
                    let (ins, outs) = if let Some(comp) = self.get_component(sel_id) {
                        self.get_component_ports_count_for(comp)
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

            if req_reset_sim {
                self.reset_simulation();
                self.ui.peripheral_status_msg = "Reset simulation to start (t=0).".to_string();
            }
            if let Some(cid) = req_clear_mem {
                self.clear_peripheral_memory(cid);
                self.ui.peripheral_status_msg = "Cleared.".to_string();
            }
            if let Some((cid, mask)) = req_kb_mask {
                self.set_keyboard_mask(cid, mask);
            }
            #[cfg(not(target_os = "android"))]
            if let Some((cid, data_bits)) = req_load_mem_file
                && let Some(path) = rfd::FileDialog::new()
                    .add_filter("Memory Image", &["bin", "hex"])
                    .set_directory(".")
                    .pick_file()
            {
                let fname = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("image.bin")
                    .to_string();
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        match crate::engine::parse_memory_file(&bytes, &fname, data_bits) {
                            Ok(words) => {
                                let count = words.len();
                                let is_rom = matches!(
                                    self.get_component(cid).map(|c| c.comp_type),
                                    Some(ComponentType::Rom)
                                );
                                self.write_peripheral_memory(cid, 0, words);
                                if is_rom {
                                    self.reset_simulation();
                                    self.ui.peripheral_status_msg = format!(
                                        "Loaded {count} words from {fname} & reset to start"
                                    );
                                } else {
                                    self.ui.peripheral_status_msg =
                                        format!("Loaded {count} words from {fname}");
                                }
                            }
                            Err(err) => {
                                self.ui.peripheral_status_msg = format!("Parse error: {err}");
                            }
                        }
                    }
                    Err(err) => {
                        self.ui.peripheral_status_msg = format!("Read error: {err}");
                    }
                }
            }
            #[cfg(target_os = "android")]
            let _ = req_load_mem_file;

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
