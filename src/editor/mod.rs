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
mod ui_assembler;
mod ui_catalog;
mod ui_debugger;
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

        let settings = state::load_app_settings();
        editor.apply_loaded_settings(&settings);

        // Default first-launch library starts empty (Pure-NAND mode); load user's saved global library if present.
        editor.engine.library = editor.global_library.to_flat_list();
        editor.rebuild_comp_map();
        editor.compile();
        editor.mark_workspace_saved();
        editor
    }

    pub fn apply_loaded_settings(&mut self, settings: &state::AppSettings) {
        self.ui.is_fullscreen = settings.is_fullscreen;
        self.ui.resolution_idx = settings.resolution_idx.min(4);
        self.ui.ui_scale = settings.ui_scale.clamp(0.6, 2.5);
        self.ui.temp_is_fullscreen = self.ui.is_fullscreen;
        self.ui.temp_resolution_idx = self.ui.resolution_idx;
        self.ui.temp_ui_scale = self.ui.ui_scale;
        self.ui.prev_is_fullscreen = self.ui.is_fullscreen;
        self.ui.prev_resolution_idx = self.ui.resolution_idx;
        self.ui.show_grid = settings.show_grid;
        self.ui.snap_to_grid = settings.snap_to_grid;
        self.ui.show_minimap = settings.show_minimap;
        self.ui.show_wire_bridges = settings.show_wire_bridges;
        self.ui.smooth_camera = settings.smooth_camera;
        self.ui.show_left_rail = settings.show_left_rail;
        self.ui.show_right_rail = settings.show_right_rail;
        self.ui.debug_single_thread = settings.single_threaded_sim;
        self.engine.ticks_per_frame = settings.default_ticks_per_frame.clamp(1, 50_000);
        self.engine.sim_speed_tps = if self.engine.ticks_per_frame <= 1 {
            60.0
        } else {
            ((self.engine.ticks_per_frame as f32) * 60.0).clamp(60.0, 600_000.0)
        };
        self.engine
            .simulator
            .set_single_threaded(settings.single_threaded_sim);
    }

    pub fn current_app_settings(&self) -> state::AppSettings {
        state::AppSettings {
            is_fullscreen: self.ui.is_fullscreen,
            resolution_idx: self.ui.resolution_idx.min(4),
            ui_scale: self.ui.ui_scale.clamp(0.6, 2.5),
            show_grid: self.ui.show_grid,
            snap_to_grid: self.ui.snap_to_grid,
            show_minimap: self.ui.show_minimap,
            show_wire_bridges: self.ui.show_wire_bridges,
            smooth_camera: self.ui.smooth_camera,
            show_left_rail: self.ui.show_left_rail,
            show_right_rail: self.ui.show_right_rail,
            default_ticks_per_frame: self.engine.ticks_per_frame.clamp(1, 50_000),
            single_threaded_sim: self.ui.debug_single_thread,
        }
    }

    pub fn save_current_settings(&self) {
        state::save_app_settings(&self.current_app_settings());
    }

    pub fn reset_settings_to_defaults(&mut self) {
        let defaults = state::AppSettings::default();
        self.apply_loaded_settings(&defaults);
        self.ui.resolution_revert_timer = None;
        self.ui
            .pending_viewport_commands
            .push(egui::ViewportCommand::Fullscreen(false));
        self.ui
            .pending_viewport_commands
            .push(egui::ViewportCommand::InnerSize(egui::vec2(1280.0, 720.0)));
        state::save_app_settings(&defaults);
    }

    fn hash_circuit_parts(
        components: &[types::VisualComponent],
        connections: &[types::VisualConnection],
        annotations: &[types::TextAnnotation],
        wire_nudges: &std::collections::HashMap<types::VisualConnection, f32>,
        color_overrides: &color_coding::ColorOverrides,
        extra_label: Option<&str>,
    ) -> u64 {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        components.len().hash(&mut hasher);
        for c in components {
            c.id.hash(&mut hasher);
            std::mem::discriminant(&c.comp_type).hash(&mut hasher);
            if let ComponentType::SubChip(sub_idx) = c.comp_type {
                sub_idx.hash(&mut hasher);
            }
            c.pos.x.to_bits().hash(&mut hasher);
            c.pos.y.to_bits().hash(&mut hasher);
            c.width.to_bits().hash(&mut hasher);
            c.height.to_bits().hash(&mut hasher);
            c.label.hash(&mut hasher);
            c.clock_period.hash(&mut hasher);
            c.bus_width.hash(&mut hasher);
            c.peripheral_cfg.hash(&mut hasher);
            if let Some(col) = c.color {
                for ch in col {
                    ch.to_bits().hash(&mut hasher);
                }
            } else {
                0u8.hash(&mut hasher);
            }
        }
        connections.len().hash(&mut hasher);
        for conn in connections {
            conn.hash(&mut hasher);
        }
        annotations.len().hash(&mut hasher);
        for ann in annotations {
            ann.text.hash(&mut hasher);
            ann.pos.x.to_bits().hash(&mut hasher);
            ann.pos.y.to_bits().hash(&mut hasher);
        }
        let mut nudges: Vec<_> = wire_nudges.iter().collect();
        nudges.sort_by_key(|(k, _)| (k.src_comp_id, k.src_port, k.tgt_comp_id, k.tgt_port));
        nudges.len().hash(&mut hasher);
        for (k, v) in nudges {
            k.hash(&mut hasher);
            v.to_bits().hash(&mut hasher);
        }
        let mut comp_cols: Vec<_> = color_overrides.component_colors.iter().collect();
        comp_cols.sort_by_key(|(id, _)| **id);
        comp_cols.len().hash(&mut hasher);
        for (id, col) in comp_cols {
            id.hash(&mut hasher);
            for ch in col {
                ch.to_bits().hash(&mut hasher);
            }
        }
        let mut wire_cols: Vec<_> = color_overrides.connection_colors.iter().collect();
        wire_cols.sort_by_key(|(k, _)| k.as_str());
        wire_cols.len().hash(&mut hasher);
        for (k, col) in wire_cols {
            k.hash(&mut hasher);
            for ch in col {
                ch.to_bits().hash(&mut hasher);
            }
        }
        extra_label.hash(&mut hasher);
        hasher.finish()
    }

    pub fn compute_main_workspace_hash(&self) -> u64 {
        if matches!(
            self.canvas.editing_target,
            state::EditingTarget::LibraryChip(_)
        ) && let Some(ref stashed) = self.canvas.stashed_main_canvas
        {
            return Self::hash_circuit_parts(
                &stashed.components,
                &stashed.connections,
                &stashed.annotations,
                &stashed.wire_nudges,
                &self.circuit.color_overrides,
                None,
            );
        }
        Self::hash_circuit_parts(
            &self.circuit.components,
            &self.circuit.connections,
            &self.circuit.annotations,
            &self.circuit.wire_nudges,
            &self.circuit.color_overrides,
            None,
        )
    }

    fn compute_active_blueprint_hash(&self) -> u64 {
        Self::hash_circuit_parts(
            &self.circuit.components,
            &self.circuit.connections,
            &self.circuit.annotations,
            &self.circuit.wire_nudges,
            &color_coding::ColorOverrides::default(),
            Some(&self.ui.chip_name_input),
        )
    }

    pub fn current_shape_counts(&self) -> state::CircuitShapeCounts {
        state::CircuitShapeCounts {
            components: self.circuit.components.len(),
            connections: self.circuit.connections.len(),
            annotations: self.circuit.annotations.len(),
            wire_nudges: self.circuit.wire_nudges.len(),
            comp_colors: self.circuit.color_overrides.component_colors.len(),
            wire_colors: self.circuit.color_overrides.connection_colors.len(),
        }
    }

    pub fn mark_workspace_saved(&mut self) {
        self.ui.saved_workspace_hash = self.compute_main_workspace_hash();
        if matches!(
            self.canvas.editing_target,
            state::EditingTarget::LibraryChip(_)
        ) && let Some(stashed_rev) = self.ui.stashed_main_revision
        {
            self.ui.saved_revision = stashed_rev.0;
            self.ui.saved_shape_counts = stashed_rev.1;
        } else {
            self.ui.saved_revision = self.ui.circuit_revision;
            self.ui.saved_shape_counts = self.current_shape_counts();
        }
    }

    pub fn has_unsaved_main_workspace_changes(&self) -> bool {
        if matches!(
            self.canvas.editing_target,
            state::EditingTarget::LibraryChip(_)
        ) && let Some((rev, counts)) = self.ui.stashed_main_revision
        {
            return rev != self.ui.saved_revision
                || counts.components != self.ui.saved_shape_counts.components
                || counts.connections != self.ui.saved_shape_counts.connections
                || counts.annotations != self.ui.saved_shape_counts.annotations
                || counts.wire_nudges != self.ui.saved_shape_counts.wire_nudges
                || self.circuit.color_overrides.component_colors.len()
                    != self.ui.saved_shape_counts.comp_colors
                || self.circuit.color_overrides.connection_colors.len()
                    != self.ui.saved_shape_counts.wire_colors;
        }
        self.ui.circuit_revision != self.ui.saved_revision
            || self.current_shape_counts() != self.ui.saved_shape_counts
    }

    pub fn has_unsaved_blueprint_changes(&self) -> bool {
        matches!(
            self.canvas.editing_target,
            state::EditingTarget::LibraryChip(_)
        ) && (self
            .ui
            .opened_blueprint_revision
            .is_some_and(|(rev, counts)| {
                rev != self.ui.circuit_revision || counts != self.current_shape_counts()
            })
            || self
                .ui
                .opened_blueprint_name
                .as_deref()
                .is_some_and(|n| n != self.ui.chip_name_input))
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.has_unsaved_main_workspace_changes() || self.has_unsaved_blueprint_changes()
    }

    pub fn has_open_workspace(&self) -> bool {
        if matches!(
            self.canvas.editing_target,
            state::EditingTarget::LibraryChip(_)
        ) {
            return true;
        }
        !self.circuit.components.is_empty()
            || !self.circuit.connections.is_empty()
            || !self.circuit.annotations.is_empty()
            || self.has_unsaved_main_workspace_changes()
    }

    /// Resets the active workspace to a clean empty schematic while preserving
    /// the background simulation worker, global library, and user display settings.
    pub fn reset_workspace(&mut self) {
        self.circuit = circuit_model::CircuitModel::default();
        self.history = state::HistoryManager::default();
        self.canvas = CanvasState::default();

        let worker = self.engine.worker.take();
        let is_playing = self.engine.is_playing;
        let ticks_per_frame = self.engine.ticks_per_frame;
        let sim_speed_tps = self.engine.sim_speed_tps;
        self.engine = EngineState::default();
        self.engine.worker = worker;
        self.engine.is_playing = is_playing;
        self.engine.ticks_per_frame = ticks_per_frame;
        self.engine.sim_speed_tps = sim_speed_tps;
        self.engine.peripheral_reset_pending = true;
        self.engine.library = self.global_library.to_flat_list();

        self.ui.chip_name_input = "MY_CHIP".to_string();
        self.ui.show_context_menu = None;
        self.ui.show_command_palette = false;
        self.ui.opened_blueprint_hash = None;
        self.ui.opened_blueprint_revision = None;
        self.ui.opened_blueprint_name = None;
        self.ui.stashed_main_revision = None;
        self.ui.pending_unsaved_action = None;
        self.ui.android_pending_after_save = None;
        self.ui.allow_close_now = false;

        self.rebuild_comp_map();
        self.ui.suppress_compile_revision_bump = true;
        self.compile();
        self.ui.suppress_compile_revision_bump = false;
        self.ui.circuit_revision = 0;
        self.rebuild_spatial_grid();
        self.mark_workspace_saved();
    }

    /// Power-cycles simulation runtime (latches, counters, clocks, displays, UART, volatile RAM)
    /// back to tick 0 while keeping circuit wiring, loaded ROM images, and Switch Input states.
    pub fn reset_simulation(&mut self) {
        let prev_inputs: Vec<(usize, bool)> = self
            .circuit
            .components
            .iter()
            .filter(|c| c.comp_type == ComponentType::Input)
            .filter_map(|c| {
                self.engine
                    .visual_to_sim_map
                    .get(&c.id)
                    .map(|&g| (c.id, self.engine.simulator.get_state(g)))
            })
            .collect();

        self.engine.simulator = crate::engine::Simulator::new();
        self.engine.visual_to_sim_map.clear();
        self.engine.port_to_sim_gate_map.clear();
        self.engine.component_ports.clear();
        self.engine.compiled_components.clear();
        self.engine.compiled_peripheral_cfgs.clear();
        self.engine.active_clocks.clear();
        self.engine.instance_tree = Default::default();
        self.engine.propagation_error = None;
        self.engine.sim_tick_counter = 0;
        self.engine.last_sent_playing = None;
        self.engine.peripheral_reset_pending = true;
        self.engine.latest_snapshot = None;
        self.engine.local_probe_history.clear();
        self.ui.display_textures.borrow_mut().clear();

        let prev_suppress = self.ui.suppress_compile_revision_bump;
        self.ui.suppress_compile_revision_bump = true;
        self.compile();
        self.ui.suppress_compile_revision_bump = prev_suppress;

        // Restore active Switch Inputs after power-on settle so circuits whose reset logic
        // depends on EN/RUN=0 at t=0 settle cleanly before re-enabling switches. If settle()
        // failed under all-low inputs (e.g. active-low RST_N), settle with restored inputs.
        let settle_failed_low = self.engine.propagation_error.is_some();
        let mut restored_any = false;
        for (comp_id, was_high) in prev_inputs {
            if was_high && let Some(&gate_idx) = self.engine.visual_to_sim_map.get(&comp_id) {
                self.engine.simulator.set_input(gate_idx, true);
                if let Some(ref worker) = self.engine.worker {
                    worker.send(crate::engine::worker::SimCommand::SetInput {
                        gate_idx,
                        value: true,
                    });
                }
                restored_any = true;
            }
        }
        if restored_any {
            let res = if settle_failed_low {
                self.engine.simulator.settle()
            } else {
                self.engine.simulator.propagate_events(100)
            };
            match res {
                Ok(_) => self.engine.propagation_error = None,
                Err(e) => self.engine.propagation_error = Some(e),
            }
        }
    }

    fn execute_workspace_action(&mut self, action: state::PendingUnsavedAction) {
        match action {
            state::PendingUnsavedAction::ExitApp => {
                self.ui.allow_close_now = true;
                self.ui
                    .pending_viewport_commands
                    .push(egui::ViewportCommand::Close);
            }
            state::PendingUnsavedAction::GoToMainMenu => {
                self.ui.show_context_menu = None;
                self.ui.show_command_palette = false;
                self.ui.mode = state::AppMode::MainMenu;
            }
            state::PendingUnsavedAction::NewWorkspace => {
                self.reset_workspace();
                self.ui.mode = state::AppMode::Editor;
            }
            state::PendingUnsavedAction::LoadProject { enter_editor } => {
                #[cfg(target_os = "android")]
                {
                    self.ui.show_android_file_dialog = Some(state::AndroidFileDialogMode::Load);
                    self.ui.android_file_dialog_status.clear();
                    let _ = enter_editor;
                }
                #[cfg(not(target_os = "android"))]
                if self.load_project() && enter_editor {
                    self.ui.mode = state::AppMode::Editor;
                }
            }
            state::PendingUnsavedAction::CancelBlueprintTab => {
                self.cancel_and_return();
            }
            state::PendingUnsavedAction::GenerateStressTest(size) => {
                self.generate_stress_test(size);
            }
            state::PendingUnsavedAction::GenerateOscillationTest => {
                self.generate_oscillation_test();
            }
        }
    }

    pub fn request_unsaved_guard_or_run(&mut self, action: state::PendingUnsavedAction) {
        let dirty = match action {
            state::PendingUnsavedAction::CancelBlueprintTab => self.has_unsaved_blueprint_changes(),
            _ => self.has_unsaved_changes(),
        };
        if dirty {
            self.ui.pending_unsaved_action = Some(action);
        } else {
            self.execute_workspace_action(action);
        }
    }

    pub fn request_go_to_main_menu(&mut self) {
        self.request_unsaved_guard_or_run(state::PendingUnsavedAction::GoToMainMenu);
    }

    pub fn request_new_workspace(&mut self) {
        self.request_unsaved_guard_or_run(state::PendingUnsavedAction::NewWorkspace);
    }

    pub fn request_load_project(&mut self, enter_editor: bool) {
        self.request_unsaved_guard_or_run(state::PendingUnsavedAction::LoadProject {
            enter_editor,
        });
    }

    pub fn request_cancel_blueprint_tab(&mut self) {
        self.request_unsaved_guard_or_run(state::PendingUnsavedAction::CancelBlueprintTab);
    }

    pub fn request_exit_app(&mut self) {
        self.request_unsaved_guard_or_run(state::PendingUnsavedAction::ExitApp);
    }

    pub fn cancel_unsaved_action(&mut self) {
        self.ui.pending_unsaved_action = None;
        self.ui.android_pending_after_save = None;
        self.ui.allow_close_now = false;
    }

    pub fn confirm_discard_unsaved_and_execute(&mut self) {
        let Some(action) = self.ui.pending_unsaved_action.take() else {
            return;
        };
        match action {
            state::PendingUnsavedAction::GoToMainMenu => {
                self.reset_workspace();
                self.ui.mode = state::AppMode::MainMenu;
            }
            state::PendingUnsavedAction::ExitApp
            | state::PendingUnsavedAction::NewWorkspace
            | state::PendingUnsavedAction::LoadProject { .. }
            | state::PendingUnsavedAction::CancelBlueprintTab
            | state::PendingUnsavedAction::GenerateStressTest(_)
            | state::PendingUnsavedAction::GenerateOscillationTest => {
                self.execute_workspace_action(action);
            }
        }
    }

    pub fn confirm_save_unsaved_and_execute(&mut self) {
        let Some(action) = self.ui.pending_unsaved_action else {
            return;
        };

        if matches!(
            self.canvas.editing_target,
            state::EditingTarget::LibraryChip(_)
        ) {
            self.save_and_repack_blueprint();
            if action == state::PendingUnsavedAction::CancelBlueprintTab {
                self.ui.pending_unsaved_action = None;
                return;
            }
            // If main workspace was otherwise clean/empty after saving the chip tab, proceed immediately
            if !self.has_unsaved_main_workspace_changes() {
                self.ui.pending_unsaved_action = None;
                self.execute_workspace_action(action);
                return;
            }
        }

        #[cfg(target_os = "android")]
        {
            self.ui.pending_unsaved_action = None;
            self.ui.android_pending_after_save = Some(action);
            self.ui.show_android_file_dialog = Some(state::AndroidFileDialogMode::Save);
            self.ui.android_file_dialog_status.clear();
        }
        #[cfg(not(target_os = "android"))]
        if self.save_project() {
            self.ui.pending_unsaved_action = None;
            self.execute_workspace_action(action);
        }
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
            self.engine.worker = Some(worker);
            self.sync_worker_controls();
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
                id: "action:main_menu".into(),
                title: "Return to Main Menu".into(),
                category: "Navigation".into(),
                shortcut: None,
            },
            CommandPaletteItem {
                id: "action:global_vault".into(),
                title: "Open Global Chip Vault".into(),
                category: "Navigation".into(),
                shortcut: None,
            },
            CommandPaletteItem {
                id: "action:new_workspace".into(),
                title: "New Workspace".into(),
                category: "File".into(),
                shortcut: None,
            },
            CommandPaletteItem {
                id: "action:save_project".into(),
                title: "Save Project".into(),
                category: "File".into(),
                shortcut: Some("Ctrl+S"),
            },
            CommandPaletteItem {
                id: "action:load_project".into(),
                title: "Load Project".into(),
                category: "File".into(),
                shortcut: Some("Ctrl+L"),
            },
            CommandPaletteItem {
                id: "action:open_settings".into(),
                title: "Open Settings".into(),
                category: "Navigation".into(),
                shortcut: None,
            },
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
            "action:main_menu" => self.request_go_to_main_menu(),
            "action:global_vault" => {
                self.ui.global_lib_return_mode = state::AppMode::Editor;
                self.ui.global_lib_status.clear();
                self.ui.mode = state::AppMode::GlobalLibraryManager;
            }
            "action:new_workspace" => self.request_new_workspace(),
            "action:save_project" => {
                #[cfg(target_os = "android")]
                {
                    self.ui.show_android_file_dialog = Some(state::AndroidFileDialogMode::Save);
                    self.ui.android_file_dialog_status.clear();
                }
                #[cfg(not(target_os = "android"))]
                {
                    let _ = self.save_project();
                }
            }
            "action:load_project" => self.request_load_project(true),
            "action:open_settings" => {
                self.ui.show_settings = true;
                self.ui.temp_is_fullscreen = self.ui.is_fullscreen;
                self.ui.temp_resolution_idx = self.ui.resolution_idx;
                self.ui.temp_ui_scale = self.ui.ui_scale;
            }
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
        let (_, out_total) = self.get_component_ports_count_for(out_comp);
        let (in_total, _) = self.get_component_ports_count_for(in_comp);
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
        let sim_active = is_editor && self.engine.is_playing && self.engine.worker.is_none();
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

        if ctx.input(|i| i.viewport().close_requested())
            && !self.ui.allow_close_now
            && self.has_unsaved_changes()
        {
            self.ui
                .pending_viewport_commands
                .push(egui::ViewportCommand::CancelClose);
            self.ui.pending_unsaved_action = Some(state::PendingUnsavedAction::ExitApp);
        }

        self.animate_camera_step(dt);
        self.update_resolution_revert_timer();

        // 1. Process and render egui panels & overlays (establishes `canvas_viewport` & `egui_wants_pointer`)
        self.draw_gui(ctx);

        // 2. Snapshot frame input from egui and update editor/simulation state before rendering the canvas (0-frame lag)
        self.canvas.frame_input = state::FrameInput::from_egui(ctx, self.canvas.last_mouse_pos);
        self.update();

        // 3. Draw 2D logic canvas (in Editor) or only the background grid (in overlay screens)
        let bg_painter = ctx.layer_painter(egui::LayerId::background());
        if self.ui.mode == state::AppMode::Editor {
            let is_mobile = self
                .ui
                .force_mobile_for_test
                .unwrap_or_else(|| self.screen_width() < 720.0);
            let canvas_painter =
                if !is_mobile && let Some((vx, vy, vw, vh)) = self.ui.canvas_viewport {
                    let vp_rect = egui::Rect::from_min_size(
                        egui::pos2(vx, vy),
                        egui::vec2(vw.max(1.0), vh.max(1.0)),
                    );
                    bg_painter.with_clip_rect(vp_rect)
                } else {
                    bg_painter
                };
            self.draw_on_painter(&canvas_painter);
        } else {
            self.draw_background_grid(&bg_painter);
        }

        // 4. Flush any pending viewport commands (fullscreen / resolution / close interception)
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
            let (w, h) = self.get_component_dimensions_for(&self.circuit.components[i]);
            self.circuit.components[i].width = self.circuit.components[i].width.max(w);
            self.circuit.components[i].height = self.circuit.components[i].height.max(h);
        }
        layout::auto_arrange(&mut self.circuit.components, &self.circuit.connections);
        self.circuit.wire_offsets.clear();
        self.circuit.wire_nudges.clear();
        self.recompute_wire_offsets(None);
        self.rebuild_spatial_grid();
    }

    /// Imports pure-NAND starter logic gates (AND, OR, XOR, NOT, NOR, XNOR) into the global library.
    /// Returns the number of newly added starter blueprints.
    pub fn import_starter_gates(&mut self) -> usize {
        let starters = vec![
            Self::create_and_blueprint(),
            Self::create_or_blueprint(),
            Self::create_xor_blueprint(),
            Self::create_not_blueprint(),
            Self::create_nor_blueprint(),
            Self::create_xnor_blueprint(),
        ];
        let old_ungrouped_len = self.global_library.ungrouped.len();
        let old_flat_len = self.engine.library.len();
        let _ = self.global_library.import_from_project(&starters);
        if self.ui.persist_global_library {
            global_library::save_global_library(&self.global_library);
        }
        self.engine.library = self.global_library.to_flat_list();
        let new_flat_len = self.engine.library.len();
        let added = new_flat_len.saturating_sub(old_flat_len);

        if added > 0 && old_flat_len > old_ungrouped_len {
            let remap_sub = |idx: &mut usize| {
                if *idx >= old_ungrouped_len {
                    *idx += added;
                }
            };
            for comp in &mut self.circuit.components {
                if let ComponentType::SubChip(ref mut idx) = comp.comp_type {
                    remap_sub(idx);
                }
            }
            if let Some(ref mut stashed) = self.canvas.stashed_main_canvas {
                for comp in &mut stashed.components {
                    if let ComponentType::SubChip(ref mut idx) = comp.comp_type {
                        remap_sub(idx);
                    }
                }
            }
            for tab in &mut self.canvas.open_tabs {
                if let state::EditingTarget::LibraryChip(idx) = tab {
                    remap_sub(idx);
                }
            }
            if let state::EditingTarget::LibraryChip(ref mut idx) = self.canvas.editing_target {
                remap_sub(idx);
            }
            if let Some(types::ActiveTool::PlaceComponent(ComponentType::SubChip(ref mut idx))) =
                self.canvas.selected_tool
            {
                remap_sub(idx);
            }
            self.bump_circuit_revision();
            self.compile();
        }
        self.ui.global_lib_status = if added > 0 {
            format!("Imported {added} NAND-built starter gates.")
        } else {
            "Starter gates are already in your library.".to_string()
        };
        added
    }

    pub fn bump_circuit_revision(&mut self) {
        self.ui.next_revision_id = self.ui.next_revision_id.saturating_add(1);
        self.ui.circuit_revision = self.ui.next_revision_id;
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
                    peripheral_cfg: None,
                }, // Comp 0
                Component {
                    component_type: ComponentType::Nand,
                    pos: (400.0, 150.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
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
                    peripheral_cfg: None,
                }, // A inverter
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 250.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // B inverter
                Component {
                    component_type: ComponentType::Nand,
                    pos: (400.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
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
                    peripheral_cfg: None,
                }, // NAND 0: Shared inputs
                Component {
                    component_type: ComponentType::Nand,
                    pos: (350.0, 100.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // NAND 1: Top branch
                Component {
                    component_type: ComponentType::Nand,
                    pos: (350.0, 250.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // NAND 2: Bottom branch
                Component {
                    component_type: ComponentType::Nand,
                    pos: (500.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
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
                    peripheral_cfg: None,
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
                    peripheral_cfg: None,
                }, // NAND 0 (NOT A)
                Component {
                    component_type: ComponentType::Nand,
                    pos: (200.0, 250.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // NAND 1 (NOT B)
                Component {
                    component_type: ComponentType::Nand,
                    pos: (400.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // NAND 2 (OR)
                Component {
                    component_type: ComponentType::Nand,
                    pos: (550.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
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
                    peripheral_cfg: None,
                }, // NAND 0
                Component {
                    component_type: ComponentType::Nand,
                    pos: (350.0, 100.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // NAND 1
                Component {
                    component_type: ComponentType::Nand,
                    pos: (350.0, 250.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // NAND 2
                Component {
                    component_type: ComponentType::Nand,
                    pos: (500.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // NAND 3 (XOR)
                Component {
                    component_type: ComponentType::Nand,
                    pos: (650.0, 175.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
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

        // Keep GlobalLibrary and Engine library strictly synchronized when reordering within a group
        let global_len = self.global_library.to_flat_list().len();
        if global_len == len {
            let from_loc = self.global_library.flat_index_to_location(from);
            let to_loc = self.global_library.flat_index_to_location(to);
            match (from_loc, to_loc) {
                (
                    Some(global_library::ChipLocation::Ungrouped(f_idx)),
                    Some(global_library::ChipLocation::Ungrouped(t_idx)),
                ) => {
                    let chip = self.global_library.ungrouped.remove(f_idx);
                    self.global_library.ungrouped.insert(t_idx, chip);
                }
                (
                    Some(global_library::ChipLocation::InFolder(f_fi, f_ci)),
                    Some(global_library::ChipLocation::InFolder(t_fi, t_ci)),
                ) if f_fi == t_fi => {
                    let chip = self.global_library.folders[f_fi].chips.remove(f_ci);
                    self.global_library.folders[t_fi].chips.insert(t_ci, chip);
                }
                _ => {
                    return;
                }
            }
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
        let (_, src_outputs) = self.get_component_ports_count_for(src);
        let (tgt_inputs, _) = self.get_component_ports_count_for(tgt);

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

    pub fn write_peripheral_memory(&mut self, comp_id: usize, offset: usize, words: Vec<u32>) {
        self.engine
            .simulator
            .write_peripheral_memory(comp_id, offset, &words);
        if self.engine.simulator.has_pending_events() {
            let _ = self.engine.simulator.propagate_events(100);
        }
        if let Some(comp) = self.get_component_mut(comp_id) {
            match &mut comp.peripheral_cfg {
                Some(crate::engine::PeripheralConfig::Rom {
                    data_bits, data, ..
                }) => {
                    let mask = crate::engine::PeripheralConfig::data_mask(*data_bits);
                    let needed = offset + words.len();
                    if data.len() < needed {
                        data.resize(needed, 0);
                    }
                    for (i, &w) in words.iter().enumerate() {
                        data[offset + i] = w & mask;
                    }
                }
                Some(crate::engine::PeripheralConfig::Ram {
                    data_bits,
                    initial_data,
                    ..
                }) => {
                    let mask = crate::engine::PeripheralConfig::data_mask(*data_bits);
                    let needed = offset + words.len();
                    if initial_data.len() < needed {
                        initial_data.resize(needed, 0);
                    }
                    for (i, &w) in words.iter().enumerate() {
                        initial_data[offset + i] = w & mask;
                    }
                }
                _ => {}
            }
            let updated_cfg = comp.peripheral_cfg.clone();
            self.engine
                .compiled_peripheral_cfgs
                .insert(comp_id, updated_cfg);
            self.bump_circuit_revision();
        }
        if let Some(ref worker) = self.engine.worker {
            worker.send(crate::engine::worker::SimCommand::WriteMemory {
                comp_id,
                offset,
                words,
            });
        }
    }

    pub fn clear_peripheral_memory(&mut self, comp_id: usize) {
        if let Some(p) = self.engine.simulator.find_peripheral_mut(comp_id) {
            p.clear_memory();
        }
        if let Some(comp) = self.get_component_mut(comp_id) {
            match &mut comp.peripheral_cfg {
                Some(crate::engine::PeripheralConfig::Rom { data, .. }) => data.clear(),
                Some(crate::engine::PeripheralConfig::Ram { initial_data, .. }) => {
                    initial_data.clear()
                }
                _ => {}
            }
            let updated_cfg = comp.peripheral_cfg.clone();
            self.engine
                .compiled_peripheral_cfgs
                .insert(comp_id, updated_cfg);
            self.bump_circuit_revision();
        }
        if let Some(ref worker) = self.engine.worker
            && let Some(comp) = self.get_component(comp_id)
        {
            match comp.comp_type {
                ComponentType::Display => {
                    worker.send(crate::engine::worker::SimCommand::ClearDisplay { comp_id });
                }
                ComponentType::Uart => {
                    worker.send(crate::engine::worker::SimCommand::ClearUart { comp_id });
                }
                ComponentType::Rom | ComponentType::Ram => {
                    let total_words = match comp.peripheral_cfg {
                        Some(crate::engine::PeripheralConfig::Rom { addr_bits, .. })
                        | Some(crate::engine::PeripheralConfig::Ram { addr_bits, .. }) => {
                            1usize << addr_bits.clamp(4, 20)
                        }
                        _ => 256,
                    };
                    worker.send(crate::engine::worker::SimCommand::WriteMemory {
                        comp_id,
                        offset: 0,
                        words: vec![0u32; total_words],
                    });
                }
                _ => {}
            }
        }
    }

    pub fn set_keyboard_mask(&mut self, comp_id: usize, mask: u16) {
        self.engine.simulator.set_keyboard_mask(comp_id, mask);
        if self.engine.simulator.has_pending_events() {
            let _ = self.engine.simulator.propagate_events(100);
        }
        if let Some(ref worker) = self.engine.worker {
            worker.send(crate::engine::worker::SimCommand::SetKeyboardMask { comp_id, mask });
        }
    }

    pub fn clear_display(&mut self, comp_id: usize) {
        self.engine.simulator.clear_display(comp_id);
        if let Some(ref worker) = self.engine.worker {
            worker.send(crate::engine::worker::SimCommand::ClearDisplay { comp_id });
        }
    }

    pub fn clear_uart(&mut self, comp_id: usize) {
        self.engine.simulator.clear_uart(comp_id);
        if let Some(ref worker) = self.engine.worker {
            worker.send(crate::engine::worker::SimCommand::ClearUart { comp_id });
        }
    }

    pub fn read_display_frame(&self, comp_id: usize) -> Option<crate::engine::DisplayFrame> {
        if let Some(ref snap) = self.engine.latest_snapshot
            && let Some(frame) = snap.display_frames.get(&comp_id)
        {
            return Some((**frame).clone());
        }
        if let Some(p) = self.engine.simulator.find_peripheral(comp_id)
            && let crate::engine::PeripheralKind::Display {
                width,
                height,
                ref pixels,
                generation,
                ..
            } = p.kind
        {
            return Some(crate::engine::DisplayFrame {
                width,
                height,
                pixels: (**pixels).clone(),
                generation,
            });
        }
        None
    }

    pub fn read_uart_log(&self, comp_id: usize) -> String {
        if let Some(ref snap) = self.engine.latest_snapshot
            && let Some(log) = snap.uart_logs.get(&comp_id)
        {
            return log.clone();
        }
        self.engine
            .simulator
            .find_peripheral(comp_id)
            .and_then(|p| p.uart_string())
            .unwrap_or_default()
    }

    pub fn read_peripheral_last_addr(&self, comp_id: usize) -> Option<usize> {
        if let Some(ref snap) = self.engine.latest_snapshot
            && let Some(addr_opt) = snap.peripheral_last_addrs.get(&comp_id)
        {
            return *addr_opt;
        }
        self.engine
            .simulator
            .find_peripheral(comp_id)
            .and_then(|p| p.last_addr())
    }

    pub fn read_keyboard_mask(&self, comp_id: usize) -> u16 {
        if let Some(ref snap) = self.engine.latest_snapshot
            && let Some(&mask) = snap.keyboard_masks.get(&comp_id)
        {
            return mask;
        }
        self.engine
            .simulator
            .find_peripheral(comp_id)
            .and_then(|p| p.keyboard_mask())
            .unwrap_or(0)
    }

    pub fn request_memory_window(&self, comp_id: usize, start: usize, len: usize) {
        if let Some(ref worker) = self.engine.worker {
            worker.send(crate::engine::worker::SimCommand::ReadMemoryWindow {
                comp_id,
                start,
                len,
            });
        }
    }

    pub fn read_memory_window(
        &self,
        comp_id: usize,
        start: usize,
        len: usize,
    ) -> Option<crate::engine::MemoryWindow> {
        if let Some(ref snap) = self.engine.latest_snapshot
            && let Some(ref win) = snap.memory_window
            && win.comp_id == comp_id
            && win.start == start
        {
            return Some((**win).clone());
        }
        self.engine
            .simulator
            .read_memory_window(comp_id, start, len)
    }
}
