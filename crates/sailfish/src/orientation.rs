// SPDX-License-Identifier: GPL-3.0-or-later
use bevy::math::{UVec2, Vec2, Vec3};

const SWITCH_AT: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Landscape {
    #[default]
    TopLeft,
    TopRight,
}

impl Landscape {
    pub fn from_device(self, device: Vec3) -> Self {
        let length = device.length();
        if length <= f32::EPSILON {
            return self;
        }
        let up = device.x / length;
        if up > SWITCH_AT {
            Self::TopLeft
        } else if up < -SWITCH_AT {
            Self::TopRight
        } else {
            self
        }
    }

    pub fn to_screen(self, device: Vec3) -> Vec3 {
        match self {
            Self::TopLeft => Vec3::new(-device.y, device.x, device.z),
            Self::TopRight => Vec3::new(device.y, -device.x, device.z),
        }
    }

    pub fn touch(self, panel: Vec2, panel_size: UVec2, window: Vec2) -> Vec2 {
        let size = panel_size.max(UVec2::ONE).as_vec2();
        let along = panel.y / size.y;
        let across = panel.x / size.x;
        let unit = match self {
            Self::TopLeft => Vec2::new(along, 1.0 - across),
            Self::TopRight => Vec2::new(1.0 - along, across),
        };
        unit * window
    }

    pub fn uv_transform(self) -> [f32; 6] {
        match self {
            Self::TopLeft => [0.0, -0.5, 0.5, -0.5, 0.0, 0.5],
            Self::TopRight => [0.0, 0.5, 0.5, 0.5, 0.0, 0.5],
        }
    }
}

pub fn render_size(panel: UVec2, scale: f32) -> UVec2 {
    let scale = scale.clamp(0.25, 1.0);
    let axis = |length: u32| (((length as f32 * scale) / 2.0).round() as u32 * 2).max(2);
    UVec2::new(axis(panel.y), axis(panel.x))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANEL: UVec2 = UVec2::new(1080, 2400);

    fn sampled(side: Landscape, panel: Vec2) -> Vec2 {
        let clip = Vec2::new(panel.x / 1080.0 * 2.0 - 1.0, 1.0 - panel.y / 2400.0 * 2.0);
        let m = side.uv_transform();
        Vec2::new(m[0] * clip.x + m[1] * clip.y + m[2], m[3] * clip.x + m[4] * clip.y + m[5])
    }

    #[test]
    fn upright_phone_reads_up_on_either_side() {
        for (device, side) in
            [(Vec3::new(9.8, 0.0, 0.0), Landscape::TopLeft), (Vec3::new(-9.8, 0.0, 0.0), Landscape::TopRight)]
        {
            let held = Landscape::default().from_device(device);
            assert_eq!(held, side);
            assert!(held.to_screen(device).abs_diff_eq(Vec3::new(0.0, 9.8, 0.0), 1e-5));
        }
    }

    #[test]
    fn side_stays_while_phone_lies_flat_or_tilts_hard() {
        for side in [Landscape::TopLeft, Landscape::TopRight] {
            assert_eq!(side.from_device(Vec3::new(0.0, 0.0, 9.8)), side);
            assert_eq!(side.from_device(Vec3::new(0.4, 9.0, 3.0)), side);
            assert_eq!(side.from_device(Vec3::ZERO), side);
        }
    }

    #[test]
    fn clockwise_tilt_pushes_screen_x_the_same_way_on_both_sides() {
        let left = Landscape::TopLeft.to_screen(Vec3::new(8.0, 4.0, 0.0));
        let right = Landscape::TopRight.to_screen(Vec3::new(-8.0, -4.0, 0.0));
        assert!(left.abs_diff_eq(right, 1e-5));
        assert!(left.x < 0.0);
    }

    #[test]
    fn touch_lands_on_the_pixel_that_is_drawn_there() {
        let window = Vec2::new(1800.0, 810.0);
        for side in [Landscape::TopLeft, Landscape::TopRight] {
            for panel in
                [Vec2::ZERO, Vec2::new(1080.0, 0.0), Vec2::new(200.0, 2100.0), Vec2::new(540.0, 1200.0)]
            {
                let touched = side.touch(panel, PANEL, window);
                let drawn = sampled(side, panel) * window;
                assert!(touched.abs_diff_eq(drawn, 0.01), "{side:?} {panel}: {touched} {drawn}");
            }
        }
    }

    #[test]
    fn top_of_phone_is_left_edge_of_picture() {
        let hit = Landscape::TopLeft.touch(Vec2::new(1080.0, 0.0), PANEL, Vec2::new(100.0, 50.0));
        assert!(hit.abs_diff_eq(Vec2::ZERO, 1e-4));
    }

    #[test]
    fn render_size_is_landscape_even_and_clamped() {
        assert_eq!(render_size(PANEL, 1.0), UVec2::new(2400, 1080));
        assert_eq!(render_size(PANEL, 0.7), UVec2::new(1680, 756));
        assert_eq!(render_size(PANEL, 0.0), UVec2::new(600, 270));
        assert_eq!(render_size(PANEL, 9.0), UVec2::new(2400, 1080));
        assert_eq!(render_size(UVec2::new(853, 479), 0.33) % 2, UVec2::ZERO);
    }
}
