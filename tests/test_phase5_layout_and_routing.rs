use logic_simulator::editor::Editor;
use logic_simulator::editor::gui::setup_egui_context;
use logic_simulator::editor::math::{Rect, Vec2};
use logic_simulator::editor::types::{VisualComponent, VisualConnection};
use logic_simulator::engine::ComponentType;

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && a.x + a.w > b.x && a.y < b.y + b.h && a.y + a.h > b.y
}

#[test]
fn test_font_setup_keeps_proportional_sans_over_monospace() {
    let ctx = egui::Context::default();
    setup_egui_context(&ctx);
    let _ = ctx.run(egui::RawInput::default(), |_| {});

    let (prop_i_w, prop_w_w, mono_i_w, mono_w_w) = ctx.fonts(|f| {
        let prop_font = egui::FontId::proportional(16.0);
        let mono_font = egui::FontId::monospace(16.0);
        let pi = f
            .layout_no_wrap(
                "iiiiiiiiii".to_string(),
                prop_font.clone(),
                egui::Color32::WHITE,
            )
            .size()
            .x;
        let pw = f
            .layout_no_wrap("WWWWWWWWWW".to_string(), prop_font, egui::Color32::WHITE)
            .size()
            .x;
        let mi = f
            .layout_no_wrap(
                "iiiiiiiiii".to_string(),
                mono_font.clone(),
                egui::Color32::WHITE,
            )
            .size()
            .x;
        let mw = f
            .layout_no_wrap("WWWWWWWWWW".to_string(), mono_font, egui::Color32::WHITE)
            .size()
            .x;
        (pi, pw, mi, mw)
    });

    assert!(
        prop_w_w > prop_i_w * 1.35,
        "FontFamily::Proportional must use a true proportional sans font, got i={} vs W={}",
        prop_i_w,
        prop_w_w
    );
    assert!(
        (mono_w_w - mono_i_w).abs() < 1.0,
        "FontFamily::Monospace must remain fixed-width, got i={} vs W={}",
        mono_i_w,
        mono_w_w
    );

    // Inter-SemiBold must be registered on its own named family so headers actually render SemiBold
    let semi_w_w = ctx.fonts(|f| {
        assert!(
            f.families()
                .contains(&egui::FontFamily::Name("semibold".into())),
            "Named 'semibold' font family must be registered for headers/titles"
        );
        let semi_font = logic_simulator::editor::theme::font_semibold(16.0);
        f.layout_no_wrap("WWWWWWWWWW".to_string(), semi_font, egui::Color32::WHITE)
            .size()
            .x
    });
    assert!(
        semi_w_w > prop_i_w * 1.35 && semi_w_w >= prop_w_w - 0.5,
        "Named 'semibold' family must resolve Inter-SemiBold cleanly, got {semi_w_w} vs regular {prop_w_w}"
    );
}

#[test]
fn test_wrapped_multiline_annotation_dimensions() {
    let editor = Editor::new();
    let multi = "=== MODULE 1 ===\nLine two short\nLine three slightly longer\nLine four";
    let (w, h) = editor.measure_text_dims(multi, 15.0);
    assert!(
        h > 15.0 * 3.0,
        "Multi-line annotation height must scale with line count, got h={h}"
    );
    assert!(
        w < 300.0,
        "Multi-line annotation width must measure longest line rather than summing all chars, got w={w}"
    );
}

#[test]
fn test_loaded_ram_alu_project_zero_component_overlaps() {
    let mut editor = Editor::new();
    assert!(
        editor.load_from_path("pure_nand_4bit_ram.logic"),
        "pure_nand_4bit_ram.logic must load cleanly"
    );

    for i in 0..editor.circuit.components.len() {
        for j in (i + 1)..editor.circuit.components.len() {
            let a = &editor.circuit.components[i];
            let b = &editor.circuit.components[j];
            let ra = Rect::new(a.pos.x, a.pos.y, a.width, a.height);
            let rb = Rect::new(b.pos.x, b.pos.y, b.width, b.height);
            assert!(
                !rects_overlap(ra, rb),
                "Top-level overlap on load between {} ({:?}) and {} ({:?})",
                a.label,
                ra,
                b.label,
                rb
            );
        }
    }

    // Verify unpacking RAM4Bit_ALU_Unit also produces zero overlapping internal blocks
    let alu_bp_idx = editor
        .engine
        .library
        .iter()
        .position(|b| b.name == "RAM4Bit_ALU_Unit")
        .expect("RAM4Bit_ALU_Unit blueprint must exist");
    editor.unpack_blueprint_to_canvas(alu_bp_idx);

    for i in 0..editor.circuit.components.len() {
        for j in (i + 1)..editor.circuit.components.len() {
            let a = &editor.circuit.components[i];
            let b = &editor.circuit.components[j];
            let ra = Rect::new(a.pos.x, a.pos.y, a.width, a.height);
            let rb = Rect::new(b.pos.x, b.pos.y, b.width, b.height);
            assert!(
                !rects_overlap(ra, rb),
                "Unpacked ALU overlap between {} ({:?}) and {} ({:?})",
                a.label,
                ra,
                b.label,
                rb
            );
        }
    }
}

#[test]
fn test_subchip_pin0_clears_header_band() {
    let mut editor = Editor::new();
    assert!(editor.load_from_path("pure_nand_4bit_ram.logic"));
    let ram = editor
        .circuit
        .components
        .iter()
        .find(|c| c.label == "RAM_4x4Bit")
        .expect("RAM_4x4Bit should exist");
    let (inputs, _) = editor.get_component_ports_count_with_width(ram.comp_type, ram.bus_width);
    let pin0 = ram.input_port_pos(0, inputs);
    assert!(
        pin0.y - ram.pos.y >= 28.0,
        "SubChip pin 0 must sit below the 24px IC header band (pin0.y - pos.y = {})",
        pin0.y - ram.pos.y
    );
}

#[test]
fn test_corridor_wire_router_separates_parallel_nets() {
    let mut editor = Editor::new();
    // Place two driver outputs at identical X=100 feeding two targets at X=340 with same offset corridor
    editor.circuit.components = vec![
        VisualComponent {
            id: 1,
            comp_type: ComponentType::Input,
            pos: Vec2::new(100.0, 100.0),
            width: 70.0,
            height: 40.0,
            label: "A0".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 2,
            comp_type: ComponentType::Input,
            pos: Vec2::new(100.0, 180.0),
            width: 70.0,
            height: 40.0,
            label: "A1".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 3,
            comp_type: ComponentType::Output,
            pos: Vec2::new(340.0, 180.0),
            width: 70.0,
            height: 40.0,
            label: "Y0".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 4,
            comp_type: ComponentType::Output,
            pos: Vec2::new(340.0, 260.0),
            width: 70.0,
            height: 40.0,
            label: "Y1".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
    ];
    let c1 = VisualConnection {
        src_comp_id: 1,
        src_port: 0,
        tgt_comp_id: 3,
        tgt_port: 0,
    };
    let c2 = VisualConnection {
        src_comp_id: 2,
        src_port: 0,
        tgt_comp_id: 4,
        tgt_port: 0,
    };
    editor.circuit.connections = vec![c1, c2];
    editor.compile();

    let mid_x_1 = 255.0 + editor.circuit.wire_offsets.get(&c1).copied().unwrap_or(0.0);
    let mid_x_2 = 255.0 + editor.circuit.wire_offsets.get(&c2).copied().unwrap_or(0.0);
    assert!(
        (mid_x_1 - mid_x_2).abs() >= 8.0,
        "Parallel distinct nets sharing overlapping Y spans must occupy separate X tracks (got x1={}, x2={})",
        mid_x_1,
        mid_x_2
    );

    // Also test staggered pairs whose midpoints match inside an identical X channel (src1=(80->360), src2=(120->320))
    editor.circuit.components.push(VisualComponent {
        id: 5,
        comp_type: ComponentType::Input,
        pos: Vec2::new(60.0, 400.0),
        width: 70.0,
        height: 40.0,
        label: "B0".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 6,
        comp_type: ComponentType::Output,
        pos: Vec2::new(380.0, 480.0),
        width: 70.0,
        height: 40.0,
        label: "Z0".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 7,
        comp_type: ComponentType::Input,
        pos: Vec2::new(100.0, 420.0),
        width: 70.0,
        height: 40.0,
        label: "B1".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 8,
        comp_type: ComponentType::Output,
        pos: Vec2::new(340.0, 500.0),
        width: 70.0,
        height: 40.0,
        label: "Z1".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    let c3 = VisualConnection {
        src_comp_id: 5,
        src_port: 0,
        tgt_comp_id: 6,
        tgt_port: 0,
    };
    let c4 = VisualConnection {
        src_comp_id: 7,
        src_port: 0,
        tgt_comp_id: 8,
        tgt_port: 0,
    };
    editor.circuit.connections.push(c3);
    editor.circuit.connections.push(c4);
    editor.compile();

    let b0_mid =
        (130.0 + 380.0) * 0.5 + editor.circuit.wire_offsets.get(&c3).copied().unwrap_or(0.0);
    let b1_mid =
        (170.0 + 340.0) * 0.5 + editor.circuit.wire_offsets.get(&c4).copied().unwrap_or(0.0);
    assert!(
        (b0_mid - b1_mid).abs() >= 6.0,
        "Staggered parallel nets with identical midpoint X must be track-separated (got {b0_mid} vs {b1_mid})"
    );
}

#[test]
fn test_auto_arrange_preserves_independent_modules() {
    let mut editor = Editor::new();
    // Module 1: 3-stage circuit at top; Module 2: 2-node circuit far below
    editor.circuit.components = vec![
        VisualComponent {
            id: 1,
            comp_type: ComponentType::Input,
            pos: Vec2::new(100.0, 100.0),
            width: 70.0,
            height: 40.0,
            label: "M1_IN".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 10,
            comp_type: ComponentType::Nand,
            pos: Vec2::new(260.0, 100.0),
            width: 70.0,
            height: 60.0,
            label: "M1_G1".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 11,
            comp_type: ComponentType::Nand,
            pos: Vec2::new(420.0, 180.0),
            width: 70.0,
            height: 60.0,
            label: "M1_G2".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 2,
            comp_type: ComponentType::Output,
            pos: Vec2::new(580.0, 100.0),
            width: 70.0,
            height: 40.0,
            label: "M1_OUT".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 3,
            comp_type: ComponentType::Input,
            pos: Vec2::new(100.0, 600.0),
            width: 70.0,
            height: 40.0,
            label: "M2_IN".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
        VisualComponent {
            id: 4,
            comp_type: ComponentType::Output,
            pos: Vec2::new(320.0, 600.0),
            width: 70.0,
            height: 40.0,
            label: "M2_OUT".into(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
    ];
    editor.circuit.connections = vec![
        VisualConnection {
            src_comp_id: 1,
            src_port: 0,
            tgt_comp_id: 10,
            tgt_port: 0,
        },
        VisualConnection {
            src_comp_id: 1,
            src_port: 0,
            tgt_comp_id: 11,
            tgt_port: 0,
        },
        VisualConnection {
            src_comp_id: 10,
            src_port: 0,
            tgt_comp_id: 2,
            tgt_port: 0,
        },
        VisualConnection {
            src_comp_id: 11,
            src_port: 0,
            tgt_comp_id: 2,
            tgt_port: 0,
        },
        VisualConnection {
            src_comp_id: 3,
            src_port: 0,
            tgt_comp_id: 4,
            tgt_port: 0,
        },
    ];
    editor.compile();
    editor.auto_arrange_components();

    let m1_max_y = [1, 10, 11, 2]
        .iter()
        .map(|&id| {
            let c = editor.get_component(id).unwrap();
            c.pos.y + c.height
        })
        .fold(f32::MIN, f32::max);
    let m2_in_y = editor.get_component(3).unwrap().pos.y;
    let m2_out_y = editor.get_component(4).unwrap().pos.y;

    assert!(
        m2_in_y >= m1_max_y + 40.0 && (m2_in_y - m2_out_y).abs() < 40.0,
        "Independent modules must stay in separate bands (m1_max_y={m1_max_y}, m2_in_y={m2_in_y}, m2_out_y={m2_out_y})"
    );
}

#[test]
fn test_look_inside_cache_separates_subchips_and_parallel_nets() {
    let mut editor = Editor::new();
    assert!(editor.load_from_path("pure_nand_4bit_ram.logic"));

    let alu_comp_id = editor
        .circuit
        .components
        .iter()
        .find(|c| c.label == "RAM4Bit_ALU_Unit")
        .expect("RAM4Bit_ALU_Unit top-level instance must exist")
        .id;

    editor.enter_inspection_for(alu_comp_id);
    let cache = editor
        .build_inspection_cache()
        .expect("Inspection cache should build cleanly for RAM4Bit_ALU_Unit");

    assert_eq!(cache.internal_comps.len(), 2);
    for i in 0..cache.internal_comps.len() {
        for j in (i + 1)..cache.internal_comps.len() {
            let a = &cache.internal_comps[i];
            let b = &cache.internal_comps[j];
            let ra = Rect::new(a.pos.x, a.pos.y, a.width, a.height);
            let rb = Rect::new(b.pos.x, b.pos.y, b.width, b.height);
            assert!(
                !rects_overlap(ra, rb),
                "Look Inside components must not overlap: {} ({ra:?}) vs {} ({rb:?})",
                a.label,
                b.label
            );
        }
    }

    // Parallel output wires inside Look Inside should have non-identical X tracks
    let mut distinct_offsets = std::collections::HashSet::new();
    for val in cache.wire_offsets.values() {
        distinct_offsets.insert((*val * 10.0).round() as i32);
    }
    assert!(
        distinct_offsets.len() >= 4,
        "Parallel nets inside RAM4Bit_ALU_Unit must spread across distinct corridor tracks, got {:?}",
        distinct_offsets
    );

    editor.exit_inspection_step();
    assert!(editor.canvas.inspection_path.is_empty());
    assert!(editor.canvas.inspection_cache.borrow().is_none());
}
