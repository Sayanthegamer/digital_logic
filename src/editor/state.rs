use crate::editor::color_coding::ContextMenuTarget;
use crate::editor::math::Vec2;
use crate::editor::types::{ActiveTool, TextAnnotation, VisualComponent, VisualConnection};
use crate::engine::compiler::SubchipTemplate;
use crate::engine::worker::{SimSnapshot, SimulationWorker};
use crate::engine::{ChipBlueprint, CompiledClock, Simulator};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct FrameInput {
    pub mouse_pos_screen: Vec2,
    pub scroll_delta_y: f32,
    pub left_pressed: bool,
    pub left_down: bool,
    pub left_released: bool,
    pub right_pressed: bool,
    pub right_down: bool,
    pub right_released: bool,
    pub shift_down: bool,
    pub ctrl_down: bool,
    pub alt_down: bool,
    pub delete_pressed: bool,
    pub space_pressed: bool,
    pub c_pressed: bool,
    pub f_pressed: bool,
    pub k_pressed: bool,
    pub escape_pressed: bool,
    pub s_pressed: bool,
    pub l_pressed: bool,
    pub g_pressed: bool,
    pub f6_pressed: bool,
    pub f11_pressed: bool,
    pub f12_pressed: bool,
    pub key1_or_i_pressed: bool,
    pub key2_or_o_pressed: bool,
    pub key3_or_n_pressed: bool,
    pub key4_or_k_pressed: bool,
    pub key5_or_t_pressed: bool,
    pub tab_pressed: bool,
    pub enter_pressed: bool,
    pub touch_points: Vec<Vec2>,
}

impl FrameInput {
    pub fn from_egui(ctx: &egui::Context, fallback_pos: Vec2) -> Self {
        ctx.input(|i| {
            let mouse_pos_screen = i
                .pointer
                .interact_pos()
                .or_else(|| i.pointer.hover_pos())
                .map(Vec2::from_pos2)
                .unwrap_or(fallback_pos);

            let mut touch_points = Vec::new();
            for event in &i.events {
                if let egui::Event::Touch { pos, phase, .. } = event
                    && matches!(phase, egui::TouchPhase::Start | egui::TouchPhase::Move)
                {
                    touch_points.push(Vec2::from_pos2(*pos));
                }
            }

            Self {
                mouse_pos_screen,
                scroll_delta_y: i.raw_scroll_delta.y,
                left_pressed: i.pointer.button_pressed(egui::PointerButton::Primary),
                left_down: i.pointer.button_down(egui::PointerButton::Primary),
                left_released: i.pointer.button_released(egui::PointerButton::Primary),
                right_pressed: i.pointer.button_pressed(egui::PointerButton::Secondary),
                right_down: i.pointer.button_down(egui::PointerButton::Secondary),
                right_released: i.pointer.button_released(egui::PointerButton::Secondary),
                shift_down: i.modifiers.shift,
                ctrl_down: i.modifiers.ctrl || i.modifiers.command,
                alt_down: i.modifiers.alt,
                delete_pressed: i.key_pressed(egui::Key::Delete)
                    || i.key_pressed(egui::Key::Backspace),
                space_pressed: i.key_pressed(egui::Key::Space),
                c_pressed: i.key_pressed(egui::Key::C),
                f_pressed: i.key_pressed(egui::Key::F),
                k_pressed: i.key_pressed(egui::Key::K),
                escape_pressed: i.key_pressed(egui::Key::Escape),
                s_pressed: i.key_pressed(egui::Key::S),
                l_pressed: i.key_pressed(egui::Key::L),
                g_pressed: i.key_pressed(egui::Key::G),
                f6_pressed: i.key_pressed(egui::Key::F6),
                f11_pressed: i.key_pressed(egui::Key::F11),
                f12_pressed: i.key_pressed(egui::Key::F12),
                key1_or_i_pressed: i.key_pressed(egui::Key::Num1) || i.key_pressed(egui::Key::I),
                key2_or_o_pressed: i.key_pressed(egui::Key::Num2) || i.key_pressed(egui::Key::O),
                key3_or_n_pressed: i.key_pressed(egui::Key::Num3) || i.key_pressed(egui::Key::N),
                key4_or_k_pressed: i.key_pressed(egui::Key::Num4) || i.key_pressed(egui::Key::K),
                key5_or_t_pressed: i.key_pressed(egui::Key::Num5) || i.key_pressed(egui::Key::T),
                tab_pressed: i.key_pressed(egui::Key::Tab),
                enter_pressed: i.key_pressed(egui::Key::Enter),
                touch_points,
            }
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CanvasSnapshot {
    pub components: Vec<VisualComponent>,
    pub connections: Vec<VisualConnection>,
    pub annotations: Vec<TextAnnotation>,
    pub next_component_id: usize,
    pub pan: Vec2,
    pub zoom: f32,
    pub wire_nudges: HashMap<VisualConnection, f32>,
    pub wire_offsets: HashMap<VisualConnection, f32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CircuitShapeCounts {
    pub components: usize,
    pub connections: usize,
    pub annotations: usize,
    pub wire_nudges: usize,
    pub comp_colors: usize,
    pub wire_colors: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum UndoCommand {
    MoveComponents(Vec<(usize, Vec2, Vec2)>),
    AddComponent {
        comp: VisualComponent,
    },
    RemoveComponents {
        comps: Vec<VisualComponent>,
        connections: Vec<VisualConnection>,
    },
    AddConnection {
        conn: VisualConnection,
        replaced: Vec<VisualConnection>,
    },
    RemoveConnections(Vec<VisualConnection>),
    Batch(Vec<UndoCommand>),
    FullSnapshot(Box<CanvasSnapshot>),
}

impl UndoCommand {
    pub fn remap_subchips(&mut self, map: &[Option<usize>]) {
        match self {
            UndoCommand::AddComponent { comp } => {
                if let crate::engine::ComponentType::SubChip(idx) = &mut comp.comp_type
                    && let Some(Some(new_idx)) = map.get(*idx)
                {
                    *idx = *new_idx;
                }
            }
            UndoCommand::RemoveComponents { comps, .. } => {
                for comp in comps {
                    if let crate::engine::ComponentType::SubChip(idx) = &mut comp.comp_type
                        && let Some(Some(new_idx)) = map.get(*idx)
                    {
                        *idx = *new_idx;
                    }
                }
            }
            UndoCommand::Batch(cmds) => {
                for c in cmds {
                    c.remap_subchips(map);
                }
            }
            UndoCommand::FullSnapshot(snap) => {
                crate::editor::remap_visual_components_and_connections(
                    &mut snap.components,
                    &mut snap.connections,
                    map,
                );
            }
            UndoCommand::MoveComponents(_)
            | UndoCommand::AddConnection { .. }
            | UndoCommand::RemoveConnections(_) => {}
        }
    }
}

pub struct HistoryManager {
    pub undo_stack: VecDeque<UndoCommand>,
    pub redo_stack: VecDeque<UndoCommand>,
    pub undo_revisions: VecDeque<(u64, u64)>,
    pub redo_revisions: VecDeque<(u64, u64)>,
    pub stashed_main_revisions: Option<(VecDeque<(u64, u64)>, VecDeque<(u64, u64)>)>,
    pub max_steps: usize,
}

impl Default for HistoryManager {
    fn default() -> Self {
        Self {
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            undo_revisions: VecDeque::new(),
            redo_revisions: VecDeque::new(),
            stashed_main_revisions: None,
            max_steps: 100,
        }
    }
}

#[derive(Clone, Debug)]
pub struct PinnedProbe {
    pub label: String,
    pub gate_idx: usize,
    pub src_comp_id: usize,
    pub src_port: usize,
}

#[derive(Clone, Debug)]
pub enum OwnedGateSpan {
    Range(usize, usize),
    List(Vec<usize>),
}

impl OwnedGateSpan {
    pub fn len(&self) -> usize {
        match self {
            OwnedGateSpan::Range(s, e) => e.saturating_sub(*s),
            OwnedGateSpan::List(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn for_each(&self, mut f: impl FnMut(usize)) {
        match self {
            OwnedGateSpan::Range(s, e) => {
                for g in *s..*e {
                    f(g);
                }
            }
            OwnedGateSpan::List(v) => {
                for &g in v {
                    f(g);
                }
            }
        }
    }
}

pub struct EngineState {
    pub library: Vec<ChipBlueprint>,
    pub simulator: Simulator,
    pub visual_to_sim_map: HashMap<usize, usize>, // Visual ID -> Sim gate index
    pub port_to_sim_gate_map: HashMap<(usize, usize), usize>, // (Visual ID, port_idx) -> Sim gate index
    pub component_ports: HashMap<usize, (Vec<Vec<(usize, u8)>>, Vec<crate::engine::OutputSource>)>,
    pub compiled_components:
        HashMap<usize, (crate::engine::ComponentType, Option<usize>, Option<usize>)>,
    pub compiled_peripheral_cfgs: HashMap<usize, Option<crate::engine::PeripheralConfig>>,
    pub peripheral_reset_pending: bool,
    pub subchip_owned_gates: HashMap<usize, OwnedGateSpan>,
    pub top_level_sleep_info: Vec<(usize, usize, bool, Vec<usize>, Vec<usize>)>,
    pub base_sleep_domains_count: usize,
    pub dynamic_resolvers: Vec<usize>,
    pub compiled_library_hash: u64,
    pub last_compile_was_incremental: bool,
    pub expanded_connections: Vec<VisualConnection>,
    pub instance_tree: crate::engine::types::InstanceTree,
    pub template_cache: HashMap<usize, SubchipTemplate>,
    pub raw_template_cache: HashMap<usize, SubchipTemplate>,
    pub active_clocks: Vec<CompiledClock>,
    pub is_playing: bool,
    pub ticks_per_frame: usize,
    pub sim_speed_tps: f32,
    pub last_sent_playing: Option<bool>,
    pub last_sent_ticks_per_frame: Option<usize>,
    pub last_sent_speed_limit_hz: Option<Option<u32>>,
    pub sim_tick_counter: usize,
    pub time_accumulator: f64,
    pub propagation_error: Option<String>,
    pub worker: Option<SimulationWorker>,
    pub latest_snapshot: Option<Arc<SimSnapshot>>,
    pub pinned_probes: Vec<PinnedProbe>,
    pub local_probe_history: VecDeque<(u64, Vec<u8>)>,
    pub execution_mode: crate::engine::ExecutionMode,
    pub last_sent_execution_mode: Option<crate::engine::ExecutionMode>,
    pub debugger: crate::engine::DebuggerState,
    pub active_isa: crate::engine::IsaDefinition,
    pub last_assembled_program: Option<crate::engine::AssembledProgram>,
}

impl EngineState {
    pub fn pinned_probe_gates(&self) -> Vec<usize> {
        self.pinned_probes.iter().map(|p| p.gate_idx).collect()
    }
}

impl Default for EngineState {
    fn default() -> Self {
        Self {
            library: Vec::new(),
            simulator: Simulator::new(),
            visual_to_sim_map: HashMap::new(),
            port_to_sim_gate_map: HashMap::new(),
            component_ports: HashMap::new(),
            compiled_components: HashMap::new(),
            compiled_peripheral_cfgs: HashMap::new(),
            peripheral_reset_pending: false,
            subchip_owned_gates: HashMap::new(),
            top_level_sleep_info: Vec::new(),
            base_sleep_domains_count: 0,
            dynamic_resolvers: Vec::new(),
            compiled_library_hash: 0,
            last_compile_was_incremental: false,
            expanded_connections: Vec::new(),
            instance_tree: crate::engine::types::InstanceTree::default(),
            template_cache: HashMap::new(),
            raw_template_cache: HashMap::new(),
            active_clocks: Vec::new(),
            is_playing: true,
            ticks_per_frame: 1,
            sim_speed_tps: 60.0,
            last_sent_playing: None,
            last_sent_ticks_per_frame: None,
            last_sent_speed_limit_hz: None,
            sim_tick_counter: 0,
            time_accumulator: 0.0,
            propagation_error: None,
            worker: None,
            latest_snapshot: None,
            pinned_probes: Vec::new(),
            local_probe_history: VecDeque::new(),
            execution_mode: crate::engine::ExecutionMode::Standard,
            last_sent_execution_mode: None,
            debugger: crate::engine::DebuggerState::new(),
            active_isa: crate::engine::IsaDefinition::mini_risc16(),
            last_assembled_program: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AppMode {
    MainMenu,
    Editor,
    ManageChips,
    GlobalLibraryManager,
    Credits,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AndroidFileDialogMode {
    Save,
    Load,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BottomDrawerTab {
    Waves,
    Console,
    Debugger,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PendingUnsavedAction {
    ExitApp,
    GoToMainMenu,
    NewWorkspace,
    LoadProject { enter_editor: bool },
    CancelBlueprintTab,
    GenerateStressTest(usize),
    GenerateOscillationTest,
}

pub struct UiState {
    pub mode: AppMode,
    pub show_settings: bool,
    pub is_fullscreen: bool,
    pub resolution_idx: usize,
    pub ui_scale: f32,
    pub temp_is_fullscreen: bool,
    pub temp_resolution_idx: usize,
    pub temp_ui_scale: f32,
    pub resolution_revert_timer: Option<f32>,
    pub prev_is_fullscreen: bool,
    pub prev_resolution_idx: usize,
    pub show_menu_mobile: bool,
    pub catalog_page: usize,
    pub catalog_scroll_request: Option<f32>,
    pub controls_scroll_request: Option<f32>,
    pub chip_name_input: String,
    pub catalog_search_text: String,
    pub egui_wants_pointer: bool,
    pub egui_wants_keyboard: bool,
    pub style_initialized: bool,
    pub semibold_heading_bound: bool,

    // Frame timing and viewport metrics (populated by eframe)
    pub screen_size: (f32, f32),
    pub elapsed_time: f64,
    pub frame_dt: f32,
    pub fps: i32,
    pub pending_viewport_commands: Vec<egui::ViewportCommand>,

    pub show_android_file_dialog: Option<AndroidFileDialogMode>,
    pub android_file_dialog_input: String,
    pub android_file_dialog_status: String,

    // Debug Suite Fields
    pub show_debug_suite: bool,
    pub debug_cull_bounds: bool,
    pub debug_single_thread: bool,
    pub drawn_components: usize,
    pub stress_test_size: usize,
    pub debug_continuous_log: bool,
    pub last_debug_log_time: f64,

    /// Screen-space canvas viewport rect (x, y, w, h) after egui panels are laid out.
    /// Used for camera fit/recenter calculations.
    pub canvas_viewport: Option<(f32, f32, f32, f32)>,

    // Custom chips DND state
    pub dragging_catalog_idx: Option<usize>,
    pub drag_hovered_idx: Option<usize>,

    // Global library manager state
    pub global_lib_selected_folder: Option<usize>,
    pub global_lib_return_mode: AppMode,
    pub global_lib_status: String,

    // Unsaved-changes guard & workspace dirty tracking
    pub saved_workspace_hash: u64,
    pub opened_blueprint_hash: Option<u64>,
    pub circuit_revision: u64,
    pub next_revision_id: u64,
    pub saved_revision: u64,
    pub saved_shape_counts: CircuitShapeCounts,
    pub stashed_main_revision: Option<(u64, CircuitShapeCounts)>,
    pub opened_blueprint_revision: Option<(u64, CircuitShapeCounts)>,
    pub opened_blueprint_name: Option<String>,
    pub suppress_compile_revision_bump: bool,
    pub persist_global_library: bool,
    pub pending_unsaved_action: Option<PendingUnsavedAction>,
    pub android_pending_after_save: Option<PendingUnsavedAction>,
    pub allow_close_now: bool,

    // Context menu state (right-click on chip/wire)
    pub show_context_menu: Option<ContextMenuTarget>,
    pub context_menu_pos: (f32, f32),
    pub context_menu_color: [f32; 4],

    // Collapsible studio rails & mobile safe-area insets
    pub show_left_rail: bool,
    pub show_right_rail: bool,
    pub show_command_palette: bool,
    pub command_palette_query: String,
    pub show_logic_analyzer: bool,
    pub bottom_drawer_tab: BottomDrawerTab,
    pub show_hardware_monitor: bool,
    pub show_assembler_studio: bool,
    pub assembler_source: String,
    pub assembler_target_comp_id: Option<usize>,
    pub assembler_isa_idx: usize,
    pub assembler_custom_isa_json: String,
    pub assembler_show_isa_editor: bool,
    pub assembler_status: String,
    pub assembler_errors: Vec<String>,
    pub debugger_bp_addr_input: String,
    pub debugger_bp_tick_input: String,
    pub debugger_step_n_input: usize,
    pub active_monitor_display_id: Option<usize>,
    pub monitor_zoom: u8,
    pub monitor_capture_keys: bool,
    pub last_keyboard_mask: u16,
    pub active_uart_comp_id: Option<usize>,
    pub hex_inspector_page: usize,
    pub hex_inspector_comp_id: Option<usize>,
    pub peripheral_status_msg: String,
    pub display_textures: std::cell::RefCell<HashMap<usize, (u64, egui::TextureHandle)>>,
    pub show_minimap: bool,
    pub show_grid: bool,
    pub snap_to_grid: bool,
    pub show_wire_bridges: bool,
    pub smooth_camera: bool,
    pub safe_area_insets: (f32, f32), // (top_dp, bottom_dp)
    pub force_mobile_for_test: Option<bool>,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub is_fullscreen: bool,
    pub resolution_idx: usize,
    pub ui_scale: f32,
    pub show_grid: bool,
    pub snap_to_grid: bool,
    pub show_minimap: bool,
    pub show_wire_bridges: bool,
    pub smooth_camera: bool,
    pub show_left_rail: bool,
    pub show_right_rail: bool,
    pub default_ticks_per_frame: usize,
    pub single_threaded_sim: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            is_fullscreen: false,
            resolution_idx: 2, // 1280x720
            ui_scale: 1.0,
            show_grid: true,
            snap_to_grid: true,
            show_minimap: true,
            show_wire_bridges: true,
            smooth_camera: true,
            show_left_rail: true,
            show_right_rail: true,
            default_ticks_per_frame: 1,
            single_threaded_sim: false,
        }
    }
}

pub fn load_app_settings() -> AppSettings {
    #[cfg(not(target_os = "android"))]
    {
        let path = crate::editor::global_library::get_global_library_dir().join("settings.json");
        if path.exists()
            && let Ok(raw) = std::fs::read_to_string(&path)
            && let Ok(mut parsed) = serde_json::from_str::<AppSettings>(&raw)
        {
            parsed.resolution_idx = parsed.resolution_idx.min(4);
            parsed.ui_scale = parsed.ui_scale.clamp(0.6, 2.5);
            parsed.default_ticks_per_frame = parsed.default_ticks_per_frame.clamp(1, 50_000);
            return parsed;
        }
    }
    AppSettings::default()
}

pub fn save_app_settings(settings: &AppSettings) {
    #[cfg(target_os = "android")]
    let _ = settings;
    #[cfg(not(target_os = "android"))]
    {
        let dir = crate::editor::global_library::get_global_library_dir();
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        let path = dir.join("settings.json");
        if let Ok(json) = serde_json::to_string_pretty(settings) {
            let _ = std::fs::write(path, json);
        }
    }
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            mode: AppMode::MainMenu,
            show_settings: false,
            is_fullscreen: false,
            resolution_idx: 2, // 1280x720 by default
            ui_scale: 1.0,
            temp_is_fullscreen: false,
            temp_resolution_idx: 2,
            temp_ui_scale: 1.0,
            resolution_revert_timer: None,
            prev_is_fullscreen: false,
            prev_resolution_idx: 2,
            show_menu_mobile: false,
            catalog_page: 0,
            catalog_scroll_request: None,
            controls_scroll_request: None,
            chip_name_input: "MY_CHIP".to_string(),
            catalog_search_text: String::new(),
            egui_wants_pointer: false,
            egui_wants_keyboard: false,
            style_initialized: false,
            semibold_heading_bound: false,

            screen_size: (1280.0, 720.0),
            elapsed_time: 0.0,
            frame_dt: 1.0 / 60.0,
            fps: 60,
            pending_viewport_commands: Vec::new(),

            show_android_file_dialog: None,
            android_file_dialog_input: "my_project.logic".to_string(),
            android_file_dialog_status: String::new(),

            show_debug_suite: false,
            debug_cull_bounds: false,
            debug_single_thread: false,
            drawn_components: 0,
            stress_test_size: 6,
            debug_continuous_log: false,
            last_debug_log_time: 0.0,

            canvas_viewport: None,
            dragging_catalog_idx: None,
            drag_hovered_idx: None,
            global_lib_selected_folder: None,
            global_lib_return_mode: AppMode::MainMenu,
            global_lib_status: String::new(),
            saved_workspace_hash: 0,
            opened_blueprint_hash: None,
            circuit_revision: 0,
            next_revision_id: 0,
            saved_revision: 0,
            saved_shape_counts: CircuitShapeCounts::default(),
            stashed_main_revision: None,
            opened_blueprint_revision: None,
            opened_blueprint_name: None,
            suppress_compile_revision_bump: false,
            persist_global_library: true,
            pending_unsaved_action: None,
            android_pending_after_save: None,
            allow_close_now: false,
            show_context_menu: None,
            context_menu_pos: (0.0, 0.0),
            context_menu_color: [0.4, 0.45, 0.85, 1.0],
            show_left_rail: true,
            show_right_rail: true,
            show_command_palette: false,
            command_palette_query: String::new(),
            show_logic_analyzer: false,
            bottom_drawer_tab: BottomDrawerTab::Waves,
            show_hardware_monitor: false,
            show_assembler_studio: false,
            assembler_source: crate::engine::IsaDefinition::mini_risc16()
                .sample_program()
                .to_string(),
            assembler_target_comp_id: None,
            assembler_isa_idx: 1,
            assembler_custom_isa_json: String::new(),
            assembler_show_isa_editor: false,
            assembler_status: String::new(),
            assembler_errors: Vec::new(),
            debugger_bp_addr_input: "0x00".to_string(),
            debugger_bp_tick_input: "100".to_string(),
            debugger_step_n_input: 10,
            active_monitor_display_id: None,
            monitor_zoom: 0,
            monitor_capture_keys: true,
            last_keyboard_mask: 0,
            active_uart_comp_id: None,
            hex_inspector_page: 0,
            hex_inspector_comp_id: None,
            peripheral_status_msg: String::new(),
            display_textures: std::cell::RefCell::new(HashMap::new()),
            show_minimap: true,
            show_grid: true,
            snap_to_grid: true,
            show_wire_bridges: true,
            smooth_camera: true,
            safe_area_insets: (0.0, 0.0),
            force_mobile_for_test: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditingTarget {
    MainCanvas,
    LibraryChip(usize),
}

pub struct CanvasState {
    pub pan: Vec2,
    pub zoom: f32,
    pub spatial_grid: crate::editor::spatial_hash::SpatialHashGrid<usize>,
    pub wire_spatial_grid:
        crate::editor::spatial_hash::SpatialHashGrid<crate::editor::types::VisualConnection>,
    pub frame_input: FrameInput,
    pub last_mouse_pos: Vec2,
    pub selected_tool: Option<ActiveTool>,
    pub active_wire_drag: Option<(usize, usize, bool)>,
    pub dragging_wire: Option<VisualConnection>,
    pub hovered_port: Option<(usize, usize, bool)>,
    pub tab_focus: Option<(usize, Option<(usize, bool)>)>,
    pub dragging_comp_id: Option<usize>,
    pub drag_offset: Vec2,
    pub drag_dist_pixels: f32,
    pub selected_comp_ids: HashSet<usize>,
    pub selected_comp_id: Option<usize>,
    pub selected_connections: HashSet<VisualConnection>,
    pub selection_box_start: Option<Vec2>,
    pub drag_start_positions: HashMap<usize, Vec2>,
    pub drag_start_sizes: HashMap<usize, Vec2>,
    /// True once we've pushed an undo snapshot for the current drag gesture.
    pub drag_snapshot_pushed: bool,

    // Annotations interaction
    pub selected_annotation_idx: Option<usize>,
    pub dragging_annotation_idx: Option<usize>,
    pub last_click_time: f64,
    pub last_clicked_annotation_idx: Option<usize>,
    pub focus_annotation_text: bool,

    // Touch
    pub last_touch_dist: Option<f32>,
    pub last_touch_center: Option<Vec2>,

    // Inspection
    pub inspection_path: Vec<usize>,
    pub inspection_camera_stack: Vec<(Vec2, f32)>,
    pub inspection_cache: std::cell::RefCell<Option<InspectionCache>>,

    // Sub-chip editing state
    pub editing_target: EditingTarget,
    pub stashed_main_canvas: Option<CanvasSnapshot>,
    pub stashed_main_history: Option<(VecDeque<UndoCommand>, VecDeque<UndoCommand>)>,
    pub stashed_main_chip_name: Option<String>,

    // Right-click context menu detection
    pub right_drag_dist: f32,
    pub alignment_guides: Vec<(Vec2, Vec2)>,
    pub render_scratch: std::cell::RefCell<WireRenderScratch>,
    pub current_wire_detour_screen: std::cell::Cell<Option<f32>>,
    pub topology_epoch: u64,
    pub last_wire_recompute_was_incremental: bool,
    pub render_cache: std::cell::RefCell<CachedRenderGeometry>,
    pub target_pan: Option<Vec2>,
    pub target_zoom: Option<f32>,
    pub xray_peek: bool,
    pub open_tabs: Vec<EditingTarget>,
}

#[derive(Clone, Debug)]
pub struct WorldGap {
    pub point_world: Vec2,
    pub lower_conn: VisualConnection,
}

#[derive(Clone, Debug, Default)]
pub struct InspectionCache {
    pub path: Vec<usize>,
    pub bp_idx: usize,
    pub bp_name: String,
    pub input_names: Vec<String>,
    pub output_names: Vec<String>,
    pub input_positions: Vec<Vec2>,
    pub output_positions: Vec<Vec2>,
    pub internal_comps: Vec<VisualComponent>,
    pub connections: Vec<(VisualConnection, crate::engine::TraceNode, bool)>,
    pub wire_offsets: HashMap<VisualConnection, f32>,
    pub wire_detours: HashMap<VisualConnection, f32>,
    pub upper_gaps: HashMap<VisualConnection, Vec<WorldGap>>,
    pub t_junctions: Vec<(Vec2, VisualConnection)>,
    pub node_drivers: HashMap<crate::engine::TraceNode, crate::engine::OutputSource>,
}

#[derive(Default)]
pub struct CachedRenderGeometry {
    pub topology_epoch: u64,
    pub covered_world_rect: crate::editor::math::Rect,
    pub zoom_bridge_enabled: bool,
    pub visible_comp_ids: Vec<usize>,
    pub sorted_visible_wires: Vec<VisualConnection>,
    pub intersections: Vec<crate::editor::wire_junctions::WireIntersection>,
    pub upper_gaps: HashMap<VisualConnection, Vec<WorldGap>>,
    pub label_galleys: HashMap<usize, (String, u32, Arc<egui::Galley>)>,
    pub annotation_galleys: HashMap<usize, (u64, u32, Arc<egui::Galley>)>,
    pub rebuilds: u64,
}

#[derive(Default)]
pub struct WireRenderScratch {
    pub final_segments: Vec<(Vec2, Vec2, bool, bool)>,
    pub bridge_arcs: Vec<(Vec2, f32, Vec2, f32)>,
    pub holes: Vec<(f32, f32)>,
    pub merged_holes: Vec<(f32, f32)>,
    pub visible_intervals: Vec<(f32, f32)>,
    pub raw_points: Vec<Vec2>,
    pub poly_points: Vec<egui::Pos2>,
    pub dashed_shapes: Vec<egui::Shape>,
}

impl WireRenderScratch {
    pub fn clear(&mut self) {
        self.final_segments.clear();
        self.bridge_arcs.clear();
        self.holes.clear();
        self.merged_holes.clear();
        self.visible_intervals.clear();
        self.raw_points.clear();
        self.poly_points.clear();
        self.dashed_shapes.clear();
    }
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            pan: Vec2::new(0.0, 0.0),
            zoom: 1.0,
            spatial_grid: crate::editor::spatial_hash::SpatialHashGrid::new(),
            wire_spatial_grid: crate::editor::spatial_hash::SpatialHashGrid::new(),
            render_scratch: std::cell::RefCell::new(WireRenderScratch::default()),
            current_wire_detour_screen: std::cell::Cell::new(None),
            frame_input: FrameInput::default(),
            last_mouse_pos: Vec2::new(0.0, 0.0),
            selected_tool: None,
            active_wire_drag: None,
            dragging_wire: None,
            hovered_port: None,
            tab_focus: None,
            dragging_comp_id: None,
            drag_offset: Vec2::ZERO,
            drag_dist_pixels: 0.0,
            selected_comp_ids: HashSet::new(),
            selected_comp_id: None,
            selected_connections: HashSet::new(),
            selection_box_start: None,
            drag_start_positions: HashMap::new(),
            drag_start_sizes: HashMap::new(),
            drag_snapshot_pushed: false,
            selected_annotation_idx: None,
            dragging_annotation_idx: None,
            last_click_time: 0.0,
            last_clicked_annotation_idx: None,
            focus_annotation_text: false,
            last_touch_dist: None,
            last_touch_center: None,
            inspection_path: Vec::new(),
            inspection_camera_stack: Vec::new(),
            inspection_cache: std::cell::RefCell::new(None),
            editing_target: EditingTarget::MainCanvas,
            stashed_main_canvas: None,
            stashed_main_history: None,
            stashed_main_chip_name: None,
            right_drag_dist: 0.0,
            alignment_guides: Vec::new(),
            topology_epoch: 1,
            last_wire_recompute_was_incremental: false,
            render_cache: std::cell::RefCell::new(CachedRenderGeometry::default()),
            target_pan: None,
            target_zoom: None,
            xray_peek: false,
            open_tabs: vec![EditingTarget::MainCanvas],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasToolMode {
    Idle,
    Placing(ActiveTool),
    Wiring,
    DraggingComponents,
    BoxSelecting,
    DraggingAnnotation,
}

impl CanvasState {
    pub fn tool_mode(&self) -> CanvasToolMode {
        if let Some(tool) = self.selected_tool {
            CanvasToolMode::Placing(tool)
        } else if self.active_wire_drag.is_some() || self.dragging_wire.is_some() {
            CanvasToolMode::Wiring
        } else if self.dragging_annotation_idx.is_some() {
            CanvasToolMode::DraggingAnnotation
        } else if self.dragging_comp_id.is_some() || !self.drag_start_positions.is_empty() {
            CanvasToolMode::DraggingComponents
        } else if self.selection_box_start.is_some() {
            CanvasToolMode::BoxSelecting
        } else {
            CanvasToolMode::Idle
        }
    }

    pub fn clear_interaction_modes(&mut self) {
        self.selected_tool = None;
        self.active_wire_drag = None;
        self.dragging_wire = None;
        self.dragging_comp_id = None;
        self.selection_box_start = None;
        self.dragging_annotation_idx = None;
        self.drag_start_positions.clear();
        self.drag_start_sizes.clear();
        self.drag_snapshot_pushed = false;
    }

    #[inline]
    pub fn bump_topology_epoch(&mut self) {
        self.topology_epoch = self.topology_epoch.wrapping_add(1);
    }

    #[inline]
    pub fn render_cache_rebuilds(&self) -> u64 {
        self.render_cache.borrow().rebuilds
    }
}
