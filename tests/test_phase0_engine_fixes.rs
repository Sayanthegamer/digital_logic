use logic_simulator::editor::Editor;
use logic_simulator::editor::math::Vec2;
use logic_simulator::editor::types::{VisualComponent, VisualConnection};
use logic_simulator::engine::Simulator;
use logic_simulator::engine::types::*;

/// Builds an active-low `/WE` gated D-Latch:
/// Input 0 = Data, Input 1 = we_n (active-low: Low = transparent/awake, High = latched/sleeping).
/// Internally inverts `we_n` with a NOT gate (NAND 0) before feeding the 4-NAND D-Latch core.
fn build_active_low_dlatch_blueprint() -> ChipBlueprint {
    let components = vec![
        // 0: Inverter on we_n -> internal active-high EN
        Component {
            component_type: ComponentType::Nand,
            pos: (0.0, 0.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        },
        // 1: NAND(Data, EN)
        Component {
            component_type: ComponentType::Nand,
            pos: (0.0, 0.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        },
        // 2: NAND(NAND1, EN)
        Component {
            component_type: ComponentType::Nand,
            pos: (0.0, 0.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        },
        // 3 (Q): NAND(NAND1, Q_bar)
        Component {
            component_type: ComponentType::Nand,
            pos: (0.0, 0.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        },
        // 4 (Q_bar): NAND(NAND2, Q)
        Component {
            component_type: ComponentType::Nand,
            pos: (0.0, 0.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        },
    ];

    let connections = vec![
        // we_n -> inverter (comp 0)
        Connection {
            source: SourcePort::ChipInput(1),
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
        // Data -> comp 1 port 0; EN -> comp 1 port 1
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
        // comp 1 -> comp 2 port 0; EN -> comp 2 port 1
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
                component_idx: 0,
                port_idx: 0,
            },
            target: TargetPort::ComponentInput {
                component_idx: 2,
                port_idx: 1,
            },
        },
        // SR core: comp 3 (Q) & comp 4 (Q_bar)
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
                component_idx: 4,
                port_idx: 0,
            },
            target: TargetPort::ComponentInput {
                component_idx: 3,
                port_idx: 1,
            },
        },
        Connection {
            source: SourcePort::ComponentOutput {
                component_idx: 2,
                port_idx: 0,
            },
            target: TargetPort::ComponentInput {
                component_idx: 4,
                port_idx: 0,
            },
        },
        Connection {
            source: SourcePort::ComponentOutput {
                component_idx: 3,
                port_idx: 0,
            },
            target: TargetPort::ComponentInput {
                component_idx: 4,
                port_idx: 1,
            },
        },
        // Output Q
        Connection {
            source: SourcePort::ComponentOutput {
                component_idx: 3,
                port_idx: 0,
            },
            target: TargetPort::ChipOutput(0),
        },
    ];

    ChipBlueprint {
        name: "ActiveLowDLatch".to_string(),
        inputs: 2,
        outputs: 1,
        input_names: vec!["Data".to_string(), "we_n".to_string()],
        output_names: vec!["Q".to_string()],
        components,
        connections,
    }
}

#[test]
fn test_active_low_sleep_domain_polarity() {
    let dlatch_bp = build_active_low_dlatch_blueprint();

    // 1. Test via Editor canvas (top-level SubChip + SubchipTemplate + top_level_sleep_info)
    let mut editor = Editor::new();
    editor.circuit.components.clear();
    editor.circuit.connections.clear();
    editor.engine.library = vec![dlatch_bp.clone()];

    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Input,
        pos: Vec2::new(0.0, 0.0),
        width: 70.0,
        height: 40.0,
        label: "D".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 2,
        comp_type: ComponentType::Input,
        pos: Vec2::new(0.0, 60.0),
        width: 70.0,
        height: 40.0,
        label: "we_n".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 3,
        comp_type: ComponentType::SubChip(0),
        pos: Vec2::new(150.0, 20.0),
        width: 120.0,
        height: 60.0,
        label: "ActiveLowDLatch".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 4,
        comp_type: ComponentType::Output,
        pos: Vec2::new(320.0, 20.0),
        width: 70.0,
        height: 40.0,
        label: "Q".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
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
        tgt_port: 1,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 3,
        src_port: 0,
        tgt_comp_id: 4,
        tgt_port: 0,
    });
    editor.compile();

    assert!(
        !editor.engine.simulator.sleep_domains.is_empty(),
        "Expected sleep domain on Editor canvas for ActiveLowDLatch"
    );

    let g_d = editor.engine.visual_to_sim_map[&1];
    let g_we_n = editor.engine.visual_to_sim_map[&2];
    let g_q = editor.engine.visual_to_sim_map[&4];

    // Active-low: we_n = High (true) means disabled -> MUST SLEEP
    editor.engine.simulator.set_input(g_d, false);
    editor.engine.simulator.set_input(g_we_n, true);
    editor.engine.simulator.propagate_events(100).unwrap();
    assert!(
        editor.engine.simulator.is_domain_sleeping(0),
        "Active-low we_n = High must put the domain to sleep"
    );

    // Active-low: we_n = Low (false) means enabled -> MUST WAKE and capture D=1
    editor.engine.simulator.set_input(g_d, true);
    editor.engine.simulator.set_input(g_we_n, false);
    editor.engine.simulator.propagate_events(100).unwrap();
    assert!(
        !editor.engine.simulator.is_domain_sleeping(0),
        "Active-low we_n = Low must wake the domain"
    );
    assert!(
        editor.engine.simulator.get_state(g_q),
        "Q should latch High while we_n=0"
    );

    // Return we_n = High -> must hibernate and keep Q=1
    editor.engine.simulator.set_input(g_d, false);
    editor.engine.simulator.set_input(g_we_n, true);
    editor.engine.simulator.propagate_events(100).unwrap();
    assert!(
        editor.engine.simulator.is_domain_sleeping(0),
        "Returning we_n = High must hibernate the domain"
    );
    assert!(
        editor.engine.simulator.get_state(g_q),
        "Q must remain High while sleeping"
    );

    // 2. Also test nested SubChip inside a parent blueprint driven by an internal gate (buffer)
    let wrapper_bp = ChipBlueprint {
        name: "ActiveLowWrapper".to_string(),
        inputs: 2,
        outputs: 1,
        input_names: vec!["D".to_string(), "we_pos".to_string()],
        output_names: vec!["Q".to_string()],
        components: vec![
            Component {
                component_type: ComponentType::SubChip(0),
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
            // Internal NOT gate inverting we_pos -> active-low we_n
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
                target: TargetPort::ChipOutput(0),
            },
        ],
    };

    let library = vec![dlatch_bp, wrapper_bp];
    let mut sim = Simulator::new();
    let mut active_clocks = Vec::new();
    let mut stack = Vec::new();
    let (iface, _) = sim
        .instantiate_chip_with_mapping(1, &library, &mut active_clocks, &mut stack)
        .expect("Failed to instantiate wrapper");

    assert!(
        !sim.sleep_domains.is_empty(),
        "Expected nested sleep domain inside wrapper"
    );
    assert!(
        !sim.sleep_domains[0].active_high,
        "Nested ActiveLowDLatch sleep domain must preserve active_high=false"
    );

    let in_d = sim.add_gate(GateType::Input);
    let in_we_pos = sim.add_gate(GateType::Input);
    for &(tgt, p) in &iface.inputs[0] {
        sim.connect(in_d, tgt, p);
    }
    for &(tgt, p) in &iface.inputs[1] {
        sim.connect(in_we_pos, tgt, p);
    }
    sim.calculate_depths();

    // we_pos = false -> internal we_n = High -> sleeps
    sim.set_input(in_we_pos, false);
    sim.propagate_events(100).unwrap();
    assert!(sim.is_domain_sleeping(0));

    // we_pos = true -> internal we_n = Low -> wakes
    sim.set_input(in_we_pos, true);
    sim.propagate_events(100).unwrap();
    assert!(!sim.is_domain_sleeping(0));
}

#[test]
fn test_incremental_compile_updates_depths_above_8192_gates() {
    let mut editor = Editor::new();
    editor.circuit.components.clear();
    editor.circuit.connections.clear();

    // Build a 10,000-gate pass-through block (SubChip 0) so total gates > 8,192
    let mut big_comps = Vec::with_capacity(10_000);
    let mut big_conns = Vec::with_capacity(10_000);
    for i in 0..10_000 {
        big_comps.push(Component {
            component_type: ComponentType::Nand,
            pos: (0.0, 0.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        });
        if i == 0 {
            big_conns.push(Connection {
                source: SourcePort::ChipInput(0),
                target: TargetPort::ComponentInput {
                    component_idx: 0,
                    port_idx: 0,
                },
            });
            big_conns.push(Connection {
                source: SourcePort::ChipInput(0),
                target: TargetPort::ComponentInput {
                    component_idx: 0,
                    port_idx: 1,
                },
            });
        } else {
            big_conns.push(Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: i - 1,
                    port_idx: 0,
                },
                target: TargetPort::ComponentInput {
                    component_idx: i,
                    port_idx: 0,
                },
            });
            big_conns.push(Connection {
                source: SourcePort::ComponentOutput {
                    component_idx: i - 1,
                    port_idx: 0,
                },
                target: TargetPort::ComponentInput {
                    component_idx: i,
                    port_idx: 1,
                },
            });
        }
    }
    big_conns.push(Connection {
        source: SourcePort::ComponentOutput {
            component_idx: 9_999,
            port_idx: 0,
        },
        target: TargetPort::ChipOutput(0),
    });

    editor.engine.library = vec![ChipBlueprint {
        name: "BigChain".to_string(),
        inputs: 7, // > 6 inputs so BigChain stays uncollapsed (> 8,192 gates) for incremental depth testing
        outputs: 1,
        input_names: (0..7).map(|i| format!("IN{i}")).collect(),
        output_names: vec!["OUT".to_string()],
        components: big_comps,
        connections: big_conns,
    }];

    editor.circuit.components.push(VisualComponent {
        id: 1,
        comp_type: ComponentType::Input,
        pos: Vec2::new(0.0, 0.0),
        width: 70.0,
        height: 40.0,
        label: "IN".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 2,
        comp_type: ComponentType::SubChip(0),
        pos: Vec2::new(150.0, 0.0),
        width: 120.0,
        height: 60.0,
        label: "BigChain".to_string(),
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
    assert!(editor.engine.simulator.nodes.len() > 8_192);

    // Now incrementally add two chained NAND gates after BigChain
    editor.circuit.components.push(VisualComponent {
        id: 10,
        comp_type: ComponentType::Nand,
        pos: Vec2::new(350.0, 0.0),
        width: 70.0,
        height: 40.0,
        label: "NAND1".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: 11,
        comp_type: ComponentType::Nand,
        pos: Vec2::new(480.0, 0.0),
        width: 70.0,
        height: 40.0,
        label: "NAND2".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 2,
        src_port: 0,
        tgt_comp_id: 10,
        tgt_port: 0,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 2,
        src_port: 0,
        tgt_comp_id: 10,
        tgt_port: 1,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 10,
        src_port: 0,
        tgt_comp_id: 11,
        tgt_port: 0,
    });
    editor.circuit.connections.push(VisualConnection {
        src_comp_id: 10,
        src_port: 0,
        tgt_comp_id: 11,
        tgt_port: 1,
    });

    editor.compile();
    assert!(editor.engine.last_compile_was_incremental);

    let g10 = editor.engine.visual_to_sim_map[&10];
    let g11 = editor.engine.visual_to_sim_map[&11];
    let d10 = editor.engine.simulator.nodes.depth(g10);
    let d11 = editor.engine.simulator.nodes.depth(g11);
    assert!(
        d10 > 0 && d11 > d10,
        "Incremental gates above 8192 nodes must receive valid topological depths (got d10={}, d11={})",
        d10,
        d11
    );
}
