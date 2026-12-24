use bevy::math::{Vec2, Vec3, Vec4};
use bevy::prelude::Image;
use bevy::render::render_resource::TextureFormat;
use helsinking_sim::track::{Island, IslandKind};
use helsinking_sim::{Theme, Track};

use crate::noise;
use crate::palette::{Ink, Palette};
use crate::shape::Shape;
use crate::textures::data_image;

const CELL: f32 = 2.5;
const FLOOR: f32 = -1.6;
const MAP_REACH: f32 = 16.0;
pub const CHUNK: f32 = 80.0;

#[derive(Clone, Debug)]
pub struct Land {
    pub theme: Theme,
    origin: Vec2,
    width: usize,
    depth: usize,
    inland: Vec<f32>,
    islands: Vec<Island>,
    bounds: (Vec2, Vec2),
}

fn away_from_track(track: &Track, at: Vec2) -> f32 {
    let count = track.samples.len();
    (0..count)
        .map(|i| {
            let (a, b) = (&track.samples[i], &track.samples[(i + 1) % count]);
            let along = b.position - a.position;
            let t = ((at - a.position).dot(along) / along.length_squared()).clamp(0.0, 1.0);
            at.distance(a.position + along * t) - (a.half_width + (b.half_width - a.half_width) * t)
        })
        .fold(f32::MAX, f32::min)
}

fn inside_island(island: &Island, at: Vec2) -> f32 {
    let count = island.outline.len();
    let mut nearest = f32::MAX;
    let mut inside = false;
    for i in 0..count {
        let (a, b) = (island.outline[i], island.outline[(i + 1) % count]);
        let along = b - a;
        let t = ((at - a).dot(along) / along.length_squared()).clamp(0.0, 1.0);
        nearest = nearest.min(at.distance(a + along * t));
        if (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
    }
    if inside { nearest } else { -nearest }
}

impl Land {
    pub fn new(track: &Track) -> Self {
        let mut bounds = (Vec2::MAX, Vec2::MIN);
        for sample in &track.samples {
            bounds = (bounds.0.min(sample.position), bounds.1.max(sample.position));
        }
        let margin = match track.theme {
            Theme::WinterNight => 140.0,
            Theme::SummerDay => 110.0,
            _ => 80.0,
        };
        let origin = bounds.0 - margin;
        let size = bounds.1 + margin - origin;
        let (width, depth) = ((size.x / CELL) as usize + 2, (size.y / CELL) as usize + 2);
        let mut land = Self {
            theme: track.theme,
            origin,
            width,
            depth,
            inland: Vec::with_capacity(width * depth),
            islands: track.islands.clone(),
            bounds,
        };
        for z in 0..depth {
            for x in 0..width {
                let at = origin + Vec2::new(x as f32, z as f32) * CELL;
                let away = away_from_track(track, at);
                land.inland.push(away.min(land.reach(at) - away));
            }
        }
        land
    }

    pub fn city(&self, at: Vec2) -> f32 {
        if self.theme != Theme::SummerDay {
            return 0.0;
        }
        let line = self.bounds.0.y + 40.0;
        ((line - at.y) / 14.0 + 0.5).clamp(0.0, 1.0)
    }

    fn reach(&self, at: Vec2) -> f32 {
        let wide = noise::smooth(at / 47.0, 11);
        match self.theme {
            Theme::WinterNight => 1000.0,
            Theme::SummerDay => 15.0 + wide * wide * 62.0 + self.city(at) * 200.0,
            Theme::AutumnMorning => 34.0 + wide * 60.0,
            Theme::MidnightSun => 11.0 + wide * wide * 74.0,
        }
    }

    fn lip(&self, at: Vec2) -> f32 {
        let bumps = noise::smooth(at / 5.0, 21);
        match self.theme {
            Theme::WinterNight => 0.55 + bumps * 0.3,
            Theme::SummerDay => {
                let rocks = 0.45 + bumps * 0.6;
                rocks + (1.35 - rocks) * self.city(at)
            }
            Theme::AutumnMorning => 0.28 + bumps * 0.35,
            Theme::MidnightSun => 0.5 + bumps * 0.8,
        }
    }

    pub fn height(&self, at: Vec2, inland: f32) -> f32 {
        let broad = noise::smooth(at / 19.0, 31);
        let rough = noise::smooth(at / 6.5, 32);
        let rise = (inland / 14.0).clamp(0.0, 1.0);
        let lip = self.lip(at);
        match self.theme {
            Theme::WinterNight => {
                let ridge = (1.0 - (noise::smooth(at / 13.0, 33) - 0.5).abs() * 9.0).max(0.0);
                lip + rise * (broad * 0.6 + ridge * rough * 2.2)
            }
            Theme::SummerDay => {
                let hill = lip + rise * (broad * broad * 5.5 + rough * 1.3);
                hill + (1.35 - hill) * self.city(at)
            }
            Theme::AutumnMorning => lip + rise * (broad * 5.5 + rough * 0.9),
            Theme::MidnightSun => lip + rise * (broad * broad * 8.0 + rough * 1.8),
        }
    }

    pub fn inland(&self, at: Vec2) -> f32 {
        let cell = ((at - self.origin) / CELL)
            .clamp(Vec2::ZERO, Vec2::new(self.width as f32, self.depth as f32) - 1.01);
        let (x, z) = (cell.x as usize, cell.y as usize);
        let t = cell.fract();
        let value = |x: usize, z: usize| self.inland[z * self.width + x];
        let north = value(x, z) + (value(x + 1, z) - value(x, z)) * t.x;
        let south = value(x, z + 1) + (value(x + 1, z + 1) - value(x, z + 1)) * t.x;
        north + (south - north) * t.y
    }

    pub fn ground(&self, at: Vec2) -> f32 {
        self.height(at, self.inland(at))
    }

    pub fn bounds(&self) -> (Vec2, Vec2) {
        self.bounds
    }

    pub fn extent(&self) -> (Vec2, Vec2) {
        (self.origin, self.origin + Vec2::new(self.width as f32 - 1.0, self.depth as f32 - 1.0) * CELL)
    }

    pub fn map_frame(&self) -> Vec4 {
        let size = Vec2::new(self.width as f32, self.depth as f32) * CELL;
        let corner = self.origin - CELL / 2.0;
        Vec4::new(corner.x, corner.y, 1.0 / size.x, 1.0 / size.y)
    }

    pub fn map_image(&self) -> Image {
        let data = (0..self.width * self.depth)
            .map(|i| {
                let at = self.origin + Vec2::new((i % self.width) as f32, (i / self.width) as f32) * CELL;
                let islands = self.islands.iter().map(|island| inside_island(island, at));
                let inland = islands.fold(self.inland[i], f32::max);
                ((0.5 + inland / (2.0 * MAP_REACH)).clamp(0.0, 1.0) * 255.0) as u8
            })
            .collect();
        data_image(self.width, self.depth, TextureFormat::R8Unorm, data, false)
    }

    fn ink(&self, palette: &Palette, at: Vec2, height: f32, inland: f32, steep: f32) -> Ink {
        let grain = noise::hash((at.x * 3.0) as i32, (at.y * 3.0) as i32, 5) * 0.16;
        let patch = noise::smooth(at / 8.0, 41);
        let rock = palette.rock.mix(palette.rock_dark, grain + steep * 0.25);
        match self.theme {
            Theme::WinterNight => palette.ground.mix(palette.shade, grain * 0.7 + steep * 0.4),
            Theme::SummerDay if self.city(at) > 0.5 => {
                let slab = ((at.x / 5.0).floor() + (at.y / 5.0).floor()) as i32 & 1;
                palette.ground.mix(palette.rock_dark, 0.05 + slab as f32 * 0.10)
            }
            Theme::AutumnMorning => {
                if inland < 2.0 + patch * 3.0 {
                    rock
                } else {
                    palette.grass.mix(palette.leaves[(patch * 2.99) as usize], 0.25 + grain * 2.0)
                }
            }
            _ => {
                let green = patch * 1.7 + inland * 0.045 - steep * 1.2 - 0.62;
                if green > 0.3 && height > 0.7 { palette.grass.mix(palette.rock_dark, grain) } else { rock }
            }
        }
    }

    fn wall_ink(&self, palette: &Palette, at: Vec2) -> Ink {
        match self.theme {
            Theme::WinterNight => Ink(0x7FC6E8),
            _ => {
                let grain = noise::hash((at.x * 1.7) as i32, (at.y * 1.7) as i32, 6) * 0.25;
                let stone = palette.rock.mix(palette.rock_dark, 0.35 + grain);
                stone.mix(palette.ground.mix(palette.rock_dark, 0.35 + grain), self.city(at))
            }
        }
    }

    pub fn terrain(&self, palette: &Palette) -> Vec<Shape> {
        let across = (self.width as f32 * CELL / CHUNK) as usize + 1;
        let down = (self.depth as f32 * CELL / CHUNK) as usize + 1;
        let mut chunks = vec![Shape::new(); across * down];
        for z in 0..self.depth - 1 {
            for x in 0..self.width - 1 {
                let corner = |dx: usize, dz: usize| {
                    let at = self.origin + Vec2::new((x + dx) as f32, (z + dz) as f32) * CELL;
                    (at, self.inland[(z + dz) * self.width + x + dx])
                };
                let chunk = (z as f32 * CELL / CHUNK) as usize * across + (x as f32 * CELL / CHUNK) as usize;
                let shape = &mut chunks[chunk];
                let (a, b, c, d) = (corner(0, 0), corner(0, 1), corner(1, 1), corner(1, 0));
                if (x + z) % 2 == 0 {
                    self.patch(shape, palette, [a, b, c]);
                    self.patch(shape, palette, [a, c, d]);
                } else {
                    self.patch(shape, palette, [a, b, d]);
                    self.patch(shape, palette, [b, c, d]);
                }
            }
        }
        chunks.retain(|shape| !shape.is_empty());
        chunks
    }

    fn patch(&self, shape: &mut Shape, palette: &Palette, corners: [(Vec2, f32); 3]) {
        let lift = |at: Vec2, inland: f32| Vec3::new(at.x, self.height(at, inland), at.y);
        let mut outline: Vec<(Vec2, f32)> = Vec::with_capacity(4);
        let mut shore = Vec::with_capacity(2);
        for i in 0..3 {
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            if a.1 > 0.0 {
                outline.push(a);
            }
            if (a.1 > 0.0) != (b.1 > 0.0) {
                let cut = a.0.lerp(b.0, a.1 / (a.1 - b.1));
                outline.push((cut, 0.0));
                shore.push((cut, a.1 > 0.0));
            }
        }
        if outline.len() < 3 {
            return;
        }
        let points: Vec<Vec3> = outline.iter().map(|&(at, inland)| lift(at, inland)).collect();
        for i in 1..points.len() - 1 {
            let (a, b, c) = (points[0], points[i], points[i + 1]);
            let middle = (a + b + c) / 3.0;
            let inland = (outline[0].1 + outline[i].1 + outline[i + 1].1) / 3.0;
            let steep = 1.0 - (b - a).cross(c - a).normalize_or(Vec3::Y).y;
            let ink = self.ink(palette, Vec2::new(middle.x, middle.z), middle.y, inland, steep);
            shape.tri(a, b, c, ink);
        }
        if let [(first, leaving), (second, _)] = shore[..] {
            let (from, to) = if leaving { (first, second) } else { (second, first) };
            let (from, to) = (lift(from, 0.0), lift(to, 0.0));
            let wall = self.wall_ink(palette, Vec2::new(from.x, from.z));
            shape.quad(from, from.with_y(FLOOR), to.with_y(FLOOR), to, wall);
            if self.city(Vec2::new(from.x, from.z)) > 0.5 {
                let run = (to - from).normalize_or_zero();
                let out = Vec3::new(-run.z, 0.0, run.x) * 0.12;
                let (high, low) = (Vec3::Y * 0.12, Vec3::Y * -0.24);
                let curb = Ink(0xF6EBD8);
                shape.both(from + out + high, from + out + low, to + out + low, to + out + high, curb);
                shape.both(
                    from - out * 4.0 + high,
                    from + out + high,
                    to + out + high,
                    to - out * 4.0 + high,
                    curb,
                );
            }
        }
    }

    pub fn island(&self, palette: &Palette, island: &Island, shape: &mut Shape) {
        let seed = (island.radius * 1000.0) as u32;
        let layer = |scale: f32, y: f32, wobble: f32| -> Vec<Vec3> {
            island
                .outline
                .iter()
                .enumerate()
                .map(|(i, &p)| {
                    let shake = noise::hash(i as i32, (scale * 100.0) as i32, seed) - 0.5;
                    let at = (p - island.centre) * scale * (1.0 + shake * 0.12 * (1.0 - scale));
                    Vec3::new(at.x, y + shake * wobble, at.y)
                })
                .collect()
        };
        let tall = island.height;
        let floe = island.kind == IslandKind::IceFloe;
        let layers = if floe {
            vec![layer(1.0, FLOOR, 0.0), layer(1.0, tall * 0.75, 0.1), layer(0.9, tall, 0.15)]
        } else {
            vec![
                layer(1.0, FLOOR, 0.0),
                layer(1.0, 0.45, 0.4),
                layer(0.82, tall * 0.45, tall * 0.25),
                layer(0.5, tall * 0.85, tall * 0.3),
            ]
        };
        let count = island.outline.len();
        for (level, pair) in layers.windows(2).enumerate() {
            for i in 0..count {
                let j = (i + 1) % count;
                let grain = noise::hash(i as i32, level as i32, seed) * 0.35;
                let ink = match (floe, level) {
                    (true, 0) => Ink(0x7FC6E8),
                    (true, _) => palette.ground,
                    (false, 0) => palette.rock_dark,
                    _ => palette.rock.mix(palette.rock_dark, grain),
                };
                shape.quad(pair[0][i], pair[1][i], pair[1][j], pair[0][j], ink);
            }
        }
        let top = &layers[layers.len() - 1];
        let peak = Vec3::Y * tall;
        let cap = match island.kind {
            IslandKind::Wooded => palette.grass,
            IslandKind::IceFloe => palette.ground,
            IslandKind::Rock => palette.rock,
        };
        for i in 0..count {
            shape.tri(peak, top[(i + 1) % count], top[i], cap);
        }
    }
}

#[cfg(test)]
mod tests {
    use helsinking_sim::{Race, RaceConfig, TrackId};

    use super::*;

    #[test]
    fn the_shore_is_drawn_where_the_boats_hit_it() {
        for id in TrackId::ALL {
            let race = Race::new(&RaceConfig::demo(id, 1));
            let land = Land::new(&race.track);
            for sample in race.track.samples.iter().step_by(5) {
                for side in [-1.0, 1.0] {
                    let shore = sample.position + sample.right() * sample.half_width * side;
                    let drawn = land.inland(shore);
                    assert!(drawn.abs() < 1.0, "{id:?}: shore is {drawn} m off at {shore}");
                }
                assert!(land.inland(sample.position) < -5.0);
            }
        }
    }
}
