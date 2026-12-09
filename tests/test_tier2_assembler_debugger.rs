use logic_simulator::editor::{Editor, Vec2, VisualComponent};
use logic_simulator::engine::{
    Breakpoint, BreakpointCondition, CompiledClock, ComponentType, DebuggerState, GateType,
    IsaDefinition, PeripheralConfig, SimCommand, SimulationWorker, Simulator, assemble,
    disassemble_word,
};
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn test_simple8_assembler_labels_org_and_disassembly() {
    let isa = IsaDefinition::simple8();
    let src = r#"
        ; Simple8 test program
        .org 0x00
        start:
            LDI 0x5
            ADD data_val
            OUT
            JMP start
            HLT
        .org 0x0C
        data_val:
            .word 0x0A, 0b1111
    "#;

    let prog = assemble(src, &isa).expect("Simple8 assembly should succeed");
    assert_eq!(prog.word_bits, 8);
    assert_eq!(prog.words.len(), 14);
    assert_eq!(prog.words[0], 0x55); // LDI 5
    assert_eq!(prog.words[1], 0x2C); // ADD 0xC
    assert_eq!(prog.words[2], 0xE0); // OUT
    assert_eq!(prog.words[3], 0x60); // JMP 0x0
    assert_eq!(prog.words[4], 0xF0); // HLT
    assert_eq!(prog.words[12], 0x0A);
    assert_eq!(prog.words[13], 0x0F);

    assert_eq!(prog.symbols.get("start"), Some(&0));
    assert_eq!(prog.symbols.get("data_val"), Some(&12));
    assert!(prog.source_map.contains_key(&0));
    assert_eq!(disassemble_word(0x55, &isa), "LDI 0x5");
    assert_eq!(disassemble_word(0xF0, &isa), "HLT");
}

#[test]
fn test_minirisc16_assembler_ascii_and_error_diagnostics() {
    let isa = IsaDefinition::mini_risc16();
    let src = r#"
        main:
            LDI R1, 0x48
            LDI R2, 1
            ADD R3, R1, R2
            JNZ R3, main
            HLT
        msg:
            .asciiz "HI\n"
    "#;

    let prog = assemble(src, &isa).expect("MiniRISC-16 assembly should succeed");
    assert_eq!(prog.word_bits, 16);
    assert_eq!(prog.words[0], 0x1148); // LDI R1, 0x48
    assert_eq!(prog.words[1], 0x1201); // LDI R2, 1
    assert_eq!(prog.words[2], 0x2312); // ADD R3, R1, R2
    assert_eq!(prog.words[3], 0xD300); // JNZ R3, 0x00
    assert_eq!(prog.words[4], 0xF000); // HLT
    assert_eq!(prog.words[5], b'H' as u32);
    assert_eq!(prog.words[6], b'I' as u32);
    assert_eq!(prog.words[7], b'\n' as u32);
    assert_eq!(prog.words[8], 0);

    let bad = assemble("FOOBAR R1, 2", &isa);
    assert!(bad.is_err());
    let errs = bad.unwrap_err();
    assert_eq!(errs[0].line_number, 1);
    assert!(errs[0].message.contains("Unknown instruction"));
}

#[test]
fn test_custom_json_isa_roundtrip() {
    let json = r#"{
        "name": "Custom4",
        "word_bits": 16,
        "opcode_bits": 4,
        "instructions": [
            { "mnemonic": "MOVI", "opcode": 1, "format": "RegImm", "description": "Load imm" },
            { "mnemonic": "STOP", "opcode": 15, "format": "NoOperands", "description": "Stop" }
        ]
    }"#;
    let isa = IsaDefinition::from_json(json).expect("Valid custom ISA JSON");
    let prog = assemble("MOVI R4, 0xAB\nSTOP\n", &isa).expect("Custom ISA assemble");
    assert_eq!(prog.words, vec![0x14AB, 0xF000]);
}

#[test]
fn test_debugger_breakpoints_watchpoints_and_worker_stepping() {
    let mut sim = Simulator::new();
    let clk_gate = sim.add_gate(GateType::Input);
    let oe_in = sim.add_gate(GateType::Input);
    sim.set_input(clk_gate, false);
    sim.set_input(oe_in, true);

    let cfg = PeripheralConfig::Rom {
        addr_bits: 4,
        data_bits: 8,
        data: vec![0x11, 0x22, 0x33],
    };
    let p_idx = sim.register_peripheral(99, &cfg);
    let a0 = sim.peripherals[p_idx].input_gates[0];
    let oe_sink = sim.peripherals[p_idx].input_gates[4];
    let d_outs = sim.peripherals[p_idx].output_gates.clone();
    sim.connect(clk_gate, a0, 0);
    sim.connect(oe_in, oe_sink, 0);
    sim.propagate_events(100).unwrap();

    // Verify watchpoint evaluation
    let (val, width, unk) = DebuggerState::eval_watchpoint_states(&sim.nodes.states, &d_outs);
    assert_eq!(val, 0x11);
    assert_eq!(width, 8);
    assert!(!unk);

    // Spawn worker and test RunUntilBreak on ROM address 1
    let worker = SimulationWorker::spawn(None);
    worker.send(SimCommand::ReplaceSimulator {
        simulator: Box::new(sim),
        clocks: vec![CompiledClock {
            gate_idx: clk_gate,
            period: 4,
            counter: 0,
            visual_id: Some(1),
        }],
        probes: vec![],
    });

    worker.send(SimCommand::SetBreakpoints(vec![Breakpoint {
        id: 1,
        enabled: true,
        label: "ROM[1]".to_string(),
        condition: BreakpointCondition::PeripheralAddress {
            comp_id: 99,
            addr: 1,
        },
        hit_count: 0,
    }]));

    worker.send(SimCommand::RunUntilBreak { max_ticks: 100 });

    let deadline = Instant::now() + Duration::from_secs(2);
    let mut hit = None;
    while Instant::now() < deadline {
        if let Some(snap) = worker.latest_snapshot()
            && snap.debug_stop.is_some()
        {
            hit = snap.debug_stop.clone();
            break;
        }
        thread::sleep(Duration::from_millis(5));
    }

    let stop = hit.expect("Worker should hit ROM address breakpoint");
    assert_eq!(stop.breakpoint_id, Some(1));
    assert!(stop.reason.contains("ROM[1]"));

    worker.shutdown();
}

#[test]
fn test_editor_assembler_flash_persists_to_rom() {
    let mut editor = Editor::new();
    let rom_id = editor.circuit.next_component_id;
    editor.circuit.next_component_id += 1;
    let rom = VisualComponent {
        id: rom_id,
        comp_type: ComponentType::Rom,
        pos: Vec2::new(100.0, 100.0),
        width: 168.0,
        height: 160.0,
        label: "ROM".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: Some(PeripheralConfig::Rom {
            addr_bits: 4,
            data_bits: 8,
            data: vec![],
        }),
    };
    editor.circuit.components.push(rom);
    editor.compile();

    let isa = IsaDefinition::simple8();
    let prog = assemble("LDI 0x7\nOUT\nHLT\n", &isa).unwrap();
    editor.flash_words_to_peripheral(rom_id, &prog.words);

    let comp = editor.get_component(rom_id).unwrap();
    if let Some(PeripheralConfig::Rom { data, .. }) = &comp.peripheral_cfg {
        assert_eq!(data, &vec![0x57, 0xE0, 0xF0]);
    } else {
        panic!("Expected ROM peripheral_cfg");
    }
    let win = editor
        .engine
        .simulator
        .read_memory_window(rom_id, 0, 3)
        .unwrap();
    assert_eq!(win.words, vec![0x57, 0xE0, 0xF0]);
}

#[test]
fn test_watchpoints_remap_after_recompile_and_drop_deleted_component() {
    let mut editor = Editor::new();
    editor.ui.persist_global_library = false;
    editor.reset_workspace();

    let id_in = 1;
    let id_nand = 2;
    editor.circuit.components.push(VisualComponent {
        id: id_in,
        comp_type: ComponentType::Input,
        pos: Vec2::new(40.0, 40.0),
        width: 70.0,
        height: 40.0,
        label: "A".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.components.push(VisualComponent {
        id: id_nand,
        comp_type: ComponentType::Nand,
        pos: Vec2::new(180.0, 40.0),
        width: 80.0,
        height: 50.0,
        label: "U1".to_string(),
        clock_period: None,
        bus_width: None,
        color: None,
        peripheral_cfg: None,
    });
    editor.circuit.next_component_id = 3;
    editor.compile();

    let nand_gate_before = editor.engine.visual_to_sim_map[&id_nand];
    editor
        .engine
        .debugger
        .add_watchpoint("U1", id_nand, vec![999_999]);
    // Force full recompile via removing input before U1 and adding another gate first
    editor.circuit.components.remove(0);
    editor.circuit.components.insert(
        0,
        VisualComponent {
            id: 10,
            comp_type: ComponentType::Nand,
            pos: Vec2::new(40.0, 120.0),
            width: 80.0,
            height: 50.0,
            label: "PRE".to_string(),
            clock_period: None,
            bus_width: None,
            color: None,
            peripheral_cfg: None,
        },
    );
    editor.compile();

    let nand_gate_after = editor.engine.visual_to_sim_map[&id_nand];
    assert_eq!(editor.engine.debugger.watchpoints.len(), 1);
    assert_eq!(
        editor.engine.debugger.watchpoints[0].gates,
        vec![nand_gate_after]
    );
    let _ = nand_gate_before;

    // Deleting watched component cleanly removes its watchpoint on next compile
    editor.circuit.components.retain(|c| c.id != id_nand);
    editor.compile();
    assert!(editor.engine.debugger.watchpoints.is_empty());
}
