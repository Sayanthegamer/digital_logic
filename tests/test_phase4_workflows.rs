use logic_simulator::editor::Editor;
use logic_simulator::editor::math::Vec2;
use logic_simulator::editor::state::EditingTarget;
use logic_simulator::editor::types::{VisualComponent, VisualConnection};
use logic_simulator::engine::types::*;

fn build_2in_1out_chip() -> ChipBlueprint {
    ChipBlueprint {
        name: "GATE2".to_string(),
        inputs: 2,
        outputs: 1,
        input_names: vec!["A".into(), "B".into()],
        output_names: vec!["Y".into()],
        components: vec![Component {
            component_type: ComponentType::Nand,
            pos: (100.0, 100.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        }],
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
                target: TargetPort::ChipOutput(0),
            },
        ],
    }
}

#[test]
fn test_spring_camera_and_inspection_breadcrumbs() {
    let mut editor = Editor::new();
    editor.ui.screen_size = (1280.0, 720.0);
    editor.canvas.pan = Vec2::ZERO;
    editor.canvas.zoom = 1.0;

    editor.focus_bounds_smooth(Vec2::new(1000.0, 500.0), Vec2::new(1400.0, 700.0));
    assert!(editor.canvas.target_pan.is_some());
    assert!(editor.canvas.target_zoom.is_some());

    let start_pan = editor.canvas.pan;
    for _ in 0..30 {
        editor.animate_camera_step(1.0 / 60.0);
    }
    assert!(
        editor.canvas.pan.distance(start_pan) > 10.0,
        "Spring camera must smoothly glide toward target pan"
    );

    // Inspection breadcrumbs jump
    editor.circuit.components.clear();
    editor.circuit.connections.clear();
    editor.engine.library = vec![build_2in_1out_chip()];
    let bp2 = ChipBlueprint {
        name: "OUTER".to_string(),
        inputs: 2,
        outputs: 1,
        input_names: vec!["X".into(), "Y".into()],
        output_names: vec!["Z".into()],
        components: vec![Component {
            component_type: ComponentType::SubChip(0),
            pos: (0.0, 0.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        }],
        connections: vec![],
    };
    editor.engine.library.push(bp2);
    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::SubChip(1),
        pos: Vec2::new(100.0, 100.0),
        width: 100.0,
        height: 60.0,
        label: "OUTER".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.compile();
    editor.enter_inspection_for(1);
    editor.canvas.inspection_path.push(0);
    assert_eq!(editor.canvas.inspection_path.len(), 2);

    editor.jump_to_inspection_depth(1);
    assert_eq!(editor.canvas.inspection_path, vec![1]);
    editor.jump_to_inspection_depth(0);
    assert!(editor.canvas.inspection_path.is_empty());
}

#[test]
fn test_blueprint_document_tabs_and_pin_reordering() {
    let mut editor = Editor::new();
    editor.circuit.components.clear();
    editor.circuit.connections.clear();
    editor.engine.library = vec![build_2in_1out_chip()];
    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Input,
        pos: Vec2::ZERO,
        width: 40.0,
        height: 40.0,
        label: "IN0".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 2,
        comp_type: ComponentType::SubChip(0),
        pos: Vec2::new(150.0, 0.0),
        width: 80.0,
        height: 60.0,
        label: "GATE2".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 1,
        src_port: 0,
        tgt_comp_id: 2,
        tgt_port: 0,
    });
    editor.compile();

    // Open blueprint tab non-destructively
    editor.open_blueprint_tab(0);
    assert_eq!(editor.canvas.editing_target, EditingTarget::LibraryChip(0));
    assert!(editor.canvas.open_tabs.contains(&EditingTarget::MainCanvas));
    assert!(
        editor
            .canvas
            .open_tabs
            .contains(&EditingTarget::LibraryChip(0))
    );

    // Switch back to MainCanvas tab and reorder pins 0 <-> 1 on SubChip 0
    editor.switch_to_tab(EditingTarget::MainCanvas);
    assert_eq!(editor.canvas.editing_target, EditingTarget::MainCanvas);
    assert!(editor.swap_blueprint_ports(0, true, 0, 1));
    assert_eq!(editor.engine.library[0].input_names, vec!["B", "A"]);
    assert_eq!(
        editor.circuit.connections[0].tgt_port, 1,
        "Top-level canvas wire must follow swapped IC pin 0 -> 1"
    );
}

#[test]
fn test_command_palette_fuzzy_match() {
    let mut editor = Editor::new();
    editor.engine.library.push(build_2in_1out_chip());
    let matches = editor.command_palette_entries("gate2");
    assert!(
        matches.iter().any(|entry| entry.title.contains("GATE2")),
        "Command palette must include matching library SubChip blueprints"
    );

    let play_matches = editor.command_palette_entries("step");
    assert!(
        !play_matches.is_empty(),
        "Command palette must expose studio actions like Step"
    );
}

#[test]
fn test_shift_bundle_wiring_and_64bit_bus_width() {
    let mut editor = Editor::new();
    editor.circuit.components.clear();
    editor.circuit.connections.clear();
    editor.history.undo_stack.clear();

    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::BusSplitter,
        pos: Vec2::new(0.0, 0.0),
        width: 50.0,
        height: 120.0,
        label: "SPLIT".into(),
        clock_period: None,
        color: None,
        bus_width: Some(4),
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 2,
        comp_type: ComponentType::BusJoiner,
        pos: Vec2::new(200.0, 0.0),
        width: 50.0,
        height: 120.0,
        label: "JOIN".into(),
        clock_period: None,
        color: None,
        bus_width: Some(4),
        peripheral_cfg: None,
    });
    editor.rebuild_comp_map();

    let count = editor.connect_wire_bundle(1, 0, false, 2, 0, true);
    assert_eq!(
        count, 4,
        "Shift-bundle wiring must link all 4 aligned sequential pins"
    );
    assert_eq!(editor.circuit.connections.len(), 4);

    // Single undo should remove the whole bundle cleanly
    editor.undo();
    assert_eq!(editor.circuit.connections.len(), 0);

    // 64-bit bus support through Junction
    editor.circuit.components.clear();
    editor.circuit.components.push(VisualComponent {
        id: 10,
        comp_type: ComponentType::BusJoiner,
        pos: Vec2::new(0.0, 0.0),
        width: 50.0,
        height: 1064.0,
        label: "J64".into(),
        clock_period: None,
        color: None,
        bus_width: Some(64),
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 11,
        comp_type: ComponentType::Junction,
        pos: Vec2::new(150.0, 200.0),
        width: 12.0,
        height: 12.0,
        label: "".into(),
        clock_period: None,
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 12,
        comp_type: ComponentType::BusSplitter,
        pos: Vec2::new(300.0, 0.0),
        width: 50.0,
        height: 1064.0,
        label: "S64".into(),
        clock_period: None,
        color: None,
        bus_width: Some(64),
        peripheral_cfg: None,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 10,
        src_port: 0,
        tgt_comp_id: 11,
        tgt_port: 0,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 11,
        src_port: 0,
        tgt_comp_id: 12,
        tgt_port: 0,
    });
    editor.compile();
    assert_eq!(
        editor.engine.expanded_connections.len(),
        128,
        "64-bit bus through Junction must expand all 64 channels cleanly"
    );
}

#[test]
fn test_logic_analyzer_probe_capture() {
    let mut editor = Editor::new();
    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Clock,
        pos: Vec2::ZERO,
        width: 60.0,
        height: 40.0,
        label: "CLK".into(),
        clock_period: Some(4),
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    });
    editor.compile();
    let clk_id = 1usize;

    editor.pin_signal_probe(clk_id, 0, "SIG0");
    assert_eq!(editor.engine.pinned_probes.len(), 1);

    editor.engine.is_playing = true;
    for _ in 0..16 {
        editor.run_simulation_ticks();
    }
    let samples = editor.recorded_probe_samples();
    assert!(
        samples.len() >= 16,
        "Pinned logic analyzer probe must record waveform history across simulation ticks"
    );
}
