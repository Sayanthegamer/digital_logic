use super::types::ComponentType;
use std::collections::VecDeque;
use std::sync::Arc;

pub const UART_RING_CAP: usize = 8192;

pub const KEYBOARD_BIT_W: u16 = 1 << 0;
pub const KEYBOARD_BIT_A: u16 = 1 << 1;
pub const KEYBOARD_BIT_S: u16 = 1 << 2;
pub const KEYBOARD_BIT_D: u16 = 1 << 3;
pub const KEYBOARD_BIT_UP: u16 = 1 << 4;
pub const KEYBOARD_BIT_DOWN: u16 = 1 << 5;
pub const KEYBOARD_BIT_LEFT: u16 = 1 << 6;
pub const KEYBOARD_BIT_RIGHT: u16 = 1 << 7;
pub const KEYBOARD_BIT_SPACE: u16 = 1 << 8;
pub const KEYBOARD_BIT_ENTER: u16 = 1 << 9;
pub const KEYBOARD_BIT_SHIFT: u16 = 1 << 10;
pub const KEYBOARD_BIT_ESC: u16 = 1 << 11;
pub const KEYBOARD_BIT_SPARE0: u16 = 1 << 12;
pub const KEYBOARD_BIT_SPARE1: u16 = 1 << 13;
pub const KEYBOARD_BIT_SPARE2: u16 = 1 << 14;
pub const KEYBOARD_BIT_SPARE3: u16 = 1 << 15;

pub const KEYBOARD_PIN_NAMES: [&str; 16] = [
    "W", "A", "S", "D", "UP", "DN", "LT", "RT", "SPC", "ENT", "SHF", "ESC", "K12", "K13", "K14",
    "K15",
];

pub const RGBA_BLACK: u32 = 0x0000_00FF;
pub const RGBA_WHITE: u32 = 0xFFFF_FFFF;

#[inline]
pub const fn rgba8888(r: u8, g: u8, b: u8, a: u8) -> u32 {
    ((r as u32) << 24) | ((g as u32) << 16) | ((b as u32) << 8) | (a as u32)
}

#[inline]
pub const fn unpack_rgba8888(px: u32) -> [u8; 4] {
    [
        (px >> 24) as u8,
        (px >> 16) as u8,
        (px >> 8) as u8,
        px as u8,
    ]
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, Default,
)]
pub enum DisplayColorMode {
    #[default]
    Mono1Bit,
    Rgb332,
    Rgb565,
}

impl DisplayColorMode {
    #[inline]
    pub const fn color_bits(self) -> u8 {
        match self {
            DisplayColorMode::Mono1Bit => 1,
            DisplayColorMode::Rgb332 => 8,
            DisplayColorMode::Rgb565 => 16,
        }
    }

    #[inline]
    pub const fn label(self) -> &'static str {
        match self {
            DisplayColorMode::Mono1Bit => "1-bit Mono",
            DisplayColorMode::Rgb332 => "RGB332 (8-bit)",
            DisplayColorMode::Rgb565 => "RGB565 (16-bit)",
        }
    }
}

#[inline]
pub fn decode_pixel_color(raw: u32, mode: DisplayColorMode) -> u32 {
    match mode {
        DisplayColorMode::Mono1Bit => {
            if (raw & 1) != 0 {
                RGBA_WHITE
            } else {
                RGBA_BLACK
            }
        }
        DisplayColorMode::Rgb332 => {
            let r3 = ((raw >> 5) & 0x07) as u8;
            let g3 = ((raw >> 2) & 0x07) as u8;
            let b2 = (raw & 0x03) as u8;
            let r = (r3 << 5) | (r3 << 2) | (r3 >> 1);
            let g = (g3 << 5) | (g3 << 2) | (g3 >> 1);
            let b = b2 * 85;
            rgba8888(r, g, b, 255)
        }
        DisplayColorMode::Rgb565 => {
            let r5 = ((raw >> 11) & 0x1F) as u8;
            let g6 = ((raw >> 5) & 0x3F) as u8;
            let b5 = (raw & 0x1F) as u8;
            let r = (r5 << 3) | (r5 >> 2);
            let g = (g6 << 2) | (g6 >> 4);
            let b = (b5 << 3) | (b5 >> 2);
            rgba8888(r, g, b, 255)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PeripheralConfig {
    Rom {
        addr_bits: u8,
        data_bits: u8,
        #[serde(default)]
        data: Vec<u32>,
    },
    Ram {
        addr_bits: u8,
        data_bits: u8,
        #[serde(default)]
        initial_data: Vec<u32>,
    },
    Display {
        width: u16,
        height: u16,
        #[serde(default)]
        color_mode: DisplayColorMode,
    },
    Keyboard,
    UartTx,
}

impl PeripheralConfig {
    pub fn default_for(comp_type: ComponentType) -> Option<Self> {
        match comp_type {
            ComponentType::Rom => Some(PeripheralConfig::Rom {
                addr_bits: 8,
                data_bits: 8,
                data: Vec::new(),
            }),
            ComponentType::Ram => Some(PeripheralConfig::Ram {
                addr_bits: 8,
                data_bits: 8,
                initial_data: Vec::new(),
            }),
            ComponentType::Display => Some(PeripheralConfig::Display {
                width: 64,
                height: 64,
                color_mode: DisplayColorMode::Mono1Bit,
            }),
            ComponentType::Keyboard => Some(PeripheralConfig::Keyboard),
            ComponentType::Uart => Some(PeripheralConfig::UartTx),
            _ => None,
        }
    }

    #[inline]
    pub const fn normalize_data_bits(bits: u8) -> u8 {
        match bits {
            0..=4 => 4,
            5..=8 => 8,
            9..=16 => 16,
            _ => 32,
        }
    }

    #[inline]
    pub const fn bits_for_dim(dim: u16) -> u8 {
        let clamped = if dim < 2 { 2 } else { dim };
        ((clamped - 1) as u32).ilog2() as u8 + 1
    }

    #[inline]
    pub const fn data_mask(data_bits: u8) -> u32 {
        match data_bits {
            4 => 0xF,
            8 => 0xFF,
            16 => 0xFFFF,
            _ => u32::MAX,
        }
    }

    pub fn sanitized(&self) -> Self {
        match self {
            PeripheralConfig::Rom {
                addr_bits,
                data_bits,
                data,
            } => PeripheralConfig::Rom {
                addr_bits: (*addr_bits).clamp(4, 20),
                data_bits: Self::normalize_data_bits(*data_bits),
                data: data.clone(),
            },
            PeripheralConfig::Ram {
                addr_bits,
                data_bits,
                initial_data,
            } => PeripheralConfig::Ram {
                addr_bits: (*addr_bits).clamp(4, 20),
                data_bits: Self::normalize_data_bits(*data_bits),
                initial_data: initial_data.clone(),
            },
            PeripheralConfig::Display {
                width,
                height,
                color_mode,
            } => PeripheralConfig::Display {
                width: (*width).clamp(16, 320),
                height: (*height).clamp(16, 240),
                color_mode: *color_mode,
            },
            PeripheralConfig::Keyboard => PeripheralConfig::Keyboard,
            PeripheralConfig::UartTx => PeripheralConfig::UartTx,
        }
    }

    pub fn port_counts(&self) -> (usize, usize) {
        match self.sanitized() {
            PeripheralConfig::Rom {
                addr_bits,
                data_bits,
                ..
            } => (addr_bits as usize + 1, data_bits as usize),
            PeripheralConfig::Ram {
                addr_bits,
                data_bits,
                ..
            } => (
                addr_bits as usize + data_bits as usize + 3,
                data_bits as usize,
            ),
            PeripheralConfig::Display {
                width,
                height,
                color_mode,
            } => {
                let x_bits = Self::bits_for_dim(width) as usize;
                let y_bits = Self::bits_for_dim(height) as usize;
                let c_bits = color_mode.color_bits() as usize;
                (x_bits + y_bits + c_bits + 3, 0)
            }
            PeripheralConfig::Keyboard => (0, 16),
            PeripheralConfig::UartTx => (9, 0),
        }
    }

    pub fn input_pin_names(&self) -> Vec<String> {
        match self.sanitized() {
            PeripheralConfig::Rom { addr_bits, .. } => {
                let mut names: Vec<String> = (0..addr_bits).map(|i| format!("A{i}")).collect();
                names.push("OE".to_string());
                names
            }
            PeripheralConfig::Ram {
                addr_bits,
                data_bits,
                ..
            } => {
                let mut names: Vec<String> = (0..addr_bits).map(|i| format!("A{i}")).collect();
                for i in 0..data_bits {
                    names.push(format!("DIN{i}"));
                }
                names.push("WE".to_string());
                names.push("OE".to_string());
                names.push("CLK".to_string());
                names
            }
            PeripheralConfig::Display {
                width,
                height,
                color_mode,
            } => {
                let xb = Self::bits_for_dim(width);
                let yb = Self::bits_for_dim(height);
                let cb = color_mode.color_bits();
                let mut names = Vec::with_capacity((xb + yb + cb + 3) as usize);
                for i in 0..xb {
                    names.push(format!("X{i}"));
                }
                for i in 0..yb {
                    names.push(format!("Y{i}"));
                }
                for i in 0..cb {
                    names.push(format!("C{i}"));
                }
                names.push("WE".to_string());
                names.push("CLK".to_string());
                names.push("CLR".to_string());
                names
            }
            PeripheralConfig::Keyboard => Vec::new(),
            PeripheralConfig::UartTx => {
                let mut names: Vec<String> = (0..8).map(|i| format!("D{i}")).collect();
                names.push("CLK".to_string());
                names
            }
        }
    }

    pub fn output_pin_names(&self) -> Vec<String> {
        match self.sanitized() {
            PeripheralConfig::Rom { data_bits, .. } => {
                (0..data_bits).map(|i| format!("D{i}")).collect()
            }
            PeripheralConfig::Ram { data_bits, .. } => {
                (0..data_bits).map(|i| format!("DOUT{i}")).collect()
            }
            PeripheralConfig::Display { .. } | PeripheralConfig::UartTx => Vec::new(),
            PeripheralConfig::Keyboard => {
                KEYBOARD_PIN_NAMES.iter().map(|s| s.to_string()).collect()
            }
        }
    }

    pub fn capacity_label(&self) -> String {
        match self.sanitized() {
            PeripheralConfig::Rom {
                addr_bits,
                data_bits,
                ..
            }
            | PeripheralConfig::Ram {
                addr_bits,
                data_bits,
                ..
            } => {
                let words = 1usize << addr_bits;
                let total_bytes = (words * data_bits as usize) / 8;
                if total_bytes >= 1024 * 1024 {
                    format!("{} MB ({}b)", total_bytes / (1024 * 1024), data_bits)
                } else if total_bytes >= 1024 && words >= 1024 {
                    format!("{} KB ({}b)", total_bytes / 1024, data_bits)
                } else {
                    format!("{} × {}b", words, data_bits)
                }
            }
            PeripheralConfig::Display {
                width,
                height,
                color_mode,
            } => format!("{}×{} • {}b", width, height, color_mode.color_bits()),
            PeripheralConfig::Keyboard => "16-KEY".to_string(),
            PeripheralConfig::UartTx => "8N1 TX".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DisplayFrame {
    pub width: u16,
    pub height: u16,
    pub pixels: Vec<u32>,
    pub generation: u64,
}

#[derive(Debug, Clone)]
pub struct MemoryWindow {
    pub comp_id: usize,
    pub start: usize,
    pub total_words: usize,
    pub data_bits: u8,
    pub words: Vec<u32>,
}

#[derive(Debug, Clone)]
pub enum PeripheralKind {
    Rom {
        addr_bits: u8,
        data_bits: u8,
        memory: Arc<Vec<u32>>,
        last_addr: Option<usize>,
    },
    Ram {
        addr_bits: u8,
        data_bits: u8,
        memory: Arc<Vec<u32>>,
        last_addr: Option<usize>,
    },
    Display {
        width: u16,
        height: u16,
        color_mode: DisplayColorMode,
        pixels: Arc<Vec<u32>>,
        dirty: bool,
        generation: u64,
    },
    Keyboard {
        key_mask: u16,
    },
    UartTx {
        buffer: VecDeque<u8>,
        dirty: bool,
    },
}

#[derive(Debug, Clone)]
pub struct PeripheralDevice {
    pub visual_id: usize,
    pub input_gates: Vec<usize>,
    pub output_gates: Vec<usize>,
    pub prev_clk: u8,
    pub kind: PeripheralKind,
}

impl PeripheralDevice {
    pub fn from_config(
        visual_id: usize,
        cfg: &PeripheralConfig,
        input_gates: Vec<usize>,
        output_gates: Vec<usize>,
    ) -> Self {
        let cfg = cfg.sanitized();
        let kind = match cfg {
            PeripheralConfig::Rom {
                addr_bits,
                data_bits,
                data,
            } => {
                let size = 1usize << addr_bits;
                let mask = PeripheralConfig::data_mask(data_bits);
                let mut mem = vec![0u32; size];
                for (dst, &src) in mem.iter_mut().zip(data.iter()) {
                    *dst = src & mask;
                }
                PeripheralKind::Rom {
                    addr_bits,
                    data_bits,
                    memory: Arc::new(mem),
                    last_addr: None,
                }
            }
            PeripheralConfig::Ram {
                addr_bits,
                data_bits,
                initial_data,
            } => {
                let size = 1usize << addr_bits;
                let mask = PeripheralConfig::data_mask(data_bits);
                let mut mem = vec![0u32; size];
                for (dst, &src) in mem.iter_mut().zip(initial_data.iter()) {
                    *dst = src & mask;
                }
                PeripheralKind::Ram {
                    addr_bits,
                    data_bits,
                    memory: Arc::new(mem),
                    last_addr: None,
                }
            }
            PeripheralConfig::Display {
                width,
                height,
                color_mode,
            } => {
                let pixel_count = width as usize * height as usize;
                PeripheralKind::Display {
                    width,
                    height,
                    color_mode,
                    pixels: Arc::new(vec![RGBA_BLACK; pixel_count]),
                    dirty: true,
                    generation: 1,
                }
            }
            PeripheralConfig::Keyboard => PeripheralKind::Keyboard { key_mask: 0 },
            PeripheralConfig::UartTx => PeripheralKind::UartTx {
                buffer: VecDeque::with_capacity(256),
                dirty: false,
            },
        };

        Self {
            visual_id,
            input_gates,
            output_gates,
            prev_clk: 0b01,
            kind,
        }
    }

    #[inline]
    pub fn last_addr(&self) -> Option<usize> {
        match &self.kind {
            PeripheralKind::Rom { last_addr, .. } | PeripheralKind::Ram { last_addr, .. } => {
                *last_addr
            }
            _ => None,
        }
    }

    #[inline]
    pub fn keyboard_mask(&self) -> Option<u16> {
        match &self.kind {
            PeripheralKind::Keyboard { key_mask } => Some(*key_mask),
            _ => None,
        }
    }

    pub fn is_compatible_for_preserve(&self, other: &PeripheralDevice) -> bool {
        match (&self.kind, &other.kind) {
            (
                PeripheralKind::Ram {
                    addr_bits: a1,
                    data_bits: d1,
                    ..
                },
                PeripheralKind::Ram {
                    addr_bits: a2,
                    data_bits: d2,
                    ..
                },
            ) => a1 == a2 && d1 == d2,
            (
                PeripheralKind::Display {
                    width: w1,
                    height: h1,
                    color_mode: c1,
                    ..
                },
                PeripheralKind::Display {
                    width: w2,
                    height: h2,
                    color_mode: c2,
                    ..
                },
            ) => w1 == w2 && h1 == h2 && c1 == c2,
            (PeripheralKind::Keyboard { .. }, PeripheralKind::Keyboard { .. }) => true,
            (PeripheralKind::UartTx { .. }, PeripheralKind::UartTx { .. }) => true,
            _ => false,
        }
    }

    pub fn preserve_runtime_state_from(&mut self, prev: &mut PeripheralDevice) {
        match (&mut self.kind, &mut prev.kind) {
            (
                PeripheralKind::Ram {
                    memory: dst,
                    last_addr: dst_la,
                    ..
                },
                PeripheralKind::Ram {
                    memory: src,
                    last_addr: src_la,
                    ..
                },
            ) if dst.len() == src.len() => {
                std::mem::swap(dst, src);
                *dst_la = *src_la;
            }
            (
                PeripheralKind::Display {
                    pixels: dst,
                    dirty,
                    generation,
                    ..
                },
                PeripheralKind::Display {
                    pixels: src,
                    generation: src_gen,
                    ..
                },
            ) if dst.len() == src.len() => {
                std::mem::swap(dst, src);
                *dirty = true;
                *generation = (*src_gen).wrapping_add(1).max(1);
            }
            (
                PeripheralKind::Keyboard { key_mask: dst },
                PeripheralKind::Keyboard { key_mask: src },
            ) => {
                *dst = *src;
            }
            (
                PeripheralKind::UartTx { buffer: dst, dirty },
                PeripheralKind::UartTx { buffer: src, .. },
            ) => {
                std::mem::swap(dst, src);
                *dirty = !dst.is_empty();
            }
            _ => {}
        }
    }

    pub fn copy_runtime_state_from(&mut self, prev: &PeripheralDevice) {
        match (&mut self.kind, &prev.kind) {
            (
                PeripheralKind::Ram {
                    memory: dst,
                    last_addr: dst_la,
                    ..
                },
                PeripheralKind::Ram {
                    memory: src,
                    last_addr: src_la,
                    ..
                },
            ) if dst.len() == src.len() => {
                *dst = Arc::clone(src);
                *dst_la = *src_la;
            }
            (
                PeripheralKind::Display {
                    pixels: dst,
                    dirty,
                    generation,
                    ..
                },
                PeripheralKind::Display {
                    pixels: src,
                    generation: src_gen,
                    ..
                },
            ) if dst.len() == src.len() => {
                *dst = Arc::clone(src);
                *dirty = true;
                *generation = (*src_gen).wrapping_add(1).max(1);
            }
            (
                PeripheralKind::Keyboard { key_mask: dst },
                PeripheralKind::Keyboard { key_mask: src },
            ) => {
                *dst = *src;
            }
            (
                PeripheralKind::UartTx { buffer: dst, dirty },
                PeripheralKind::UartTx { buffer: src, .. },
            ) => {
                *dst = src.clone();
                *dirty = !dst.is_empty();
            }
            _ => {}
        }
    }

    pub fn write_memory(&mut self, offset: usize, words: &[u32]) {
        match &mut self.kind {
            PeripheralKind::Rom {
                data_bits, memory, ..
            } => {
                let mask = PeripheralConfig::data_mask(*data_bits);
                let mem = Arc::make_mut(memory);
                for (i, &w) in words.iter().enumerate() {
                    let addr = offset + i;
                    if addr >= mem.len() {
                        break;
                    }
                    mem[addr] = w & mask;
                }
            }
            PeripheralKind::Ram {
                data_bits, memory, ..
            } => {
                let mask = PeripheralConfig::data_mask(*data_bits);
                let mem = Arc::make_mut(memory);
                for (i, &w) in words.iter().enumerate() {
                    let addr = offset + i;
                    if addr >= mem.len() {
                        break;
                    }
                    mem[addr] = w & mask;
                }
            }
            _ => {}
        }
    }

    pub fn read_memory_window(&self, start: usize, len: usize) -> Option<MemoryWindow> {
        match &self.kind {
            PeripheralKind::Rom {
                data_bits, memory, ..
            } => {
                let total_words = memory.len();
                let s = start.min(total_words);
                let e = s.saturating_add(len).min(total_words);
                Some(MemoryWindow {
                    comp_id: self.visual_id,
                    start: s,
                    total_words,
                    data_bits: *data_bits,
                    words: memory[s..e].to_vec(),
                })
            }
            PeripheralKind::Ram {
                data_bits, memory, ..
            } => {
                let total_words = memory.len();
                let s = start.min(total_words);
                let e = s.saturating_add(len).min(total_words);
                Some(MemoryWindow {
                    comp_id: self.visual_id,
                    start: s,
                    total_words,
                    data_bits: *data_bits,
                    words: memory[s..e].to_vec(),
                })
            }
            _ => None,
        }
    }

    pub fn clear_memory(&mut self) {
        match &mut self.kind {
            PeripheralKind::Rom {
                memory, last_addr, ..
            } => {
                Arc::make_mut(memory).fill(0);
                *last_addr = None;
            }
            PeripheralKind::Ram {
                memory, last_addr, ..
            } => {
                Arc::make_mut(memory).fill(0);
                *last_addr = None;
            }
            PeripheralKind::Display {
                pixels,
                dirty,
                generation,
                ..
            } => {
                Arc::make_mut(pixels).fill(RGBA_BLACK);
                *dirty = true;
                *generation = generation.wrapping_add(1);
            }
            PeripheralKind::UartTx { buffer, dirty } => {
                buffer.clear();
                *dirty = true;
            }
            PeripheralKind::Keyboard { key_mask } => {
                *key_mask = 0;
            }
        }
    }

    pub fn uart_string(&self) -> Option<String> {
        if let PeripheralKind::UartTx { ref buffer, .. } = self.kind {
            let bytes: Vec<u8> = buffer.iter().copied().collect();
            Some(String::from_utf8_lossy(&bytes).into_owned())
        } else {
            None
        }
    }
}

#[inline]
pub fn read_bits_from_gates(states: &[u8], gates: &[usize]) -> u32 {
    let mut val = 0u32;
    for (bit, &g) in gates.iter().enumerate() {
        if g < states.len() && states[g] == 0b10 {
            val |= 1u32 << bit;
        }
    }
    val
}

/// Parses `.bin` (raw binary) or `.hex` (Intel HEX or whitespace-separated hex words) into `u32` words.
pub fn parse_memory_file(bytes: &[u8], file_name: &str, data_bits: u8) -> Result<Vec<u32>, String> {
    let mask = PeripheralConfig::data_mask(data_bits);
    let lower = file_name.to_ascii_lowercase();

    if lower.ends_with(".hex")
        && let Ok(text) = std::str::from_utf8(bytes)
    {
        let trimmed = text.trim();
        if trimmed.lines().any(|l| l.trim_start().starts_with(':')) {
            return parse_intel_hex(trimmed, data_bits);
        }
        let mut out = Vec::new();
        for tok in trimmed.split_whitespace() {
            let clean = tok
                .strip_prefix("0x")
                .or_else(|| tok.strip_prefix("0X"))
                .unwrap_or(tok);
            if clean.is_empty() {
                continue;
            }
            let val =
                u32::from_str_radix(clean, 16).map_err(|_| format!("Invalid hex token '{tok}'"))?;
            out.push(val & mask);
        }
        return Ok(out);
    }

    // Raw binary packing (little-endian per word)
    let bytes_per_word = match data_bits {
        4 | 8 => 1,
        16 => 2,
        _ => 4,
    };
    let mut out = Vec::with_capacity(bytes.len().div_ceil(bytes_per_word));
    for chunk in bytes.chunks(bytes_per_word) {
        let mut word = 0u32;
        for (i, &b) in chunk.iter().enumerate() {
            word |= (b as u32) << (i * 8);
        }
        out.push(word & mask);
    }
    Ok(out)
}

fn parse_intel_hex(text: &str, data_bits: u8) -> Result<Vec<u32>, String> {
    let mut byte_map: Vec<(usize, u8)> = Vec::new();
    let mut upper_base: usize = 0;
    let mut max_addr: usize = 0;

    for (line_no, raw_line) in text.lines().enumerate() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if !line.starts_with(':') {
            continue;
        }
        let hex = &line[1..];
        if hex.len() < 10 || hex.len() % 2 != 0 {
            return Err(format!("Malformed Intel HEX line {}", line_no + 1));
        }
        let byte_count =
            usize::from_str_radix(&hex[0..2], 16).map_err(|_| "Invalid byte count".to_string())?;
        let addr_lo =
            usize::from_str_radix(&hex[2..6], 16).map_err(|_| "Invalid address".to_string())?;
        let rec_type =
            u8::from_str_radix(&hex[6..8], 16).map_err(|_| "Invalid record type".to_string())?;
        if hex.len() < 8 + byte_count * 2 + 2 {
            return Err(format!("Truncated Intel HEX line {}", line_no + 1));
        }
        match rec_type {
            0x00 => {
                for i in 0..byte_count {
                    let b = u8::from_str_radix(&hex[8 + i * 2..10 + i * 2], 16)
                        .map_err(|_| "Invalid data byte".to_string())?;
                    let abs = upper_base + addr_lo + i;
                    max_addr = max_addr.max(abs + 1);
                    byte_map.push((abs, b));
                }
            }
            0x01 => break,
            0x02 if byte_count == 2 => {
                let seg = usize::from_str_radix(&hex[8..12], 16)
                    .map_err(|_| "Invalid segment".to_string())?;
                upper_base = seg << 4;
            }
            0x04 if byte_count == 2 => {
                let hi = usize::from_str_radix(&hex[8..12], 16)
                    .map_err(|_| "Invalid extended addr".to_string())?;
                upper_base = hi << 16;
            }
            _ => {}
        }
    }

    let mut flat_bytes = vec![0u8; max_addr];
    for (addr, b) in byte_map {
        if addr < flat_bytes.len() {
            flat_bytes[addr] = b;
        }
    }
    parse_memory_file(&flat_bytes, "image.bin", data_bits)
}
