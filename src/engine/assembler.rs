use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Operand encoding layout for an instruction in a custom user-defined ISA.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OperandFormat {
    /// Opcode only (remaining low bits zeroed).
    NoOperands,
    /// Opcode + single immediate or label value occupying the remaining low bits.
    Imm,
    /// Opcode + 4-bit register index (`rd`).
    Reg,
    /// Opcode + 4-bit `rd` + remaining low bits as immediate/label (`imm8` in 16-bit, `imm20` in 32-bit).
    RegImm,
    /// Opcode + 4-bit `rd` + 4-bit `rs1`.
    RegReg,
    /// Opcode + 4-bit `rd` + 4-bit `rs1` + 4-bit `rs2`.
    RegRegReg,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsaInstruction {
    pub mnemonic: String,
    pub opcode: u32,
    pub format: OperandFormat,
    #[serde(default)]
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IsaDefinition {
    pub name: String,
    /// Instruction word width in bits (8, 16, or 32).
    pub word_bits: u8,
    /// High bits reserved for opcode (e.g., 4 bits in Simple8 / MiniRisc16).
    pub opcode_bits: u8,
    pub instructions: Vec<IsaInstruction>,
}

impl IsaDefinition {
    /// Classic 8-bit accumulator ISA (4-bit opcode + 4-bit operand, 16-word or paged ROM).
    pub fn simple8() -> Self {
        let inst = |m: &str, op: u32, fmt: OperandFormat, desc: &str| IsaInstruction {
            mnemonic: m.to_string(),
            opcode: op,
            format: fmt,
            description: desc.to_string(),
        };
        Self {
            name: "Simple8 (8-bit Accumulator)".to_string(),
            word_bits: 8,
            opcode_bits: 4,
            instructions: vec![
                inst("NOP", 0x0, OperandFormat::NoOperands, "No operation"),
                inst("LDA", 0x1, OperandFormat::Imm, "Load A from RAM[addr]"),
                inst("ADD", 0x2, OperandFormat::Imm, "A = A + RAM[addr]"),
                inst("SUB", 0x3, OperandFormat::Imm, "A = A - RAM[addr]"),
                inst("STA", 0x4, OperandFormat::Imm, "Store A into RAM[addr]"),
                inst(
                    "LDI",
                    0x5,
                    OperandFormat::Imm,
                    "Load 4-bit immediate into A",
                ),
                inst(
                    "JMP",
                    0x6,
                    OperandFormat::Imm,
                    "Jump unconditionally to addr",
                ),
                inst("JC", 0x7, OperandFormat::Imm, "Jump if carry flag set"),
                inst("JZ", 0x8, OperandFormat::Imm, "Jump if zero flag set"),
                inst(
                    "OUT",
                    0xE,
                    OperandFormat::NoOperands,
                    "Output A to display/UART",
                ),
                inst("HLT", 0xF, OperandFormat::NoOperands, "Halt CPU"),
            ],
        }
    }

    /// 16-bit RISC ISA (4-bit opcode, 4-bit rd, 4-bit rs1, 4-bit rs2 or 8-bit imm).
    pub fn mini_risc16() -> Self {
        let inst = |m: &str, op: u32, fmt: OperandFormat, desc: &str| IsaInstruction {
            mnemonic: m.to_string(),
            opcode: op,
            format: fmt,
            description: desc.to_string(),
        };
        Self {
            name: "MiniRISC-16 (16-bit RISC)".to_string(),
            word_bits: 16,
            opcode_bits: 4,
            instructions: vec![
                inst("NOP", 0x0, OperandFormat::NoOperands, "No operation"),
                inst("LDI", 0x1, OperandFormat::RegImm, "Rd = imm8"),
                inst("ADD", 0x2, OperandFormat::RegRegReg, "Rd = Rs1 + Rs2"),
                inst("SUB", 0x3, OperandFormat::RegRegReg, "Rd = Rs1 - Rs2"),
                inst("AND", 0x4, OperandFormat::RegRegReg, "Rd = Rs1 & Rs2"),
                inst("OR", 0x5, OperandFormat::RegRegReg, "Rd = Rs1 | Rs2"),
                inst("XOR", 0x6, OperandFormat::RegRegReg, "Rd = Rs1 ^ Rs2"),
                inst("SHL", 0x7, OperandFormat::RegReg, "Rd = Rs1 << 1"),
                inst("SHR", 0x8, OperandFormat::RegReg, "Rd = Rs1 >> 1"),
                inst("LD", 0x9, OperandFormat::RegImm, "Rd = RAM[addr8]"),
                inst("ST", 0xA, OperandFormat::RegImm, "RAM[addr8] = Rd"),
                inst("JMP", 0xB, OperandFormat::Imm, "PC = addr12"),
                inst(
                    "JZ",
                    0xC,
                    OperandFormat::RegImm,
                    "If Rd == 0 then PC = addr8",
                ),
                inst(
                    "JNZ",
                    0xD,
                    OperandFormat::RegImm,
                    "If Rd != 0 then PC = addr8",
                ),
                inst("OUT", 0xE, OperandFormat::Reg, "Write Rd to UART/Display"),
                inst("HLT", 0xF, OperandFormat::NoOperands, "Halt CPU"),
            ],
        }
    }

    pub fn builtin_presets() -> Vec<Self> {
        vec![Self::simple8(), Self::mini_risc16()]
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let isa: Self = serde_json::from_str(raw).map_err(|e| format!("Invalid ISA JSON: {e}"))?;
        if !matches!(isa.word_bits, 8 | 16 | 32) {
            return Err("ISA word_bits must be 8, 16, or 32".to_string());
        }
        if isa.opcode_bits == 0 || isa.opcode_bits > isa.word_bits {
            return Err("ISA opcode_bits must be between 1 and word_bits".to_string());
        }
        Ok(isa)
    }

    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn word_mask(&self) -> u32 {
        match self.word_bits {
            8 => 0xFF,
            16 => 0xFFFF,
            _ => 0xFFFF_FFFF,
        }
    }

    pub fn find_instruction(&self, mnemonic: &str) -> Option<&IsaInstruction> {
        self.instructions
            .iter()
            .find(|i| i.mnemonic.eq_ignore_ascii_case(mnemonic))
    }

    pub fn sample_program(&self) -> &'static str {
        if self.word_bits == 8 {
            "; Simple8 counter & sum demo\n\
             .org 0x00\n\
             start:\n\
               LDI 1\n\
               ADD val\n\
               OUT\n\
               JMP start\n\
               HLT\n\
             .org 0x0E\n\
             val:\n\
               .word 0x03\n"
        } else {
            "; MiniRISC-16 UART 'HI!' & loop demo\n\
             .org 0x00\n\
             main:\n\
               LDI R1, 0x48   ; 'H'\n\
               OUT R1\n\
               LDI R1, 0x49   ; 'I'\n\
               OUT R1\n\
               LDI R1, 0x21   ; '!'\n\
               OUT R1\n\
               LDI R2, 1\n\
               LDI R3, 5\n\
             loop:\n\
               SUB R3, R3, R2\n\
               JNZ R3, loop\n\
               HLT\n"
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLineInfo {
    pub line_number: usize,
    pub source_text: String,
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssemblerError {
    pub line_number: usize,
    pub message: String,
}

impl std::fmt::Display for AssemblerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Line {}: {}", self.line_number, self.message)
    }
}

#[derive(Clone, Debug, Default)]
pub struct AssembledProgram {
    pub words: Vec<u32>,
    pub word_bits: u8,
    pub source_map: HashMap<usize, SourceLineInfo>,
    pub symbols: HashMap<String, usize>,
}

#[derive(Clone, Debug)]
enum ParsedItem {
    Org(usize),
    DataWords {
        line: usize,
        raw: String,
        label: Option<String>,
        values: Vec<String>,
    },
    Ascii {
        line: usize,
        raw: String,
        label: Option<String>,
        bytes: Vec<u8>,
    },
    Instruction {
        line: usize,
        raw: String,
        label: Option<String>,
        mnemonic: String,
        operands: Vec<String>,
    },
}

fn strip_comment(line: &str) -> &str {
    let mut in_quotes = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'"' && (i == 0 || bytes[i - 1] != b'\\') {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            if b == b';' {
                return &line[..i];
            }
            if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                return &line[..i];
            }
        }
        i += 1;
    }
    line
}

fn parse_number(token: &str) -> Result<i64, String> {
    let t = token.trim().trim_start_matches('#');
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        i64::from_str_radix(hex, 16).map_err(|_| format!("Invalid hex literal '{token}'"))
    } else if let Some(bin) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        i64::from_str_radix(bin, 2).map_err(|_| format!("Invalid binary literal '{token}'"))
    } else if t.starts_with('\'') && t.ends_with('\'') && t.len() == 3 {
        Ok(t.as_bytes()[1] as i64)
    } else {
        t.parse::<i64>()
            .map_err(|_| format!("Invalid numeric literal '{token}'"))
    }
}

fn parse_register(token: &str) -> Result<u32, String> {
    let clean = token.trim();
    let rest = clean
        .strip_prefix('R')
        .or_else(|| clean.strip_prefix('r'))
        .ok_or_else(|| format!("Expected register R0..R15, got '{token}'"))?;
    let idx = rest
        .parse::<u32>()
        .map_err(|_| format!("Invalid register '{token}'"))?;
    if idx > 15 {
        return Err(format!("Register index out of range (0..15): '{token}'"));
    }
    Ok(idx)
}

fn parse_quoted_ascii(s: &str) -> Result<Vec<u8>, String> {
    let trimmed = s.trim();
    if !trimmed.starts_with('"') || !trimmed.ends_with('"') || trimmed.len() < 2 {
        return Err("Expected quoted string for .ascii directive".to_string());
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let mut out = Vec::new();
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push(b'\n'),
                Some('r') => out.push(b'\r'),
                Some('t') => out.push(b'\t'),
                Some('0') => out.push(0),
                Some('\\') => out.push(b'\\'),
                Some('"') => out.push(b'"'),
                Some(other) => out.push(other as u8),
                None => return Err("Trailing backslash in .ascii string".to_string()),
            }
        } else {
            out.push(ch as u8);
        }
    }
    Ok(out)
}

fn split_operands(rest: &str) -> Vec<String> {
    if rest.trim().is_empty() {
        return Vec::new();
    }
    rest.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn resolve_value(token: &str, symbols: &HashMap<String, usize>) -> Result<u32, String> {
    let t = token.trim();
    if let Some(&addr) = symbols.get(t) {
        return Ok(addr as u32);
    }
    if let Some(&addr) = symbols.get(&t.to_ascii_lowercase()) {
        return Ok(addr as u32);
    }
    parse_number(t).map(|v| v as u32)
}

/// Two-pass assembler for any `IsaDefinition`.
pub fn assemble(
    source: &str,
    isa: &IsaDefinition,
) -> Result<AssembledProgram, Vec<AssemblerError>> {
    let mut errors = Vec::new();
    let mut items = Vec::new();
    let mut symbols: HashMap<String, usize> = HashMap::new();
    let mut pc: usize = 0;
    let mut pending_label: Option<String> = None;

    // Pass 1: parse directives/instructions and compute label addresses
    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx + 1;
        let clean = strip_comment(raw_line).trim();
        if clean.is_empty() {
            continue;
        }

        let mut rest = clean;
        if let Some(colon) = rest.find(':')
            && !rest[..colon].contains('"')
            && !rest[..colon].contains(' ')
        {
            let lbl = rest[..colon].trim();
            if lbl.is_empty() {
                errors.push(AssemblerError {
                    line_number: line_no,
                    message: "Empty label before ':'".to_string(),
                });
                continue;
            }
            symbols.insert(lbl.to_string(), pc);
            symbols.insert(lbl.to_ascii_lowercase(), pc);
            pending_label = Some(lbl.to_string());
            rest = rest[colon + 1..].trim();
            if rest.is_empty() {
                continue;
            }
        }

        let (head, tail) = match rest.find(|c: char| c.is_whitespace()) {
            Some(pos) => (&rest[..pos], rest[pos..].trim()),
            None => (rest, ""),
        };

        let head_lower = head.to_ascii_lowercase();
        match head_lower.as_str() {
            ".org" => match parse_number(tail) {
                Ok(v) if v >= 0 => {
                    pc = v as usize;
                    items.push(ParsedItem::Org(pc));
                }
                Ok(_) => errors.push(AssemblerError {
                    line_number: line_no,
                    message: ".org address must be non-negative".to_string(),
                }),
                Err(e) => errors.push(AssemblerError {
                    line_number: line_no,
                    message: e,
                }),
            },
            ".word" | ".byte" => {
                let vals = split_operands(tail);
                if vals.is_empty() {
                    errors.push(AssemblerError {
                        line_number: line_no,
                        message: format!("{head} requires at least one value"),
                    });
                } else {
                    pc += vals.len();
                    items.push(ParsedItem::DataWords {
                        line: line_no,
                        raw: clean.to_string(),
                        label: pending_label.take(),
                        values: vals,
                    });
                }
            }
            ".ascii" | ".asciiz" => match parse_quoted_ascii(tail) {
                Ok(mut bytes) => {
                    if head_lower == ".asciiz" {
                        bytes.push(0);
                    }
                    pc += bytes.len();
                    items.push(ParsedItem::Ascii {
                        line: line_no,
                        raw: clean.to_string(),
                        label: pending_label.take(),
                        bytes,
                    });
                }
                Err(e) => errors.push(AssemblerError {
                    line_number: line_no,
                    message: e,
                }),
            },
            _ => {
                if isa.find_instruction(head).is_none() {
                    errors.push(AssemblerError {
                        line_number: line_no,
                        message: format!("Unknown instruction '{head}' in ISA '{}'", isa.name),
                    });
                } else {
                    pc += 1;
                    items.push(ParsedItem::Instruction {
                        line: line_no,
                        raw: clean.to_string(),
                        label: pending_label.take(),
                        mnemonic: head.to_string(),
                        operands: split_operands(tail),
                    });
                }
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    // Pass 2: encode words and populate source map
    let mut words: Vec<u32> = Vec::new();
    let mut source_map: HashMap<usize, SourceLineInfo> = HashMap::new();
    let mut write_pc: usize = 0;
    let mask = isa.word_mask();
    let op_shift = (isa.word_bits - isa.opcode_bits) as u32;
    let op_mask = if isa.opcode_bits >= 32 {
        u32::MAX
    } else {
        (1u32 << isa.opcode_bits) - 1
    };

    let write_word = |words: &mut Vec<u32>, addr: usize, val: u32| {
        if addr >= words.len() {
            words.resize(addr + 1, 0);
        }
        words[addr] = val & mask;
    };

    for item in items {
        match item {
            ParsedItem::Org(addr) => {
                write_pc = addr;
            }
            ParsedItem::DataWords {
                line,
                raw,
                label,
                values,
            } => {
                for (i, tok) in values.iter().enumerate() {
                    match resolve_value(tok, &symbols) {
                        Ok(v) => {
                            write_word(&mut words, write_pc, v);
                            source_map.insert(
                                write_pc,
                                SourceLineInfo {
                                    line_number: line,
                                    source_text: raw.clone(),
                                    label: if i == 0 { label.clone() } else { None },
                                },
                            );
                            write_pc += 1;
                        }
                        Err(e) => errors.push(AssemblerError {
                            line_number: line,
                            message: e,
                        }),
                    }
                }
            }
            ParsedItem::Ascii {
                line,
                raw,
                label,
                bytes,
            } => {
                for (i, b) in bytes.into_iter().enumerate() {
                    write_word(&mut words, write_pc, b as u32);
                    source_map.insert(
                        write_pc,
                        SourceLineInfo {
                            line_number: line,
                            source_text: raw.clone(),
                            label: if i == 0 { label.clone() } else { None },
                        },
                    );
                    write_pc += 1;
                }
            }
            ParsedItem::Instruction {
                line,
                raw,
                label,
                mnemonic,
                operands,
            } => {
                let Some(inst) = isa.find_instruction(&mnemonic) else {
                    continue;
                };
                let op_bits = (inst.opcode & op_mask) << op_shift;
                let payload_bits = op_shift;

                let encoded = match inst.format {
                    OperandFormat::NoOperands => {
                        if !operands.is_empty() {
                            Err(format!("'{}' takes no operands", inst.mnemonic))
                        } else {
                            Ok(op_bits)
                        }
                    }
                    OperandFormat::Imm => {
                        if operands.len() != 1 {
                            Err(format!(
                                "'{}' expects 1 immediate/label operand",
                                inst.mnemonic
                            ))
                        } else {
                            let imm_mask = if payload_bits >= 32 {
                                u32::MAX
                            } else {
                                (1u32 << payload_bits) - 1
                            };
                            resolve_value(&operands[0], &symbols).map(|v| op_bits | (v & imm_mask))
                        }
                    }
                    OperandFormat::Reg => {
                        if operands.len() != 1 {
                            Err(format!("'{}' expects 1 register operand", inst.mnemonic))
                        } else {
                            let rd_shift = payload_bits.saturating_sub(4);
                            parse_register(&operands[0])
                                .map(|rd| op_bits | ((rd & 0xF) << rd_shift))
                        }
                    }
                    OperandFormat::RegImm => {
                        if operands.len() != 2 {
                            Err(format!(
                                "'{}' expects 2 operands: Rd, imm/label",
                                inst.mnemonic
                            ))
                        } else {
                            let rd_shift = payload_bits.saturating_sub(4);
                            let imm_bits = rd_shift;
                            let imm_mask = if imm_bits >= 32 {
                                u32::MAX
                            } else {
                                (1u32 << imm_bits) - 1
                            };
                            match (
                                parse_register(&operands[0]),
                                resolve_value(&operands[1], &symbols),
                            ) {
                                (Ok(rd), Ok(imm)) => {
                                    Ok(op_bits | ((rd & 0xF) << rd_shift) | (imm & imm_mask))
                                }
                                (Err(e), _) | (_, Err(e)) => Err(e),
                            }
                        }
                    }
                    OperandFormat::RegReg => {
                        if operands.len() != 2 {
                            Err(format!("'{}' expects 2 registers: Rd, Rs1", inst.mnemonic))
                        } else {
                            let rd_shift = payload_bits.saturating_sub(4);
                            let rs1_shift = payload_bits.saturating_sub(8);
                            match (parse_register(&operands[0]), parse_register(&operands[1])) {
                                (Ok(rd), Ok(rs1)) => Ok(op_bits
                                    | ((rd & 0xF) << rd_shift)
                                    | ((rs1 & 0xF) << rs1_shift)),
                                (Err(e), _) | (_, Err(e)) => Err(e),
                            }
                        }
                    }
                    OperandFormat::RegRegReg => {
                        if operands.len() != 3 {
                            Err(format!(
                                "'{}' expects 3 registers: Rd, Rs1, Rs2",
                                inst.mnemonic
                            ))
                        } else {
                            let rd_shift = payload_bits.saturating_sub(4);
                            let rs1_shift = payload_bits.saturating_sub(8);
                            let rs2_shift = payload_bits.saturating_sub(12);
                            match (
                                parse_register(&operands[0]),
                                parse_register(&operands[1]),
                                parse_register(&operands[2]),
                            ) {
                                (Ok(rd), Ok(rs1), Ok(rs2)) => Ok(op_bits
                                    | ((rd & 0xF) << rd_shift)
                                    | ((rs1 & 0xF) << rs1_shift)
                                    | ((rs2 & 0xF) << rs2_shift)),
                                (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(e),
                            }
                        }
                    }
                };

                match encoded {
                    Ok(word) => {
                        write_word(&mut words, write_pc, word);
                        source_map.insert(
                            write_pc,
                            SourceLineInfo {
                                line_number: line,
                                source_text: raw,
                                label,
                            },
                        );
                        write_pc += 1;
                    }
                    Err(msg) => errors.push(AssemblerError {
                        line_number: line,
                        message: msg,
                    }),
                }
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    Ok(AssembledProgram {
        words,
        word_bits: isa.word_bits,
        source_map,
        symbols,
    })
}

/// Disassembles a single machine word using the active `IsaDefinition`.
pub fn disassemble_word(word: u32, isa: &IsaDefinition) -> String {
    let op_shift = (isa.word_bits - isa.opcode_bits) as u32;
    let op_mask = if isa.opcode_bits >= 32 {
        u32::MAX
    } else {
        (1u32 << isa.opcode_bits) - 1
    };
    let opcode = (word >> op_shift) & op_mask;
    let payload_bits = op_shift;
    let payload_mask = if payload_bits >= 32 {
        u32::MAX
    } else {
        (1u32 << payload_bits) - 1
    };
    let payload = word & payload_mask;

    if let Some(inst) = isa.instructions.iter().find(|i| i.opcode == opcode) {
        match inst.format {
            OperandFormat::NoOperands => inst.mnemonic.clone(),
            OperandFormat::Imm => format!("{} 0x{:X}", inst.mnemonic, payload),
            OperandFormat::Reg => {
                let rd = (payload >> payload_bits.saturating_sub(4)) & 0xF;
                format!("{} R{}", inst.mnemonic, rd)
            }
            OperandFormat::RegImm => {
                let rd_shift = payload_bits.saturating_sub(4);
                let rd = (payload >> rd_shift) & 0xF;
                let imm_mask = (1u32 << rd_shift).saturating_sub(1);
                let imm = payload & imm_mask;
                format!("{} R{}, 0x{:X}", inst.mnemonic, rd, imm)
            }
            OperandFormat::RegReg => {
                let rd = (payload >> payload_bits.saturating_sub(4)) & 0xF;
                let rs1 = (payload >> payload_bits.saturating_sub(8)) & 0xF;
                format!("{} R{}, R{}", inst.mnemonic, rd, rs1)
            }
            OperandFormat::RegRegReg => {
                let rd = (payload >> payload_bits.saturating_sub(4)) & 0xF;
                let rs1 = (payload >> payload_bits.saturating_sub(8)) & 0xF;
                let rs2 = (payload >> payload_bits.saturating_sub(12)) & 0xF;
                format!("{} R{}, R{}, R{}", inst.mnemonic, rd, rs1, rs2)
            }
        }
    } else {
        format!(".word 0x{:X}", word & isa.word_mask())
    }
}
