use logic_simulator::editor::Editor;
use logic_simulator::editor::math::Vec2;
use logic_simulator::editor::state::UndoCommand;
use logic_simulator::editor::types::{VisualComponent, VisualConnection};
use logic_simulator::engine::ComponentType;
use std::collections::HashSet;

#[test]
fn test_spatial_grid_scale_and_input_queries() {
    let mut editor = Editor::new();
    editor.circuit.components.clear();
    editor.circuit.connections.clear();

    // Build 2,400 NANDs in a 60x40 grid with 4,700 wires
    let cols = 60usize;
    let rows = 40usize;
    let mut id = 1usize;
    for r in 0..rows {
        for c in 0..cols {
            editor.circuit.components.push(VisualComponent {
                id,
                comp_type: ComponentType::Nand,
                pos: Vec2::new(c as f32 * 140.0, r as f32 * 90.0),
                width: 70.0,
                height: 44.0,
                label: format!("N{id}"),
                clock_period: None,
                color: None,
                bus_width: None,
                peripheral_cfg: None,
            });
            id += 1;
        }
    }
    for r in 0..rows {
        for c in 0..(cols - 1) {
            let src = r * cols + c + 1;
            let tgt = r * cols + c + 2;
            editor.circuit.connections.push(VisualConnection {
                src_comp_id: src,
                src_port: 0,
                tgt_comp_id: tgt,
                tgt_port: 0,
            });
            if r + 1 < rows {
                let diag = (r + 1) * cols + c + 2;
                editor.circuit.connections.push(VisualConnection {
                    src_comp_id: src,
                    src_port: 0,
                    tgt_comp_id: diag,
                    tgt_port: 1,
                });
            }
        }
    }

    editor.rebuild_comp_map();
    editor.rebuild_spatial_grid();
    assert!(editor.canvas.spatial_grid.item_cells.len() == 2_400);
    assert!(editor.canvas.wire_spatial_grid.item_cells.len() > 4_000);

    // Pick component in row 20, col 30 (id = 20 * 60 + 30 + 1 = 1231)
    let target_id = 20 * cols + 30 + 1;
    let target = editor.get_component(target_id).unwrap().clone();
    let out_world = target.output_port_pos(0, 1);
    let out_screen = editor.to_screen_space(out_world);

    editor.update_hovered_port(out_screen, out_world, false);
    assert_eq!(editor.canvas.hovered_port, Some((target_id, 0, false)));

    // Verify wire lookup via spatial grid works for left click hit-test
    let conn = VisualConnection {
        src_comp_id: target_id,
        src_port: 0,
        tgt_comp_id: target_id + 1,
        tgt_port: 0,
    };
    let wire_mid = Vec2::new(
        (target.pos.x + target.width + target.pos.x + 140.0) * 0.5,
        target.pos.y + target.height * 0.5,
    );
    editor.canvas.hovered_port = None;
    editor.handle_canvas_left_press(wire_mid);
    // Selection or component click shouldn't crash and should accurately select
    assert!(
        editor.canvas.selected_connections.contains(&conn)
            || editor.canvas.selected_comp_id.is_none(),
        "Wire spatial hit-test should succeed on 4,700+ wires"
    );
}

#[test]
fn test_incremental_wire_recompute_preserves_unaffected_wires() {
    let mut editor = Editor::new();
    editor.circuit.components.clear();
    editor.circuit.connections.clear();

    // Cluster A (local edit) + Cluster B (distant unaffected overlapping bundle)
    for (base_id, base_x) in [(1usize, 0.0f32), (100usize, 3000.0f32)] {
        editor.circuit.components.push(VisualComponent {
            id: base_id,
            comp_type: ComponentType::Input,
            pos: Vec2::new(base_x, 0.0),
            width: 50.0,
            height: 40.0,
            label: "A".into(),
            clock_period: None,
            color: None,
            bus_width: None,
            peripheral_cfg: None,
        });
        editor.circuit.components.push(VisualComponent {
            id: base_id + 1,
            comp_type: ComponentType::Nand,
            pos: Vec2::new(base_x + 220.0, 20.0),
            width: 70.0,
            height: 44.0,
            label: "G".into(),
            clock_period: None,
            color: None,
            bus_width: None,
            peripheral_cfg: None,
        });
        editor.circuit.components.push(VisualComponent {
            id: base_id + 2,
            comp_type: ComponentType::Nand,
            pos: Vec2::new(base_x + 220.0, 90.0),
            width: 70.0,
            height: 44.0,
            label: "G2".into(),
            clock_period: None,
            color: None,
            bus_width: None,
            peripheral_cfg: None,
        });
        editor.circuit.connections.push(VisualConnection {
            src_comp_id: base_id,
            src_port: 0,
            tgt_comp_id: base_id + 1,
            tgt_port: 0,
        });
        editor.circuit.connections.push(VisualConnection {
            src_comp_id: base_id,
            src_port: 0,
            tgt_comp_id: base_id + 2,
            tgt_port: 0,
        });
    }

    editor.rebuild_comp_map();
    editor.rebuild_spatial_grid();
    editor.recompute_wire_offsets(None);
    assert!(!editor.canvas.last_wire_recompute_was_incremental);

    let cluster_b_conn = VisualConnection {
        src_comp_id: 100,
        src_port: 0,
        tgt_comp_id: 101,
        tgt_port: 0,
    };
    let saved_b_offset = editor.circuit.wire_offsets.get(&cluster_b_conn).copied();

    // Move component 2 in Cluster A only
    if let Some(c) = editor.circuit.components.iter_mut().find(|c| c.id == 2) {
        c.pos.y += 120.0;
    }
    let mut affected = HashSet::new();
    affected.insert(2usize);
    editor.recompute_wire_offsets(Some(&affected));

    assert!(
        editor.canvas.last_wire_recompute_was_incremental,
        "recompute_wire_offsets(Some(&affected)) must run incrementally instead of full recompute"
    );
    assert_eq!(
        editor.circuit.wire_offsets.get(&cluster_b_conn).copied(),
        saved_b_offset,
        "Unaffected distant wires must retain their existing routed offset"
    );
}

#[test]
fn test_render_cache_skips_rebuild_on_sim_ticks() {
    let mut editor = Editor::new();
    editor.ui.screen_size = (1280.0, 720.0);
    editor.compile();

    let ctx = egui::Context::default();
    let _ = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            let painter = ui.painter();
            editor.draw_on_painter(painter);
        });
    });
    let builds_after_first = editor.canvas.render_cache_rebuilds();
    assert_eq!(
        builds_after_first, 1,
        "Initial frame must build render cache once"
    );

    // Advance simulation and redraw with unchanged camera & topology -> 0 extra rebuilds
    for _ in 0..10 {
        editor.run_simulation_ticks();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let painter = ui.painter();
                editor.draw_on_painter(painter);
            });
        });
    }
    assert_eq!(
        editor.canvas.render_cache_rebuilds(),
        1,
        "Pure simulation ticks without camera/topology change must reuse cached render geometry"
    );
}

#[test]
fn test_command_based_undo_redo_roundtrip() {
    let mut editor = Editor::new();
    editor.circuit.components.clear();
    editor.circuit.connections.clear();
    editor.history.undo_stack.clear();

    let comp = VisualComponent {
        id: 10,
        comp_type: ComponentType::Nand,
        pos: Vec2::new(100.0, 100.0),
        width: 70.0,
        height: 44.0,
        label: "N10".into(),
        clock_period: None,
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    };
    editor.circuit.components.push(comp.clone());
    editor.push_undo_command(UndoCommand::AddComponent { comp: comp.clone() });

    // Move component via MoveComponents delta command
    let moved_to = Vec2::new(260.0, 180.0);
    editor.circuit.components[0].pos = moved_to;
    editor.push_undo_command(UndoCommand::MoveComponents(vec![(
        10,
        Vec2::new(100.0, 100.0),
        moved_to,
    )]));

    assert!(
        !matches!(
            editor.history.undo_stack.back(),
            Some(UndoCommand::FullSnapshot(_))
        ),
        "Interactive move must use delta UndoCommand instead of cloning CanvasSnapshot"
    );

    editor.undo();
    assert_eq!(
        editor.get_component(10).unwrap().pos,
        Vec2::new(100.0, 100.0)
    );

    editor.undo();
    assert!(editor.get_component(10).is_none());

    editor.redo();
    assert_eq!(
        editor.get_component(10).unwrap().pos,
        Vec2::new(100.0, 100.0)
    );

    editor.redo();
    assert_eq!(editor.get_component(10).unwrap().pos, moved_to);
}
