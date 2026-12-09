use logic_simulator::engine::Simulator;
use logic_simulator::engine::compiler::{SubchipTemplate, compile_subchip_template_with_options};
use logic_simulator::engine::storage::SoAGateStorage;
use logic_simulator::engine::types::*;
use logic_simulator::engine::worker::{SimCommand, SimulationWorker};
use std::collections::HashMap;
use std::time::Duration;

fn build_xor_bp() -> ChipBlueprint {
    ChipBlueprint {
        name: "XOR".to_string(),
        inputs: 2,
        outputs: 1,
        input_names: vec!["A".into(), "B".into()],
        output_names: vec!["OUT".into()],
        components: vec![
            Component {
                component_type: ComponentType::Nand,
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
            Component {
                component_type: ComponentType::Nand,
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
            Component {
                component_type: ComponentType::Nand,
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
            Component {
                component_type: ComponentType::Nand,
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
        ],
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

#[test]
fn test_csr_compaction_and_hybrid_mutation() {
    let mut storage = SoAGateStorage::with_capacity(64);
    let g0 = storage.insert(GateType::Input, 0b01);
    let g1 = storage.insert(GateType::Nand, 0b10);
    let g2 = storage.insert(GateType::Nand, 0b10);
    storage.connect(g0, g1, 0);
    storage.connect(g0, g2, 0);
    storage.connect(g1, g2, 1);

    storage.freeze_csr();
    assert!(storage.is_csr_frozen());
    assert!(
        storage.dependents.is_empty(),
        "Freezing CSR must release per-gate Vec<Vec<u32>> heap vectors"
    );
    assert_eq!(storage.csr_targets_for(g0), &[g1 as u32, g2 as u32]);

    // Adding a new dynamic gate and connecting from a frozen CSR gate works seamlessly
    let g3 = storage.insert(GateType::Output, 0b01);
    storage.connect(g0, g3, 0);
    let mut collected = Vec::new();
    storage.for_each_dependent(g0, |dep| collected.push(dep));
    assert_eq!(collected, vec![g1, g2, g3]);
}

#[test]
fn test_arithmetic_subchip_offset_and_recursive_template_cache() {
    let xor_bp = build_xor_bp();
    // Build a 3-level hierarchy: Level1 = 4x XOR, Level2 = 4x Level1
    let mut library = vec![xor_bp];
    for depth in 1..=2 {
        let prev = depth - 1;
        let comps = (0..4)
            .map(|_| Component {
                component_type: ComponentType::SubChip(prev),
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            })
            .collect();
        let conns = vec![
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
                    component_idx: 1,
                    port_idx: 0,
                },
                target: TargetPort::ComponentInput {
                    component_idx: 2,
                    port_idx: 0,
                },
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 1,
                    port_idx: 0,
                },
                target: TargetPort::ComponentInput {
                    component_idx: 2,
                    port_idx: 1,
                },
            },
            Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: 2,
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
        ];
        library.push(ChipBlueprint {
            name: format!("L{depth}"),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".into(), "B".into()],
            output_names: vec!["OUT".into()],
            components: comps,
            connections: conns,
        });
    }

    let mut cache: HashMap<usize, SubchipTemplate> = HashMap::new();
    let tmpl = compile_subchip_template_with_options(2, &library, &mut cache, false)
        .expect("Recursive template compile failed");

    // Child templates must have been populated and reused in cache
    assert!(cache.contains_key(&0));
    assert!(cache.contains_key(&1));

    // Verify zero nested leaf-gate HashMap bloat in InstanceTree
    assert!(
        tmpl.instance_tree.sub_instances.is_empty(),
        "Template InstanceTree should not allocate per-gate or nested HashMap nodes; use arithmetic child_offsets"
    );

    // Arithmetic resolution down path [2 (comp inside L2), 1 (comp inside L1)] -> NAND 3 inside XOR
    let resolved = tmpl.resolve_component_gate(&[2, 1], 3, &cache);
    assert!(
        resolved.is_some(),
        "Arithmetic path resolution must locate nested NAND gate"
    );
}

#[test]
fn test_lut6_collapsing_4state_exactness() {
    let xor_bp = build_xor_bp();
    let library = vec![xor_bp];

    // Compile raw NAND reference
    let mut cache_raw = HashMap::new();
    let raw_tmpl =
        compile_subchip_template_with_options(0, &library, &mut cache_raw, false).unwrap();

    // Compile collapsed LUT-6 supergate
    let mut cache_lut = HashMap::new();
    let lut_tmpl =
        compile_subchip_template_with_options(0, &library, &mut cache_lut, true).unwrap();

    assert!(
        lut_tmpl.gate_types.len() < raw_tmpl.gate_types.len(),
        "Collapsed XOR should use fewer gates than 4 raw NANDs (got {})",
        lut_tmpl.gate_types.len()
    );

    let mut sim_raw = Simulator::new();
    let mut sim_lut = Simulator::new();
    let mut c1 = Vec::new();
    let mut c2 = Vec::new();
    let (iface_raw, _) = raw_tmpl.instantiate_into(&mut sim_raw, &mut c1);
    let (iface_lut, _) = lut_tmpl.instantiate_into(&mut sim_lut, &mut c2);

    let in_raw_a = sim_raw.add_gate(GateType::Input);
    let in_raw_b = sim_raw.add_gate(GateType::Input);
    for &(g, p) in &iface_raw.inputs[0] {
        sim_raw.connect(in_raw_a, g, p);
    }
    for &(g, p) in &iface_raw.inputs[1] {
        sim_raw.connect(in_raw_b, g, p);
    }

    let in_lut_a = sim_lut.add_gate(GateType::Input);
    let in_lut_b = sim_lut.add_gate(GateType::Input);
    for &(g, p) in &iface_lut.inputs[0] {
        sim_lut.connect(in_lut_a, g, p);
    }
    for &(g, p) in &iface_lut.inputs[1] {
        sim_lut.connect(in_lut_b, g, p);
    }

    let out_raw = match iface_raw.outputs[0] {
        OutputSource::DrivenByGate(g) => g,
        _ => panic!(),
    };
    let out_lut = match iface_lut.outputs[0] {
        OutputSource::DrivenByGate(g) => g,
        _ => panic!(),
    };

    sim_raw.calculate_depths();
    sim_lut.calculate_depths();

    // Test ALL 16 4-state pairs (0b00, 0b01, 0b10, 0b11) for bit-exact equivalence!
    for va in 0u8..4 {
        for vb in 0u8..4 {
            sim_raw.nodes.states[in_raw_a] = va;
            sim_raw.nodes.states[in_raw_b] = vb;
            sim_raw.settle().unwrap();

            sim_lut.nodes.states[in_lut_a] = va;
            sim_lut.nodes.states[in_lut_b] = vb;
            sim_lut.settle().unwrap();

            assert_eq!(
                sim_lut.get_raw_state(out_lut),
                sim_raw.get_raw_state(out_raw),
                "4-state mismatch on XOR({va:#04b}, {vb:#04b})"
            );
        }
    }
}

#[test]
fn test_simulation_worker_ticks_and_edge_skipping() {
    let mut sim = Simulator::new();
    let clk = sim.add_gate(GateType::Input);
    let inv = sim.add_gate(GateType::Nand);
    sim.connect(clk, inv, 0);
    sim.connect(clk, inv, 1);
    sim.calculate_depths();
    sim.settle().unwrap();

    let clocks = vec![CompiledClock {
        gate_idx: clk,
        period: 100, // half_period = 50
        counter: 0,
        visual_id: Some(1),
    }];

    let worker = SimulationWorker::spawn(None);
    worker.send(SimCommand::ReplaceSimulator {
        simulator: Box::new(sim),
        clocks,
        probes: vec![clk, inv],
    });
    worker.send(SimCommand::SetPlaying(true));

    // Poll briefly for background worker to advance clock edges via edge skipping
    let mut saw_progress = false;
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(10));
        if let Some(snap) = worker.latest_snapshot()
            && snap.sim_tick_counter >= 100
            && !snap.probe_history.is_empty()
        {
            saw_progress = true;
            break;
        }
    }
    worker.shutdown();
    assert!(
        saw_progress,
        "SimulationWorker must run ticks and publish probe snapshots asynchronously"
    );
}

#[test]
fn test_simulation_worker_idle_while_playing_does_not_spin_counter() {
    let mut sim = Simulator::new();
    let in_a = sim.add_gate(GateType::Input);
    let gate = sim.add_gate(GateType::Nand);
    let out = sim.add_gate(GateType::Output);
    sim.connect(in_a, gate, 0);
    sim.connect(in_a, gate, 1);
    sim.connect(gate, out, 0);
    sim.calculate_depths();
    sim.set_input(in_a, true);
    sim.settle().unwrap();

    let worker = SimulationWorker::spawn(None);
    worker.send(SimCommand::ReplaceSimulator {
        simulator: Box::new(sim),
        clocks: Vec::new(),
        probes: vec![out],
    });
    worker.send(SimCommand::SetPlaying(true));

    // Give worker thread ample time; without clocks or pending events it must stay idle at tick 0
    std::thread::sleep(Duration::from_millis(120));
    let snap_counter = worker.latest_snapshot().map(|s| s.sim_tick_counter);
    worker.shutdown();

    assert_eq!(
        snap_counter.unwrap_or(0),
        0,
        "SimulationWorker must not spin sim_tick_counter when playing with zero clocks and zero pending events"
    );
}

#[test]
fn test_incremental_subchip_deletion_via_free_list() {
    use logic_simulator::editor::Editor;
    use logic_simulator::editor::types::{VisualComponent, VisualConnection};

    let mut editor = Editor::new();
    editor.circuit.components.clear();
    editor.circuit.connections.clear();
    editor.engine.library.push(build_xor_bp());
    let xor_bp_idx = editor.engine.library.len() - 1;

    // Place 6 SubChips + Inputs + Outputs so deleting 1 SubChip keeps dead ratio < 33%
    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Input,
        pos: logic_simulator::editor::math::Vec2::new(0.0, 0.0),
        width: 40.0,
        height: 40.0,
        label: "A".into(),
        clock_period: None,
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 2,
        comp_type: ComponentType::Input,
        pos: logic_simulator::editor::math::Vec2::new(0.0, 60.0),
        width: 40.0,
        height: 40.0,
        label: "B".into(),
        clock_period: None,
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    });
    for i in 0..6usize {
        editor.circuit.components.push(VisualComponent {
            id: 10 + i,
            comp_type: ComponentType::SubChip(xor_bp_idx),
            pos: logic_simulator::editor::math::Vec2::new(150.0, i as f32 * 80.0),
            width: 80.0,
            height: 60.0,
            label: format!("XOR_{i}"),
            clock_period: None,
            color: None,
            bus_width: None,
            peripheral_cfg: None,
        });
        editor.circuit.connections.push(VisualConnection {
            src_comp_id: 1,
            src_port: 0,
            tgt_comp_id: 10 + i,
            tgt_port: 0,
        });
        editor.circuit.connections.push(VisualConnection {
            src_comp_id: 2,
            src_port: 0,
            tgt_comp_id: 10 + i,
            tgt_port: 1,
        });
    }
    editor.circuit.components.push(VisualComponent {
        id: 50,
        comp_type: ComponentType::Output,
        pos: logic_simulator::editor::math::Vec2::new(300.0, 0.0),
        width: 40.0,
        height: 40.0,
        label: "OUT".into(),
        clock_period: None,
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 10,
        src_port: 0,
        tgt_comp_id: 50,
        tgt_port: 0,
    });

    editor.compile();
    assert!(!editor.engine.last_compile_was_incremental);
    let surviving_gate = editor.engine.port_to_sim_gate_map[&(10, 0)];

    // Delete SubChip id=11 (not id=10) -> must compile incrementally via free_list
    editor.circuit.components.retain(|c| c.id != 11);
    editor
        .circuit
        .connections
        .retain(|c| c.src_comp_id != 11 && c.tgt_comp_id != 11);
    editor.compile();

    assert!(
        editor.engine.last_compile_was_incremental,
        "Deleting 1 of 6 SubChips (<33% dead ratio) must compile incrementally via free_list"
    );
    assert!(!editor.engine.simulator.nodes.free_list.is_empty());
    assert_eq!(editor.engine.port_to_sim_gate_map[&(10, 0)], surviving_gate);

    // Re-adding a SubChip should reuse freed slots incrementally and stay functionally exact
    editor.circuit.components.push(VisualComponent {
        id: 11,
        comp_type: ComponentType::SubChip(xor_bp_idx),
        pos: logic_simulator::editor::math::Vec2::new(150.0, 80.0),
        width: 80.0,
        height: 60.0,
        label: "XOR_1".into(),
        clock_period: None,
        color: None,
        bus_width: None,
        peripheral_cfg: None,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 1,
        src_port: 0,
        tgt_comp_id: 11,
        tgt_port: 0,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 2,
        src_port: 0,
        tgt_comp_id: 11,
        tgt_port: 1,
    });
    editor.compile();
    assert!(editor.engine.last_compile_was_incremental);

    let in_a = editor.engine.visual_to_sim_map[&1];
    editor.set_input_and_sync(in_a, true);
    editor.engine.simulator.settle().unwrap();
    assert!(editor.get_wire_state(10, 0));
    assert!(editor.get_wire_state(11, 0));
}
