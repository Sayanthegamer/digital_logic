use logic_simulator::editor::Editor;
use logic_simulator::editor::math::Vec2;
use logic_simulator::editor::types::{SUBCHIP_HEADER_H, TextAnnotation, VisualComponent};
use logic_simulator::engine::ComponentType;

#[test]
fn test_long_label_input_output_resizes_capsule_cleanly() {
    let mut editor = Editor::new();
    assert!(editor.load_from_path("pure_nand_4bit_ram.logic"));

    let op0 = editor
        .circuit
        .components
        .iter()
        .find(|c| c.label == "Op0" || c.label == "Addr0")
        .expect("Input component should exist");
    assert!(
        op0.width >= 76.0,
        "Input capsule with label '{}' must widen beyond bare 70px to clear toggle indicator (got {})",
        op0.label,
        op0.width
    );

    let ram_q0 = editor
        .circuit
        .components
        .iter()
        .find(|c| c.label == "RAM_Q0")
        .expect("RAM_Q0 output should exist");
    assert!(
        ram_q0.width >= 92.0,
        "Output capsule with label 'RAM_Q0' must expand beyond 70px so text clears the LED (got {})",
        ram_q0.width
    );
}

#[test]
fn test_svg_export_includes_subchip_header_and_vector_gates() {
    let mut editor = Editor::new();
    editor.circuit.components = vec![
        VisualComponent {
            id: 1,
            comp_type: ComponentType::Nand,
            pos: Vec2::new(100.0, 100.0),
            width: 70.0,
            height: 50.0,
            label: "NAND".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 2,
            comp_type: ComponentType::TriStateBuffer,
            pos: Vec2::new(220.0, 100.0),
            width: 70.0,
            height: 50.0,
            label: "TRI".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 3,
            comp_type: ComponentType::SubChip(0),
            pos: Vec2::new(340.0, 100.0),
            width: 140.0,
            height: 80.0,
            label: "AND".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
    ];
    editor.circuit.annotations.push(TextAnnotation {
        text: "Header Line\nSecond Line".into(),
        pos: Vec2::new(100.0, 40.0),
    });
    editor.compile();

    let tmp_path = std::env::temp_dir().join("logic_sim_phase6_svg_test.svg");
    editor
        .export_svg_to_path(&tmp_path)
        .expect("SVG export should succeed");
    let svg = std::fs::read_to_string(&tmp_path).expect("Read exported SVG");
    let _ = std::fs::remove_file(&tmp_path);

    // SubChip header divider line + pin leads + vector NAND & TriState paths + multi-line tspan annotations
    assert!(
        svg.contains("class=\"subchip-header\""),
        "Exported SVG must render dedicated SubChip header band"
    );
    assert!(
        svg.contains("class=\"pin-lead\""),
        "Exported SVG must render metallic pin leads on SubChips"
    );
    assert!(
        svg.contains("class=\"gate-shape\""),
        "Exported SVG must render vector gate glyphs for NAND/TriState"
    );
    assert!(
        svg.contains("<tspan"),
        "Exported SVG must split multi-line annotations into wrapped <tspan> elements"
    );
    let _ = SUBCHIP_HEADER_H;
}

#[test]
fn test_center_camera_on_inspection_uses_resolved_cache_bounds() {
    let mut editor = Editor::new();
    assert!(editor.load_from_path("pure_nand_4bit_ram.logic"));

    let alu_id = editor
        .circuit
        .components
        .iter()
        .find(|c| c.label == "RAM4Bit_ALU_Unit")
        .expect("RAM4Bit_ALU_Unit exists")
        .id;

    editor.enter_inspection_for(alu_id);
    assert!(
        editor.canvas.inspection_cache.borrow().is_some(),
        "enter_inspection_for / center_camera_on_inspection_view must populate InspectionCache"
    );
    editor.exit_inspection_step();
}

#[test]
fn test_tab_undo_isolation_and_chip_name_sync() {
    let mut editor = Editor::new();
    editor.ui.chip_name_input = "MAIN_DESIGN".into();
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
    editor.ui.persist_global_library = false;
    editor.import_starter_gates();
    assert_eq!(editor.history.undo_stack.len(), 1);

    editor.open_blueprint_tab(0);
    let expected_name = editor.engine.library[0].name.clone();
    assert_eq!(
        editor.ui.chip_name_input, expected_name,
        "Opening blueprint tab must sync chip_name_input to active blueprint name"
    );
    assert_eq!(
        editor.history.undo_stack.len(),
        0,
        "Blueprint tab must have its own empty undo stack instead of leaking Main Canvas history"
    );

    editor.save_and_repack_blueprint();
    assert_eq!(editor.ui.chip_name_input, "MAIN_DESIGN");
    assert_eq!(editor.history.undo_stack.len(), 1);
}
