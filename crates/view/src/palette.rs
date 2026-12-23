use bevy::color::{Color, ColorToComponents, LinearRgba};
use bevy::math::{Vec3, Vec4};
use helsinking_sim::Theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink(pub u32);

impl Ink {
    pub fn linear(self) -> LinearRgba {
        let [_, r, g, b] = self.0.to_be_bytes();
        Color::srgb_u8(r, g, b).to_linear()
    }

    pub fn array(self) -> [f32; 4] {
        self.linear().to_f32_array()
    }

    pub fn vec4(self) -> Vec4 {
        self.linear().to_vec4()
    }

    pub fn color(self) -> Color {
        let [_, r, g, b] = self.0.to_be_bytes();
        Color::srgb_u8(r, g, b)
    }

    pub fn mix(self, other: Self, share: f32) -> Self {
        let blend = |shift: u32| {
            let (a, b) = ((self.0 >> shift & 255) as f32, (other.0 >> shift & 255) as f32);
            ((a + (b - a) * share.clamp(0.0, 1.0)) as u32) << shift
        };
        Self(blend(16) | blend(8) | blend(0))
    }
}

pub const PAPER: Ink = Ink(0xFFF6E3);
pub const INK: Ink = Ink(0x14233A);
pub const BUOY: Ink = Ink(0xF2452D);
pub const SUN: Ink = Ink(0xFFC23A);
pub const SEA: Ink = Ink(0x0E6F94);
pub const FAIRWAY: Ink = Ink(0x1FA36B);

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub theme: Theme,
    pub sun: Vec3,
    pub light: Ink,
    pub shade: Ink,
    pub sky: [Ink; 4],
    pub fog: Ink,
    pub fog_reach: f32,
    pub water: [Ink; 4],
    pub foam: Ink,
    pub glint: Ink,
    pub glitter: f32,
    pub ground: Ink,
    pub rock: Ink,
    pub rock_dark: Ink,
    pub grass: Ink,
    pub leaves: [Ink; 3],
    pub spruce: Ink,
    pub trunk: Ink,
    pub far: [Ink; 3],
    pub lamps: bool,
}

impl Palette {
    pub fn of(theme: Theme) -> Self {
        match theme {
            Theme::SummerDay => Self {
                theme,
                sun: Vec3::new(-0.55, 0.62, -0.56),
                light: Ink(0xFFF4DC),
                shade: Ink(0x6F86C4),
                sky: [Ink(0x1C9AD6), Ink(0x55BFE6), Ink(0xA5DFEA), Ink(0xFFF0CB)],
                fog: Ink(0xBFE6E6),
                fog_reach: 520.0,
                water: [Ink(0x075C8E), Ink(0x0E86B4), Ink(0x35B4C6), Ink(0x9FE6D6)],
                foam: Ink(0xFFFDF4),
                glint: Ink(0xFFFFFF),
                glitter: 0.8,
                ground: Ink(0xCFC2B2),
                rock: Ink(0xD79C86),
                rock_dark: Ink(0x8C5F5C),
                grass: Ink(0x86BC4B),
                leaves: [Ink(0x4FA24A), Ink(0x79BB3F), Ink(0x2F8757)],
                spruce: Ink(0x1F6E54),
                trunk: Ink(0xF3EADB),
                far: [Ink(0x4DA5A8), Ink(0x7FC4C6), Ink(0xA9DADA)],
                lamps: false,
            },
            Theme::AutumnMorning => Self {
                theme,
                sun: Vec3::new(0.70, 0.34, -0.62),
                light: Ink(0xFFE7BE),
                shade: Ink(0x6B6F9E),
                sky: [Ink(0x7FA9B5), Ink(0xC9CDB9), Ink(0xF4D7A4), Ink(0xFFE9C2)],
                fog: Ink(0xF1D9B4),
                fog_reach: 210.0,
                water: [Ink(0x123F49), Ink(0x23656B), Ink(0x5C9A8F), Ink(0xE8C98F)],
                foam: Ink(0xFFF6E2),
                glint: Ink(0xFFE8AE),
                glitter: 0.6,
                ground: Ink(0xB99B62),
                rock: Ink(0xA9998E),
                rock_dark: Ink(0x5F5A66),
                grass: Ink(0xB9A33F),
                leaves: [Ink(0xE2561F), Ink(0xF39A1E), Ink(0xF7C832)],
                spruce: Ink(0x24503F),
                trunk: Ink(0xF1E6D4),
                far: [Ink(0xB08A5B), Ink(0xD2AE7D), Ink(0xE8CBA0)],
                lamps: false,
            },
            Theme::MidnightSun => Self {
                theme,
                sun: Vec3::new(0.78, 0.14, 0.61),
                light: Ink(0xFFC98A),
                shade: Ink(0x7A4AA0),
                sky: [Ink(0x3C2A78), Ink(0xA83C86), Ink(0xFF6B4A), Ink(0xFFD06A)],
                fog: Ink(0xFF9A62),
                fog_reach: 420.0,
                water: [Ink(0x2B1C63), Ink(0x5E2C85), Ink(0xC1447E), Ink(0xFF9A5E)],
                foam: Ink(0xFFE9D0),
                glint: Ink(0xFFE28C),
                glitter: 1.0,
                ground: Ink(0xB98A8A),
                rock: Ink(0xE58C78),
                rock_dark: Ink(0x6A3F74),
                grass: Ink(0x8A8A4E),
                leaves: [Ink(0x5E7A4C), Ink(0x86914A), Ink(0x3F6656)],
                spruce: Ink(0x2F4A5C),
                trunk: Ink(0xFFE0C8),
                far: [Ink(0x6A2F78), Ink(0xA8447E), Ink(0xE0606A)],
                lamps: true,
            },
            Theme::WinterNight => Self {
                theme,
                sun: Vec3::new(-0.42, 0.58, 0.70),
                light: Ink(0xD6ECFF),
                shade: Ink(0x3A4FA8),
                sky: [Ink(0x070B2A), Ink(0x0E1F4E), Ink(0x1B4377), Ink(0x3C7C9E)],
                fog: Ink(0x1D4675),
                fog_reach: 400.0,
                water: [Ink(0x040C26), Ink(0x0B2450), Ink(0x17527C), Ink(0x46B5A8)],
                foam: Ink(0xE4F6FF),
                glint: Ink(0xA8FFE0),
                glitter: 0.7,
                ground: Ink(0xEAF4FC),
                rock: Ink(0x8FA3C4),
                rock_dark: Ink(0x4A5A86),
                grass: Ink(0xEAF4FC),
                leaves: [Ink(0xDCEBF8), Ink(0xC4DAF0), Ink(0xEEF7FF)],
                spruce: Ink(0x24476A),
                trunk: Ink(0x5A6A92),
                far: [Ink(0x12305C), Ink(0x1A3F6E), Ink(0x24527F)],
                lamps: true,
            },
        }
    }
}
