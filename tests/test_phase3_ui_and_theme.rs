use logic_simulator::editor::Editor;
use logic_simulator::editor::math::{Color, Vec2};
use logic_simulator::editor::state::AppMode;
use logic_simulator::editor::theme;
use logic_simulator::editor::types::{VisualComponent, VisualConnection};
use logic_simulator::engine::ComponentType;

fn collect_all_colors(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::Color32> {
    fn visit(shape: &egui::Shape, out: &mut Vec<egui::Color32>) {
        match shape {
            egui::Shape::Rect(r) => {
                if r.fill != egui::Color32::TRANSPARENT {
                    out.push(r.fill);
                }
                if r.stroke.color != egui::Color32::TRANSPARENT {
                    out.push(r.stroke.color);
                }
            }
            egui::Shape::Circle(c) => {
                if c.fill != egui::Color32::TRANSPARENT {
                    out.push(c.fill);
                }
                if c.stroke.color != egui::Color32::TRANSPARENT {
                    out.push(c.stroke.color);
                }
            }
            egui::Shape::Path(p) => {
                if p.fill != egui::Color32::TRANSPARENT {
                    out.push(p.fill);
                }
                if let egui::epaint::ColorMode::Solid(sc) = p.stroke.color
                    && sc != egui::Color32::TRANSPARENT
                {
                    out.push(sc);
                }
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    visit(s, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for cs in shapes {
        visit(&cs.shape, &mut out);
    }
    out
}

#[test]
fn test_4state_electrical_palette_separation() {
    let floating = theme::signal_color_for_state(0b00).mq().to_egui();
    let low = theme::signal_color_for_state(0b01).mq().to_egui();
    let high = theme::signal_color_for_state(0b10).mq().to_egui();
    let contention = theme::signal_color_for_state(0b11).mq().to_egui();
    let nand_accent = theme::COMP_NAND.mq().to_egui();

    assert_ne!(
        contention, nand_accent,
        "4-state contention must not share COMP_NAND amber"
    );
    assert_ne!(contention, high);
    assert_ne!(contention, low);
    assert_ne!(contention, floating);
    assert_ne!(high, low);
    assert_ne!(low, floating);
}

#[test]
fn test_4state_pin_rendering_distinguishes_contention_and_floating() {
    let mut editor = Editor::new();
    editor.circuit.components.clear();
    editor.circuit.connections.clear();
    editor.ui.screen_size = (1280.0, 720.0);

    // Build two opposing Inputs (0 & 1) tied to a TriStateBuffer / output NAND to produce 0b11 contention on wire + pin
    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Input,
        pos: Vec2::new(100.0, 120.0),
        width: 60.0,
        height: 40.0,
        label: "HI".into(),
        clock_period: None,
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 2,
        comp_type: ComponentType::Input,
        pos: Vec2::new(100.0, 220.0),
        width: 60.0,
        height: 40.0,
        label: "LO".into(),
        clock_period: None,
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 3,
        comp_type: ComponentType::Nand,
        pos: Vec2::new(340.0, 170.0),
        width: 80.0,
        height: 48.0,
        label: "NAND".into(),
        clock_period: None,
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 1,
        src_port: 0,
        tgt_comp_id: 3,
        tgt_port: 0,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 2,
        src_port: 0,
        tgt_comp_id: 3,
        tgt_port: 0,
    });

    editor.compile();
    let in1 = editor.engine.visual_to_sim_map[&1];
    let in2 = editor.engine.visual_to_sim_map[&2];
    editor.engine.simulator.set_input(in1, true);
    editor.engine.simulator.set_input(in2, false);
    editor.engine.simulator.settle().unwrap();

    let ctx = egui::Context::default();
    let output = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            editor.draw_on_painter(ui.painter());
        });
    });

    let colors = collect_all_colors(&output.shapes);
    let contention_c: Color = theme::SIGNAL_CONTENTION.mq();
    assert!(
        colors.contains(&contention_c.to_egui()),
        "Contention 0b11 net & input pin must render with SIGNAL_CONTENTION crimson instead of falling back to Low/High/COMP_NAND"
    );
}

#[test]
fn test_responsive_desktop_chrome_and_mobile_safe_area() {
    let mut editor = Editor::new();
    editor.ui.mode = AppMode::Editor;
    editor.ui.screen_size = (1280.0, 720.0);
    editor.ui.show_left_rail = true;
    editor.ui.show_right_rail = true;

    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1280.0, 720.0),
        )),
        ..Default::default()
    };
    let _ = ctx.run(raw.clone(), |ctx| {
        editor.step_frame(ctx);
    });
    let open_vp = editor
        .ui
        .canvas_viewport
        .expect("Desktop viewport must be set");

    // Collapsing both rails must expand canvas viewport cleanly toward edge-to-edge canvas
    editor.ui.show_left_rail = false;
    editor.ui.show_right_rail = false;
    let _ = ctx.run(raw, |ctx| {
        editor.step_frame(ctx);
    });
    let collapsed_vp = editor
        .ui
        .canvas_viewport
        .expect("Collapsed desktop viewport must be set");
    assert!(
        collapsed_vp.2 > open_vp.2 + 200.0,
        "Collapsing left/right rails should expand edge-to-edge canvas width ({} vs {})",
        collapsed_vp.2,
        open_vp.2
    );

    // Mobile safe area insets (e.g., Android status bar / display cutout top=44, bottom=34)
    editor.ui.safe_area_insets = (44.0, 34.0);
    editor.set_mobile_mode_for_test(true);
    let mobile_raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(390.0, 844.0),
        )),
        ..Default::default()
    };
    editor.ui.screen_size = (390.0, 844.0);
    let _ = ctx.run(mobile_raw, |ctx| {
        editor.step_frame(ctx);
    });
    let (mx, my, mw, mh) = editor
        .ui
        .canvas_viewport
        .expect("Mobile viewport must be set");
    assert!(mx >= 0.0 && mw > 300.0);
    assert!(
        my >= 44.0,
        "Mobile top chrome/viewport must respect top safe-area inset (got y={my})"
    );
    assert!(
        my + mh <= 844.0 - 34.0,
        "Mobile bottom chrome/viewport must respect bottom safe-area inset"
    );
}

#[test]
fn test_main_menu_centered_pill_and_footer_alignment() {
    let mut editor = Editor::new();
    editor.ui.mode = AppMode::MainMenu;
    editor.ui.screen_size = (1920.0, 1080.0);

    let ctx = egui::Context::default();
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1920.0, 1080.0),
        )),
        ..Default::default()
    };
    let output = ctx.run(raw, |ctx| {
        editor.step_frame(ctx);
    });

    fn visit_rects(shape: &egui::Shape, out: &mut Vec<egui::Rect>) {
        match shape {
            egui::Shape::Rect(r) => out.push(r.rect),
            egui::Shape::Vec(v) => {
                for s in v {
                    visit_rects(s, out);
                }
            }
            _ => {}
        }
    }
    let mut rects = Vec::new();
    for cs in &output.shapes {
        visit_rects(&cs.shape, &mut rects);
    }

    let wide_ui_rects: Vec<_> = rects
        .iter()
        .filter(|r| r.width() > 460.0 && r.width() < 1900.0)
        .collect();
    assert!(
        wide_ui_rects.is_empty(),
        "Main menu badge/buttons must not stretch across screen width: {wide_ui_rects:?}"
    );

    for r in rects
        .iter()
        .filter(|r| r.width() >= 180.0 && r.width() <= 430.0)
    {
        assert!(
            r.left() > 600.0 && r.right() < 1320.0,
            "Menu card/button rect {:?} must be centered near x=960, not left-aligned",
            r
        );
    }
}
