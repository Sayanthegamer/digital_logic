use logic_simulator::editor::Editor;
use logic_simulator::editor::math::Vec2;
use logic_simulator::editor::types::{TextAnnotation, VisualComponent, VisualConnection};
use logic_simulator::engine::peripherals::{
    DisplayColorMode, PeripheralConfig, PeripheralKind, RGBA_WHITE,
};
use logic_simulator::engine::turbo::{ExecutionMode, TurboEngine};
use logic_simulator::engine::{
    ChipBlueprint, Component, ComponentType, Connection, SourcePort, TargetPort,
};
use std::path::Path;
use std::time::Instant;

fn c_nand(x: f32, y: f32) -> Component {
    Component {
        component_type: ComponentType::Nand,
        pos: (x, y),
        clock_period: None,
        bus_width: None,
        peripheral_cfg: None,
    }
}

fn c_sub(idx: usize, x: f32, y: f32) -> Component {
    Component {
        component_type: ComponentType::SubChip(idx),
        pos: (x, y),
        clock_period: None,
        bus_width: None,
        peripheral_cfg: None,
    }
}

fn conn_in(in_idx: usize, comp: usize, port: usize) -> Connection {
    Connection {
        source: SourcePort::ChipInput(in_idx),
        target: TargetPort::ComponentInput {
            component_idx: comp,
            port_idx: port,
        },
    }
}

fn conn_cc(sc: usize, sp: usize, tc: usize, tp: usize) -> Connection {
    Connection {
        source: SourcePort::ComponentOutput {
            component_idx: sc,
            port_idx: sp,
        },
        target: TargetPort::ComponentInput {
            component_idx: tc,
            port_idx: tp,
        },
    }
}

fn conn_out(comp: usize, port: usize, out_idx: usize) -> Connection {
    Connection {
        source: SourcePort::ComponentOutput {
            component_idx: comp,
            port_idx: port,
        },
        target: TargetPort::ChipOutput(out_idx),
    }
}

/// Builds a 100% Pure-NAND chip library:
/// 0: NOT, 1: AND, 2: XOR, 3: MUX2, 4: MUX4, 5: MUX16, 6: DFF_RST, 7: COUNT4
fn build_pure_nand_library() -> Vec<ChipBlueprint> {
    // 0: NOT (1 NAND)
    let bp_not = ChipBlueprint {
        name: "NOT".into(),
        inputs: 1,
        outputs: 1,
        input_names: vec!["A".into()],
        output_names: vec!["Y".into()],
        components: vec![c_nand(0.0, 0.0)],
        connections: vec![conn_in(0, 0, 0), conn_in(0, 0, 1), conn_out(0, 0, 0)],
    };

    // 1: AND (2 NANDs)
    let bp_and = ChipBlueprint {
        name: "AND".into(),
        inputs: 2,
        outputs: 1,
        input_names: vec!["A".into(), "B".into()],
        output_names: vec!["Y".into()],
        components: vec![c_nand(0.0, 0.0), c_nand(100.0, 0.0)],
        connections: vec![
            conn_in(0, 0, 0),
            conn_in(1, 0, 1),
            conn_cc(0, 0, 1, 0),
            conn_cc(0, 0, 1, 1),
            conn_out(1, 0, 0),
        ],
    };

    // 2: XOR (4 NANDs)
    let bp_xor = ChipBlueprint {
        name: "XOR".into(),
        inputs: 2,
        outputs: 1,
        input_names: vec!["A".into(), "B".into()],
        output_names: vec!["Y".into()],
        components: vec![
            c_nand(0.0, 0.0),
            c_nand(100.0, -40.0),
            c_nand(100.0, 40.0),
            c_nand(200.0, 0.0),
        ],
        connections: vec![
            conn_in(0, 0, 0),
            conn_in(1, 0, 1),
            conn_in(0, 1, 0),
            conn_cc(0, 0, 1, 1),
            conn_cc(0, 0, 2, 0),
            conn_in(1, 2, 1),
            conn_cc(1, 0, 3, 0),
            conn_cc(2, 0, 3, 1),
            conn_out(3, 0, 0),
        ],
    };

    // 3: MUX2 (S, D0, D1 -> Y) using 4 NANDs
    let bp_mux2 = ChipBlueprint {
        name: "MUX2".into(),
        inputs: 3,
        outputs: 1,
        input_names: vec!["S".into(), "D0".into(), "D1".into()],
        output_names: vec!["Y".into()],
        components: vec![
            c_nand(0.0, -60.0),   // 0: NOT(S)
            c_nand(100.0, -40.0), // 1: NAND(D0, NOT(S))
            c_nand(100.0, 40.0),  // 2: NAND(D1, S)
            c_nand(200.0, 0.0),   // 3: NAND(1, 2)
        ],
        connections: vec![
            conn_in(0, 0, 0),
            conn_in(0, 0, 1),
            conn_in(1, 1, 0),
            conn_cc(0, 0, 1, 1),
            conn_in(2, 2, 0),
            conn_in(0, 2, 1),
            conn_cc(1, 0, 3, 0),
            conn_cc(2, 0, 3, 1),
            conn_out(3, 0, 0),
        ],
    };

    // 4: MUX4 (S0, S1, D0..D3 -> Y) using 3x MUX2 (idx 3)
    let bp_mux4 = ChipBlueprint {
        name: "MUX4".into(),
        inputs: 6,
        outputs: 1,
        input_names: vec![
            "S0".into(),
            "S1".into(),
            "D0".into(),
            "D1".into(),
            "D2".into(),
            "D3".into(),
        ],
        output_names: vec!["Y".into()],
        components: vec![
            c_sub(3, 0.0, -40.0),
            c_sub(3, 0.0, 40.0),
            c_sub(3, 140.0, 0.0),
        ],
        connections: vec![
            conn_in(0, 0, 0),
            conn_in(2, 0, 1),
            conn_in(3, 0, 2),
            conn_in(0, 1, 0),
            conn_in(4, 1, 1),
            conn_in(5, 1, 2),
            conn_in(1, 2, 0),
            conn_cc(0, 0, 2, 1),
            conn_cc(1, 0, 2, 2),
            conn_out(2, 0, 0),
        ],
    };

    // 5: MUX16 (S0..S3, D0..D15 -> Y) using 5x MUX4 (idx 4)
    let mut mux16_in_names = vec!["S0".into(), "S1".into(), "S2".into(), "S3".into()];
    for i in 0..16 {
        mux16_in_names.push(format!("D{i}"));
    }
    let mut mux16_conns = Vec::new();
    for g in 0..4 {
        mux16_conns.push(conn_in(0, g, 0));
        mux16_conns.push(conn_in(1, g, 1));
        for k in 0..4 {
            mux16_conns.push(conn_in(4 + g * 4 + k, g, 2 + k));
        }
        mux16_conns.push(conn_cc(g, 0, 4, 2 + g));
    }
    mux16_conns.push(conn_in(2, 4, 0));
    mux16_conns.push(conn_in(3, 4, 1));
    mux16_conns.push(conn_out(4, 0, 0));

    let bp_mux16 = ChipBlueprint {
        name: "MUX16".into(),
        inputs: 20,
        outputs: 1,
        input_names: mux16_in_names,
        output_names: vec!["Y".into()],
        components: vec![
            c_sub(4, 0.0, -150.0),
            c_sub(4, 0.0, -50.0),
            c_sub(4, 0.0, 50.0),
            c_sub(4, 0.0, 150.0),
            c_sub(4, 180.0, 0.0),
        ],
        connections: mux16_conns,
    };

    // 6: DFF_RST (D, CLK, RST -> Q)
    // Master-Slave Positive-Edge-Triggered Pure-NAND D Flip-Flop with active-high async RST.
    // Master transparent when CLK=0, Slave transparent when CLK=1.
    // When RST=1, RST_N=0 forces both Master and Slave Q=0, Q_n=1 cleanly.
    let bp_dff_rst = ChipBlueprint {
        name: "DFF_RST".into(),
        inputs: 3,
        outputs: 1,
        input_names: vec!["D".into(), "CLK".into(), "RST".into()],
        output_names: vec!["Q".into()],
        components: vec![
            c_nand(0.0, -100.0), // 0: CLK_N = NAND(CLK, CLK)
            c_nand(0.0, 100.0),  // 1: RST_N = NAND(RST, RST)
            // Master gated D-latch (enabled by CLK_N)
            c_nand(80.0, -60.0),    // 2: Sm = NAND(D, CLK_N)
            c_nand(80.0, 20.0),     // 3: Rm = NAND(Sm, CLK_N)
            c_nand(160.0, -60.0),   // 4: Qm_raw = NAND(Sm, Qmn)
            c_sub(1, 230.0, -60.0), // 5: Qm = AND(Qm_raw, RST_N)
            c_nand(160.0, 20.0),    // 6: Qmn = NAND(Rm, Qm)
            // Slave gated D-latch (enabled by CLK)
            c_nand(310.0, -60.0),   // 7: Ss = NAND(Qm, CLK)
            c_nand(310.0, 20.0),    // 8: Rs = NAND(Qmn, CLK)
            c_nand(390.0, -60.0),   // 9: Qs_raw = NAND(Ss, Qsn)
            c_sub(1, 460.0, -60.0), // 10: Qs = AND(Qs_raw, RST_N)
            c_nand(390.0, 20.0),    // 11: Qsn = NAND(Rs, Qs)
        ],
        connections: vec![
            // CLK_N
            conn_in(1, 0, 0),
            conn_in(1, 0, 1),
            // RST_N
            conn_in(2, 1, 0),
            conn_in(2, 1, 1),
            // Master
            conn_in(0, 2, 0),
            conn_cc(0, 0, 2, 1),
            conn_cc(2, 0, 3, 0),
            conn_cc(0, 0, 3, 1),
            conn_cc(2, 0, 4, 0),
            conn_cc(6, 0, 4, 1),
            conn_cc(4, 0, 5, 0),
            conn_cc(1, 0, 5, 1),
            conn_cc(3, 0, 6, 0),
            conn_cc(5, 0, 6, 1),
            // Slave
            conn_cc(5, 0, 7, 0),
            conn_in(1, 7, 1),
            conn_cc(6, 0, 8, 0),
            conn_in(1, 8, 1),
            conn_cc(7, 0, 9, 0),
            conn_cc(11, 0, 9, 1),
            conn_cc(9, 0, 10, 0),
            conn_cc(1, 0, 10, 1),
            conn_cc(8, 0, 11, 0),
            conn_cc(10, 0, 11, 1),
            // Out
            conn_out(10, 0, 0),
        ],
    };

    // 7: COUNT4 (CLK, EN, RST -> Q0, Q1, Q2, Q3, COUT)
    // 4-bit Synchronous Pure-NAND Counter:
    //   T0 = EN, T1 = T0 & Q0, T2 = T1 & Q1, T3 = T2 & Q2, COUT = T3 & Q3
    //   Di = Qi XOR Ti
    let bp_count4 = ChipBlueprint {
        name: "COUNT4".into(),
        inputs: 3,
        outputs: 5,
        input_names: vec!["CLK".into(), "EN".into(), "RST".into()],
        output_names: vec![
            "Q0".into(),
            "Q1".into(),
            "Q2".into(),
            "Q3".into(),
            "COUT".into(),
        ],
        components: vec![
            // 0..3: DFF_RST (idx 6)
            c_sub(6, 200.0, -150.0),
            c_sub(6, 200.0, -50.0),
            c_sub(6, 200.0, 50.0),
            c_sub(6, 200.0, 150.0),
            // 4..7: XOR (idx 2)
            c_sub(2, 100.0, -150.0),
            c_sub(2, 100.0, -50.0),
            c_sub(2, 100.0, 50.0),
            c_sub(2, 100.0, 150.0),
            // 8..11: AND (idx 1) for carry chain T1, T2, T3, COUT
            c_sub(1, 0.0, -100.0), // 8: T1 = EN & Q0
            c_sub(1, 0.0, 0.0),    // 9: T2 = T1 & Q1
            c_sub(1, 0.0, 100.0),  // 10: T3 = T2 & Q2
            c_sub(1, 0.0, 200.0),  // 11: COUT = T3 & Q3
        ],
        connections: vec![
            // Clocks & Resets to all 4 DFFs
            conn_in(0, 0, 1),
            conn_in(2, 0, 2),
            conn_in(0, 1, 1),
            conn_in(2, 1, 2),
            conn_in(0, 2, 1),
            conn_in(2, 2, 2),
            conn_in(0, 3, 1),
            conn_in(2, 3, 2),
            // XORs: Di = Qi XOR Ti
            conn_cc(0, 0, 4, 0),
            conn_in(1, 4, 1), // D0 = Q0 ^ EN
            conn_cc(1, 0, 5, 0),
            conn_cc(8, 0, 5, 1), // D1 = Q1 ^ T1
            conn_cc(2, 0, 6, 0),
            conn_cc(9, 0, 6, 1), // D2 = Q2 ^ T2
            conn_cc(3, 0, 7, 0),
            conn_cc(10, 0, 7, 1), // D3 = Q3 ^ T3
            // XOR -> DFF.D
            conn_cc(4, 0, 0, 0),
            conn_cc(5, 0, 1, 0),
            conn_cc(6, 0, 2, 0),
            conn_cc(7, 0, 3, 0),
            // Carry chain
            conn_in(1, 8, 0),
            conn_cc(0, 0, 8, 1),
            conn_cc(8, 0, 9, 0),
            conn_cc(1, 0, 9, 1),
            conn_cc(9, 0, 10, 0),
            conn_cc(2, 0, 10, 1),
            conn_cc(10, 0, 11, 0),
            conn_cc(3, 0, 11, 1),
            // Outputs
            conn_out(0, 0, 0),
            conn_out(1, 0, 1),
            conn_out(2, 0, 2),
            conn_out(3, 0, 3),
            conn_out(11, 0, 4),
        ],
    };

    // 8. MUX32: Pure-NAND 32-to-1 mux from 2x MUX16 + MUX2
    // Inputs: S0..S4 (0..4), D0..D31 (5..36) -> Y (0)
    let mut mux32_in_names: Vec<String> = (0..5).map(|i| format!("S{i}")).collect();
    mux32_in_names.extend((0..32).map(|i| format!("D{i}")));
    let mut mux32_conns = Vec::with_capacity(44);
    for s in 0..4usize {
        mux32_conns.push(conn_in(s, 0, s));
        mux32_conns.push(conn_in(s, 1, s));
    }
    for d in 0..16usize {
        mux32_conns.push(conn_in(5 + d, 0, 4 + d));
        mux32_conns.push(conn_in(21 + d, 1, 4 + d));
    }
    mux32_conns.push(conn_in(4, 2, 0));
    mux32_conns.push(conn_cc(0, 0, 2, 1));
    mux32_conns.push(conn_cc(1, 0, 2, 2));
    mux32_conns.push(conn_out(2, 0, 0));

    let bp_mux32 = ChipBlueprint {
        name: "MUX32".into(),
        inputs: 37,
        outputs: 1,
        input_names: mux32_in_names,
        output_names: vec!["Y".into()],
        components: vec![
            c_sub(5, 0.0, -80.0), // 0: MUX16 lo
            c_sub(5, 0.0, 80.0),  // 1: MUX16 hi
            c_sub(3, 180.0, 0.0), // 2: MUX2(S4, lo, hi)
        ],
        connections: mux32_conns,
    };

    vec![
        bp_not, bp_and, bp_xor, bp_mux2, bp_mux4, bp_mux16, bp_dff_rst, bp_count4, bp_mux32,
    ]
}

/// Generates a crisp 4-frame 64x64 1-bit animated apple silhouette demo (1,024 words).
fn generate_builtin_demo_frames(num_frames: usize) -> Vec<u32> {
    let mut words = vec![0u32; num_frames * 256];
    for fr in 0..num_frames {
        let angle = (std::f32::consts::TAU * fr as f32) / num_frames as f32;
        let cx = 32.0 + 10.0 * angle.cos();
        let cy = 32.0 + 6.0 * (angle * 2.0).sin();
        for y in 0..64usize {
            if !(8..56).contains(&y) {
                continue; // 4:3 letterbox bars
            }
            for x in 0..64usize {
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let r = (dx * dx + dy * dy).sqrt();
                let in_body = r < 14.0 && !(dx > 7.5 && dy.abs() < 5.0);
                let in_leaf = (x as f32 - (cx + 2.0)).abs() < 3.0
                    && (y as f32) >= cy - 18.0
                    && (y as f32) <= cy - 13.0;
                if in_body || in_leaf {
                    let word_idx = fr * 256 + y * 4 + (x >> 4);
                    words[word_idx] |= 1u32 << (x & 15);
                }
            }
        }
    }
    words
}

fn populate_bad_apple_editor(editor: &mut Editor, rom_words: Vec<u32>) {
    let library = build_pure_nand_library();
    let mut components = Vec::new();
    let mut connections = Vec::new();

    // ID 1: Master Clock (period = 2 -> toggles every tick!)
    components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Clock,
        pos: Vec2::new(-520.0, -180.0),
        width: 72.0,
        height: 44.0,
        label: "PIXEL_CLK".into(),
        clock_period: Some(2),
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });

    // ID 2: RST toggle (pulse HIGH then LOW to reset frame/pixel counter to 0)
    components.push(VisualComponent {
        id: 2,
        comp_type: ComponentType::Input,
        pos: Vec2::new(-520.0, -80.0),
        width: 72.0,
        height: 40.0,
        label: "RST".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });

    // ID 3: RUN / OE / WE enable toggle (set HIGH to play!)
    components.push(VisualComponent {
        id: 3,
        comp_type: ComponentType::Input,
        pos: Vec2::new(-520.0, 20.0),
        width: 72.0,
        height: 40.0,
        label: "RUN (ON)".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });

    // ID 4: RST_N_GATE = NOT(RST) -> SubChip(0)
    // ID 5: ACTIVE_RST = NAND(NOT(RST), RUN) -> holds counters cleanly in reset (0) when RUN=0 or RST=1,
    //       preventing SR-latch power-on metastability when turning RUN (ON) = HIGH without pulsing RST!
    components.push(VisualComponent {
        id: 4,
        comp_type: ComponentType::SubChip(0), // NOT
        pos: Vec2::new(-432.0, -82.0),
        width: 68.0,
        height: 40.0,
        label: "RST_INV".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    components.push(VisualComponent {
        id: 5,
        comp_type: ComponentType::Nand,
        pos: Vec2::new(-432.0, -18.0),
        width: 68.0,
        height: 44.0,
        label: "RUN_RST".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    connections.push(VisualConnection {
        src_comp_id: 2,
        src_port: 0,
        tgt_comp_id: 4,
        tgt_port: 0,
    });
    connections.push(VisualConnection {
        src_comp_id: 4,
        src_port: 0,
        tgt_comp_id: 5,
        tgt_port: 0,
    });
    connections.push(VisualConnection {
        src_comp_id: 3,
        src_port: 0,
        tgt_comp_id: 5,
        tgt_port: 1,
    });

    // IDs 10..15: 6x COUNT4 (24-bit Pure-NAND Synchronous Pixel & Frame Counter)
    // Bits 0..5   -> Display X0..X5
    // Bits 6..11  -> Display Y0..Y5
    // Bits 0..3   -> MUX16 S0..S3 (pixel bit within 16-bit ROM word)
    // Bits 4..23  -> ROM A0..A19 (word address across up to 4,096 frames!)
    for stage in 0..6usize {
        let id = 10 + stage;
        components.push(VisualComponent {
            id,
            comp_type: ComponentType::SubChip(7), // COUNT4
            pos: Vec2::new(-320.0, -280.0 + stage as f32 * 125.0),
            width: 110.0,
            height: 100.0,
            label: format!("CNT_{}_{}", stage * 4, stage * 4 + 3),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        });
        // CLK -> port 0, ACTIVE_RST (id 5) -> port 2
        connections.push(VisualConnection {
            src_comp_id: 1,
            src_port: 0,
            tgt_comp_id: id,
            tgt_port: 0,
        });
        connections.push(VisualConnection {
            src_comp_id: 5,
            src_port: 0,
            tgt_comp_id: id,
            tgt_port: 2,
        });
        // EN chain: stage 0 gets RUN (id 3), stage k gets stage (k-1) COUT (port 4)
        if stage == 0 {
            connections.push(VisualConnection {
                src_comp_id: 3,
                src_port: 0,
                tgt_comp_id: id,
                tgt_port: 1,
            });
        } else {
            connections.push(VisualConnection {
                src_comp_id: id - 1,
                src_port: 4,
                tgt_comp_id: id,
                tgt_port: 1,
            });
        }
    }

    // ID 20: ROM (20-bit addr x 16-bit data = 1,048,576 words = 4,096 frames of 64x64)
    components.push(VisualComponent {
        id: 20,
        comp_type: ComponentType::Rom,
        pos: Vec2::new(-40.0, -260.0),
        width: 150.0,
        height: 460.0,
        label: "BAD_APPLE_ROM".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: Some(PeripheralConfig::Rom {
            addr_bits: 20,
            data_bits: 16,
            data: rom_words,
        }),
    });

    // Connect Counter bits 4..23 -> ROM A0..A19
    for a in 0..20usize {
        let bit = a + 4;
        let stage = bit / 4;
        let port = bit % 4;
        connections.push(VisualConnection {
            src_comp_id: 10 + stage,
            src_port: port,
            tgt_comp_id: 20,
            tgt_port: a,
        });
    }
    // ROM OE (port 20) <- RUN (id 3)
    connections.push(VisualConnection {
        src_comp_id: 3,
        src_port: 0,
        tgt_comp_id: 20,
        tgt_port: 20,
    });

    // ID 21: MUX16 (selects 1 pixel bit out of 16-bit ROM word)
    components.push(VisualComponent {
        id: 21,
        comp_type: ComponentType::SubChip(5), // MUX16
        pos: Vec2::new(220.0, -220.0),
        width: 120.0,
        height: 360.0,
        label: "PIXEL_MUX16".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    // MUX16 S0..S3 <- Counter bits 0..3 (stage 0, ports 0..3)
    for s in 0..4usize {
        connections.push(VisualConnection {
            src_comp_id: 10,
            src_port: s,
            tgt_comp_id: 21,
            tgt_port: s,
        });
    }
    // MUX16 D0..D15 <- ROM D0..D15
    for d in 0..16usize {
        connections.push(VisualConnection {
            src_comp_id: 20,
            src_port: d,
            tgt_comp_id: 21,
            tgt_port: 4 + d,
        });
    }

    // ID 22: NOT gate for Display CLK (latches pixel on falling edge of PIXEL_CLK, zero race!)
    components.push(VisualComponent {
        id: 22,
        comp_type: ComponentType::SubChip(0), // NOT
        pos: Vec2::new(220.0, 200.0),
        width: 80.0,
        height: 44.0,
        label: "DISP_CLK_INV".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    connections.push(VisualConnection {
        src_comp_id: 1,
        src_port: 0,
        tgt_comp_id: 22,
        tgt_port: 0,
    });

    // ID 30: 64x64 Mono1Bit Display Peripheral
    // Pinout: X0..X5 (0..5), Y0..Y5 (6..11), C0 (12), WE (13), CLK (14), CLR (15)
    components.push(VisualComponent {
        id: 30,
        comp_type: ComponentType::Display,
        pos: Vec2::new(450.0, -220.0),
        width: 300.0,
        height: 320.0,
        label: "BAD_APPLE_64x64".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: Some(PeripheralConfig::Display {
            width: 64,
            height: 64,
            color_mode: DisplayColorMode::Mono1Bit,
        }),
    });

    // X0..X5 <- Counter bits 0..5, Y0..Y5 <- Counter bits 6..11
    for bit in 0..12usize {
        let stage = bit / 4;
        let port = bit % 4;
        connections.push(VisualConnection {
            src_comp_id: 10 + stage,
            src_port: port,
            tgt_comp_id: 30,
            tgt_port: bit,
        });
    }
    // C0 (port 12) <- MUX16.Y
    connections.push(VisualConnection {
        src_comp_id: 21,
        src_port: 0,
        tgt_comp_id: 30,
        tgt_port: 12,
    });
    // WE (port 13) <- RUN (id 3)
    connections.push(VisualConnection {
        src_comp_id: 3,
        src_port: 0,
        tgt_comp_id: 30,
        tgt_port: 13,
    });
    // CLK (port 14) <- DISP_CLK_INV
    connections.push(VisualConnection {
        src_comp_id: 22,
        src_port: 0,
        tgt_comp_id: 30,
        tgt_port: 14,
    });
    // CLR (port 15) <- RST (id 2)
    connections.push(VisualConnection {
        src_comp_id: 2,
        src_port: 0,
        tgt_comp_id: 30,
        tgt_port: 15,
    });

    let annotations = vec![
        TextAnnotation {
            text: "PURE-NAND BAD APPLE PLAYER (100% NAND GATES + 20-BIT ROM + 64x64 DISPLAY)".into(),
            pos: Vec2::new(-520.0, -350.0),
        },
        TextAnnotation {
            text: "1) Turn RUN (ON) = HIGH  2) Switch top-bar 'Turbo: Off' -> 'Turbo JIT'  3) Set Speed = MAX  4) Load examples/bad_apple_demo.bin into ROM".into(),
            pos: Vec2::new(-520.0, -320.0),
        },
    ];

    editor.engine.library = library;
    editor.circuit.components = components;
    editor.circuit.connections = connections;
    editor.circuit.annotations = annotations;
    editor.circuit.next_component_id = 31;
}

#[test]
fn test_generate_and_verify_pure_nand_bad_apple_player() {
    let demo_words = generate_builtin_demo_frames(4);

    // 1. Build on Editor and save ready-to-open project file into examples/bad_apple_pure_nand.json
    let out_dir = Path::new("examples");
    std::fs::create_dir_all(out_dir).expect("create examples dir");
    let out_path = out_dir.join("bad_apple_pure_nand.json");
    {
        let mut builder = Editor::new();
        builder.ui.persist_global_library = false;
        populate_bad_apple_editor(&mut builder, demo_words.clone());
        builder
            .save_to_path(&out_path)
            .expect("save examples/bad_apple_pure_nand.json");
    }

    // 2. Load it back through the real Editor loader and compile to Simulator
    let mut editor = Editor::new();
    editor.ui.persist_global_library = false;
    assert!(
        editor.load_from_path(&out_path),
        "Editor should cleanly load examples/bad_apple_pure_nand.json"
    );

    let clk_gate = editor.engine.visual_to_sim_map[&1];
    let rst_gate = editor.engine.visual_to_sim_map[&2];
    let run_gate = editor.engine.visual_to_sim_map[&3];

    let mut sim = editor.engine.simulator.clone();
    sim.truncate_sleep_domains(0);
    let total_gates = sim.nodes.states.len();

    // Keep RUN=HIGH while pulsing RST=HIGH->LOW so all 24 Pure-NAND flip-flops are awake & reset cleanly to 0
    sim.set_input(clk_gate, false);
    sim.set_input(run_gate, true);
    sim.set_input(rst_gate, true);
    sim.propagate_events(10_000).unwrap();
    sim.set_input(rst_gate, false);
    sim.propagate_events(10_000).unwrap();

    // Compile Turbo JIT on the Pure-NAND Bad Apple Player!
    let jit = TurboEngine::compile_from_simulator(&sim, ExecutionMode::TurboJit);
    eprintln!("JIT status: {:?}", jit.status());
    assert!(
        jit.status().parity_verified,
        "Bad Apple Pure-NAND player failed Turbo parity self-test: {:?}",
        jit.status()
    );
    #[cfg(all(
        feature = "jit",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64",
            target_arch = "s390x"
        )
    ))]
    assert_eq!(
        jit.status().active_mode,
        ExecutionMode::TurboJit,
        "Expected Cranelift Turbo JIT to be active"
    );

    // Clock one full 64x64 frame (4,096 pixels = 4,096 rising + 4,096 falling edges)
    // Note: on initial CLK=0 -> Display already has pixel 0 ready; each full cycle:
    //   CLK=0 (DISP_CLK=1 latches current pixel), then CLK=1 (counter increments to next pixel)
    let t0 = Instant::now();
    for _ in 0..4096 {
        sim.set_input(clk_gate, false);
        jit.propagate(&mut sim, 64).unwrap();
        sim.set_input(clk_gate, true);
        jit.propagate(&mut sim, 64).unwrap();
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let est_fps = 1000.0 / elapsed_ms.max(0.001);

    // Verify EVERY SINGLE ONE of the 4,096 pixels in the Display peripheral matches Frame 0!
    let disp = sim
        .peripherals
        .iter()
        .find(|p| p.visual_id == 30)
        .expect("Display peripheral 30 missing");

    let mut mismatches = 0usize;
    let mut lit_pixels = 0usize;
    if let PeripheralKind::Display { pixels, .. } = &disp.kind {
        assert_eq!(pixels.len(), 64 * 64);
        for y in 0..64usize {
            for x in 0..64usize {
                let word = demo_words[y * 4 + (x >> 4)];
                let expected_lit = ((word >> (x & 15)) & 1) != 0;
                if expected_lit {
                    lit_pixels += 1;
                }
                let px = pixels[y * 64 + x];
                let actual_lit = px == RGBA_WHITE;
                if actual_lit != expected_lit {
                    mismatches += 1;
                }
            }
        }
    } else {
        panic!("Peripheral 30 is not a Display");
    }

    assert!(
        lit_pixels > 400,
        "Demo frame should have a visible apple silhouette"
    );
    assert_eq!(
        mismatches, 0,
        "Pure-NAND Bad Apple Player had {mismatches} pixel mismatches out of 4,096!"
    );

    eprintln!(
        "Pure-NAND Bad Apple Player verified! Gates: {total_gates} | 64x64 frame in {elapsed_ms:.2} ms (~{est_fps:.1} FPS in debug build!)"
    );
}

#[test]
fn test_bad_apple_gui_run_without_rst_no_oscillation() {
    // Regression: opening the Bad Apple Player and immediately toggling RUN (ON) = HIGH
    // without first pulsing RST must NOT oscillate in either Pure-NAND (with sleep domains) or Turbo JIT.
    let demo_words = generate_builtin_demo_frames(4);
    let tmp_path = std::env::temp_dir().join("bad_apple_gui_repro_check.json");
    {
        let mut builder = Editor::new();
        builder.ui.persist_global_library = false;
        populate_bad_apple_editor(&mut builder, demo_words);
        builder
            .save_to_path(&tmp_path)
            .expect("save temp bad apple");
    }
    let mut editor = Editor::new();
    editor.ui.persist_global_library = false;
    assert!(editor.load_from_path(&tmp_path));
    let _ = std::fs::remove_file(&tmp_path);

    let clk_gate = editor.engine.visual_to_sim_map[&1];
    let run_gate = editor.engine.visual_to_sim_map[&3];

    // 1. Pure-NAND (Standard) mode with sleep domains active, RUN=1, RST untouched (0)
    let mut sim_std = editor.engine.simulator.clone();
    sim_std.set_input(run_gate, true);
    sim_std
        .propagate_events(100)
        .expect("RUN=1 without prior RST pulse must settle cleanly in Pure-NAND mode");

    for tick in 0..64usize {
        let cur = sim_std.get_state(clk_gate);
        sim_std.set_input(clk_gate, !cur);
        sim_std
            .propagate_events(100)
            .unwrap_or_else(|e| panic!("Pure-NAND oscillated at tick {tick}: {e}"));
    }

    // 2. Turbo JIT mode from the freshly loaded project (RUN=1, RST untouched)
    let mut sim_jit = editor.engine.simulator.clone();
    sim_jit.truncate_sleep_domains(0);
    sim_jit.set_input(run_gate, true);
    let jit = TurboEngine::compile_from_simulator(&sim_jit, ExecutionMode::TurboJit);
    assert!(
        jit.status().parity_verified,
        "Turbo parity self-test must pass on fresh RUN=1 without prior RST pulse: {:?}",
        jit.status()
    );
    #[cfg(all(
        feature = "jit",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64",
            target_arch = "s390x"
        )
    ))]
    assert_eq!(jit.status().active_mode, ExecutionMode::TurboJit);
    for tick in 0..64usize {
        let cur = sim_jit.get_state(clk_gate);
        sim_jit.set_input(clk_gate, !cur);
        jit.propagate(&mut sim_jit, 256)
            .unwrap_or_else(|e| panic!("Turbo JIT oscillated at tick {tick}: {e}"));
    }
}

#[test]
fn test_reset_simulation_rewinds_counter_and_preserves_rom() {
    let demo_words = generate_builtin_demo_frames(2);
    let mut editor = Editor::new();
    editor.ui.persist_global_library = false;
    populate_bad_apple_editor(&mut editor, demo_words.clone());
    editor.rebuild_comp_map();
    editor.compile();

    let clk_gate = editor.engine.visual_to_sim_map[&1];
    let run_gate = editor.engine.visual_to_sim_map[&3];
    editor.engine.simulator.set_input(run_gate, true);
    editor.engine.simulator.propagate_events(100).unwrap();

    // Advance well past address 0 and render pixels into the display
    for _ in 0..1000usize {
        let cur = editor.engine.simulator.get_state(clk_gate);
        editor.engine.simulator.set_input(clk_gate, !cur);
        editor.engine.simulator.propagate_events(100).unwrap();
    }
    let rom_addr_before = editor
        .engine
        .simulator
        .find_peripheral(20)
        .and_then(|p| p.last_addr());
    assert!(
        rom_addr_before.unwrap_or(0) > 0,
        "Expected ROM address to advance before reset, got {rom_addr_before:?}"
    );

    // Power-cycle simulation while RUN (ON) remains true
    editor.reset_simulation();
    assert!(
        editor.engine.propagation_error.is_none(),
        "reset_simulation must settle cleanly even with RUN=1 active: {:?}",
        editor.engine.propagation_error
    );

    let new_run_gate = editor.engine.visual_to_sim_map[&3];
    assert!(
        editor.engine.simulator.get_state(new_run_gate),
        "Active Switch Input RUN (ON) must remain preserved across reset_simulation"
    );

    let rom = editor.engine.simulator.find_peripheral(20).unwrap();
    assert!(
        matches!(rom.last_addr(), None | Some(0)),
        "ROM address must reset to 0 after reset_simulation, got {:?}",
        rom.last_addr()
    );
    if let PeripheralKind::Rom { memory, .. } = &rom.kind {
        assert_eq!(
            &memory[..demo_words.len()],
            demo_words.as_slice(),
            "ROM contents must be preserved across reset_simulation"
        );
    } else {
        panic!("Peripheral 20 is not ROM");
    }

    let disp = editor.engine.simulator.find_peripheral(30).unwrap();
    if let PeripheralKind::Display { pixels, .. } = &disp.kind {
        assert!(
            pixels.iter().all(|&px| px != RGBA_WHITE),
            "Display framebuffer must clear to black on reset_simulation"
        );
    } else {
        panic!("Peripheral 30 is not Display");
    }
}

/// Generates a 128x128 1-bit animated apple silhouette demo packed into 32-bit ROM words (512 words/frame).
fn generate_builtin_demo_frames_128x128(num_frames: usize) -> Vec<u32> {
    let mut words = vec![0u32; num_frames * 512];
    for fr in 0..num_frames {
        let angle = (std::f32::consts::TAU * fr as f32) / num_frames as f32;
        let cx = 64.0 + 20.0 * angle.cos();
        let cy = 64.0 + 12.0 * (angle * 2.0).sin();
        for y in 0..128usize {
            if !(16..112).contains(&y) {
                continue; // 4:3 letterbox bars
            }
            for x in 0..128usize {
                let dx = (x as f32 - cx) * 0.5;
                let dy = (y as f32 - cy) * 0.5;
                let r = (dx * dx + dy * dy).sqrt();
                let in_body = r < 14.0 && !(dx > 7.5 && dy.abs() < 5.0);
                let in_leaf = dx.abs() < 3.0 && (-18.0..=-13.0).contains(&dy);
                if in_body || in_leaf {
                    let word_idx = fr * 512 + y * 4 + (x >> 5);
                    words[word_idx] |= 1u32 << (x & 31);
                }
            }
        }
    }
    words
}

fn populate_bad_apple_128x128_editor(editor: &mut Editor, rom_words: Vec<u32>) {
    let library = build_pure_nand_library();
    let mut components = Vec::new();
    let mut connections = Vec::new();

    // ID 1..5: Clock, RST, RUN (ON), RST_INV, RUN_RST
    components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Clock,
        pos: Vec2::new(-520.0, -180.0),
        width: 72.0,
        height: 44.0,
        label: "PIXEL_CLK".into(),
        clock_period: Some(2),
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    components.push(VisualComponent {
        id: 2,
        comp_type: ComponentType::Input,
        pos: Vec2::new(-520.0, -80.0),
        width: 72.0,
        height: 40.0,
        label: "RST".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    components.push(VisualComponent {
        id: 3,
        comp_type: ComponentType::Input,
        pos: Vec2::new(-520.0, 20.0),
        width: 72.0,
        height: 40.0,
        label: "RUN (ON)".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    components.push(VisualComponent {
        id: 4,
        comp_type: ComponentType::SubChip(0), // NOT
        pos: Vec2::new(-432.0, -82.0),
        width: 68.0,
        height: 40.0,
        label: "RST_INV".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    components.push(VisualComponent {
        id: 5,
        comp_type: ComponentType::Nand,
        pos: Vec2::new(-432.0, -18.0),
        width: 68.0,
        height: 44.0,
        label: "RUN_RST".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    connections.push(VisualConnection {
        src_comp_id: 2,
        src_port: 0,
        tgt_comp_id: 4,
        tgt_port: 0,
    });
    connections.push(VisualConnection {
        src_comp_id: 4,
        src_port: 0,
        tgt_comp_id: 5,
        tgt_port: 0,
    });
    connections.push(VisualConnection {
        src_comp_id: 3,
        src_port: 0,
        tgt_comp_id: 5,
        tgt_port: 1,
    });

    // IDs 10..16: 7x COUNT4 (28-bit Pure-NAND Synchronous Counter)
    // Bits 0..6   -> Display X0..X6 (128px)
    // Bits 7..13  -> Display Y0..Y6 (128px)
    // Bits 0..4   -> MUX32 S0..S4 (pixel bit within 32-bit ROM word)
    // Bits 5..24  -> ROM A0..A19 (word address across up to 2,048 frames!)
    for stage in 0..7usize {
        let id = 10 + stage;
        components.push(VisualComponent {
            id,
            comp_type: ComponentType::SubChip(7), // COUNT4
            pos: Vec2::new(-320.0, -320.0 + stage as f32 * 120.0),
            width: 110.0,
            height: 100.0,
            label: format!("CNT_{}_{}", stage * 4, stage * 4 + 3),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        });
        connections.push(VisualConnection {
            src_comp_id: 1,
            src_port: 0,
            tgt_comp_id: id,
            tgt_port: 0,
        });
        connections.push(VisualConnection {
            src_comp_id: 5,
            src_port: 0,
            tgt_comp_id: id,
            tgt_port: 2,
        });
        if stage == 0 {
            connections.push(VisualConnection {
                src_comp_id: 3,
                src_port: 0,
                tgt_comp_id: id,
                tgt_port: 1,
            });
        } else {
            connections.push(VisualConnection {
                src_comp_id: id - 1,
                src_port: 4,
                tgt_comp_id: id,
                tgt_port: 1,
            });
        }
    }

    // ID 20: ROM (20-bit addr x 32-bit data = 4 MB = 2,048 frames of 128x128)
    components.push(VisualComponent {
        id: 20,
        comp_type: ComponentType::Rom,
        pos: Vec2::new(-40.0, -340.0),
        width: 155.0,
        height: 680.0,
        label: "BAD_APPLE_ROM_32B".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: Some(PeripheralConfig::Rom {
            addr_bits: 20,
            data_bits: 32,
            data: rom_words,
        }),
    });
    for a in 0..20usize {
        let bit = a + 5;
        connections.push(VisualConnection {
            src_comp_id: 10 + (bit / 4),
            src_port: bit % 4,
            tgt_comp_id: 20,
            tgt_port: a,
        });
    }
    connections.push(VisualConnection {
        src_comp_id: 3,
        src_port: 0,
        tgt_comp_id: 20,
        tgt_port: 20, // OE
    });

    // ID 21: MUX32 (selects 1 pixel bit out of 32-bit ROM word)
    components.push(VisualComponent {
        id: 21,
        comp_type: ComponentType::SubChip(8), // MUX32
        pos: Vec2::new(220.0, -320.0),
        width: 125.0,
        height: 600.0,
        label: "PIXEL_MUX32".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    for s in 0..5usize {
        connections.push(VisualConnection {
            src_comp_id: 10 + (s / 4),
            src_port: s % 4,
            tgt_comp_id: 21,
            tgt_port: s,
        });
    }
    for d in 0..32usize {
        connections.push(VisualConnection {
            src_comp_id: 20,
            src_port: d,
            tgt_comp_id: 21,
            tgt_port: 5 + d,
        });
    }

    // ID 22: NOT gate for Display CLK
    components.push(VisualComponent {
        id: 22,
        comp_type: ComponentType::SubChip(0), // NOT
        pos: Vec2::new(220.0, 320.0),
        width: 80.0,
        height: 44.0,
        label: "DISP_CLK_INV".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    connections.push(VisualConnection {
        src_comp_id: 1,
        src_port: 0,
        tgt_comp_id: 22,
        tgt_port: 0,
    });

    // ID 30: 128x128 Mono1Bit Display Peripheral
    // Pinout: X0..X6 (0..6), Y0..Y6 (7..13), C0 (14), WE (15), CLK (16), CLR (17)
    components.push(VisualComponent {
        id: 30,
        comp_type: ComponentType::Display,
        pos: Vec2::new(450.0, -260.0),
        width: 360.0,
        height: 380.0,
        label: "BAD_APPLE_128x128".into(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: Some(PeripheralConfig::Display {
            width: 128,
            height: 128,
            color_mode: DisplayColorMode::Mono1Bit,
        }),
    });
    for bit in 0..14usize {
        connections.push(VisualConnection {
            src_comp_id: 10 + (bit / 4),
            src_port: bit % 4,
            tgt_comp_id: 30,
            tgt_port: bit,
        });
    }
    connections.push(VisualConnection {
        src_comp_id: 21,
        src_port: 0,
        tgt_comp_id: 30,
        tgt_port: 14, // C0
    });
    connections.push(VisualConnection {
        src_comp_id: 3,
        src_port: 0,
        tgt_comp_id: 30,
        tgt_port: 15, // WE
    });
    connections.push(VisualConnection {
        src_comp_id: 22,
        src_port: 0,
        tgt_comp_id: 30,
        tgt_port: 16, // CLK
    });
    connections.push(VisualConnection {
        src_comp_id: 2,
        src_port: 0,
        tgt_comp_id: 30,
        tgt_port: 17, // CLR
    });

    let annotations = vec![
        TextAnnotation {
            text: "PURE-NAND BAD APPLE PLAYER 128x128 (100% NAND + 32-BIT ROM + 128x128 DISPLAY)".into(),
            pos: Vec2::new(-520.0, -390.0),
        },
        TextAnnotation {
            text: "1) Turn RUN (ON) = HIGH  2) Switch top bar to 'Turbo: JIT'  3) Speed = MAX  4) Load examples/bad_apple_demo_128x128.bin into ROM".into(),
            pos: Vec2::new(-520.0, -360.0),
        },
    ];

    editor.engine.library = library;
    editor.circuit.components = components;
    editor.circuit.connections = connections;
    editor.circuit.annotations = annotations;
    editor.circuit.next_component_id = 31;
}

#[test]
fn test_generate_and_verify_pure_nand_bad_apple_128x128_player() {
    let demo_words = generate_builtin_demo_frames_128x128(4);

    let out_dir = Path::new("examples");
    std::fs::create_dir_all(out_dir).expect("create examples dir");
    let out_path = out_dir.join("bad_apple_128x128_pure_nand.json");
    {
        let mut builder = Editor::new();
        builder.ui.persist_global_library = false;
        populate_bad_apple_128x128_editor(&mut builder, demo_words.clone());
        builder
            .save_to_path(&out_path)
            .expect("save examples/bad_apple_128x128_pure_nand.json");
    }

    let mut editor = Editor::new();
    editor.ui.persist_global_library = false;
    assert!(
        editor.load_from_path(&out_path),
        "Editor should cleanly load examples/bad_apple_128x128_pure_nand.json"
    );

    let clk_gate = editor.engine.visual_to_sim_map[&1];
    let run_gate = editor.engine.visual_to_sim_map[&3];

    let mut sim = editor.engine.simulator.clone();
    sim.set_input(run_gate, true);
    sim.propagate_events(100)
        .expect("128x128 RUN=1 without prior RST pulse must settle cleanly");

    let jit = TurboEngine::compile_from_simulator(&sim, ExecutionMode::TurboJit);
    assert!(
        jit.status().parity_verified,
        "128x128 Bad Apple must pass Turbo JIT parity: {:?}",
        jit.status()
    );
    #[cfg(all(
        feature = "jit",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64",
            target_arch = "s390x"
        )
    ))]
    assert_eq!(jit.status().active_mode, ExecutionMode::TurboJit);

    let t0 = Instant::now();
    for _pixel in 0..(128 * 128) {
        sim.nodes.states[clk_gate] = 0b10;
        jit.propagate(&mut sim, 64).unwrap();
        sim.nodes.states[clk_gate] = 0b01;
        jit.propagate(&mut sim, 64).unwrap();
    }
    let elapsed = t0.elapsed();
    eprintln!(
        "[Bad Apple 128x128 Pure-NAND] {:?} — 128x128 frame (16,384 px / 32,768 ticks) in {:.2} ms (~{:.1} FPS)",
        jit.status(),
        elapsed.as_secs_f64() * 1000.0,
        1.0 / elapsed.as_secs_f64().max(1e-6),
    );

    let disp = sim
        .peripherals
        .iter()
        .find(|p| p.visual_id == 30)
        .expect("128x128 Display missing");
    let mut mismatches = 0usize;
    let mut lit_pixels = 0usize;
    if let PeripheralKind::Display { pixels, .. } = &disp.kind {
        assert_eq!(pixels.len(), 128 * 128);
        for y in 0..128usize {
            for x in 0..128usize {
                let word = demo_words[y * 4 + (x >> 5)];
                let expected_lit = ((word >> (x & 31)) & 1) != 0;
                if expected_lit {
                    lit_pixels += 1;
                }
                let actual_lit = pixels[y * 128 + x] == RGBA_WHITE;
                if actual_lit != expected_lit {
                    mismatches += 1;
                }
            }
        }
    } else {
        panic!("Peripheral 30 is not Display");
    }

    assert!(
        lit_pixels > 1600,
        "128x128 demo should have >1600 lit pixels"
    );
    assert_eq!(
        mismatches, 0,
        "128x128 Bad Apple Player had {mismatches} pixel mismatches out of 16,384!"
    );
}
