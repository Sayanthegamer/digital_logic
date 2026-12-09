use logic_simulator::editor::Editor;
use logic_simulator::editor::global_library::ChipFolder;
use logic_simulator::editor::math::Vec2;
use logic_simulator::editor::state::{AppMode, EditingTarget, PendingUnsavedAction};
use logic_simulator::editor::theme;
use logic_simulator::editor::types::VisualComponent;
use logic_simulator::engine::ComponentType;

fn flatten_shapes(shapes: &[egui::epaint::ClippedShape]) -> Vec<&egui::Shape> {
    fn visit<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::Shape>) {
        match shape {
            egui::Shape::Vec(v) => {
                for s in v {
                    visit(s, out);
                }
            }
            other => out.push(other),
        }
    }
    let mut out = Vec::new();
    for cs in shapes {
        visit(&cs.shape, &mut out);
    }
    out
}

fn find_text_shape_index(shapes: &[&egui::Shape], needle: &str) -> Option<usize> {
    shapes.iter().position(|s| match s {
        egui::Shape::Text(t) => t.galley.text().contains(needle),
        _ => false,
    })
}

fn find_text_shape_pos(shapes: &[&egui::Shape], needle: &str) -> Option<egui::Pos2> {
    shapes.iter().find_map(|s| match s {
        egui::Shape::Text(t) if t.galley.text().contains(needle) => Some(t.pos),
        _ => None,
    })
}

fn find_last_opaque_fullscreen_canvas_rect_index(
    shapes: &[&egui::Shape],
    w: f32,
    h: f32,
) -> Option<usize> {
    let canvas_fill = theme::BG_CANVAS.mq().to_egui();
    shapes.iter().rposition(|s| match s {
        egui::Shape::Rect(r) => {
            r.fill == canvas_fill && r.rect.width() >= w - 1.0 && r.rect.height() >= h - 1.0
        }
        _ => false,
    })
}

fn make_raw_input(w: f32, h: f32) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(w, h),
        )),
        ..Default::default()
    }
}

fn run_settled_frame(
    ctx: &egui::Context,
    editor: &mut Editor,
    raw: &egui::RawInput,
) -> egui::FullOutput {
    let _ = ctx.run(raw.clone(), |ctx| {
        editor.step_frame(ctx);
    });
    ctx.run(raw.clone(), |ctx| {
        editor.step_frame(ctx);
    })
}

#[test]
fn test_global_chip_vault_renders_above_canvas_background() {
    let mut editor = Editor::new();
    editor.ui.persist_global_library = false;
    editor.global_library.ungrouped.clear();
    editor.global_library.folders.clear();
    editor.engine.library.clear();
    editor.import_starter_gates();
    editor.ui.mode = AppMode::GlobalLibraryManager;
    editor.ui.screen_size = (1280.0, 720.0);

    let ctx = egui::Context::default();
    let raw = make_raw_input(1280.0, 720.0);
    let output = run_settled_frame(&ctx, &mut editor, &raw);
    let shapes = flatten_shapes(&output.shapes);

    let title_idx = find_text_shape_index(&shapes, "Global Chip Vault")
        .expect("Global Chip Vault title must be rendered");
    let ungrouped_idx = find_text_shape_index(&shapes, "Ungrouped")
        .expect("Global Chip Vault Ungrouped folder must be rendered");
    let back_idx =
        find_text_shape_index(&shapes, "Back").expect("Global Chip Vault Back button must exist");
    let last_bg_rect_idx = find_last_opaque_fullscreen_canvas_rect_index(&shapes, 1280.0, 720.0);

    assert!(
        last_bg_rect_idx
            .is_none_or(|bg_idx| title_idx > bg_idx && ungrouped_idx > bg_idx && back_idx > bg_idx),
        "Global Chip Vault UI (title={title_idx}, ungrouped={ungrouped_idx}, back={back_idx}) must render ABOVE opaque canvas background rect ({last_bg_rect_idx:?})"
    );

    // Verify vertical layout inside both cards (not squashed onto a single horizontal row)
    let folders_y = find_text_shape_pos(&shapes, "Folders").unwrap().y;
    let ungrouped_y = find_text_shape_pos(&shapes, "Ungrouped (").unwrap().y;
    assert!(
        ungrouped_y > folders_y + 18.0,
        "Ungrouped row (y={ungrouped_y}) must stack vertically below Folders heading (y={folders_y})"
    );

    let and_y = find_text_shape_pos(&shapes, "AND (2->1)")
        .expect("AND chip row must be visible")
        .y;
    let or_needle = format!("{} OR (2->1)", theme::ICON_SETTINGS);
    let or_y = find_text_shape_pos(&shapes, &or_needle)
        .expect("OR chip row must be visible")
        .y;
    let xor_y = find_text_shape_pos(&shapes, "XOR (2->1)")
        .expect("XOR chip row must be visible")
        .y;
    assert!(
        or_y > and_y + 18.0 && xor_y > or_y + 18.0,
        "Chip rows must stack vertically (AND={and_y}, OR={or_y}, XOR={xor_y})"
    );
    let back_y = find_text_shape_pos(&shapes, "Back").unwrap().y;
    assert!(
        back_y > xor_y + 18.0,
        "Bottom action bar (y={back_y}) must appear below chip rows (XOR={xor_y})"
    );
}

#[test]
fn test_all_overlay_screens_render_cleanly_on_desktop_and_mobile() {
    for (w, h, mobile) in [
        (1280.0, 720.0, false),
        (640.0, 480.0, true),
        (390.0, 844.0, true),
    ] {
        for (mode, expected_text) in [
            (AppMode::MainMenu, "Global Chip Vault"),
            (AppMode::GlobalLibraryManager, "Global Chip Vault"),
            (AppMode::Credits, "Credits"),
            (AppMode::ManageChips, "Manage Saved Chips"),
        ] {
            let mut editor = Editor::new();
            editor.set_mobile_mode_for_test(mobile);
            editor.ui.mode = mode;
            editor.ui.screen_size = (w, h);
            let ctx = egui::Context::default();
            let raw = make_raw_input(w, h);
            let output = run_settled_frame(&ctx, &mut editor, &raw);
            let shapes = flatten_shapes(&output.shapes);
            assert!(
                find_text_shape_index(&shapes, expected_text).is_some(),
                "Screen {mode:?} at {w}x{h} must render '{expected_text}'"
            );
        }
    }
}

#[test]
fn test_editor_displays_main_menu_button_and_command_palette_entry() {
    let mut editor = Editor::new();
    editor.ui.mode = AppMode::Editor;
    editor.ui.screen_size = (1280.0, 720.0);

    let ctx = egui::Context::default();
    let raw = make_raw_input(1280.0, 720.0);
    let output = run_settled_frame(&ctx, &mut editor, &raw);
    let shapes = flatten_shapes(&output.shapes);
    assert!(
        find_text_shape_index(&shapes, "Main Menu").is_some(),
        "Desktop editor toolbar must provide a visible 'Main Menu' button"
    );

    let matches = editor.command_palette_entries("main menu");
    assert!(
        matches.iter().any(|e| e.id == "action:main_menu"),
        "Command palette must include 'Return to Main Menu'"
    );
}

#[test]
fn test_close_requested_with_unsaved_work_cancels_close_and_shows_warning() {
    let mut editor = Editor::new();
    editor.ui.mode = AppMode::Editor;
    editor.ui.screen_size = (1280.0, 720.0);

    // Clean workspace should allow close without CancelClose
    let ctx = egui::Context::default();
    let mut raw = make_raw_input(1280.0, 720.0);
    raw.viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);

    let clean_out = ctx.run(raw.clone(), |ctx| {
        editor.step_frame(ctx);
    });
    assert!(
        !clean_out.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .contains(&egui::ViewportCommand::CancelClose),
        "Clean empty workspace should not block closing"
    );

    // Add unsaved work to the workspace
    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Nand,
        pos: Vec2::new(200.0, 200.0),
        width: 70.0,
        height: 50.0,
        label: "NAND".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.compile();
    assert!(editor.has_unsaved_changes());

    let output = ctx.run(raw.clone(), |ctx| {
        editor.step_frame(ctx);
    });
    assert!(
        output.viewport_output[&egui::ViewportId::ROOT]
            .commands
            .contains(&egui::ViewportCommand::CancelClose),
        "Closing window with unsaved workspace work must emit ViewportCommand::CancelClose"
    );
    assert_eq!(
        editor.ui.pending_unsaved_action,
        Some(PendingUnsavedAction::ExitApp)
    );

    // Next frames without Close event should render the Unsaved Changes warning modal
    let mut raw_next = raw;
    if let Some(vp) = raw_next.viewports.get_mut(&egui::ViewportId::ROOT) {
        vp.events.clear();
    }
    let output2 = run_settled_frame(&ctx, &mut editor, &raw_next);
    let shapes2 = flatten_shapes(&output2.shapes);
    assert!(
        find_text_shape_index(&shapes2, "Unsaved").is_some(),
        "Unsaved changes warning modal must render after intercepting close"
    );
    assert!(
        find_text_shape_index(&shapes2, "Save & Exit").is_some(),
        "Modal must offer Save & Exit"
    );
    assert!(
        find_text_shape_index(&shapes2, "Discard & Exit").is_some(),
        "Modal must offer Discard & Exit"
    );
}

#[test]
fn test_navigation_and_tab_unsaved_guards_and_undo_restores_clean_state() {
    let mut editor = Editor::new();
    editor.ui.mode = AppMode::Editor;
    assert!(!editor.has_unsaved_changes());

    // Clean workspace goes straight to MainMenu without warning
    editor.request_go_to_main_menu();
    assert_eq!(editor.ui.mode, AppMode::MainMenu);
    assert_eq!(editor.ui.pending_unsaved_action, None);

    // Return to editor and add component with undo snapshot
    editor.ui.mode = AppMode::Editor;
    editor.push_history_snapshot();
    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Input,
        pos: Vec2::new(100.0, 100.0),
        width: 70.0,
        height: 40.0,
        label: "A".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.compile();
    assert!(editor.has_unsaved_changes());

    // Undo back to clean state should clear unsaved warning
    editor.undo();
    assert!(!editor.has_unsaved_changes());

    // Redo makes it dirty again
    editor.redo();
    assert!(editor.has_unsaved_changes());

    // Request MainMenu / NewWorkspace / LoadProject while dirty -> must hold and prompt
    editor.request_go_to_main_menu();
    assert_eq!(editor.ui.mode, AppMode::Editor);
    assert_eq!(
        editor.ui.pending_unsaved_action,
        Some(PendingUnsavedAction::GoToMainMenu)
    );
    editor.cancel_unsaved_action();
    assert_eq!(editor.ui.pending_unsaved_action, None);
    assert_eq!(editor.circuit.components.len(), 1);

    editor.request_new_workspace();
    assert_eq!(
        editor.ui.pending_unsaved_action,
        Some(PendingUnsavedAction::NewWorkspace)
    );
    editor.cancel_unsaved_action();

    editor.request_load_project(true);
    assert_eq!(
        editor.ui.pending_unsaved_action,
        Some(PendingUnsavedAction::LoadProject { enter_editor: true })
    );

    // Confirming discard on GoToMainMenu resets workspace and switches to MainMenu cleanly
    editor.request_go_to_main_menu();
    editor.confirm_discard_unsaved_and_execute();
    assert_eq!(editor.ui.mode, AppMode::MainMenu);
    assert!(!editor.has_unsaved_changes());
    assert!(editor.circuit.components.is_empty());

    // Editing a LibraryChip tab with unsaved blueprint changes must also trigger guard
    editor.ui.persist_global_library = false;
    editor.import_starter_gates();
    editor.ui.mode = AppMode::Editor;
    assert!(!editor.engine.library.is_empty());
    editor.open_blueprint_tab(0);
    assert!(!editor.has_unsaved_blueprint_changes());
    editor.circuit.components.push(VisualComponent {
        id: 99,
        comp_type: ComponentType::Nand,
        pos: Vec2::new(50.0, 50.0),
        width: 70.0,
        height: 50.0,
        label: "EXTRA".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    assert!(editor.has_unsaved_blueprint_changes());
    assert!(editor.has_unsaved_changes());
    editor.request_cancel_blueprint_tab();
    assert_eq!(
        editor.ui.pending_unsaved_action,
        Some(PendingUnsavedAction::CancelBlueprintTab)
    );
    editor.confirm_discard_unsaved_and_execute();
    assert_eq!(editor.canvas.editing_target, EditingTarget::MainCanvas);
    assert!(!editor.has_unsaved_changes());
}

#[test]
fn test_reset_workspace_preserves_worker_and_ui_settings_and_load_resets_tabs() {
    let ctx = egui::Context::default();
    let mut editor = Editor::new();
    editor.ui.persist_global_library = false;
    editor.import_starter_gates();
    editor.enable_worker_thread(&ctx);
    editor.ui.ui_scale = 1.5;
    editor.ui.is_fullscreen = true;
    editor.ui.resolution_idx = 4;
    editor.open_blueprint_tab(0);

    editor.reset_workspace();
    assert!(
        editor.engine.worker.is_some(),
        "reset_workspace must keep the background SimulationWorker alive"
    );
    assert!((editor.ui.ui_scale - 1.5).abs() < 1e-4);
    assert!(editor.ui.is_fullscreen);
    assert_eq!(editor.ui.resolution_idx, 4);
    assert_eq!(editor.canvas.editing_target, EditingTarget::MainCanvas);
    assert!(editor.canvas.stashed_main_canvas.is_none());
    assert_eq!(editor.canvas.open_tabs, vec![EditingTarget::MainCanvas]);
    assert!(!editor.has_unsaved_changes());

    // Saving then loading while a chip tab is open must cleanly reset tabs and dirty state
    let tmp = std::env::temp_dir().join("test_ui_load_reset_tabs.logic");
    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Input,
        pos: Vec2::new(40.0, 40.0),
        width: 70.0,
        height: 40.0,
        label: "IN".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.compile();
    editor.save_to_path(&tmp).unwrap();
    assert!(!editor.has_unsaved_changes());

    editor.open_blueprint_tab(0);
    assert!(editor.load_from_path(&tmp));
    let _ = std::fs::remove_file(&tmp);
    assert_eq!(editor.canvas.editing_target, EditingTarget::MainCanvas);
    assert!(editor.canvas.stashed_main_canvas.is_none());
    assert_eq!(editor.canvas.open_tabs, vec![EditingTarget::MainCanvas]);
    assert!(!editor.has_unsaved_changes());
}

#[test]
fn test_global_library_folder_delete_shifts_selected_folder_index() {
    let mut editor = Editor::new();
    editor.global_library.folders = vec![
        ChipFolder {
            name: "F0".into(),
            color: None,
            chips: vec![],
        },
        ChipFolder {
            name: "F1".into(),
            color: None,
            chips: vec![],
        },
    ];
    editor.ui.global_lib_selected_folder = Some(1);
    editor.delete_global_library_folder(0);
    assert_eq!(
        editor.ui.global_lib_selected_folder,
        Some(0),
        "Deleting folder before selection must shift selected folder index down"
    );

    editor.delete_global_library_folder(0);
    assert_eq!(editor.ui.global_lib_selected_folder, None);
}

#[test]
fn test_main_menu_settled_frame_stays_centered_on_1920x1080() {
    let mut editor = Editor::new();
    editor.ui.mode = AppMode::MainMenu;
    editor.ui.screen_size = (1920.0, 1080.0);

    let ctx = egui::Context::default();
    let raw = make_raw_input(1920.0, 1080.0);
    let output = run_settled_frame(&ctx, &mut editor, &raw);

    let mut rects = Vec::new();
    for s in flatten_shapes(&output.shapes) {
        if let egui::Shape::Rect(r) = s {
            rects.push(r.rect);
        }
    }

    let cards: Vec<_> = rects
        .iter()
        .filter(|r| (r.width() - 420.0).abs() < 2.0 && (r.height() - 52.0).abs() < 2.0)
        .collect();
    assert!(
        cards.len() >= 3,
        "Settled Main Menu must render at least 3 action cards (found {})",
        cards.len()
    );
    for r in cards {
        assert!(
            (r.center().x - 960.0).abs() < 40.0,
            "Main Menu card {:?} must be centered near x=960, got center.x={}",
            r,
            r.center().x
        );
    }
}

#[test]
fn test_mobile_editor_exposes_main_menu_in_top_bar_and_drawer() {
    let mut editor = Editor::new();
    editor.set_mobile_mode_for_test(true);
    editor.ui.mode = AppMode::Editor;
    editor.ui.screen_size = (390.0, 844.0);
    editor.ui.show_menu_mobile = true;

    let ctx = egui::Context::default();
    let raw = make_raw_input(390.0, 844.0);
    let output = run_settled_frame(&ctx, &mut editor, &raw);
    let shapes = flatten_shapes(&output.shapes);
    assert!(
        find_text_shape_index(&shapes, "Main Menu").is_some(),
        "Mobile Parts & Inspector options must expose 'Main Menu'"
    );
}

#[test]
fn test_settings_dialog_options_and_editor_settings_behavior() {
    let mut editor = Editor::new();
    editor.ui.mode = AppMode::Editor;
    editor.ui.screen_size = (1280.0, 720.0);
    editor.ui.show_settings = true;
    editor.ui.temp_is_fullscreen = editor.ui.is_fullscreen;
    editor.ui.temp_resolution_idx = editor.ui.resolution_idx;
    editor.ui.temp_ui_scale = editor.ui.ui_scale;

    let ctx = egui::Context::default();
    let raw = make_raw_input(1280.0, 720.0);
    let output = run_settled_frame(&ctx, &mut editor, &raw);
    let shapes = flatten_shapes(&output.shapes);

    for expected in [
        "Display",
        "Canvas & Routing",
        "Simulation",
        "Show Background Grid",
        "Snap to Grid",
        "Show Minimap",
        "Wire Jump Bridges",
        "Camera Smoothing",
        "Apply Changes",
        "Reset Defaults",
    ] {
        assert!(
            find_text_shape_index(&shapes, expected).is_some(),
            "Settings dialog must display '{expected}'"
        );
    }

    // Verify smooth_camera = false snaps camera immediately without spring interpolation
    editor.ui.smooth_camera = false;
    editor.canvas.pan = Vec2::ZERO;
    editor.canvas.zoom = 1.0;
    editor.focus_bounds_smooth(Vec2::new(800.0, 400.0), Vec2::new(1000.0, 600.0));
    editor.animate_camera_step(1.0 / 60.0);
    assert!(
        editor.canvas.target_pan.is_none() && editor.canvas.target_zoom.is_none(),
        "With smooth_camera = false, animate_camera_step must snap immediately"
    );

    // Verify snap_to_grid = false places component at unaligned coordinate
    editor.ui.snap_to_grid = false;
    editor.canvas.selected_tool = Some(logic_simulator::editor::types::ActiveTool::PlaceComponent(
        ComponentType::Nand,
    ));
    editor.handle_canvas_left_press(Vec2::new(107.0, 113.0));
    let placed = editor.circuit.components.last().unwrap();
    assert!(
        (placed.pos.x % 20.0).abs() > 0.1 || (placed.pos.y % 20.0).abs() > 0.1,
        "With snap_to_grid = false, placed component must not snap to 20px grid (got {:?})",
        placed.pos
    );
}

#[test]
fn test_pure_nand_empty_vault_and_starter_import_is_pure_nand_and_idempotent() {
    let mut editor = Editor::new();
    editor.ui.persist_global_library = false;
    editor.ui.mode = AppMode::Editor;
    editor.engine.library.clear();
    editor.global_library.ungrouped.clear();
    editor.global_library.folders.clear();
    editor.ui.global_lib_selected_folder = None;

    // Empty library catalog and Global Chip Vault must offer the optional starter gates import button
    let ctx = egui::Context::default();
    let raw_tall = make_raw_input(1280.0, 1400.0);
    let output_catalog = run_settled_frame(&ctx, &mut editor, &raw_tall);
    let shapes_catalog = flatten_shapes(&output_catalog.shapes);
    assert!(
        find_text_shape_index(&shapes_catalog, "Import Starter Gates (NAND-built)").is_some(),
        "Empty Custom Chips catalog must display optional Import Starter Gates button"
    );

    editor.ui.mode = AppMode::GlobalLibraryManager;
    let raw_vault = make_raw_input(1280.0, 720.0);
    let output_vault = run_settled_frame(&ctx, &mut editor, &raw_vault);
    let shapes_vault = flatten_shapes(&output_vault.shapes);
    assert!(
        find_text_shape_index(&shapes_vault, "Import Starter Gates (NAND-built)").is_some(),
        "Empty Global Chip Vault must display optional Import Starter Gates button"
    );

    let first_count = editor.import_starter_gates();
    assert!(
        first_count >= 5,
        "Expected starter pack to import >= 5 Pure-NAND blueprints, got {first_count}"
    );
    for bp in &editor.engine.library {
        for comp in &bp.components {
            assert!(
                matches!(
                    comp.component_type,
                    ComponentType::Nand | ComponentType::Input | ComponentType::Output
                ),
                "Starter gate '{}' must be strictly built from Pure-NAND + I/O, found {:?}",
                bp.name,
                comp.component_type
            );
        }
    }

    let second_count = editor.import_starter_gates();
    assert_eq!(
        second_count, 0,
        "Re-importing starter gates must be idempotent"
    );
}

#[test]
fn test_o1_revision_dirty_tracking_placement_parity_and_smooth_zoom() {
    let mut editor = Editor::new();
    editor.ui.persist_global_library = false;
    editor.reset_workspace();
    editor.ui.mode = AppMode::Editor;
    editor.ui.snap_to_grid = false;

    assert!(!editor.has_unsaved_main_workspace_changes());
    let base_rev = editor.ui.circuit_revision;

    // 1. Place Input component and check centered capsule width parity + O(1) dirty bump
    editor.canvas.selected_tool = Some(logic_simulator::editor::types::ActiveTool::PlaceComponent(
        ComponentType::Input,
    ));
    let click_world = Vec2::new(313.0, 227.0);
    editor.handle_canvas_left_press(click_world);

    let placed = editor.circuit.components.last().unwrap().clone();
    let expected_w = Editor::io_capsule_width(&placed.label);
    assert!(
        (placed.width - expected_w).abs() < 0.01,
        "Placed Input width {} must match io_capsule_width {}",
        placed.width,
        expected_w
    );
    let placed_cx = placed.pos.x + placed.width * 0.5;
    assert!(
        (placed_cx - click_world.x).abs() < 0.1,
        "Placed Input center x={} must match click x={} (no post-compile shift)",
        placed_cx,
        click_world.x
    );
    assert!(editor.ui.circuit_revision > base_rev);
    assert!(editor.has_unsaved_main_workspace_changes());

    // 2. Undo restores saved revision cleanly; Redo restores dirty state
    editor.undo();
    assert_eq!(editor.ui.circuit_revision, base_rev);
    assert!(
        !editor.has_unsaved_main_workspace_changes(),
        "Undo back to saved state must clear unsaved dirty status via revision tracking"
    );
    editor.redo();
    assert!(editor.has_unsaved_main_workspace_changes());

    // 3. Smooth mouse-wheel zoom accumulates target_zoom/target_pan and preserves anchor
    editor.ui.smooth_camera = true;
    editor.canvas.zoom = 1.0;
    editor.canvas.pan = Vec2::new(40.0, -20.0);
    editor.canvas.target_zoom = None;
    editor.canvas.target_pan = None;

    let anchor_screen = Vec2::new(500.0, 350.0);
    let world_before = (anchor_screen - editor.canvas.pan) / editor.canvas.zoom;
    editor.canvas.frame_input.scroll_delta_y = 1.0;
    editor.handle_mouse_zoom(anchor_screen, false);

    assert!(
        (editor.canvas.zoom - 1.0).abs() < 0.001,
        "Smooth zoom must interpolate instead of snapping instantaneously"
    );
    let tgt_zoom = editor
        .canvas
        .target_zoom
        .expect("Smooth scroll zoom must set target_zoom");
    let tgt_pan = editor
        .canvas
        .target_pan
        .expect("Smooth scroll zoom must set target_pan");
    assert!((tgt_zoom - 1.15).abs() < 0.001);
    let world_at_target = (anchor_screen - tgt_pan) / tgt_zoom;
    assert!(
        world_before.distance(world_at_target) < 0.01,
        "Target zoom anchor must map cursor back to same world point"
    );

    editor.animate_camera_step(1.0 / 60.0);
    assert!(editor.canvas.zoom > 1.0 && editor.canvas.zoom < tgt_zoom);
}
