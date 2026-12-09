use serde::{Deserialize, Serialize};

pub const ZONE_COUNT: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    #[default]
    Static,
    Breath,
    WaveLeft,
    WaveRight,
    Hue,
}

impl Effect {
    pub const ALL: [Self; 5] = [
        Self::Static,
        Self::Breath,
        Self::WaveLeft,
        Self::WaveRight,
        Self::Hue,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Static => 0,
            Self::Breath => 1,
            Self::WaveLeft => 2,
            Self::WaveRight => 3,
            Self::Hue => 4,
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Static => "Solid",
            Self::Breath => "Pulse",
            Self::WaveLeft => "Wave L",
            Self::WaveRight => "Wave R",
            Self::Hue => "Hue",
        }
    }

    pub const fn uses_zone_colors(self) -> bool {
        matches!(self, Self::Static | Self::Breath)
    }

    pub const fn uses_speed(self) -> bool {
        !matches!(self, Self::Static)
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::Static => 0x01,
            Self::Breath => 0x03,
            Self::WaveLeft | Self::WaveRight => 0x04,
            Self::Hue => 0x06,
        }
    }

    pub const fn wave_flags(self) -> (u8, u8) {
        match self {
            Self::WaveLeft => (0, 1),
            Self::WaveRight => (1, 0),
            _ => (0, 0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Brightness {
    Low,
    #[default]
    High,
}

impl Brightness {
    pub const fn code(self) -> u8 {
        match self {
            Self::Low => 1,
            Self::High => 2,
        }
    }

    pub const fn level(self) -> f32 {
        match self {
            Self::Low => 0.58,
            Self::High => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightingState {
    pub zones: [Rgb; ZONE_COUNT],
    pub brightness: Brightness,
    pub effect: Effect,
    pub speed: u8,
    pub enabled: bool,
}

impl Default for LightingState {
    fn default() -> Self {
        Self {
            zones: [
                Rgb::new(124, 92, 255),
                Rgb::new(61, 169, 255),
                Rgb::new(34, 211, 238),
                Rgb::new(244, 114, 182),
            ],
            brightness: Brightness::High,
            effect: Effect::Static,
            speed: 2,
            enabled: true,
        }
    }
}

impl LightingState {
    pub fn normalized(mut self) -> Self {
        self.speed = self.speed.clamp(1, 4);
        self
    }

    pub fn display_colors(self) -> [Rgb; ZONE_COUNT] {
        if self.enabled {
            self.zones
        } else {
            [Rgb::default(); ZONE_COUNT]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Brightness, Effect, LightingState};

    #[test]
    fn normalizes_speed_into_hardware_range() {
        let state = LightingState {
            speed: 9,
            ..LightingState::default()
        };
        assert_eq!(state.normalized().speed, 4);
    }

    #[test]
    fn maps_hardware_codes_from_research() {
        assert_eq!(Effect::Static.code(), 0x01);
        assert_eq!(Effect::Breath.code(), 0x03);
        assert_eq!(Effect::WaveLeft.code(), 0x04);
        assert_eq!(Effect::WaveLeft.wave_flags(), (0, 1));
        assert_eq!(Effect::WaveRight.wave_flags(), (1, 0));
        assert_eq!(Effect::Hue.code(), 0x06);
        assert_eq!(Brightness::Low.code(), 1);
        assert_eq!(Brightness::High.code(), 2);
    }
}
