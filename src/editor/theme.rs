use crate::editor::math::Color;
use egui::Color32;

// --- Colors ---

pub struct ThemeColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl ThemeColor {
    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn mq(&self) -> Color {
        Color::new(self.r, self.g, self.b, self.a)
    }

    pub fn mq_with_alpha(&self, alpha: f32) -> Color {
        Color::new(self.r, self.g, self.b, alpha)
    }

    pub fn egui(&self) -> Color32 {
        Color32::from_rgba_unmultiplied(
            (self.r * 255.0).round() as u8,
            (self.g * 255.0).round() as u8,
            (self.b * 255.0).round() as u8,
            (self.a * 255.0).round() as u8,
        )
    }

    pub fn egui_with_alpha(&self, alpha: f32) -> Color32 {
        Color32::from_rgba_unmultiplied(
            (self.r * 255.0).round() as u8,
            (self.g * 255.0).round() as u8,
            (self.b * 255.0).round() as u8,
            (alpha.clamp(0.0, 1.0) * 255.0).round() as u8,
        )
    }

    pub fn to_hex(&self) -> String {
        format!(
            "#{:02X}{:02X}{:02X}",
            (self.r * 255.0).round() as u8,
            (self.g * 255.0).round() as u8,
            (self.b * 255.0).round() as u8
        )
    }
}

// Surface Palette (Deep Obsidian Silicon Workbench)
pub const BG_CANVAS: ThemeColor = ThemeColor::new(0.051, 0.063, 0.086, 1.0); // #0D1016 Deep Canvas
pub const BG_PANEL: ThemeColor = ThemeColor::new(0.078, 0.094, 0.129, 1.0); // #141821 Panel Chrome
pub const BG_SURFACE: ThemeColor = ThemeColor::new(0.110, 0.133, 0.188, 1.0); // #1C2230 Elevated Surface
pub const BORDER: ThemeColor = ThemeColor::new(0.173, 0.208, 0.290, 1.0); // #2C354A Crisp Hairline
pub const BORDER_SUBTLE: ThemeColor = ThemeColor::new(0.137, 0.165, 0.231, 1.0); // #232A3B

// Text Hierarchy
pub const TEXT_PRIMARY: ThemeColor = ThemeColor::new(0.875, 0.902, 0.925, 1.0); // #DFE6EC
pub const TEXT_SECONDARY: ThemeColor = ThemeColor::new(0.518, 0.569, 0.627, 1.0); // #8491A0

// 4-State Electrical Signal Palette
pub const SIGNAL_FLOATING: ThemeColor = ThemeColor::new(0.294, 0.333, 0.388, 1.0); // #4B5563 Hi-Z / Floating (0b00)
pub const SIGNAL_LOW: ThemeColor = ThemeColor::new(0.392, 0.455, 0.545, 1.0); // #64748B Driven Low (0b01)
pub const SIGNAL_HIGH: ThemeColor = ThemeColor::new(0.00, 0.831, 1.00, 1.0); // #00D4FF Luminous Cyan High (0b10)
pub const SIGNAL_CONTENTION: ThemeColor = ThemeColor::new(1.00, 0.200, 0.400, 1.0); // #FF3366 Crimson Contention (0b11)

#[inline]
pub fn subchip_accent_color(name: &str) -> &'static ThemeColor {
    const PALETTE: &[ThemeColor] = &[
        ThemeColor::new(0.424, 0.486, 1.00, 1.0), // Indigo
        ThemeColor::new(0.00, 0.72, 0.92, 1.0),   // Sky Cyan
        ThemeColor::new(0.20, 0.80, 0.56, 1.0),   // Mint Emerald
        ThemeColor::new(0.96, 0.65, 0.22, 1.0),   // Warm Amber
        ThemeColor::new(0.68, 0.52, 0.98, 1.0),   // Violet
        ThemeColor::new(0.95, 0.45, 0.55, 1.0),   // Coral Rose
        ThemeColor::new(0.18, 0.78, 0.78, 1.0),   // Teal
    ];
    let mut hash: u32 = 2_166_136_261;
    for b in name.as_bytes() {
        hash ^= *b as u32;
        hash = hash.wrapping_mul(16_777_619);
    }
    &PALETTE[(hash as usize) % PALETTE.len()]
}

#[inline]
pub fn signal_color_for_state(state: u8) -> &'static ThemeColor {
    match state {
        0b00 => &SIGNAL_FLOATING,
        0b01 => &SIGNAL_LOW,
        0b10 => &SIGNAL_HIGH,
        _ => &SIGNAL_CONTENTION,
    }
}

// Accents
pub const ACCENT_PRIMARY: ThemeColor = SIGNAL_HIGH;
pub const ACCENT_ACTIVE: ThemeColor = ThemeColor::new(0.15, 0.85, 0.40, 1.0); // #26D966
pub const ACCENT_ERROR: ThemeColor = SIGNAL_CONTENTION;
pub const ACCENT_INACTIVE: ThemeColor = SIGNAL_LOW;
pub const ACCENT_GENERIC: ThemeColor = SIGNAL_FLOATING;

// Component Specific Identities
pub const COMP_NAND: ThemeColor = ThemeColor::new(1.0, 0.55, 0.15, 1.0); // Warm Amber (#FF8C26)
pub const COMP_CLOCK: ThemeColor = SIGNAL_HIGH; // Electric Cyan
pub const COMP_SUBCHIP: ThemeColor = ThemeColor::new(0.424, 0.486, 1.00, 1.0); // Royal Indigo (#6C7CFF)
pub const COMP_TRISTATE: ThemeColor = ThemeColor::new(0.655, 0.545, 0.980, 1.0); // Soft Violet (#A78BFA)
pub const COMP_SEVENSEG: ThemeColor = ThemeColor::new(1.00, 0.231, 0.306, 1.0); // Ruby LED (#FF3B4E)
pub const COMP_ROM: ThemeColor = ThemeColor::new(0.96, 0.65, 0.14, 1.0); // Gold Amber (#F5A623)
pub const COMP_RAM: ThemeColor = ThemeColor::new(0.18, 0.80, 0.44, 1.0); // Emerald (#2ECC71)
pub const COMP_DISPLAY: ThemeColor = ThemeColor::new(0.00, 0.72, 1.00, 1.0); // Cyan (#00B8FF)
pub const COMP_KEYBOARD: ThemeColor = ThemeColor::new(0.68, 0.55, 0.98, 1.0); // Lavender (#AD8CFA)
pub const COMP_UART: ThemeColor = ThemeColor::new(0.95, 0.45, 0.35, 1.0); // Coral (#F27359)

// Spacing & Layout Constants
pub const PADDING_SMALL: f32 = 4.0;
pub const PADDING_BASE: f32 = 8.0;
pub const PADDING_LARGE: f32 = 16.0;

// Icon Unicode Constants (Material Icons)
pub const ICON_PLAY: &str = "\u{e037}"; // play_arrow
pub const ICON_PAUSE: &str = "\u{e034}"; // pause
pub const ICON_STOP: &str = "\u{e047}"; // stop
pub const ICON_DELETE: &str = "\u{e872}"; // delete
pub const ICON_ADD: &str = "\u{e145}"; // add
pub const ICON_UNDO: &str = "\u{e166}"; // undo
pub const ICON_SETTINGS: &str = "\u{e8b8}"; // settings
pub const ICON_SAVE: &str = "\u{e161}"; // save
pub const ICON_INFO: &str = "\u{e88e}"; // info
pub const ICON_WARNING: &str = "\u{e002}"; // warning
pub const ICON_FOLDER: &str = "\u{e2c7}"; // folder
pub const ICON_EDIT: &str = "\u{e3c9}"; // edit
pub const ICON_SEARCH: &str = "\u{e8b6}"; // search
pub const ICON_CLOSE: &str = "\u{e5cd}"; // close
pub const ICON_CLEAR: &str = "\u{e14c}"; // clear
pub const ICON_REDO: &str = "\u{e15a}"; // redo
pub const ICON_RECENTER: &str = "\u{e55c}"; // pin_drop / filter_center_focus
pub const ICON_REFRESH: &str = "\u{e5d5}"; // refresh
pub const ICON_IMAGE: &str = "\u{e3f4}"; // image / export picture
pub const ICON_HOME: &str = "\u{e88a}"; // home
pub const ICON_MENU: &str = "\u{e5d2}"; // menu
pub const ICON_BACK: &str = "\u{e5c4}"; // arrow_back
pub const ICON_EXIT: &str = "\u{e879}"; // exit_to_app
pub const ICON_STEP: &str = "\u{e044}"; // skip_next
pub const ICON_WAVES: &str = "\u{e1b8}"; // graphic_eq
pub const ICON_MONITOR: &str = "\u{e30b}"; // tv / display monitor
pub const ICON_TERMINAL: &str = "\u{eb8e}"; // terminal
pub const ICON_SIDEBAR: &str = "\u{f114}"; // view_sidebar
pub const ICON_INSPECTOR: &str = "\u{e429}"; // tune
pub const ICON_SPEED: &str = "\u{e9e4}"; // speed
pub const ICON_ARRANGE: &str = "\u{e9f4}"; // hub
pub const ICON_CMD: &str = "\u{eae7}"; // keyboard_command_key
pub const ICON_POPOUT: &str = "\u{e89e}"; // open_in_new
pub const ICON_PIN: &str = "\u{f10d}"; // push_pin
pub const ICON_CHEVRON_LEFT: &str = "\u{e5cb}"; // chevron_left
pub const ICON_CHEVRON_RIGHT: &str = "\u{e5cc}"; // chevron_right
pub const ICON_CHECK: &str = "\u{e5ca}"; // check

#[inline]
pub fn font_semibold(size: f32) -> egui::FontId {
    egui::FontId::new(size, egui::FontFamily::Name("semibold".into()))
}

#[inline]
pub fn semibold_family_for_ctx(ctx: &egui::Context) -> egui::FontFamily {
    let target = egui::FontFamily::Name("semibold".into());
    if ctx.fonts(|f| f.families().contains(&target)) {
        target
    } else {
        egui::FontFamily::Proportional
    }
}

#[inline]
pub fn font_semibold_for_ctx(ctx: &egui::Context, size: f32) -> egui::FontId {
    egui::FontId::new(size, semibold_family_for_ctx(ctx))
}
