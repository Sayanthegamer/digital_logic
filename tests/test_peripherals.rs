use logic_simulator::editor::{Editor, Vec2, VisualComponent, VisualConnection};
use logic_simulator::engine::worker::{SimCommand, SimulationWorker};
use logic_simulator::engine::{
    ChipBlueprint, Component, ComponentType, Connection, DisplayColorMode, GateType,
    PeripheralConfig, PeripheralKind, RGBA_BLACK, RGBA_WHITE, Simulator, SourcePort, TargetPort,
    decode_pixel_color, parse_memory_file, rgba8888,
};
use std::time::{Duration, Instant};

fn build_nand_not_blueprint() -> ChipBlueprint {
    ChipBlueprint {
        name: "NOT".to_string(),
        inputs: 1,
        outputs: 1,
        input_names: vec!["A".to_string()],
        output_names: vec!["Y".to_string()],
        components: vec![Component {
            component_type: ComponentType::Nand,
            pos: (0.0, 0.0),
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

/// Pure-NAND gated D-latch with async active-low reset: inputs (D=0, E=1, RST_N=2) -> outputs (Q=0, Qn=1)
fn build_nand_dlatch_blueprint(not_idx: usize) -> ChipBlueprint {
    // 0: NOT(D), 1: NAND(D, E) -> s, 2: NAND(!D, E) -> r
    // 3: NAND(r, RST_N), 4: NOT(3) -> r_eff = r & RST_N
    // 5: NOT(s), 6: NAND(5, RST_N) -> s_eff = s | !RST_N
    // 7: NAND(s_eff, Qn) -> Q, 8: NAND(r_eff, Q) -> Qn
    let nand = |x: f32, y: f32| Component {
        component_type: ComponentType::Nand,
        pos: (x, y),
        clock_period: None,
        bus_width: None,
        peripheral_cfg: None,
    };
    let not_c = |x: f32, y: f32| Component {
        component_type: ComponentType::SubChip(not_idx),
        pos: (x, y),
        clock_period: None,
        bus_width: None,
        peripheral_cfg: None,
    };
    let wire = |sc: usize, sp: usize, tc: usize, tp: usize| Connection {
        source: SourcePort::ComponentOutput {
            component_idx: sc,
            port_idx: sp,
        },
        target: TargetPort::ComponentInput {
            component_idx: tc,
            port_idx: tp,
        },
    };
    let in_wire = |ip: usize, tc: usize, tp: usize| Connection {
        source: SourcePort::ChipInput(ip),
        target: TargetPort::ComponentInput {
            component_idx: tc,
            port_idx: tp,
        },
    };
    ChipBlueprint {
        name: "DLATCH_RST".to_string(),
        inputs: 3,
        outputs: 2,
        input_names: vec!["D".to_string(), "E".to_string(), "RST_N".to_string()],
        output_names: vec!["Q".to_string(), "Qn".to_string()],
        components: vec![
            not_c(0.0, 0.0),    // 0: !D
            nand(40.0, 0.0),    // 1: s
            nand(40.0, 40.0),   // 2: r
            nand(80.0, 40.0),   // 3: !(r & RST_N)
            not_c(120.0, 40.0), // 4: r_eff
            not_c(80.0, 0.0),   // 5: !s
            nand(120.0, 0.0),   // 6: s_eff
            nand(160.0, 0.0),   // 7: Q
            nand(160.0, 40.0),  // 8: Qn
        ],
        connections: vec![
            in_wire(0, 0, 0),
            in_wire(0, 1, 0),
            in_wire(1, 1, 1),
            wire(0, 0, 2, 0),
            in_wire(1, 2, 1),
            wire(2, 0, 3, 0),
            in_wire(2, 3, 1),
            wire(3, 0, 4, 0),
            wire(1, 0, 5, 0),
            wire(5, 0, 6, 0),
            in_wire(2, 6, 1),
            wire(6, 0, 7, 0),
            wire(8, 0, 7, 1),
            wire(4, 0, 8, 0),
            wire(7, 0, 8, 1),
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 7,
                    port_idx: 0,
                },
                target: TargetPort::ChipOutput(0),
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 8,
                    port_idx: 0,
                },
                target: TargetPort::ChipOutput(1),
            },
        ],
    }
}

/// Pure-NAND positive-edge D flip-flop with async reset: inputs (D=0, CLK=1, RST_N=2) -> outputs (Q=0, Qn=1)
fn build_nand_dff_blueprint(not_idx: usize, dlatch_idx: usize) -> ChipBlueprint {
    // 0: NOT(CLK), 1: Master DLATCH(D, !CLK, RST_N), 2: Slave DLATCH(Master.Q, CLK, RST_N)
    ChipBlueprint {
        name: "DFF_RST".to_string(),
        inputs: 3,
        outputs: 2,
        input_names: vec!["D".to_string(), "CLK".to_string(), "RST_N".to_string()],
        output_names: vec!["Q".to_string(), "Qn".to_string()],
        components: vec![
            Component {
                component_type: ComponentType::SubChip(not_idx),
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
            Component {
                component_type: ComponentType::SubChip(dlatch_idx),
                pos: (40.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
            Component {
                component_type: ComponentType::SubChip(dlatch_idx),
                pos: (80.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
        ],
        connections: vec![
            Connection {
                source: SourcePort::ChipInput(1),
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
                source: SourcePort::ChipInput(2),
                target: TargetPort::ComponentInput {
                    component_idx: 1,
                    port_idx: 2,
                },
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 1,
                    port_idx: 0,
                },
                target: TargetPort::ComponentInput {
                    component_idx: 2,
                    port_idx: 0,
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
                source: SourcePort::ChipInput(2),
                target: TargetPort::ComponentInput {
                    component_idx: 2,
                    port_idx: 2,
                },
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 2,
                    port_idx: 0,
                },
                target: TargetPort::ChipOutput(0),
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 2,
                    port_idx: 1,
                },
                target: TargetPort::ChipOutput(1),
            },
        ],
    }
}

/// 2-bit pure-NAND ripple counter: inputs (CLK=0, RST_N=1) -> outputs (Q0=0, Q1=1)
fn build_nand_2bit_counter_blueprint(dff_idx: usize) -> ChipBlueprint {
    ChipBlueprint {
        name: "CNT2".to_string(),
        inputs: 2,
        outputs: 2,
        input_names: vec!["CLK".to_string(), "RST_N".to_string()],
        output_names: vec!["Q0".to_string(), "Q1".to_string()],
        components: vec![
            Component {
                component_type: ComponentType::SubChip(dff_idx),
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
            Component {
                component_type: ComponentType::SubChip(dff_idx),
                pos: (60.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
        ],
        connections: vec![
            // DFF0: D = Qn0, CLK = ChipInput(0), RST_N = ChipInput(1)
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 0,
                    port_idx: 1,
                },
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
                    component_idx: 0,
                    port_idx: 2,
                },
            },
            // DFF1: D = Qn1, CLK = DFF0.Qn, RST_N = ChipInput(1)
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 1,
                    port_idx: 1,
                },
                target: TargetPort::ComponentInput {
                    component_idx: 1,
                    port_idx: 0,
                },
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 0,
                    port_idx: 1,
                },
                target: TargetPort::ComponentInput {
                    component_idx: 1,
                    port_idx: 1,
                },
            },
            Connection {
                source: SourcePort::ChipInput(1),
                target: TargetPort::ComponentInput {
                    component_idx: 1,
                    port_idx: 2,
                },
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 0,
                    port_idx: 0,
                },
                target: TargetPort::ChipOutput(0),
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 1,
                    port_idx: 0,
                },
                target: TargetPort::ChipOutput(1),
            },
        ],
    }
}

fn read_byte(sim: &Simulator, gates: &[usize]) -> u32 {
    let mut v = 0u32;
    for (b, &g) in gates.iter().enumerate() {
        if sim.get_state(g) {
            v |= 1u32 << b;
        }
    }
    v
}

#[test]
fn test_pure_nand_counter_drives_rom_sequence() {
    let library = vec![
        build_nand_not_blueprint(),           // 0
        build_nand_dlatch_blueprint(0),       // 1
        build_nand_dff_blueprint(0, 1),       // 2
        build_nand_2bit_counter_blueprint(2), // 3
    ];

    let mut sim = Simulator::new();
    let clk_in = sim.add_gate(GateType::Input);
    let rst_n_in = sim.add_gate(GateType::Input);
    let oe_in = sim.add_gate(GateType::Input);

    let cnt_iface = sim.instantiate_chip(3, &library).expect("instantiate CNT2");
    for &(tgt, port) in &cnt_iface.inputs[0] {
        sim.connect(clk_in, tgt, port);
    }
    for &(tgt, port) in &cnt_iface.inputs[1] {
        sim.connect(rst_n_in, tgt, port);
    }

    let expected_seq = [0xA5u32, 0x3C, 0x7E, 0x91];
    let rom_cfg = PeripheralConfig::Rom {
        addr_bits: 4,
        data_bits: 8,
        data: expected_seq.to_vec(),
    };
    let rom_idx = sim.register_peripheral(1, &rom_cfg);
    let rom_in = sim.peripherals[rom_idx].input_gates.clone();
    let rom_out = sim.peripherals[rom_idx].output_gates.clone();

    // Wire CNT2 Q0 -> A0, Q1 -> A1, OE -> oe_in
    for (bit, &rom_gate) in rom_in.iter().enumerate().take(2) {
        let logic_simulator::engine::OutputSource::DrivenByGate(q_gate) = cnt_iface.outputs[bit]
        else {
            panic!("expected DrivenByGate for CNT2 output {bit}");
        };
        sim.connect(q_gate, rom_gate, 0);
    }
    sim.connect(oe_in, rom_in[4], 0); // OE is port 4 (addr_bits=4)

    sim.calculate_depths();

    // Assert RST_N=0 to reset counter cleanly to 00, then release RST_N=1
    sim.set_input(oe_in, true);
    sim.set_input(clk_in, false);
    sim.set_input(rst_n_in, false);
    sim.settle().expect("settle reset");

    sim.set_input(rst_n_in, true);
    sim.propagate_events(200).expect("release reset");

    // Verify ROM outputs expected byte sequence across 0, 1, 2, 3
    for (step, &expected_byte) in expected_seq.iter().enumerate() {
        let byte = read_byte(&sim, &rom_out);
        assert_eq!(byte, expected_byte, "ROM mismatch at step {step}");

        // Rising clock edge advances 2-bit counter
        sim.set_input(clk_in, true);
        sim.propagate_events(200).expect("clk high");
        sim.set_input(clk_in, false);
        sim.propagate_events(200).expect("clk low");
    }

    // Verify OE=0 tri-states ROM outputs to 0b00 (Floating)
    sim.set_input(oe_in, false);
    sim.propagate_events(200).expect("oe low");
    for &g in &rom_out {
        assert_eq!(
            sim.get_raw_state(g),
            0b00,
            "ROM output must float when OE=0"
        );
    }
}

#[test]
fn test_ram_sync_write_read_and_tristate_bus() {
    let mut sim = Simulator::new();
    let ram_cfg = PeripheralConfig::Ram {
        addr_bits: 4,
        data_bits: 8,
        initial_data: vec![0x11],
    };

    // Two RAMs sharing a 4-bit/8-bit tri-state bus via BusResolver
    let r1 = sim.register_peripheral(1, &ram_cfg);
    let r2 = sim.register_peripheral(2, &ram_cfg);
    let r1_in = sim.peripherals[r1].input_gates.clone();
    let r1_out = sim.peripherals[r1].output_gates.clone();
    let r2_in = sim.peripherals[r2].input_gates.clone();
    let r2_out = sim.peripherals[r2].output_gates.clone();

    let mut addr_pins = Vec::new();
    for _ in 0..4 {
        let g = sim.add_gate(GateType::Input);
        sim.connect(g, r1_in[addr_pins.len()], 0);
        sim.connect(g, r2_in[addr_pins.len()], 0);
        addr_pins.push(g);
    }
    let mut din_pins = Vec::new();
    for i in 0..8 {
        let g = sim.add_gate(GateType::Input);
        sim.connect(g, r1_in[4 + i], 0);
        sim.connect(g, r2_in[4 + i], 0);
        din_pins.push(g);
    }

    let we1 = sim.add_gate(GateType::Input);
    let oe1 = sim.add_gate(GateType::Input);
    let clk1 = sim.add_gate(GateType::Input);
    sim.connect(we1, r1_in[12], 0);
    sim.connect(oe1, r1_in[13], 0);
    sim.connect(clk1, r1_in[14], 0);

    let we2 = sim.add_gate(GateType::Input);
    let oe2 = sim.add_gate(GateType::Input);
    let clk2 = sim.add_gate(GateType::Input);
    sim.connect(we2, r2_in[12], 0);
    sim.connect(oe2, r2_in[13], 0);
    sim.connect(clk2, r2_in[14], 0);

    let mut bus_resolvers = Vec::new();
    for i in 0..8 {
        let res = sim.add_gate(GateType::BusResolver);
        sim.connect(r1_out[i], res, 0);
        sim.connect(r2_out[i], res, 1);
        bus_resolvers.push(res);
    }

    sim.calculate_depths();
    sim.settle().expect("settle");

    // Initially OE1=0, OE2=0 -> all bus lines must be Floating (0b00)
    for &g in &bus_resolvers {
        assert_eq!(sim.get_raw_state(g), 0b00);
    }

    // Write 0x5A into RAM1 at addr 0x05 with OE1=0
    for (b, &g) in addr_pins.iter().enumerate() {
        sim.set_input(g, (0x05 >> b) & 1 != 0);
    }
    for (b, &g) in din_pins.iter().enumerate() {
        sim.set_input(g, (0x5A >> b) & 1 != 0);
    }
    sim.set_input(we1, true);
    sim.propagate_events(100).unwrap();
    // Before rising edge, value is NOT written yet
    sim.set_input(we1, false);
    sim.set_input(oe1, true);
    sim.propagate_events(100).unwrap();
    assert_eq!(read_byte(&sim, &bus_resolvers), 0x00);

    // Now write 0x5A on rising edge of clk1
    sim.set_input(oe1, false);
    sim.set_input(we1, true);
    sim.set_input(clk1, false);
    sim.propagate_events(100).unwrap();
    sim.set_input(clk1, true);
    sim.propagate_events(100).unwrap();
    sim.set_input(clk1, false);
    sim.set_input(we1, false);
    sim.set_input(oe1, true);
    sim.propagate_events(100).unwrap();

    // RAM1 drives 0x5A while RAM2 has OE2=0 (floating) -> bus cleanly reads 0x5A
    assert_eq!(read_byte(&sim, &bus_resolvers), 0x5A);

    // Switch OE1=0, OE2=1 -> bus reads RAM2 initial_data at addr 0 (let's select addr 0)
    sim.set_input(oe1, false);
    sim.set_input(oe2, true);
    for &g in &addr_pins {
        sim.set_input(g, false);
    }
    sim.propagate_events(100).unwrap();
    assert_eq!(read_byte(&sim, &bus_resolvers), 0x11);

    // OE1=0 and OE2=0 -> bus floats again
    sim.set_input(oe2, false);
    sim.propagate_events(100).unwrap();
    for &g in &bus_resolvers {
        assert_eq!(sim.get_raw_state(g), 0b00);
    }
}

#[test]
fn test_display_pixel_write_updates_rgba_and_dirty_and_clear() {
    let mut sim = Simulator::new();
    let disp_cfg = PeripheralConfig::Display {
        width: 16,
        height: 16,
        color_mode: DisplayColorMode::Rgb332,
    };
    let d_idx = sim.register_peripheral(10, &disp_cfg);
    let d_in = sim.peripherals[d_idx].input_gates.clone();
    // 16x16 => 4 X bits, 4 Y bits, 8 C bits, WE (16), CLK (17), CLEAR (18)
    assert_eq!(d_in.len(), 19);

    let mut inputs = Vec::new();
    for &g in &d_in {
        let inp = sim.add_gate(GateType::Input);
        sim.connect(inp, g, 0);
        inputs.push(inp);
    }
    sim.calculate_depths();
    sim.settle().unwrap();

    // Clear initial dirty flag
    if let PeripheralKind::Display { ref mut dirty, .. } = sim.peripherals[d_idx].kind {
        *dirty = false;
    }

    // Write pixel at (x=3, y=5) with color 0b111_000_11 (max red + max blue)
    let x_val = 3usize;
    let y_val = 5usize;
    let col_val = 0b1110_0011_u32;
    for b in 0..4 {
        sim.set_input(inputs[b], (x_val >> b) & 1 != 0);
        sim.set_input(inputs[4 + b], (y_val >> b) & 1 != 0);
    }
    for b in 0..8 {
        sim.set_input(inputs[8 + b], (col_val >> b) & 1 != 0);
    }
    sim.set_input(inputs[16], true); // WE=1
    sim.set_input(inputs[17], false); // CLK=0
    sim.propagate_events(100).unwrap();

    sim.set_input(inputs[17], true); // CLK rising edge
    sim.propagate_events(100).unwrap();

    let expected_rgba = decode_pixel_color(col_val, DisplayColorMode::Rgb332);
    assert_eq!(expected_rgba, rgba8888(255, 0, 255, 255));
    match &sim.peripherals[d_idx].kind {
        PeripheralKind::Display {
            width,
            pixels,
            dirty,
            ..
        } => {
            assert!(*dirty, "Display must be marked dirty after pixel write");
            assert_eq!(pixels[y_val * (*width as usize) + x_val], expected_rgba);
        }
        _ => panic!("expected Display"),
    }

    // Assert CLEAR resets screen to black and marks dirty
    if let PeripheralKind::Display { ref mut dirty, .. } = sim.peripherals[d_idx].kind {
        *dirty = false;
    }
    sim.set_input(inputs[18], true); // CLEAR=1
    sim.propagate_events(100).unwrap();
    match &sim.peripherals[d_idx].kind {
        PeripheralKind::Display { pixels, dirty, .. } => {
            assert!(*dirty);
            assert!(pixels.iter().all(|&p| p == RGBA_BLACK));
        }
        _ => panic!("expected Display"),
    }
    assert_ne!(RGBA_WHITE, RGBA_BLACK);
}

#[test]
fn test_uart_rising_edge_captures_hello_newline() {
    let mut sim = Simulator::new();
    let u_idx = sim.register_peripheral(20, &PeripheralConfig::UartTx);
    let u_in = sim.peripherals[u_idx].input_gates.clone();
    assert_eq!(u_in.len(), 9);

    let mut d_pins = Vec::new();
    for &in_g in u_in.iter().take(8) {
        let g = sim.add_gate(GateType::Input);
        sim.connect(g, in_g, 0);
        d_pins.push(g);
    }
    let strobe = sim.add_gate(GateType::Input);
    sim.connect(strobe, u_in[8], 0);

    sim.calculate_depths();
    sim.settle().unwrap();

    for &ch in b"HELLO\n" {
        for (b, &g) in d_pins.iter().enumerate() {
            sim.set_input(g, (ch >> b) & 1 != 0);
        }
        sim.set_input(strobe, false);
        sim.propagate_events(100).unwrap();
        sim.set_input(strobe, true);
        sim.propagate_events(100).unwrap();
    }

    let text = sim.peripherals[u_idx]
        .uart_string()
        .expect("UART buffer string");
    assert_eq!(text, "HELLO\n");
}

#[test]
fn test_defragmentation_remaps_peripheral_gates() {
    let mut sim = Simulator::new();
    // Create and remove a dummy gate to introduce fragmentation before peripheral
    let dummy = sim.add_gate(GateType::Nand);
    sim.remove_gate(dummy);

    let rom_cfg = PeripheralConfig::Rom {
        addr_bits: 4,
        data_bits: 4,
        data: vec![0x9, 0x5],
    };
    let p_idx = sim.register_peripheral(1, &rom_cfg);
    let in_gates = sim.peripherals[p_idx].input_gates.clone();
    let out_gates = sim.peripherals[p_idx].output_gates.clone();

    let a0 = sim.add_gate(GateType::Input);
    let oe = sim.add_gate(GateType::Input);
    sim.connect(a0, in_gates[0], 0);
    sim.connect(oe, in_gates[4], 0);

    sim.calculate_depths();
    let mapping = sim.defragment_and_sort_by_depth();
    let new_a0 = mapping[a0];
    let new_oe = mapping[oe];
    let new_out: Vec<usize> = out_gates.iter().map(|&g| mapping[g]).collect();

    sim.set_input(new_oe, true);
    sim.set_input(new_a0, false);
    sim.settle().unwrap();
    assert_eq!(read_byte(&sim, &new_out), 0x9);

    sim.set_input(new_a0, true);
    sim.propagate_events(100).unwrap();
    assert_eq!(read_byte(&sim, &new_out), 0x5);
}

#[test]
fn test_worker_commands_and_snapshot_bridge() {
    let mut sim = Simulator::new();
    let ram_idx = sim.register_peripheral(
        1,
        &PeripheralConfig::Ram {
            addr_bits: 4,
            data_bits: 8,
            initial_data: vec![],
        },
    );
    let kb_idx = sim.register_peripheral(2, &PeripheralConfig::Keyboard);
    let uart_idx = sim.register_peripheral(3, &PeripheralConfig::UartTx);
    let disp_idx = sim.register_peripheral(
        4,
        &PeripheralConfig::Display {
            width: 16,
            height: 16,
            color_mode: DisplayColorMode::Mono1Bit,
        },
    );

    let oe_in = sim.add_gate(GateType::Input);
    sim.connect(oe_in, sim.peripherals[ram_idx].input_gates[13], 0);
    let kb_out0 = sim.peripherals[kb_idx].output_gates[0];
    let ram_out0 = sim.peripherals[ram_idx].output_gates[0];
    let _ = (uart_idx, disp_idx);

    sim.calculate_depths();
    sim.settle().unwrap();

    let worker = SimulationWorker::spawn(None);
    worker.send(SimCommand::ReplaceSimulator {
        simulator: Box::new(sim),
        clocks: vec![],
        probes: vec![],
    });
    worker.send(SimCommand::WriteMemory {
        comp_id: 1,
        offset: 0,
        words: vec![0xAB],
    });
    worker.send(SimCommand::SetInput {
        gate_idx: oe_in,
        value: true,
    });
    worker.send(SimCommand::SetKeyboardMask {
        comp_id: 2,
        mask: 0x0001,
    });
    worker.send(SimCommand::ReadMemoryWindow {
        comp_id: 1,
        start: 0,
        len: 4,
    });

    let deadline = Instant::now() + Duration::from_secs(3);
    let mut passed = false;
    while Instant::now() < deadline {
        if let Some(snap) = worker.latest_snapshot()
            && let Some(ref win) = snap.memory_window
            && win.words.first() == Some(&0xAB)
            && snap.states.get(ram_out0) == Some(&0b10)
            && snap.states.get(kb_out0) == Some(&0b10)
            && snap.display_frames.contains_key(&4)
            && snap.uart_logs.contains_key(&3)
        {
            passed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    worker.shutdown();
    assert!(
        passed,
        "Worker snapshot did not reflect peripheral updates in time"
    );
}

#[test]
fn test_editor_incremental_compile_preserves_ram_and_display_and_saves_rom() {
    let mut editor = Editor::new();
    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Ram,
        pos: Vec2::new(100.0, 100.0),
        width: 188.0,
        height: 240.0,
        label: "RAM".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: Some(PeripheralConfig::Ram {
            addr_bits: 4,
            data_bits: 8,
            initial_data: vec![0x42],
        }),
    });
    editor.circuit.components.push(VisualComponent {
        id: 2,
        comp_type: ComponentType::Rom,
        pos: Vec2::new(400.0, 100.0),
        width: 168.0,
        height: 160.0,
        label: "ROM".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: Some(PeripheralConfig::Rom {
            addr_bits: 4,
            data_bits: 8,
            data: vec![0xDE, 0xAD],
        }),
    });
    editor.circuit.next_component_id = 3;
    editor.compile();

    // Mutate RAM live in simulator
    editor.write_peripheral_memory(1, 3, vec![0x77]);

    // Add an unrelated NAND gate and wire, triggering incremental compile
    editor.circuit.components.push(VisualComponent {
        id: 3,
        comp_type: ComponentType::Input,
        pos: Vec2::new(0.0, 0.0),
        width: 70.0,
        height: 56.0,
        label: "IN".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 3,
        src_port: 0,
        tgt_comp_id: 1,
        tgt_port: 13, // RAM OE
    });
    editor.circuit.next_component_id = 4;
    editor.compile();
    assert!(editor.engine.last_compile_was_incremental);

    let win = editor
        .read_memory_window(1, 0, 4)
        .expect("RAM memory window");
    assert_eq!(win.words[0], 0x42);
    assert_eq!(win.words[3], 0x77);

    // Save and reload .logic file round-trip
    let tmp_path = std::env::temp_dir().join("logic_sim_peripherals_test.logic");
    editor.save_to_path(&tmp_path).expect("save project");
    let mut loaded = Editor::new();
    assert!(loaded.load_from_path(&tmp_path));
    let _ = std::fs::remove_file(&tmp_path);

    let rom_win = loaded
        .read_memory_window(2, 0, 2)
        .expect("loaded ROM window");
    assert_eq!(rom_win.words, vec![0xDE, 0xAD]);
}

#[test]
fn test_parse_memory_file_bin_and_hex() {
    let bin_words = parse_memory_file(&[0x12, 0x34, 0xAB, 0xCD], "prog.bin", 16).unwrap();
    assert_eq!(bin_words, vec![0x3412, 0xCDAB]);

    let txt_hex = parse_memory_file(b"0xAA 55 ff\n01", "prog.hex", 8).unwrap();
    assert_eq!(txt_hex, vec![0xAA, 0x55, 0xFF, 0x01]);

    // Intel HEX with 3 bytes at 0x0000: 48 69 21 ("Hi!")
    let ihex = ":030000004869210B\n:00000001FF\n";
    let ihex_words = parse_memory_file(ihex.as_bytes(), "fw.hex", 8).unwrap();
    assert_eq!(ihex_words, vec![0x48, 0x69, 0x21]);
}

#[test]
fn test_ram_and_display_preserve_arc_backing_without_realloc_on_preserve() {
    use logic_simulator::engine::PeripheralDevice;
    use std::sync::Arc;

    let ram_cfg = PeripheralConfig::Ram {
        addr_bits: 12,
        data_bits: 8,
        initial_data: vec![0xAA; 16],
    };
    let disp_cfg = PeripheralConfig::Display {
        width: 128,
        height: 64,
        color_mode: DisplayColorMode::Rgb332,
    };

    let mut old_ram = PeripheralDevice::from_config(1, &ram_cfg, vec![], vec![]);
    let mut new_ram = PeripheralDevice::from_config(1, &ram_cfg, vec![], vec![]);
    let mut old_disp = PeripheralDevice::from_config(2, &disp_cfg, vec![], vec![]);
    let mut new_disp = PeripheralDevice::from_config(2, &disp_cfg, vec![], vec![]);

    old_ram.write_memory(5, &[0x55]);
    let old_ram_ptr = match &old_ram.kind {
        PeripheralKind::Ram { memory, .. } => Arc::as_ptr(memory),
        _ => unreachable!(),
    };
    let old_disp_ptr = match &old_disp.kind {
        PeripheralKind::Display { pixels, .. } => Arc::as_ptr(pixels),
        _ => unreachable!(),
    };

    new_ram.preserve_runtime_state_from(&mut old_ram);
    new_disp.preserve_runtime_state_from(&mut old_disp);

    match &new_ram.kind {
        PeripheralKind::Ram { memory, .. } => {
            assert_eq!(
                Arc::as_ptr(memory),
                old_ram_ptr,
                "preserve_runtime_state_from must transfer RAM Arc backing without memcpy"
            );
            assert_eq!(memory[5], 0x55);
        }
        _ => unreachable!(),
    }
    match &new_disp.kind {
        PeripheralKind::Display { pixels, .. } => {
            assert_eq!(
                Arc::as_ptr(pixels),
                old_disp_ptr,
                "preserve_runtime_state_from must transfer Display Arc backing without memcpy"
            );
        }
        _ => unreachable!(),
    }
}
