use logic_simulator::engine::{
    ChipBlueprint, CompiledClock, Component, ComponentType, Connection, ExecutionMode, GateType,
    PeripheralConfig, SimCommand, SimulationWorker, Simulator, SourcePort, TargetPort, TurboEngine,
    compile_verified_subchip_lut,
};
use std::thread;
use std::time::{Duration, Instant};

fn nand_comp() -> Component {
    Component {
        component_type: ComponentType::Nand,
        pos: (0.0, 0.0),
        clock_period: None,
        bus_width: None,
        peripheral_cfg: None,
    }
}

fn build_pure_nand_xor_blueprint() -> ChipBlueprint {
    ChipBlueprint {
        name: "XOR_PURE".to_string(),
        inputs: 2,
        outputs: 1,
        input_names: vec!["A".into(), "B".into()],
        output_names: vec!["Y".into()],
        components: vec![nand_comp(), nand_comp(), nand_comp(), nand_comp()],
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
                source: SourcePort::ChipInput(1),
                target: TargetPort::ComponentInput {
                    component_idx: 2,
                    port_idx: 1,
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
                target: TargetPort::ChipOutput(0),
            },
        ],
    }
}

fn build_pure_nand_sr_latch_blueprint() -> ChipBlueprint {
    ChipBlueprint {
        name: "SR_LATCH".to_string(),
        inputs: 2,
        outputs: 2,
        input_names: vec!["S_N".into(), "R_N".into()],
        output_names: vec!["Q".into(), "Q_N".into()],
        components: vec![nand_comp(), nand_comp()],
        connections: vec![
            Connection {
                source: SourcePort::ChipInput(0),
                target: TargetPort::ComponentInput {
                    component_idx: 0,
                    port_idx: 0,
                },
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 1,
                    port_idx: 0,
                },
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

#[test]
fn test_verified_subchip_lut_exhaustive_parity_and_stateful_rejection() {
    let xor_bp = build_pure_nand_xor_blueprint();
    let lut = compile_verified_subchip_lut(&xor_bp, &[]).expect("XOR should verify as LUT");
    assert_eq!(lut.verified_combinations, 4);
    assert_eq!(lut.eval(0b00), 0);
    assert_eq!(lut.eval(0b01), 1);
    assert_eq!(lut.eval(0b10), 1);
    assert_eq!(lut.eval(0b11), 0);

    // Stateful SR latch must be rejected so we never collapse sequential memory into a LUT
    let sr_bp = build_pure_nand_sr_latch_blueprint();
    let err = compile_verified_subchip_lut(&sr_bp, &[]);
    assert!(
        err.is_err(),
        "Stateful SR latch should be rejected by LUT verifier"
    );
}

#[test]
fn test_turbo_fast_path_and_cranelift_jit_4state_parity() {
    let mut base = Simulator::new();
    let in_a = base.add_gate(GateType::Input);
    let in_b = base.add_gate(GateType::Input);
    let in_c = base.add_gate(GateType::Input);
    let in_en = base.add_gate(GateType::Input);

    // Pure-NAND XOR(A, B)
    let n0 = base.add_gate(GateType::Nand);
    let n1 = base.add_gate(GateType::Nand);
    let n2 = base.add_gate(GateType::Nand);
    let n3 = base.add_gate(GateType::Nand);
    base.connect(in_a, n0, 0);
    base.connect(in_b, n0, 1);
    base.connect(in_a, n1, 0);
    base.connect(n0, n1, 1);
    base.connect(n0, n2, 0);
    base.connect(in_b, n2, 1);
    base.connect(n1, n3, 0);
    base.connect(n2, n3, 1);

    // TriState driving BusResolver with C
    let tri = base.add_gate(GateType::TriStateBuffer);
    base.connect(n3, tri, 0);
    base.connect(in_en, tri, 1);

    let bus = base.add_gate(GateType::BusResolver);
    base.connect(tri, bus, 0);
    base.connect(in_c, bus, 1);

    let out_gate = base.add_gate(GateType::Output);
    base.connect(bus, out_gate, 0);

    base.set_input(in_a, false);
    base.set_input(in_b, false);
    base.set_input(in_c, false);
    base.set_input(in_en, false);
    base.propagate_events(1000).unwrap();

    let fast = TurboEngine::compile_from_simulator(&base, ExecutionMode::TurboFastPath);
    assert!(fast.status().parity_verified);
    assert_eq!(fast.status().active_mode, ExecutionMode::TurboFastPath);

    let jit = TurboEngine::compile_from_simulator(&base, ExecutionMode::TurboJit);
    assert!(jit.status().parity_verified);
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

    // Sweep all 256 4-state combinations on (in_a, in_b, in_c, in_en)
    for pattern in 0..256u32 {
        let sa = (pattern & 0b11) as u8;
        let sb = ((pattern >> 2) & 0b11) as u8;
        let sc = ((pattern >> 4) & 0b11) as u8;
        let se = ((pattern >> 6) & 0b11) as u8;

        let mut sim_std = base.clone();
        let mut sim_fast = base.clone();
        let mut sim_jit = base.clone();

        for s in [&mut sim_std, &mut sim_fast, &mut sim_jit] {
            s.set_input_raw(in_a, sa);
            s.set_input_raw(in_b, sb);
            s.set_input_raw(in_c, sc);
            s.set_input_raw(in_en, se);
        }

        sim_std.propagate_events(1000).unwrap();
        fast.propagate(&mut sim_fast, 64).unwrap();
        jit.propagate(&mut sim_jit, 64).unwrap();

        assert_eq!(
            sim_std.nodes.states, sim_fast.nodes.states,
            "Fast-Path diverged on 4-state pattern 0x{pattern:02X}"
        );
        assert_eq!(
            sim_std.nodes.states, sim_jit.nodes.states,
            "Cranelift JIT diverged on 4-state pattern 0x{pattern:02X}"
        );
    }
}

#[test]
fn test_worker_turbo_jit_with_rom_peripheral() {
    let mut sim = Simulator::new();
    let clk = sim.add_gate(GateType::Input);
    let oe = sim.add_gate(GateType::Input);
    sim.set_input(clk, false);
    sim.set_input(oe, true);

    let cfg = PeripheralConfig::Rom {
        addr_bits: 4,
        data_bits: 8,
        data: vec![0xA5, 0x5A],
    };
    let p_idx = sim.register_peripheral(77, &cfg);
    let a0 = sim.peripherals[p_idx].input_gates[0];
    let oe_sink = sim.peripherals[p_idx].input_gates[4];
    sim.connect(clk, a0, 0);
    sim.connect(oe, oe_sink, 0);
    sim.propagate_events(100).unwrap();

    let worker = SimulationWorker::spawn(None);
    worker.send(SimCommand::SetExecutionMode(ExecutionMode::TurboJit));
    worker.send(SimCommand::ReplaceSimulator {
        simulator: Box::new(sim),
        clocks: vec![CompiledClock {
            gate_idx: clk,
            period: 2,
            counter: 0,
            visual_id: Some(1),
        }],
        probes: vec![],
    });
    worker.send(SimCommand::StepClockEdge);

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut snap = None;
    while Instant::now() < deadline {
        if let Some(s) = worker.latest_snapshot()
            && s.sim_tick_counter >= 1
        {
            snap = Some(s);
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }
    let s = snap.expect("Worker should publish snapshot after StepClockEdge");
    assert!(s.turbo_status.parity_verified);
    #[cfg(all(
        feature = "jit",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64",
            target_arch = "s390x"
        )
    ))]
    assert_eq!(s.turbo_status.active_mode, ExecutionMode::TurboJit);
    assert_eq!(s.peripheral_last_addrs.get(&77), Some(&Some(1)));

    worker.shutdown();
}
