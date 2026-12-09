use crate::engine::simulator::Simulator;
use crate::engine::*;

#[test]
fn test_single_nand() {
    let mut sim = Simulator::new();

    let in_a = sim.add_gate(GateType::Input);
    let in_b = sim.add_gate(GateType::Input);
    let nand = sim.add_gate(GateType::Nand);
    let out = sim.add_gate(GateType::Output);

    sim.connect(in_a, nand, 0);
    sim.connect(in_b, nand, 1);
    sim.connect(nand, out, 0);

    // Run initial propagation to settle floating/initial connections
    assert!(sim.propagate_events(100).is_ok());

    // Test NAND truth table:
    // A=0, B=0 => OUT=1
    sim.set_input(in_a, false);
    sim.set_input(in_b, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));

    // A=0, B=1 => OUT=1
    sim.set_input(in_a, false);
    sim.set_input(in_b, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));

    // A=1, B=0 => OUT=1
    sim.set_input(in_a, true);
    sim.set_input(in_b, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));

    // A=1, B=1 => OUT=0
    sim.set_input(in_a, true);
    sim.set_input(in_b, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(out));
}

#[test]
fn test_nand_inverter() {
    let mut sim = Simulator::new();

    let input = sim.add_gate(GateType::Input);
    let nand = sim.add_gate(GateType::Nand);
    let out = sim.add_gate(GateType::Output);

    sim.connect(input, nand, 0);
    sim.connect(input, nand, 1);
    sim.connect(nand, out, 0);

    assert!(sim.propagate_events(100).is_ok());

    // Input = false => Out = true
    sim.set_input(input, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));

    // Input = true => Out = false
    sim.set_input(input, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(out));
}

#[test]
fn test_and_gate() {
    let mut sim = Simulator::new();

    let in_a = sim.add_gate(GateType::Input);
    let in_b = sim.add_gate(GateType::Input);
    let nand1 = sim.add_gate(GateType::Nand);
    let nand2 = sim.add_gate(GateType::Nand); // inverter
    let out = sim.add_gate(GateType::Output);

    sim.connect(in_a, nand1, 0);
    sim.connect(in_b, nand1, 1);
    sim.connect(nand1, nand2, 0);
    sim.connect(nand1, nand2, 1);
    sim.connect(nand2, out, 0);

    assert!(sim.propagate_events(100).is_ok());

    // Test AND truth table:
    // A=0, B=0 => OUT=0
    sim.set_input(in_a, false);
    sim.set_input(in_b, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(out));

    // A=0, B=1 => OUT=0
    sim.set_input(in_a, false);
    sim.set_input(in_b, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(out));

    // A=1, B=0 => OUT=0
    sim.set_input(in_a, true);
    sim.set_input(in_b, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(out));

    // A=1, B=1 => OUT=1
    sim.set_input(in_a, true);
    sim.set_input(in_b, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));
}

#[test]
fn test_or_gate() {
    let mut sim = Simulator::new();

    let in_a = sim.add_gate(GateType::Input);
    let in_b = sim.add_gate(GateType::Input);
    let inv_a = sim.add_gate(GateType::Nand);
    let inv_b = sim.add_gate(GateType::Nand);
    let nand = sim.add_gate(GateType::Nand);
    let out = sim.add_gate(GateType::Output);

    sim.connect(in_a, inv_a, 0);
    sim.connect(in_a, inv_a, 1);
    sim.connect(in_b, inv_b, 0);
    sim.connect(in_b, inv_b, 1);

    sim.connect(inv_a, nand, 0);
    sim.connect(inv_b, nand, 1);
    sim.connect(nand, out, 0);

    assert!(sim.propagate_events(100).is_ok());

    // Test OR truth table:
    // A=0, B=0 => OUT=0
    sim.set_input(in_a, false);
    sim.set_input(in_b, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(out));

    // A=0, B=1 => OUT=1
    sim.set_input(in_a, false);
    sim.set_input(in_b, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));

    // A=1, B=0 => OUT=1
    sim.set_input(in_a, true);
    sim.set_input(in_b, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));

    // A=1, B=1 => OUT=1
    sim.set_input(in_a, true);
    sim.set_input(in_b, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));
}

#[test]
fn test_sr_latch() {
    let mut sim = Simulator::new();

    // Active-low inputs: S_bar and R_bar
    let s_bar = sim.add_gate(GateType::Input);
    let r_bar = sim.add_gate(GateType::Input);
    let q_nand = sim.add_gate(GateType::Nand);
    let q_bar_nand = sim.add_gate(GateType::Nand);
    let q_out = sim.add_gate(GateType::Output);
    let q_bar_out = sim.add_gate(GateType::Output);

    // Cross-coupled logic:
    // Q = Nand(S_bar, Q_bar)
    sim.connect(s_bar, q_nand, 0);
    sim.connect(q_bar_nand, q_nand, 1);

    // Q_bar = Nand(Q, R_bar)
    sim.connect(q_nand, q_bar_nand, 0);
    sim.connect(r_bar, q_bar_nand, 1);

    // Connect to outputs
    sim.connect(q_nand, q_out, 0);
    sim.connect(q_bar_nand, q_bar_out, 0);

    // Initialize the latch: start with S_bar = false (set) and R_bar = true to force a valid complementary state
    sim.set_input(s_bar, false);
    sim.set_input(r_bar, true);
    assert!(sim.propagate_events(100).is_ok());

    // Release Set (S_bar = true) -> state should latch (Q=1, Q_bar=0)
    sim.set_input(s_bar, true);
    assert!(sim.propagate_events(100).is_ok());

    // Latch should settle in a valid state (either Q=0/Q_bar=1 or Q=1/Q_bar=0)
    let q_init = sim.get_state(q_out);
    let q_bar_init = sim.get_state(q_bar_out);
    assert!(
        q_init != q_bar_init,
        "Initial state should be complementary"
    );

    // Action: Pulse Set (S_bar = 0)
    sim.set_input(s_bar, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(q_out));
    assert!(!sim.get_state(q_bar_out));

    // Release Set (S_bar = 1) -> state should latch (Q=1, Q_bar=0)
    sim.set_input(s_bar, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(q_out));
    assert!(!sim.get_state(q_bar_out));

    // Action: Pulse Reset (R_bar = 0)
    sim.set_input(r_bar, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(q_out));
    assert!(sim.get_state(q_bar_out));

    // Release Reset (R_bar = 1) -> state should latch (Q=0, Q_bar=1)
    sim.set_input(r_bar, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(q_out));
    assert!(sim.get_state(q_bar_out));
}

#[test]
fn test_oscillation_detection() {
    let mut sim = Simulator::new();

    // Create an oscillator: NAND gate with output fed back to both inputs
    let nand = sim.add_gate(GateType::Nand);
    sim.connect(nand, nand, 0); // feed back to port 0
    sim.connect(nand, nand, 1); // feed back to port 1

    // Attempting to propagate events should exceed the max_steps limit
    let res = sim.propagate_events(100);
    assert!(res.is_err());
    assert!(res.unwrap_err().contains("Oscillation detected"));
}

#[test]
fn test_compilation_and_nesting() {
    let library = vec![
        // 0: AND (2 NANDs)
        ChipBlueprint {
            name: "AND".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::Nand,
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 0
                Component {
                    component_type: ComponentType::Nand,
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 1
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
                    target: TargetPort::ChipOutput(0),
                },
            ],
        },
        // 1: OR (3 NANDs)
        ChipBlueprint {
            name: "OR".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::Nand,
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 0: A inverter
                Component {
                    component_type: ComponentType::Nand,
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 1: B inverter
                Component {
                    component_type: ComponentType::Nand,
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 2: NAND combination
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
                    source: SourcePort::ChipInput(0),
                    target: TargetPort::ComponentInput {
                        component_idx: 0,
                        port_idx: 1,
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
                        component_idx: 0,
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
                    target: TargetPort::ChipOutput(0),
                },
            ],
        },
        // 2: XOR (nested OR, NAND, AND)
        ChipBlueprint {
            name: "XOR".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::SubChip(1),
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 0: OR
                Component {
                    component_type: ComponentType::Nand,
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 1: Nand
                Component {
                    component_type: ComponentType::SubChip(0),
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 2: AND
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
                    target: TargetPort::ChipOutput(0),
                },
            ],
        },
        // 3: PassThrough
        ChipBlueprint {
            name: "PassThrough".to_string(),
            inputs: 1,
            outputs: 1,
            input_names: vec!["IN".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![],
            connections: vec![Connection {
                source: SourcePort::ChipInput(0),
                target: TargetPort::ChipOutput(0),
            }],
        },
        // 4: BufferTest (Nand inverter -> PassThrough -> ChipOutput)
        ChipBlueprint {
            name: "BufferTest".to_string(),
            inputs: 1,
            outputs: 1,
            input_names: vec!["IN".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![
                Component {
                    component_type: ComponentType::Nand,
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 0: inverter
                Component {
                    component_type: ComponentType::SubChip(3),
                    pos: (0.0, 0.0),
                    clock_period: None,
                    bus_width: None,
                    peripheral_cfg: None,
                }, // Comp 1: PassThrough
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
                    target: TargetPort::ComponentInput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                },
                Connection {
                    source: SourcePort::ComponentOutput {
                        component_idx: 1,
                        port_idx: 0,
                    },
                    target: TargetPort::ChipOutput(0),
                },
            ],
        },
    ];

    let mut sim = Simulator::new();

    // 1. Compile XOR
    let in_a = sim.add_gate(GateType::Input);
    let in_b = sim.add_gate(GateType::Input);
    let xor_interface = sim
        .instantiate_chip(2, &library)
        .expect("Failed to compile XOR");
    let out = sim.add_gate(GateType::Output);

    for &(tgt_idx, tgt_port) in &xor_interface.inputs[0] {
        sim.connect(in_a, tgt_idx, tgt_port);
    }
    for &(tgt_idx, tgt_port) in &xor_interface.inputs[1] {
        sim.connect(in_b, tgt_idx, tgt_port);
    }

    match xor_interface.outputs[0] {
        OutputSource::DrivenByGate(g_idx) => {
            sim.connect(g_idx, out, 0);
        }
        _ => panic!("Expected XOR output to be driven by a gate!"),
    }

    assert!(sim.propagate_events(100).is_ok());

    // Test XOR truth table:
    // A=0, B=0 => OUT=0
    sim.set_input(in_a, false);
    sim.set_input(in_b, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(out));

    // A=0, B=1 => OUT=1
    sim.set_input(in_a, false);
    sim.set_input(in_b, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));

    // A=1, B=0 => OUT=1
    sim.set_input(in_a, true);
    sim.set_input(in_b, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(out));

    // A=1, B=1 => OUT=0
    sim.set_input(in_a, true);
    sim.set_input(in_b, true);
    assert!(sim.propagate_events(100).is_ok());
    assert!(!sim.get_state(out));

    // 2. Compile and test BufferTest (inverter -> PassThrough -> output)
    let mut sim2 = Simulator::new();
    let b_in = sim2.add_gate(GateType::Input);
    let b_interface = sim2
        .instantiate_chip(4, &library)
        .expect("Failed to compile BufferTest");
    let b_out = sim2.add_gate(GateType::Output);

    for &(tgt_idx, tgt_port) in &b_interface.inputs[0] {
        sim2.connect(b_in, tgt_idx, tgt_port);
    }

    match b_interface.outputs[0] {
        OutputSource::DrivenByGate(g_idx) => {
            sim2.connect(g_idx, b_out, 0);
        }
        _ => panic!("Expected BufferTest output to resolve to DrivenByGate!"),
    }

    // Test inverter + PassThrough:
    // Input = false => Output = true
    sim2.set_input(b_in, false);
    assert!(sim2.propagate_events(100).is_ok());
    assert!(sim2.get_state(b_out));

    // Input = true => Output = false
    sim2.set_input(b_in, true);
    assert!(sim2.propagate_events(100).is_ok());
    assert!(!sim2.get_state(b_out));
}

#[test]
fn test_serialization() {
    let blueprint = ChipBlueprint {
        name: "TestBP".to_string(),
        inputs: 1,
        outputs: 1,
        input_names: vec!["IN".to_string()],
        output_names: vec!["OUT".to_string()],
        components: vec![Component {
            component_type: ComponentType::Clock,
            pos: (10.0, 20.0),
            clock_period: Some(50),
            bus_width: None,
            peripheral_cfg: None,
        }],
        connections: vec![Connection {
            source: SourcePort::ComponentOutput {
                component_idx: 0,
                port_idx: 0,
            },
            target: TargetPort::ChipOutput(0),
        }],
    };

    let serialized = serde_json::to_string(&blueprint).expect("Failed to serialize blueprint");
    let deserialized: ChipBlueprint =
        serde_json::from_str(&serialized).expect("Failed to deserialize blueprint");
    assert_eq!(deserialized.name, "TestBP");
    assert_eq!(deserialized.inputs, 1);
    assert_eq!(deserialized.components[0].clock_period, Some(50));
}

#[test]
fn test_multi_domain_clocks() {
    let mut sim = Simulator::new();
    let library = vec![ChipBlueprint {
        name: "ClockChip".to_string(),
        inputs: 0,
        outputs: 1,
        input_names: vec![],
        output_names: vec!["OUT".to_string()],
        components: vec![Component {
            component_type: ComponentType::Clock,
            pos: (0.0, 0.0),
            clock_period: Some(10),
            bus_width: None,
            peripheral_cfg: None,
        }],
        connections: vec![Connection {
            source: SourcePort::ComponentOutput {
                component_idx: 0,
                port_idx: 0,
            },
            target: TargetPort::ChipOutput(0),
        }],
    }];

    let mut active_clocks = Vec::new();

    let mut blueprint_stack = Vec::new();
    let (interface, _tree) = sim
        .instantiate_chip_with_mapping(0, &library, &mut active_clocks, &mut blueprint_stack)
        .expect("Failed to instantiate ClockChip");

    assert_eq!(active_clocks.len(), 1);
    let clock = &mut active_clocks[0];
    assert_eq!(clock.period, 10);

    // Ticks/propagation test
    let mut val = false;
    sim.set_input(clock.gate_idx, val);

    for tick in 1..=30 {
        clock.counter += 1;
        let half_period = (clock.period / 2).max(1); // 5 ticks
        if clock.counter >= half_period {
            clock.counter = 0;
            val = !val;
            sim.set_input(clock.gate_idx, val);
        }
        let _ = sim.propagate_events(50);

        let expected_val = (tick / 5) % 2 == 1;
        let out_idx = match interface.outputs[0] {
            OutputSource::DrivenByGate(g_idx) => g_idx,
            _ => panic!("Expected driven by gate output"),
        };
        assert_eq!(
            sim.get_state(out_idx),
            expected_val,
            "Failed at tick {}",
            tick
        );
    }
}

#[test]
fn test_invalid_nested_component_compile_error() {
    let mut sim = Simulator::new();

    // Create a library with a blueprint that has an internal Input/Output component type
    let library = vec![
        ChipBlueprint {
            name: "BadInputChip".to_string(),
            inputs: 1,
            outputs: 1,
            input_names: vec!["IN".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![Component {
                component_type: ComponentType::Input, // Invalid nested component type
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            }],
            connections: vec![],
        },
        ChipBlueprint {
            name: "BadOutputChip".to_string(),
            inputs: 1,
            outputs: 1,
            input_names: vec!["IN".to_string()],
            output_names: vec!["OUT".to_string()],
            components: vec![Component {
                component_type: ComponentType::Output, // Invalid nested component type
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            }],
            connections: vec![],
        },
    ];

    let mut active_clocks = Vec::new();

    let mut blueprint_stack = Vec::new();

    // Compiling BadInputChip should fail with the exact error message
    let res_in =
        sim.instantiate_chip_with_mapping(0, &library, &mut active_clocks, &mut blueprint_stack);
    assert!(res_in.is_err());
    assert_eq!(
        res_in.unwrap_err(),
        "Blueprint components cannot contain top-level Input or Output internally"
    );

    // Compiling BadOutputChip should also fail with the exact error message
    let mut blueprint_stack_2 = Vec::new();
    let res_out =
        sim.instantiate_chip_with_mapping(1, &library, &mut active_clocks, &mut blueprint_stack_2);
    assert!(res_out.is_err());
    assert_eq!(
        res_out.unwrap_err(),
        "Blueprint components cannot contain top-level Input or Output internally"
    );
}

#[test]
fn test_recursive_chip_compilation_cycle() {
    let mut sim = Simulator::new();
    let library = vec![ChipBlueprint {
        name: "CyclicChip".to_string(),
        inputs: 1,
        outputs: 1,
        input_names: vec!["in".to_string()],
        output_names: vec!["out".to_string()],
        components: vec![Component {
            component_type: ComponentType::SubChip(0),
            pos: (0.0, 0.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        }],
        connections: vec![],
    }];

    let res = sim.instantiate_chip(0, &library);
    assert!(res.is_err());
    assert_eq!(
        res.unwrap_err(),
        "Recursion cycle detected in custom chip blueprints"
    );
}

#[test]
fn test_nested_subchip_inspection_logic() {
    let mut sim = Simulator::new();
    let mut library = Vec::new();

    // 1. Inner chip: Input -> Nand -> Output
    let inner_chip = ChipBlueprint {
        name: "Inner".to_string(),
        inputs: 1,
        outputs: 1,
        input_names: vec!["IN".to_string()],
        output_names: vec!["OUT".to_string()],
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
    };
    library.push(inner_chip);

    // 2. Outer chip: Input -> InnerChip -> Output
    let outer_chip = ChipBlueprint {
        name: "Outer".to_string(),
        inputs: 1,
        outputs: 1,
        input_names: vec!["IN".to_string()],
        output_names: vec!["OUT".to_string()],
        components: vec![Component {
            component_type: ComponentType::SubChip(0), // Inner chip
            pos: (50.0, 0.0),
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
                source: SourcePort::ComponentOutput {
                    component_idx: 0,
                    port_idx: 0,
                },
                target: TargetPort::ChipOutput(0),
            },
        ],
    };
    library.push(outer_chip);

    // Instantiate Outer chip
    let interface = sim.instantiate_chip(1, &library).unwrap();

    // Test passes if it compiles cleanly without string lookup error and trace completes correctly
    assert_eq!(interface.inputs.len(), 1);
    assert_eq!(interface.outputs.len(), 1);
}

#[test]
fn test_seven_segment_8th_input_port_compiles() {
    let mut sim = Simulator::new();

    // Blueprint: 8 chip inputs wired to SevenSegment component inputs 0..7.
    // This exercises the 8th input port (port_idx = 7) and should not panic.
    let library = vec![ChipBlueprint {
        name: "SevenSegWrapper".to_string(),
        inputs: 8,
        outputs: 0,
        input_names: (0..8).map(|i| format!("IN{}", i)).collect(),
        output_names: vec![],
        components: vec![Component {
            component_type: ComponentType::SevenSegment,
            pos: (0.0, 0.0),
            clock_period: None,
            bus_width: None,
            peripheral_cfg: None,
        }],
        connections: (0..8)
            .map(|i| Connection {
                source: SourcePort::ChipInput(i),
                target: TargetPort::ComponentInput {
                    component_idx: 0,
                    port_idx: i,
                },
            })
            .collect(),
    }];

    let interface = sim
        .instantiate_chip(0, &library)
        .expect("Failed to compile SevenSegment wrapper blueprint");

    assert_eq!(interface.inputs.len(), 8);
    // Ensure the 8th input (port 7) has a concrete target (the internal sink gate).
    assert_eq!(interface.inputs[7].len(), 1);
}

#[test]
fn test_parallel_gates_share_topological_depth() {
    let mut sim = Simulator::new();
    let in_gate = sim.add_gate(GateType::Input);

    let mut nand_gates = Vec::new();
    for _ in 0..50 {
        let nand = sim.add_gate(GateType::Nand);
        sim.connect(in_gate, nand, 0);
        sim.connect(in_gate, nand, 1);
        nand_gates.push(nand);
    }

    sim.calculate_depths();

    assert_eq!(
        sim.nodes.depths[in_gate], 0,
        "Input gate should have depth 0"
    );

    for &nand in &nand_gates {
        assert_eq!(
            sim.nodes.depths[nand], 1,
            "Parallel NAND gate {} should have topological depth 1, but found {}",
            nand, sim.nodes.depths[nand]
        );
    }
}

#[test]
fn test_subchip_multiple_tristate_drivers_resolve() {
    let mut sim = Simulator::new();
    let mut library = Vec::new();

    // Blueprint with 4 inputs and 1 output:
    // Comp 0: TriStateBuffer (Data=In0, En=In1)
    // Comp 1: TriStateBuffer (Data=In2, En=In3)
    // Both connect to ChipOutput(0)
    let bp = ChipBlueprint {
        name: "DualTriStateBus".to_string(),
        inputs: 4,
        outputs: 1,
        input_names: vec![
            "D1".to_string(),
            "EN1".to_string(),
            "D2".to_string(),
            "EN2".to_string(),
        ],
        output_names: vec!["BusOut".to_string()],
        components: vec![
            Component {
                component_type: ComponentType::TriStateBuffer,
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
            Component {
                component_type: ComponentType::TriStateBuffer,
                pos: (0.0, 50.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            },
        ],
        connections: vec![
            // Comp 0: D1 -> Port 0, EN1 -> Port 1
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
            // Comp 1: D2 -> Port 0, EN2 -> Port 1
            Connection {
                source: SourcePort::ChipInput(2),
                target: TargetPort::ComponentInput {
                    component_idx: 1,
                    port_idx: 0,
                },
            },
            Connection {
                source: SourcePort::ChipInput(3),
                target: TargetPort::ComponentInput {
                    component_idx: 1,
                    port_idx: 1,
                },
            },
            // BOTH outputs drive ChipOutput(0)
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
                target: TargetPort::ChipOutput(0),
            },
        ],
    };
    library.push(bp);

    let mut active_clocks = Vec::new();
    let mut blueprint_stack = Vec::new();
    let (interface, _tree) = sim
        .instantiate_chip_with_mapping(0, &library, &mut active_clocks, &mut blueprint_stack)
        .expect("Failed to instantiate DualTriStateBus");

    let in_d1 = sim.add_gate(GateType::Input);
    let in_en1 = sim.add_gate(GateType::Input);
    let in_d2 = sim.add_gate(GateType::Input);
    let in_en2 = sim.add_gate(GateType::Input);
    let out = sim.add_gate(GateType::Output);

    // Wire inputs to the chip's internal target gates
    for &(g_idx, port) in &interface.inputs[0] {
        sim.connect(in_d1, g_idx, port);
    }
    for &(g_idx, port) in &interface.inputs[1] {
        sim.connect(in_en1, g_idx, port);
    }
    for &(g_idx, port) in &interface.inputs[2] {
        sim.connect(in_d2, g_idx, port);
    }
    for &(g_idx, port) in &interface.inputs[3] {
        sim.connect(in_en2, g_idx, port);
    }

    // Wire the chip output to our external output gate
    match interface.outputs[0] {
        OutputSource::DrivenByGate(g_idx) => {
            sim.connect(g_idx, out, 0);
        }
        _ => panic!(
            "Expected chip output 0 to be DrivenByGate, found {:?}",
            interface.outputs[0]
        ),
    }

    // Scenario 1: Buffer 1 enabled (High), Buffer 2 disabled -> BusOut = High (0b10)
    sim.set_input(in_d1, true);
    sim.set_input(in_en1, true);
    sim.set_input(in_d2, false);
    sim.set_input(in_en2, false);
    assert!(sim.propagate_events(100).is_ok());
    assert_eq!(
        sim.get_raw_state(out),
        0b10,
        "Buffer 1 alone should drive BusOut to High"
    );

    // Scenario 2: Buffer 1 disabled, Buffer 2 enabled (Low) -> BusOut = Low (0b01)
    sim.set_input(in_en1, false);
    sim.set_input(in_en2, true);
    assert!(sim.propagate_events(100).is_ok());
    assert_eq!(
        sim.get_raw_state(out),
        0b01,
        "Buffer 2 alone should drive BusOut to Low"
    );

    // Scenario 3: Contention! Both enabled with opposing levels (D1=High, D2=Low)
    sim.set_input(in_en1, true);
    sim.set_input(in_en2, true);
    assert!(sim.propagate_events(100).is_ok());
    assert_eq!(
        sim.get_raw_state(out),
        0b11,
        "Simultaneous conflicting drivers must produce Bus Contention (0b11)"
    );
}

#[test]
fn test_feedback_loop_drains_upstream_events_in_single_pass() {
    let mut sim = Simulator::new();

    // Inverter 1 -> Inverter 2 -> Inverter 3 -> Inverter 1 (3-stage ring oscillator)
    let inv1 = sim.add_gate(GateType::Nand);
    let inv2 = sim.add_gate(GateType::Nand);
    let inv3 = sim.add_gate(GateType::Nand);

    // Wire inverters (input a and input b connected to same driver)
    sim.connect(inv1, inv2, 0);
    sim.connect(inv1, inv2, 1);

    sim.connect(inv2, inv3, 0);
    sim.connect(inv2, inv3, 1);

    sim.connect(inv3, inv1, 0);
    sim.connect(inv3, inv1, 1);

    // Explicitly give inv3 a higher depth than inv1 if manual depths are set
    sim.nodes.depths[inv1] = 0;
    sim.nodes.depths[inv2] = 1;
    sim.nodes.depths[inv3] = 2;

    // Propagation MUST detect the oscillation and drain upstream events
    let res = sim.propagate_events(10);
    assert!(res.is_err());
    assert!(res.unwrap_err().contains("Oscillation detected"));
}

#[test]
fn test_oscillation_budget_regression() {
    let mut sim = Simulator::new();

    // Create an oscillator: NAND gate with output fed back to both inputs
    let nand = sim.add_gate(GateType::Nand);
    sim.connect(nand, nand, 0); // feed back to port 0
    sim.connect(nand, nand, 1); // feed back to port 1

    // ~2k independent gates to artificially inflate capacity
    for _ in 0..2_000 {
        sim.add_gate(GateType::Nand);
    }

    // Attempting to propagate events should exceed the max_steps limit quickly
    let res = sim.propagate_events(100);
    assert!(
        res.is_err(),
        "Oscillation should be detected quickly despite 2k capacity"
    );
}

#[test]
fn test_compiler_rejects_out_of_bounds_connections() {
    let mut sim = Simulator::new();
    let malformed_blueprint = ChipBlueprint {
        name: "CorruptChip".to_string(),
        inputs: 1,
        outputs: 1,
        input_names: vec!["IN".to_string()],
        output_names: vec!["OUT".to_string()],
        components: vec![], // No components!
        connections: vec![Connection {
            source: SourcePort::ComponentOutput {
                component_idx: 0,
                port_idx: 0,
            },
            target: TargetPort::ChipOutput(0),
        }],
    };
    let library = vec![malformed_blueprint];
    let mut clocks = Vec::new();
    let mut stack = Vec::new();

    let res = sim.instantiate_chip_with_mapping(0, &library, &mut clocks, &mut stack);
    assert!(res.is_err());
    assert!(res.unwrap_err().contains("Invalid source component index"));
}

#[test]
fn test_nand_dominant_low_and_contention_propagation() {
    let mut sim = Simulator::new();

    // Create two opposing tri-state drivers to produce 0b11 Contention on a bus
    let d1 = sim.add_gate(GateType::Input);
    let en1 = sim.add_gate(GateType::Input);
    let tri1 = sim.add_gate(GateType::TriStateBuffer);
    sim.connect(d1, tri1, 0);
    sim.connect(en1, tri1, 1);

    let d2 = sim.add_gate(GateType::Input);
    let en2 = sim.add_gate(GateType::Input);
    let tri2 = sim.add_gate(GateType::TriStateBuffer);
    sim.connect(d2, tri2, 0);
    sim.connect(en2, tri2, 1);

    let bus = sim.add_gate(GateType::BusResolver);
    sim.connect(tri1, bus, 0);
    sim.connect(tri2, bus, 1);

    let ctrl = sim.add_gate(GateType::Input);
    let nand = sim.add_gate(GateType::Nand);
    let out = sim.add_gate(GateType::Output);
    sim.connect(bus, nand, 0);
    sim.connect(ctrl, nand, 1);
    sim.connect(nand, out, 0);

    sim.calculate_depths();

    // Enable both drivers with opposite levels -> bus is 0b11 (Contention)
    sim.set_input(d1, true);
    sim.set_input(en1, true);
    sim.set_input(d2, false);
    sim.set_input(en2, true);

    // Case 1: ctrl = Low (0b01) -> NAND(0b11, 0b01) must output High (0b10) due to dominant low
    sim.set_input(ctrl, false);
    assert!(sim.propagate_events(100).is_ok());
    assert_eq!(sim.get_raw_state(bus), 0b11);
    assert_eq!(sim.get_raw_state(out), 0b10);

    // Case 2: ctrl = High (0b10) -> NAND(0b11, 0b10) must propagate Contention (0b11)
    sim.set_input(ctrl, true);
    assert!(sim.propagate_events(100).is_ok());
    assert_eq!(sim.get_raw_state(out), 0b11);
}

#[test]
fn test_oscillation_error_cleans_event_queue_for_recovery() {
    let mut sim = Simulator::new();
    let enable = sim.add_gate(GateType::Input);
    let nand = sim.add_gate(GateType::Nand);

    // Feedback on port 0, enable on port 1
    sim.connect(nand, nand, 0);
    sim.connect(enable, nand, 1);
    sim.calculate_depths();

    // Enable = true -> oscillates
    sim.set_input(enable, true);
    let res = sim.propagate_events(100);
    assert!(res.is_err());

    // Queue and in_queue flags must be cleanly reset after oscillation abort
    assert!(sim.event_queue.iter().all(|q| q.is_empty()));
    assert!(!sim.nodes.in_queue.contains(nand));

    // Disabling the ring oscillator (enable = false) must now settle cleanly to High
    sim.set_input(enable, false);
    assert!(sim.propagate_events(100).is_ok());
    assert!(sim.get_state(nand));
}

#[test]
fn test_sleep_domain_defragmentation_remaps_sleeping_gates_bitset() {
    let mut sim = Simulator::new();

    // Create gates out of topological order so defragment_and_sort_by_depth reorders them
    let sleeping_nand = sim.add_gate(GateType::Nand); // index 0 initially, depth 1
    let ctrl_in = sim.add_gate(GateType::Input); // index 1 initially, depth 0
    sim.connect(ctrl_in, sleeping_nand, 0);
    sim.connect(ctrl_in, sleeping_nand, 1);

    // ctrl_in is initially Low (0b01), so registering an active-high sleep domain immediately hibernates it
    let domain = crate::engine::sleep::SleepDomain::new(
        0,
        ctrl_in,
        true,
        vec![sleeping_nand],
        vec![sleeping_nand],
    );
    sim.register_sleep_domain(domain);
    assert!(sim.sleeping_gates.contains(sleeping_nand));

    sim.calculate_depths();
    let old_to_new = sim.defragment_and_sort_by_depth();
    let new_nand_idx = old_to_new[sleeping_nand];
    let new_ctrl_idx = old_to_new[ctrl_in];

    assert_ne!(new_nand_idx, sleeping_nand);
    assert!(
        sim.sleeping_gates.contains(new_nand_idx),
        "sleeping_gates bitset must track the remapped gate index after defragmentation"
    );
    assert!(
        !sim.sleeping_gates.contains(new_ctrl_idx),
        "control input gate must not be marked as sleeping after defragmentation"
    );
}

#[test]
fn test_static_validate_library_catches_cycles_and_bad_ports() {
    // 1. Recursive 2-chip cycle (Chip 0 -> Chip 1 -> Chip 0)
    let cyclic_lib = vec![
        ChipBlueprint {
            name: "A".to_string(),
            inputs: 1,
            outputs: 1,
            input_names: vec!["I".to_string()],
            output_names: vec!["O".to_string()],
            components: vec![Component {
                component_type: ComponentType::SubChip(1),
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            }],
            connections: vec![],
        },
        ChipBlueprint {
            name: "B".to_string(),
            inputs: 1,
            outputs: 1,
            input_names: vec!["I".to_string()],
            output_names: vec!["O".to_string()],
            components: vec![Component {
                component_type: ComponentType::SubChip(0),
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            }],
            connections: vec![],
        },
    ];
    let res = Simulator::validate_library(&cyclic_lib);
    assert!(res.is_err());
    assert!(res.unwrap_err().contains("Recursion cycle detected"));

    // 2. Valid DAG library passes static validation
    let valid_lib = vec![
        ChipBlueprint {
            name: "Inner".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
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
        },
        ChipBlueprint {
            name: "Outer".to_string(),
            inputs: 2,
            outputs: 1,
            input_names: vec!["A".to_string(), "B".to_string()],
            output_names: vec!["Y".to_string()],
            components: vec![Component {
                component_type: ComponentType::SubChip(0),
                pos: (0.0, 0.0),
                clock_period: None,
                bus_width: None,
                peripheral_cfg: None,
            }],
            connections: vec![],
        },
    ];
    assert!(Simulator::validate_library(&valid_lib).is_ok());
}
