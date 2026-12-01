mod canvas;
pub mod circuit_model;
pub mod color_coding;
pub mod constants;
mod drawing;
mod drawing_shapes;
mod drawing_wires;
pub mod global_library;
pub mod gui;
mod history;
mod input;
mod input_context_menu;
mod input_delete;
mod input_down;
mod input_hover;
mod input_interactions;
mod input_keyboard;
mod input_navigation;
mod input_press;
mod input_release;
mod input_simulation;
mod inspection_logic;
mod inspection_ui;
mod layout;
pub mod math;
mod persistence;
mod spatial_hash;
pub mod state;
mod stress_test;
pub mod svg_exporter;
pub mod theme;
pub mod types;
mod ui_catalog;
mod ui_global_library;
mod ui_main_menu;
mod ui_properties;
mod wire_junctions;

#[cfg(test)]
mod tests;

// Re-export public types
pub use math::{Color, GRAY, GREEN, RED, Rect, Vec2, vec2};
pub use persistence::ProjectFile;
use state::{CanvasState, EngineState, UiState};
pub use types::*;

use crate::engine::{ChipBlueprint, Component, ComponentType, Connection, SourcePort, TargetPort};

pub struct Editor {
    pub circuit: circuit_model::CircuitModel,

    // Sub-states
    pub engine: EngineState,
    pub ui: UiState,
    pub canvas: CanvasState,
    pub history: state::HistoryManager,

    // Global chip library (persisted across projects)
    pub global_library: global_library::GlobalLibrary,
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

pub(crate) fn remap_visual_components_and_connections(
    components: &mut Vec<types::VisualComponent>,
    connections: &mut Vec<types::VisualConnection>,
    map: &[Option<usize>],
) {
    let mut removed_ids = std::collections::HashSet::new();
    components.retain_mut(|comp| {
        if let ComponentType::SubChip(ref mut idx) = comp.comp_type {
            match map.get(*idx).copied().flatten() {
                Some(new_idx) => {
                    *idx = new_idx;
                    true
                }
                None => {
                    removed_ids.insert(comp.id);
                    false
                }
            }
        } else {
            true
        }
    });
    if !removed_ids.is_empty() {
        connections.retain(|conn| {
            !removed_ids.contains(&conn.src_comp_id) && !removed_ids.contains(&conn.tgt_comp_id)
        });
    }
}

fn remap_blueprint_subchips(bp: &mut ChipBlueprint, map: &[Option<usize>]) {
    for comp in &mut bp.components {
        if let ComponentType::SubChip(ref mut idx) = comp.component_type
            && let Some(Some(new_idx)) = map.get(*idx)
        {
            *idx = *new_idx;
        }
    }
}

#[derive(Clone, Debug)]
pub struct CommandPaletteItem {
    pub id: String,
    pub title: String,
    pub category: String,
    pub shortcut: Option<&'static str>,
}

fn remap_port_swap(port: usize, a: usize, b: usize) -> usize {
    if port == a {
        b
    } else if port == b {
        a
    } else {
        port
    }
}

fn sync_blueprint_into_global(
    global_lib: &mut global_library::GlobalLibrary,
    flat_idx: usize,
    bp: &ChipBlueprint,
) {
    if let Some(loc) = global_lib.flat_index_to_location(flat_idx) {
        match loc {
            global_library::ChipLocation::Ungrouped(idx) => {
                if idx < global_lib.ungrouped.len() {
                    global_lib.ungrouped[idx] = bp.clone();
                }
            }
            global_library::ChipLocation::InFolder(fi, ci) => {
                if fi < global_lib.folders.len() && ci < global_lib.folders[fi].chips.len() {
                    global_lib.folders[fi].chips[ci] = bp.clone();
                }
            }
        }
    }
}

impl Editor {
    pub fn new() -> Self {
        let mut editor = Self {
            circuit: circuit_model::CircuitModel::default(),
            engine: EngineState::default(),
            ui: UiState::default(),
            canvas: CanvasState::default(),
            history: state::HistoryManager::default(),
            global_library: global_library::load_global_library(),
        };

        // If global library has chips, use them; otherwise set up defaults and save
        if editor.global_library.to_flat_list().is_empty() {
            editor.setup_default_library();
            // Save default chips to global library
            editor
                .global_library
                .import_from_project(&editor.engine.library);
            global_library::save_global_library(&editor.global_library);
        } else {
            editor.engine.library = editor.global_library.to_flat_list();
        }
        editor.rebuild_comp_map();
        editor.compile();
        editor
    }

    #[inline(always)]
    pub fn screen_width(&self) -> f32 {
        self.ui.screen_size.0.max(1.0)
    }

    #[inline(always)]
    pub fn screen_height(&self) -> f32 {
        self.ui.screen_size.1.max(1.0)
    }

    /// Deterministic multi-line text width/height measurement (used for layout & hit-testing).
    #[inline(always)]
    pub fn measure_text_dims(&self, text: &str, font_size: f32) -> (f32, f32) {
        let mut max_chars = 0usize;
        let mut line_count = 0usize;
        for line in text.split('\n') {
            line_count += 1;
            max_chars = max_chars.max(line.chars().count());
        }
        let line_count = line_count.max(1);
        let width = (max_chars as f32) * font_size * 0.50;
        let height = (line_count as f32) * font_size * 1.32;
        (width, height)
    }

    pub fn enable_worker_thread(&mut self, ctx: &egui::Context) {
        if self.engine.worker.is_none() {
            let worker = crate::engine::worker::SimulationWorker::spawn(Some(ctx.clone()));
            worker.send(crate::engine::worker::SimCommand::ReplaceSimulator {
                simulator: Box::new(self.engine.simulator.clone()),
                clocks: self.engine.active_clocks.clone(),
                probes: self.engine.pinned_probe_gates(),
            });
            worker.send(crate::engine::worker::SimCommand::SetPlaying(
                self.engine.is_playing,
            ));
            worker.send(crate::engine::worker::SimCommand::SetTicksPerFrame(
                self.engine.ticks_per_frame,
            ));
            self.engine.worker = Some(worker);
        }
    }

    pub fn enter_inspection_for(&mut self, comp_id: usize) {
        let was_empty = self.canvas.inspection_path.is_empty();
        self.canvas
            .inspection_camera_stack
            .push((self.canvas.pan, self.canvas.zoom));
        self.canvas.inspection_path.push(comp_id);
        self.canvas.selected_comp_id = None;
        *self.canvas.inspection_cache.borrow_mut() = None;
        if was_empty {
            // Recompile top-level inspected SubChip as raw uncollapsed NANDs for live internal probing
            self.engine.compiled_components.remove(&comp_id);
            self.compile();
        }
        self.center_camera_on_inspection_view();
    }

    pub fn exit_inspection_step(&mut self) {
        let popped = self.canvas.inspection_path.pop();
        *self.canvas.inspection_cache.borrow_mut() = None;
        if let Some((stashed_pan, stashed_zoom)) = self.canvas.inspection_camera_stack.pop() {
            self.canvas.pan = stashed_pan;
            self.canvas.zoom = stashed_zoom;
        }
        self.canvas.selected_comp_id = None;
        if self.canvas.inspection_path.is_empty()
            && let Some(top_id) = popped
        {
            self.engine.compiled_components.remove(&top_id);
            self.compile();
        }
    }

    pub fn jump_to_inspection_depth(&mut self, target_depth: usize) {
        while self.canvas.inspection_path.len() > target_depth {
            self.exit_inspection_step();
        }
    }

    pub fn open_blueprint_tab(&mut self, bp_idx: usize) {
        if bp_idx >= self.engine.library.len() {
            return;
        }
        let target = state::EditingTarget::LibraryChip(bp_idx);
        if !self.canvas.open_tabs.contains(&target) {
            self.canvas.open_tabs.push(target);
        }
        self.switch_to_tab(target);
    }

    pub fn switch_to_tab(&mut self, target: state::EditingTarget) {
        if target == self.canvas.editing_target {
            return;
        }
        if matches!(
            self.canvas.editing_target,
            state::EditingTarget::LibraryChip(_)
        ) {
            self.save_and_repack_blueprint();
        }
        if let state::EditingTarget::LibraryChip(bp_idx) = target {
            if !self.canvas.open_tabs.contains(&target) {
                self.canvas.open_tabs.push(target);
            }
            self.unpack_blueprint_to_canvas(bp_idx);
        }
    }

    pub fn close_blueprint_tab(&mut self, bp_idx: usize) {
        let target = state::EditingTarget::LibraryChip(bp_idx);
        if self.canvas.editing_target == target {
            self.switch_to_tab(state::EditingTarget::MainCanvas);
        }
        self.canvas.open_tabs.retain(|&t| t != target);
    }

    /// Reorders two input or output ports on a custom chip blueprint and updates all references cleanly.
    pub fn swap_blueprint_ports(
        &mut self,
        bp_idx: usize,
        is_input: bool,
        a: usize,
        b: usize,
    ) -> bool {
        if a == b || bp_idx >= self.engine.library.len() {
            return false;
        }
        {
            let bp = &mut self.engine.library[bp_idx];
            let count = if is_input { bp.inputs } else { bp.outputs };
            if a >= count || b >= count {
                return false;
            }
            if is_input {
                if bp.input_names.len() < count {
                    bp.input_names.resize(count, "IN".to_string());
                }
                bp.input_names.swap(a, b);
                for conn in &mut bp.connections {
                    if let crate::engine::SourcePort::ChipInput(idx) = &mut conn.source {
                        *idx = remap_port_swap(*idx, a, b);
                    }
                }
            } else {
                if bp.output_names.len() < count {
                    bp.output_names.resize(count, "OUT".to_string());
                }
                bp.output_names.swap(a, b);
                for conn in &mut bp.connections {
                    if let crate::engine::TargetPort::ChipOutput(idx) = &mut conn.target {
                        *idx = remap_port_swap(*idx, a, b);
                    }
                }
            }
        }
        let updated_bp = self.engine.library[bp_idx].clone();
        sync_blueprint_into_global(&mut self.global_library, bp_idx, &updated_bp);

        // Remap parent library blueprints containing SubChip(bp_idx)
        for lib_bp in &mut self.engine.library {
            let comps = &lib_bp.components;
            for conn in &mut lib_bp.connections {
                if is_input {
                    if let crate::engine::TargetPort::ComponentInput {
                        component_idx,
                        port_idx,
                    } = &mut conn.target
                        && comps
                            .get(*component_idx)
                            .is_some_and(|c| c.component_type == ComponentType::SubChip(bp_idx))
                    {
                        *port_idx = remap_port_swap(*port_idx, a, b);
                    }
                } else if let crate::engine::SourcePort::ComponentOutput {
                    component_idx,
                    port_idx,
                } = &mut conn.source
                    && comps
                        .get(*component_idx)
                        .is_some_and(|c| c.component_type == ComponentType::SubChip(bp_idx))
                {
                    *port_idx = remap_port_swap(*port_idx, a, b);
                }
            }
        }

        // Remap active canvas connections referencing SubChip(bp_idx)
        self.rebuild_comp_map();
        for conn in &mut self.circuit.connections {
            if is_input {
                if self
                    .circuit
                    .comp_map
                    .get(&conn.tgt_comp_id)
                    .and_then(|&idx| self.circuit.components.get(idx))
                    .is_some_and(|c| c.comp_type == ComponentType::SubChip(bp_idx))
                {
                    conn.tgt_port = remap_port_swap(conn.tgt_port, a, b);
                }
            } else if self
                .circuit
                .comp_map
                .get(&conn.src_comp_id)
                .and_then(|&idx| self.circuit.components.get(idx))
                .is_some_and(|c| c.comp_type == ComponentType::SubChip(bp_idx))
            {
                conn.src_port = remap_port_swap(conn.src_port, a, b);
            }
        }

        self.engine.template_cache.clear();
        self.engine.raw_template_cache.clear();
        self.engine.compiled_components.clear();
        self.compile();
        true
    }

    pub fn command_palette_entries(&self, query: &str) -> Vec<CommandPaletteItem> {
        let q = query.trim().to_lowercase();
        let mut items = vec![
            CommandPaletteItem {
                id: "action:toggle_play".into(),
                title: if self.engine.is_playing {
                    "Pause Simulation".into()
                } else {
                    "Play Simulation".into()
                },
                category: "Simulation".into(),
                shortcut: Some("Space"),
            },
            CommandPaletteItem {
                id: "action:step".into(),
                title: "Step Simulation Tick".into(),
                category: "Simulation".into(),
                shortcut: None,
            },
            CommandPaletteItem {
                id: "action:fit_screen".into(),
                title: "Fit Circuit to Screen".into(),
                category: "View".into(),
                shortcut: Some("F"),
            },
            CommandPaletteItem {
                id: "action:auto_arrange".into(),
                title: "Auto Arrange Circuit".into(),
                category: "Layout".into(),
                shortcut: None,
            },
            CommandPaletteItem {
                id: "action:toggle_analyzer".into(),
                title: "Toggle Logic Analyzer Drawer".into(),
                category: "View".into(),
                shortcut: None,
            },
            CommandPaletteItem {
                id: "action:toggle_left_rail".into(),
                title: "Toggle Parts Toolbox".into(),
                category: "View".into(),
                shortcut: None,
            },
            CommandPaletteItem {
                id: "action:toggle_right_rail".into(),
                title: "Toggle Properties Inspector".into(),
                category: "View".into(),
                shortcut: None,
            },
            CommandPaletteItem {
                id: "tool:nand".into(),
                title: "Place NAND Gate".into(),
                category: "Primitive".into(),
                shortcut: Some("3 / N"),
            },
            CommandPaletteItem {
                id: "tool:input".into(),
                title: "Place Switch Input".into(),
                category: "I/O".into(),
                shortcut: Some("1 / I"),
            },
            CommandPaletteItem {
                id: "tool:output".into(),
                title: "Place Light Output".into(),
                category: "I/O".into(),
                shortcut: Some("2 / O"),
            },
            CommandPaletteItem {
                id: "tool:clock".into(),
                title: "Place Clock".into(),
                category: "Primitive".into(),
                shortcut: Some("4"),
            },
            CommandPaletteItem {
                id: "tool:tristate".into(),
                title: "Place Tri-State Buffer".into(),
                category: "Routing".into(),
                shortcut: None,
            },
            CommandPaletteItem {
                id: "tool:7seg".into(),
                title: "Place 7-Segment Display".into(),
                category: "I/O".into(),
                shortcut: None,
            },
        ];
        for (idx, bp) in self.engine.library.iter().enumerate() {
            items.push(CommandPaletteItem {
                id: format!("chip:{idx}"),
                title: format!("Place SubChip: {}", bp.name),
                category: "Custom Chip".into(),
                shortcut: None,
            });
        }
        if q.is_empty() {
            return items;
        }
        items
            .into_iter()
            .filter(|item| {
                item.title.to_lowercase().contains(&q) || item.category.to_lowercase().contains(&q)
            })
            .collect()
    }

    pub fn execute_command_palette_item(&mut self, id: &str) {
        match id {
            "action:toggle_play" => self.engine.is_playing = !self.engine.is_playing,
            "action:step" => {
                if let Some(ref worker) = self.engine.worker {
                    worker.send(crate::engine::worker::SimCommand::StepOnce);
                } else {
                    let _ = self.engine.simulator.propagate_events(100);
                }
            }
            "action:fit_screen" => {
                if !self.circuit.components.is_empty() {
                    let (mut min_x, mut min_y) = (f32::MAX, f32::MAX);
                    let (mut max_x, mut max_y) = (f32::MIN, f32::MIN);
                    for c in &self.circuit.components {
                        min_x = min_x.min(c.pos.x);
                        min_y = min_y.min(c.pos.y);
                        max_x = max_x.max(c.pos.x + c.width);
                        max_y = max_y.max(c.pos.y + c.height);
                    }
                    self.focus_bounds_smooth(Vec2::new(min_x, min_y), Vec2::new(max_x, max_y));
                }
            }
            "action:auto_arrange" => self.auto_arrange_components(),
            "action:toggle_analyzer" => self.ui.show_logic_analyzer = !self.ui.show_logic_analyzer,
            "action:toggle_left_rail" => self.ui.show_left_rail = !self.ui.show_left_rail,
            "action:toggle_right_rail" => self.ui.show_right_rail = !self.ui.show_right_rail,
            "tool:nand" => {
                self.canvas.selected_tool =
                    Some(types::ActiveTool::PlaceComponent(ComponentType::Nand))
            }
            "tool:input" => {
                self.canvas.selected_tool =
                    Some(types::ActiveTool::PlaceComponent(ComponentType::Input))
            }
            "tool:output" => {
                self.canvas.selected_tool =
                    Some(types::ActiveTool::PlaceComponent(ComponentType::Output))
            }
            "tool:clock" => {
                self.canvas.selected_tool =
                    Some(types::ActiveTool::PlaceComponent(ComponentType::Clock))
            }
            "tool:tristate" => {
                self.canvas.selected_tool = Some(types::ActiveTool::PlaceComponent(
                    ComponentType::TriStateBuffer,
                ))
            }
            "tool:7seg" => {
                self.canvas.selected_tool = Some(types::ActiveTool::PlaceComponent(
                    ComponentType::SevenSegment,
                ))
            }
            _ => {
                if let Some(rest) = id.strip_prefix("chip:")
                    && let Ok(bp_idx) = rest.parse::<usize>()
                    && bp_idx < self.engine.library.len()
                {
                    self.canvas.selected_tool = Some(types::ActiveTool::PlaceComponent(
                        ComponentType::SubChip(bp_idx),
                    ));
                }
            }
        }
        self.ui.show_command_palette = false;
    }

    /// Shift-bundle wiring: wires consecutive sequential ports starting from the endpoints
    /// until either source outputs or target inputs are exhausted, in a single UndoCommand::Batch.
    pub fn connect_wire_bundle(
        &mut self,
        src_id: usize,
        src_port: usize,
        src_is_input: bool,
        tgt_id: usize,
        tgt_port: usize,
        tgt_is_input: bool,
    ) -> usize {
        if src_id == tgt_id || src_is_input == tgt_is_input {
            return 0;
        }
        let (out_id, out_start, in_id, in_start) = if src_is_input {
            (tgt_id, tgt_port, src_id, src_port)
        } else {
            (src_id, src_port, tgt_id, tgt_port)
        };
        let (Some(out_comp), Some(in_comp)) =
            (self.get_component(out_id), self.get_component(in_id))
        else {
            return 0;
        };
        let (_, out_total) = self
            .get_component_ports_count_with_width(out_comp.comp_type, Some(out_comp.bus_width()));
        let (in_total, _) =
            self.get_component_ports_count_with_width(in_comp.comp_type, Some(in_comp.bus_width()));
        let count = out_total
            .saturating_sub(out_start)
            .min(in_total.saturating_sub(in_start));
        if count == 0 {
            return 0;
        }
        let is_junction = in_comp.comp_type == ComponentType::Junction;
        let mut cmds = Vec::with_capacity(count);
        for offset in 0..count {
            let sp = out_start + offset;
            let tp = in_start + offset;
            let mut replaced = Vec::new();
            if !is_junction {
                self.circuit.connections.retain(|c| {
                    let drop_conn = c.tgt_comp_id == in_id && c.tgt_port == tp;
                    if drop_conn {
                        replaced.push(*c);
                    }
                    !drop_conn
                });
            }
            self.circuit.connections.retain(|c| {
                !(c.src_comp_id == out_id
                    && c.src_port == sp
                    && c.tgt_comp_id == in_id
                    && c.tgt_port == tp)
            });
            let new_conn = types::VisualConnection {
                src_comp_id: out_id,
                src_port: sp,
                tgt_comp_id: in_id,
                tgt_port: tp,
            };
            self.circuit.connections.push(new_conn);
            cmds.push(state::UndoCommand::AddConnection {
                conn: new_conn,
                replaced,
            });
        }
        self.push_undo_command(state::UndoCommand::Batch(cmds));
        self.compile();
        count
    }

    pub fn pin_signal_probe(&mut self, comp_id: usize, port_idx: usize, label: impl Into<String>) {
        if self
            .engine
            .pinned_probes
            .iter()
            .any(|p| p.src_comp_id == comp_id && p.src_port == port_idx)
        {
            self.ui.show_logic_analyzer = true;
            return;
        }
        let gate_idx = self
            .engine
            .port_to_sim_gate_map
            .get(&(comp_id, port_idx))
            .copied()
            .or_else(|| self.engine.visual_to_sim_map.get(&comp_id).copied())
            .unwrap_or(0);
        self.engine.pinned_probes.push(state::PinnedProbe {
            label: label.into(),
            gate_idx,
            src_comp_id: comp_id,
            src_port: port_idx,
        });
        self.ui.show_logic_analyzer = true;
        if let Some(ref worker) = self.engine.worker {
            worker.send(crate::engine::worker::SimCommand::SetProbes(
                self.engine.pinned_probe_gates(),
            ));
        }
    }

    pub fn unpin_signal_probe(&mut self, idx: usize) {
        if idx < self.engine.pinned_probes.len() {
            self.engine.pinned_probes.remove(idx);
            self.engine.local_probe_history.clear();
            if let Some(ref worker) = self.engine.worker {
                worker.send(crate::engine::worker::SimCommand::SetProbes(
                    self.engine.pinned_probe_gates(),
                ));
            }
        }
    }

    pub fn recorded_probe_samples(&self) -> Vec<(u64, Vec<u8>)> {
        if let Some(ref snap) = self.engine.latest_snapshot
            && !snap.probe_history.is_empty()
        {
            return snap.probe_history.clone();
        }
        self.engine.local_probe_history.iter().cloned().collect()
    }

    /// Returns true when the application needs another continuous repaint frame
    /// (e.g., active simulation playback, continuous timers, or active canvas animations/drags).
    pub fn should_request_repaint(&self) -> bool {
        let is_editor = self.ui.mode == state::AppMode::Editor;
        let sim_active = is_editor && self.engine.is_playing;
        let animating_canvas = is_editor
            && (self.canvas.hovered_port.is_some()
                || self.canvas.active_wire_drag.is_some()
                || self.canvas.dragging_comp_id.is_some()
                || self.canvas.selection_box_start.is_some()
                || self.canvas.dragging_wire.is_some()
                || self.canvas.dragging_annotation_idx.is_some()
                || self.canvas.target_pan.is_some()
                || self.canvas.target_zoom.is_some());
        sim_active
            || animating_canvas
            || self.ui.resolution_revert_timer.is_some()
            || self.ui.debug_continuous_log
    }

    /// Executes one full frame of the eframe application (UI panels, input, simulation ticks, and 2D canvas rendering).
    pub fn step_frame(&mut self, ctx: &egui::Context) {
        let screen_rect = ctx.screen_rect();
        self.ui.screen_size = (screen_rect.width(), screen_rect.height());
        let (time, dt) = ctx.input(|i| (i.time, i.stable_dt.clamp(1e-4, 0.25)));
        self.ui.elapsed_time = time;
        self.ui.frame_dt = dt;
        self.ui.fps = (1.0 / dt).round() as i32;

        self.animate_camera_step(dt);

        // 1. Process and render egui panels & overlays (establishes `canvas_viewport` & `egui_wants_pointer`)
        self.draw_gui(ctx);

        // 2. Snapshot frame input from egui and update editor/simulation state before rendering the canvas (0-frame lag)
        self.canvas.frame_input = state::FrameInput::from_egui(ctx, self.canvas.last_mouse_pos);
        self.update();

        // 3. Draw 2D logic canvas in the background layer, clipped to the live editor viewport
        let bg_painter = ctx.layer_painter(egui::LayerId::background());
        let canvas_painter = if self.ui.mode == state::AppMode::Editor
            && let Some((vx, vy, vw, vh)) = self.ui.canvas_viewport
        {
            let vp_rect =
                egui::Rect::from_min_size(egui::pos2(vx, vy), egui::vec2(vw.max(1.0), vh.max(1.0)));
            bg_painter.with_clip_rect(vp_rect)
        } else {
            bg_painter
        };
        self.draw_on_painter(&canvas_painter);

        // 4. Flush any pending viewport commands (fullscreen / resolution changes)
        for cmd in self.ui.pending_viewport_commands.drain(..) {
            ctx.send_viewport_cmd(cmd);
        }
    }

    pub fn rebuild_comp_map(&mut self) {
        self.circuit.comp_map.clear();
        for (idx, comp) in self.circuit.components.iter().enumerate() {
            self.circuit.comp_map.insert(comp.id, idx);
        }
    }

    pub fn get_component_idx(&self, id: usize) -> Option<usize> {
        self.circuit.comp_map.get(&id).copied()
    }

    pub fn get_component(&self, id: usize) -> Option<&VisualComponent> {
        let idx = self.get_component_idx(id)?;
        self.circuit.components.get(idx)
    }

    pub fn get_component_mut(&mut self, id: usize) -> Option<&mut VisualComponent> {
        let idx = self.get_component_idx(id)?;
        self.circuit.components.get_mut(idx)
    }

    pub fn auto_arrange_components(&mut self) {
        if self.circuit.components.is_empty() {
            return;
        }
        self.push_history_snapshot();
        for i in 0..self.circuit.components.len() {
            let comp_type = self.circuit.components[i].comp_type;
            let bus_w = self.circuit.components[i].bus_width;
            let (w, h) = self.get_component_dimensions_with_width(comp_type, bus_w);
            self.circuit.components[i].width = self.circuit.components[i].width.max(w);
            self.circuit.components[i].height = self.circuit.components[i].height.max(h);
        }
        layout::auto_arrange(&mut self.circuit.components, &self.circuit.connections);
        self.circuit.wire_offsets.clear();
        self.circuit.wire_nudges.clear();
        self.recompute_wire_offsets(None);
        self.rebuild_spatial_grid();
    }

    fn setup_default_library(&mut self) {
        self.engine.library.push(Self::create_and_blueprint());
        self.engine.library.push(Self::create_or_blueprint());
        self.engine.library.push(Self::create_xor_blueprint());
        self.engine.library.push(Self::create_not_blueprint());
        self.engine.library.push(Self::create_nor_blueprint());
        self.engine.library.push(Self::create_xnor_blueprint());
    }

    fn create_and_blueprint() -> ChipBlueprint {
        ChipBlueprint {
            name: "AND".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 150.0),
                    clock_period: None,
                    bus_width: None,
                }, // Comp 0
                Component {
                    component_type: ComponentType::Nand,
                    pos: (400.0, 150.0),
                    clock_period: None,
                    bus_width: None,
                }, // Comp 1
            ],
            connections: vec![
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(1),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                    target: TargetPort::ChipOutput(0),
                },
            ],
        }
    }

    fn create_or_blueprint() -> ChipBlueprint {
        ChipBlueprint {
            name: "OR".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 100.0),
                    clock_period: None,
                    bus_width: None,
                }, // A inverter
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 250.0),
                    clock_period: None,
                    bus_width: None,
                }, // B inverter
                Component {
                    component_type: ComponentType::Nand,
                    pos: (400.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                }, // final NAND
            ],
            connections: vec![
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(1),
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(1),
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 2,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 2,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 2,
                        port_idx: 0,
                    },
                    target: TargetPort::ChipOutput(0),
                },
            ],
        }
    }

    fn create_xor_blueprint() -> ChipBlueprint {
        ChipBlueprint {
            name: "XOR".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 0: Shared inputs
                Component {
                    component_type: ComponentType::Nand,
                    pos: (350.0, 100.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 1: Top branch
                Component {
                    component_type: ComponentType::Nand,
                    pos: (350.0, 250.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 2: Bottom branch
                Component {
                    component_type: ComponentType::Nand,
                    pos: (500.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 3: Combiner
            ],
            connections: vec![
                // A -> NAND 0 input 0, and NAND 1 input 0
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                },
                // B -> NAND 0 input 1, and NAND 2 input 1
                Connection {
                    source: SourcePort::ChipInput(1),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(1),
                    target: TargetPort::ComponentInput {
                        component_idx: 2,
                        port_idx: 1,
                    },
                },
                // NAND 0 output -> NAND 1 input 1, and NAND 2 input 0
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 2,
                        port_idx: 0,
                    },
                },
                // NAND 1 output -> NAND 3 input 0
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 3,
                        port_idx: 0,
                    },
                },
                // NAND 2 output -> NAND 3 input 1
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 2,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 3,
                        port_idx: 1,
                    },
                },
                // NAND 3 output -> Chip Output 0
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 3,
                        port_idx: 0,
                    },
                    target: TargetPort::ChipOutput(0),
                },
            ],
        }
    }

    fn create_not_blueprint() -> ChipBlueprint {
        ChipBlueprint {
            name: "NOT".to_string(),
            inputs: 1,
            outputs: 1,
            input_names: vec!["IN".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 150.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 0
            ],
            connections: vec![
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                    target: TargetPort::ChipOutput(0),
                },
            ],
        }
    }

    fn create_nor_blueprint() -> ChipBlueprint {
        ChipBlueprint {
            name: "NOR".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 100.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 0 (NOT A)
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 250.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 1 (NOT B)
                Component {
                    component_type: ComponentType::Nand,
                    pos: (400.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 2 (OR)
                Component {
                    component_type: ComponentType::Nand,
                    pos: (550.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 3 (NOT)
            ],
            connections: vec![
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(1),
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(1),
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 2,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 2,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 2,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 3,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 2,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 3,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 3,
                        port_idx: 0,
                    },
                    target: TargetPort::ChipOutput(0),
                },
            ],
        }
    }

    fn create_xnor_blueprint() -> ChipBlueprint {
        ChipBlueprint {
            name: "XNOR".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 0
                Component {
                    component_type: ComponentType::Nand,
                    pos: (350.0, 100.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 1
                Component {
                    component_type: ComponentType::Nand,
                    pos: (350.0, 250.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 2
                Component {
                    component_type: ComponentType::Nand,
                    pos: (500.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 3 (XOR)
                Component {
                    component_type: ComponentType::Nand,
                    pos: (650.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                }, // NAND 4 (NOT)
            ],
            connections: vec![
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(1),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ChipInput(1),
                    target: TargetPort::ComponentInput {
                        component_idx: 2,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 0,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 2,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 3,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 2,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 3,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 3,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 4,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 3,
                        port_idx: 0,
                    },
                    target: TargetPort::ComponentInput {
                        component_idx: 4,
                        port_idx: 1,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 4,
                        port_idx: 0,
                    },
                    target: TargetPort::ChipOutput(0),
                },
            ],
        }
    }

    /// Centralised remapping helper whenever library chip indices move or are deleted.
    /// `map[old_idx] = Some(new_idx)` if retained, or `None` if deleted.
    pub fn apply_library_index_map(&mut self, map: &[Option<usize>]) {
        // 1. Remap main canvas
        remap_visual_components_and_connections(
            &mut self.circuit.components,
            &mut self.circuit.connections,
            map,
        );

        // 2. Remap stashed main canvas if currently editing a blueprint
        if let Some(ref mut stashed) = self.canvas.stashed_main_canvas {
            remap_visual_components_and_connections(
                &mut stashed.components,
                &mut stashed.connections,
                map,
            );
        }

        // 3. Remap undo and redo history stacks
        for cmd in &mut self.history.undo_stack {
            cmd.remap_subchips(map);
        }
        for cmd in &mut self.history.redo_stack {
            cmd.remap_subchips(map);
        }

        // 4. Remap internal SubChip references inside engine.library and global_library
        for bp in &mut self.engine.library {
            remap_blueprint_subchips(bp, map);
        }
        for bp in &mut self.global_library.ungrouped {
            remap_blueprint_subchips(bp, map);
        }
        for folder in &mut self.global_library.folders {
            for bp in &mut folder.chips {
                remap_blueprint_subchips(bp, map);
            }
        }

        // 5. Remap selected_tool if it points to a SubChip
        if let Some(crate::editor::types::ActiveTool::PlaceComponent(ComponentType::SubChip(
            old_idx,
        ))) = self.canvas.selected_tool
        {
            match map.get(old_idx).copied().flatten() {
                Some(new_idx) => {
                    self.canvas.selected_tool =
                        Some(crate::editor::types::ActiveTool::PlaceComponent(
                            ComponentType::SubChip(new_idx),
                        ));
                }
                None => {
                    self.canvas.selected_tool = None;
                }
            }
        }

        // 6. Remap editing_target if editing a library chip
        if let state::EditingTarget::LibraryChip(old_idx) = self.canvas.editing_target {
            if let Some(Some(new_idx)) = map.get(old_idx) {
                self.canvas.editing_target = state::EditingTarget::LibraryChip(*new_idx);
            } else {
                self.canvas.editing_target = state::EditingTarget::MainCanvas;
            }
        }
    }

    pub fn remap_library_chip(&mut self, from: usize, to: usize) {
        let len = self.engine.library.len();
        if from == to || from >= len || to >= len {
            return;
        }

        let mut new_order: Vec<usize> = (0..len).collect();
        let item = new_order.remove(from);
        new_order.insert(to, item);

        let mut map = vec![None; len];
        for (new_idx, &old_idx) in new_order.iter().enumerate() {
            map[old_idx] = Some(new_idx);
        }

        let mut new_library = Vec::with_capacity(len);
        for &old_idx in &new_order {
            new_library.push(self.engine.library[old_idx].clone());
        }
        self.engine.library = new_library;

        // Also reorder inside ungrouped or folder if both indices belong to the same group
        if from < self.global_library.ungrouped.len() && to < self.global_library.ungrouped.len() {
            let chip = self.global_library.ungrouped.remove(from);
            self.global_library.ungrouped.insert(to, chip);
        }

        self.apply_library_index_map(&map);
        global_library::save_global_library(&self.global_library);
    }

    pub fn delete_library_chip(&mut self, flat_idx: usize) {
        let old_len = self.engine.library.len();
        if flat_idx >= old_len {
            return;
        }

        let _ = self.global_library.remove_at_flat_index(flat_idx);
        if flat_idx < self.engine.library.len() {
            self.engine.library.remove(flat_idx);
        }

        let mut map = Vec::with_capacity(old_len);
        for i in 0..old_len {
            if i < flat_idx {
                map.push(Some(i));
            } else if i == flat_idx {
                map.push(None);
            } else {
                map.push(Some(i - 1));
            }
        }

        self.apply_library_index_map(&map);
        global_library::save_global_library(&self.global_library);
        self.compile();
    }

    pub fn get_connection_ports(
        &self,
        conn: &types::VisualConnection,
        src: &types::VisualComponent,
        tgt: &types::VisualComponent,
    ) -> (Vec2, Vec2) {
        let (_, src_outputs) =
            self.get_component_ports_count_with_width(src.comp_type, Some(src.bus_width()));
        let (tgt_inputs, _) =
            self.get_component_ports_count_with_width(tgt.comp_type, Some(tgt.bus_width()));

        let src_is_junc = src.comp_type == ComponentType::Junction;
        let tgt_is_junc = tgt.comp_type == ComponentType::Junction;

        if src_is_junc && tgt_is_junc {
            let src_pos = src.output_port_pos(conn.src_port, src_outputs);
            let tgt_pos = tgt.input_port_pos(conn.tgt_port, tgt_inputs);
            (src_pos, tgt_pos)
        } else if src_is_junc {
            let tgt_pos = tgt.input_port_pos(conn.tgt_port, tgt_inputs);
            let src_pos = self.get_junction_connect_pos(src, tgt_pos);
            (src_pos, tgt_pos)
        } else if tgt_is_junc {
            let src_pos = src.output_port_pos(conn.src_port, src_outputs);
            let tgt_pos = self.get_junction_connect_pos(tgt, src_pos);
            (src_pos, tgt_pos)
        } else {
            let src_pos = src.output_port_pos(conn.src_port, src_outputs);
            let tgt_pos = tgt.input_port_pos(conn.tgt_port, tgt_inputs);
            (src_pos, tgt_pos)
        }
    }

    fn get_junction_connect_pos(&self, junc: &types::VisualComponent, other_pos: Vec2) -> Vec2 {
        let horizontal = junc.width >= junc.height;
        if horizontal {
            let x = other_pos.x.clamp(junc.pos.x, junc.pos.x + junc.width);
            Vec2::new(x, junc.pos.y + junc.height / 2.0)
        } else {
            let y = other_pos.y.clamp(junc.pos.y, junc.pos.y + junc.height);
            Vec2::new(junc.pos.x + junc.width / 2.0, y)
        }
    }
}
