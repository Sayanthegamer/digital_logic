pub use crate::editor::math::{Color, Rect, Vec2, vec2};
use crate::engine::{ChipBlueprint, ComponentType, PeripheralConfig};

/// Vertical header band reserved at the top of packaged `SubChip` ICs so pin 0 never collides with the chip title.
pub const SUBCHIP_HEADER_H: f32 = 24.0;
/// Horizontal external metallic pin lead length extending from the IC chassis to each terminal pad.
pub const SUBCHIP_PIN_LEAD: f32 = 7.0;

pub mod serde_vec2 {
    use crate::editor::math::Vec2;
    use serde::{self, Deserialize, Deserializer, Serializer};

    pub fn serialize<S>(vec: &Vec2, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let tup = (vec.x, vec.y);
        serde::Serialize::serialize(&tup, serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Vec2, D::Error>
    where
        D: Deserializer<'de>,
    {
        let tup: (f32, f32) = Deserialize::deserialize(deserializer)?;
        Ok(Vec2::new(tup.0, tup.1))
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VisualComponent {
    pub id: usize,
    pub comp_type: ComponentType,
    #[serde(with = "serde_vec2")]
    pub pos: Vec2,
    pub width: f32,
    pub height: f32,
    pub label: String,
    pub clock_period: Option<usize>, // Localized period in ticks (only for Clock)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus_width: Option<usize>, // Width of the bus (only for BusJoiner/BusSplitter)
    /// Per-component colour override (RGBA). None = use theme default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[f32; 4]>,
    /// Optional peripheral configuration (for ROM, RAM, Display, Keyboard, UART).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peripheral_cfg: Option<PeripheralConfig>,
}

impl VisualComponent {
    pub fn bus_width(&self) -> usize {
        self.bus_width.unwrap_or(4)
    }

    pub fn port_counts(&self, library: &[ChipBlueprint]) -> (usize, usize) {
        self.comp_type.get_port_counts_with_cfg(
            self.bus_width,
            self.peripheral_cfg.as_ref(),
            library,
        )
    }

    pub fn input_port_pos(&self, port_idx: usize, num_inputs: usize) -> Vec2 {
        if self.comp_type == ComponentType::Junction {
            // Treat a Junction as a thin bar (either horizontal or vertical).
            let horizontal = self.width >= self.height;
            if horizontal {
                // input = left end
                return Vec2::new(self.pos.x, self.pos.y + self.height / 2.0);
            }
            // input = top end
            return Vec2::new(self.pos.x + self.width / 2.0, self.pos.y);
        }
        if num_inputs == 0 {
            return self.pos;
        }
        let top_pad = if (matches!(self.comp_type, ComponentType::SubChip(_))
            || self.comp_type.is_peripheral())
            && self.height > 36.0
        {
            SUBCHIP_HEADER_H
        } else {
            0.0
        };
        let body_h = (self.height - top_pad).max(12.0);
        let spacing = body_h / (num_inputs + 1) as f32;
        let y = self.pos.y + top_pad + spacing * (port_idx + 1) as f32;
        Vec2::new(self.pos.x, y)
    }

    pub fn output_port_pos(&self, port_idx: usize, num_outputs: usize) -> Vec2 {
        if self.comp_type == ComponentType::Junction {
            // Treat a Junction as a thin bar (either horizontal or vertical).
            let horizontal = self.width >= self.height;
            if horizontal {
                // output = right end
                return Vec2::new(self.pos.x + self.width, self.pos.y + self.height / 2.0);
            }
            // output = bottom end
            return Vec2::new(self.pos.x + self.width / 2.0, self.pos.y + self.height);
        }
        if num_outputs == 0 {
            return self.pos + Vec2::new(self.width, 0.0);
        }
        let top_pad = if (matches!(self.comp_type, ComponentType::SubChip(_))
            || self.comp_type.is_peripheral())
            && self.height > 36.0
        {
            SUBCHIP_HEADER_H
        } else {
            0.0
        };
        let body_h = (self.height - top_pad).max(12.0);
        let spacing = body_h / (num_outputs + 1) as f32;
        let y = self.pos.y + top_pad + spacing * (port_idx + 1) as f32;
        Vec2::new(self.pos.x + self.width, y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, Hash)]
pub struct VisualConnection {
    pub src_comp_id: usize,
    pub src_port: usize,
    pub tgt_comp_id: usize,
    pub tgt_port: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ActiveTool {
    PlaceComponent(ComponentType),
    PlaceAnnotation,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TextAnnotation {
    pub text: String,
    #[serde(with = "serde_vec2")]
    pub pos: Vec2,
}
