use bevy::math::{Vec2, Vec3};

use crate::noise::hash;
use crate::palette::{BUOY, INK, Ink, PAPER, SUN};
use crate::shape::{Shape, ring};

const GLASS: Ink = Ink(0x2E4A66);
const WARM: Ink = Ink(0xFFD27A);
const COPPER: Ink = Ink(0x4FB394);
const FACADES: [Ink; 7] =
    [Ink(0xF6D98B), Ink(0xF3E9D6), Ink(0xEBA98A), Ink(0xCFE0D0), Ink(0xF0C06A), Ink(0xE9D3C0), Ink(0xBFD3DE)];

fn windows(s: &mut Shape, centre: Vec3, size: Vec3, lamps: bool, seed: u32) {
    let rows = ((size.y - 0.8) / 2.3) as i32;
    for (axis, wide, deep) in [(Vec3::X, size.x, size.z), (Vec3::Z, size.z, size.x)] {
        let out = Vec3::new(axis.z, 0.0, axis.x);
        let columns = (wide / 2.3) as i32;
        for face in [-1.0, 1.0] {
            for row in 0..rows {
                for column in 0..columns {
                    let along = (column as f32 - (columns - 1) as f32 / 2.0) * wide / columns as f32;
                    let y = centre.y - size.y / 2.0 + 1.5 + row as f32 * 2.3;
                    let at =
                        Vec3::new(centre.x, y, centre.z) + axis * along + out * face * (deep / 2.0 + 0.03);
                    let lit = lamps && hash(column + row * 31, face as i32 + axis.x as i32 * 7, seed) > 0.45;
                    let (w, h) = (axis * 0.45, Vec3::Y * 0.7);
                    let ink = if lit { WARM } else { GLASS };
                    let flip = (face > 0.0) == (axis.x > 0.0);
                    let w = if flip { w } else { -w };
                    s.glowing(if lit { 1.0 } else { 0.0 }, |s| {
                        s.quad(at - w - h, at + w - h, at + w + h, at - w + h, ink)
                    });
                }
            }
        }
    }
}

pub fn townhouse(s: &mut Shape, at: Vec3, size: Vec3, lamps: bool, seed: u32) {
    let ink = FACADES[(hash(1, 1, seed) * 6.99) as usize];
    let centre = at + Vec3::Y * size.y / 2.0;
    s.cuboid(centre, size, ink);
    s.cuboid(at + Vec3::Y * 0.4, Vec3::new(size.x + 0.2, 0.9, size.z + 0.2), ink.mix(INK, 0.35));
    s.cuboid(at + Vec3::Y * (size.y - 0.1), Vec3::new(size.x + 0.5, 0.35, size.z + 0.5), PAPER);
    let roof = [COPPER, Ink(0xB9553F), Ink(0x59606E)][(hash(2, 1, seed) * 2.99) as usize];
    let tall = 1.6 + hash(3, 1, seed) * 1.4;
    s.taper(
        at + Vec3::Y * (size.y + tall / 2.0),
        Vec3::new(size.x + 0.2, tall, size.z + 0.2),
        Vec2::new(0.82, 0.35),
        roof,
        roof,
    );
    windows(s, centre, size, lamps, seed);
}

pub fn cathedral(s: &mut Shape) {
    const STONE: Ink = Ink(0xFFFAEE);
    for step in 0..6 {
        let spread = (5 - step) as f32;
        let centre = Vec3::new(0.0, step as f32 * 0.8 + 0.4, 14.0 + spread * 0.7);
        s.cuboid(centre, Vec3::new(44.0, 0.8, 12.0 + spread * 1.4), Ink(0xE3D5C0));
    }
    let base = 4.8;
    s.cuboid(Vec3::new(0.0, base / 2.0, -2.0), Vec3::new(46.0, base, 34.0), Ink(0xE3D5C0));
    s.cuboid(Vec3::new(0.0, base + 6.0, -2.0), Vec3::new(18.0, 12.0, 30.0), STONE);
    s.cuboid(Vec3::new(0.0, base + 6.0, -2.0), Vec3::new(30.0, 12.0, 18.0), STONE);
    windows(s, Vec3::new(0.0, base + 5.5, -2.0), Vec3::new(18.2, 9.0, 30.2), false, 3);
    for (turn, reach) in [(0.0_f32, 13.0), (1.0, 13.0), (2.0, 13.0), (3.0, 13.0)] {
        let place = crate::shape::turned(Vec3::new(0.0, base, -2.0), turn * std::f32::consts::FRAC_PI_2);
        s.placed(place, |s| {
            for column in 0..6 {
                let x = (column as f32 - 2.5) * 2.6;
                s.prism(Vec3::new(x, 0.0, reach + 4.2), 9.6, (0.62, 0.52), 8, STONE);
            }
            s.cuboid(Vec3::new(0.0, 10.3, reach + 2.6), Vec3::new(16.4, 1.4, 5.4), STONE);
            let (l, r, t) = (
                Vec3::new(-8.6, 11.0, reach + 5.4),
                Vec3::new(8.6, 11.0, reach + 5.4),
                Vec3::new(0.0, 15.0, reach + 5.4),
            );
            let back = Vec3::Z * -12.0;
            s.tri(l, r, t, STONE.mix(Ink(0xE3D5C0), 0.4));
            s.quad(r, r + back, t + back, t, COPPER);
            s.quad(l + back, l, t, t + back, COPPER);
        });
    }
    let dome = |s: &mut Shape, at: Vec3, r: f32, drum: f32| {
        s.lathe(at, &[(r, 0.0), (r, drum)], 14, false, STONE);
        for turn in ring(10, r + 0.25) {
            s.prism(at + Vec3::new(turn.x, 0.0, turn.y), drum, (r * 0.09, r * 0.09), 5, STONE);
        }
        s.lathe(at + Vec3::Y * drum, &[(r * 1.12, 0.0), (r * 1.12, r * 0.14)], 14, false, STONE);
        let cap: Vec<(f32, f32)> = (0..=6)
            .map(|i| (i as f32 / 6.0 * std::f32::consts::FRAC_PI_2).sin_cos())
            .map(|(y, x)| (x * r, r * 0.14 + y * r * 1.15))
            .collect();
        s.lathe(at + Vec3::Y * drum, &cap, 14, true, COPPER);
        let tip = at + Vec3::Y * (drum + r * 1.25);
        s.prism(tip, r * 0.32, (r * 0.13, r * 0.11), 8, STONE);
        s.ball_of(tip + Vec3::Y * r * 0.45, Vec3::splat(r * 0.13), (8, 5), SUN);
        s.cuboid(tip + Vec3::Y * r * 0.78, Vec3::new(r * 0.05, r * 0.5, r * 0.05), SUN);
        s.cuboid(tip + Vec3::Y * r * 0.86, Vec3::new(r * 0.28, r * 0.05, r * 0.05), SUN);
    };
    dome(s, Vec3::new(0.0, base + 11.0, -2.0), 6.6, 7.5);
    for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        dome(s, Vec3::new(x * 11.0, base + 11.0, -2.0 + z * 11.0), 2.7, 3.6);
    }
}

pub fn wheel(s: &mut Shape, turn: f32) {
    let hub = Vec3::Y * 17.0;
    for side in [-1.0, 1.0] {
        for foot in [-1.0, 1.0] {
            s.rod(Vec3::new(foot * 8.0, 0.0, side * 2.2), hub + Vec3::Z * side * 1.4, 0.35, 6, PAPER);
        }
        let rim: Vec<Vec2> = ring(24, 14.5).collect();
        for i in 0..24 {
            let place = |p: Vec2| hub + Vec3::new(p.x, p.y, side * 0.9);
            s.rod(place(rim[i]), place(rim[(i + 1) % 24]), 0.2, 5, PAPER);
            if i % 2 == 0 {
                s.rod(hub + Vec3::Z * side * 0.9, place(rim[i]), 0.08, 4, PAPER);
            }
        }
    }
    s.placed(crate::shape::at(hub.x, hub.y, hub.z), |s| {
        for (i, p) in ring(12, 14.5).enumerate() {
            let p = Vec2::from_angle(turn).rotate(p);
            let ink = if i == 0 { SUN } else { Ink(0x2F7FC4) };
            s.cuboid(Vec3::new(p.x, p.y - 1.3, 0.0), Vec3::new(1.7, 1.7, 1.6), ink);
            s.cuboid(Vec3::new(p.x, p.y - 1.1, 0.0), Vec3::new(1.75, 0.7, 1.65), GLASS);
        }
    });
    s.cuboid(Vec3::Y * 0.4, Vec3::new(20.0, 0.8, 7.0), Ink(0xCDBB9E));
}

pub fn stall(s: &mut Shape, at: Vec3, yaw: f32, seed: u32) {
    let ink = [BUOY, Ink(0xFF8A1F), Ink(0x2F9BF0), Ink(0x23C2A0)][(hash(1, 2, seed) * 3.99) as usize];
    s.placed(crate::shape::turned(at, yaw), |s| {
        for (x, z) in [(-1.4, -1.0), (1.4, -1.0), (-1.4, 1.0), (1.4, 1.0)] {
            s.prism(Vec3::new(x, 0.0, z), 2.2, (0.05, 0.05), 4, PAPER);
        }
        s.cuboid(Vec3::new(0.0, 0.5, 0.4), Vec3::new(2.7, 0.9, 0.8), Ink(0xD9A66B));
        for i in 0..6 {
            let shade = if i % 2 == 0 { ink } else { PAPER };
            let (x0, x1) = (-1.7 + i as f32 * 0.567, -1.7 + (i + 1) as f32 * 0.567);
            let (ridge, eave) = (3.1, 2.1);
            for side in [-1.0, 1.0] {
                let (a, b) = (Vec3::new(x0, eave, side * 1.4), Vec3::new(x1, eave, side * 1.4));
                s.both(a, b, Vec3::new(x1, ridge, 0.0), Vec3::new(x0, ridge, 0.0), shade);
            }
        }
        for i in 0..5 {
            let ink = [BUOY, SUN, Ink(0x4FA24A), Ink(0x5B3FA0), BUOY][i];
            s.ball_of(Vec3::new(-1.0 + i as f32 * 0.5, 1.05, 0.5), Vec3::new(0.2, 0.16, 0.26), (6, 4), ink);
        }
    });
}

pub fn cottage(s: &mut Shape, at: Vec3, yaw: f32, lamps: bool, seed: u32) {
    let red = [Ink(0xB8362B), Ink(0xC4452F), Ink(0xE8B347)][(hash(1, 7, seed) * 2.99) as usize];
    s.placed(crate::shape::turned(at, yaw), |s| {
        s.cuboid(Vec3::new(0.0, 0.1, 0.0), Vec3::new(5.4, 1.0, 4.2), Ink(0xA79A92));
        s.cuboid(Vec3::new(0.0, 1.7, 0.0), Vec3::new(5.2, 2.6, 4.0), red);
        for x in [-2.6, 2.6] {
            for z in [-2.0, 2.0] {
                s.cuboid(Vec3::new(x, 1.7, z), Vec3::new(0.24, 2.6, 0.24), PAPER);
            }
        }
        let roof = Ink(0x3E4456);
        for side in [-1.0, 1.0] {
            let eave = |x: f32| Vec3::new(x, 2.75, side * 2.5);
            let ridge = |x: f32| Vec3::new(x, 4.6, 0.0);
            s.both(eave(-3.0), eave(3.0), ridge(3.0), ridge(-3.0), roof);
            s.both(
                Vec3::new(side * 2.6, 3.0, -2.0),
                Vec3::new(side * 2.6, 3.0, 2.0),
                Vec3::new(side * 2.6, 4.5, 0.0),
                Vec3::new(side * 2.6, 4.5, 0.0),
                red,
            );
            for x in [-1.4, 1.4] {
                s.cuboid(Vec3::new(x, 1.8, side * 2.02), Vec3::new(1.1, 1.2, 0.06), PAPER);
                s.glowing(if lamps { 1.0 } else { 0.0 }, |s| {
                    let ink = if lamps { WARM } else { GLASS };
                    s.cuboid(Vec3::new(x, 1.8, side * 2.05), Vec3::new(0.8, 0.9, 0.06), ink);
                });
            }
        }
        s.cuboid(Vec3::new(1.2, 4.6, 0.3), Vec3::new(0.6, 1.4, 0.6), Ink(0xA79A92));
    });
}

pub fn jetty(s: &mut Shape, at: Vec3, yaw: f32, reach: f32) {
    let wood = Ink(0xB98A5E);
    s.placed(crate::shape::turned(at, yaw), |s| {
        let planks = (reach / 0.8) as i32;
        for i in 0..planks {
            let shade = wood.mix(INK, 0.10 * (i % 3) as f32);
            s.cuboid(Vec3::new(0.0, 0.0, i as f32 * 0.8), Vec3::new(1.8, 0.12, 0.72), shade);
        }
        for i in 0..=(reach / 3.0) as i32 {
            for x in [-0.85, 0.85] {
                s.prism(Vec3::new(x, -2.0, i as f32 * 3.0), 2.4, (0.1, 0.1), 5, wood.mix(INK, 0.4));
            }
        }
    });
}

pub fn fortress(s: &mut Shape, along: &[Vec3], tall: f32, stone: Ink, grass: Ink) {
    for pair in along.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let run = (b - a).with_y(0.0);
        let back = Vec3::new(-run.z, 0.0, run.x).normalize_or_zero();
        let up = Vec3::Y * tall;
        let slope = back * 0.9;
        let deep = back * 5.5;
        let courses = 4;
        for course in 0..courses {
            let low = course as f32 / courses as f32;
            let high = (course + 1) as f32 / courses as f32;
            let blocks = (run.length() / 2.6).ceil() as i32;
            for block in 0..blocks {
                let (t0, t1) = (block as f32 / blocks as f32, (block + 1) as f32 / blocks as f32);
                let grain = hash(block + a.x as i32 * 13, course, a.z as i32 as u32) * 0.34;
                let point = |t: f32, h: f32| a.lerp(b, t) + up * h + slope * h - Vec3::Y * 0.6;
                s.both(
                    point(t0, low),
                    point(t1, low),
                    point(t1, high),
                    point(t0, high),
                    stone.mix(INK, grain),
                );
            }
        }
        let (top_a, top_b) = (a + up + slope - Vec3::Y * 0.6, b + up + slope - Vec3::Y * 0.6);
        s.both(top_a, top_b, top_b + deep + Vec3::Y * 0.9, top_a + deep + Vec3::Y * 0.9, grass);
        s.both(
            top_a + deep + Vec3::Y * 0.9,
            top_b + deep + Vec3::Y * 0.9,
            b + deep * 1.7,
            a + deep * 1.7,
            grass,
        );
        let arch = a.lerp(b, 0.5) + up * 0.42 + slope * 0.42 - Vec3::Y * 0.6 - back * 0.08;
        let side = run.normalize_or_zero() * 0.7;
        s.both(
            arch - side - Vec3::Y * 0.7,
            arch + side - Vec3::Y * 0.7,
            arch + side + Vec3::Y * 0.4,
            arch - side + Vec3::Y * 0.4,
            INK,
        );
        s.both(
            arch - side + Vec3::Y * 0.4,
            arch + side + Vec3::Y * 0.4,
            arch + Vec3::Y * 0.95,
            arch + Vec3::Y * 0.95,
            INK,
        );
    }
}

pub fn church_light(s: &mut Shape, lamps: bool) {
    let stone = Ink(0xF6E3C4);
    s.cuboid(Vec3::Y * 4.0, Vec3::new(11.0, 8.0, 15.0), stone);
    s.taper(Vec3::Y * 9.6, Vec3::new(11.6, 3.2, 15.6), Vec2::new(0.3, 0.8), COPPER, COPPER);
    s.cuboid(Vec3::new(0.0, 8.0, -8.0), Vec3::new(6.0, 16.0, 6.0), stone);
    s.prism(Vec3::new(0.0, 16.0, -8.0), 3.6, (2.5, 2.3), 8, stone);
    s.glowing(1.0, |s| {
        s.prism(Vec3::new(0.0, 19.6, -8.0), 1.5, (1.3, 1.3), 8, if lamps { WARM } else { SUN })
    });
    s.lathe(Vec3::new(0.0, 21.1, -8.0), &[(1.9, 0.0), (1.6, 1.0), (0.8, 1.8), (0.0, 2.4)], 8, true, COPPER);
    windows(s, Vec3::Y * 4.0, Vec3::new(11.1, 7.0, 15.1), lamps, 9);
}

pub fn lighthouse(s: &mut Shape) {
    let brick = Ink(0xC9463A);
    s.cuboid(Vec3::Y * 2.6, Vec3::new(9.0, 5.2, 7.0), Ink(0xE9DCC8));
    s.taper(Vec3::Y * 6.2, Vec3::new(9.4, 2.0, 7.4), Vec2::new(0.9, 0.2), Ink(0x4A5A86), Ink(0x4A5A86));
    windows(s, Vec3::Y * 2.6, Vec3::new(9.1, 5.0, 7.1), true, 4);
    s.taper(Vec3::new(0.0, 10.0, 0.0), Vec3::new(4.8, 20.0, 4.8), Vec2::splat(0.86), brick, brick);
    for i in 0..5 {
        let y = 3.0 + i as f32 * 3.6;
        let wide = 4.95 - i as f32 * 0.12;
        s.cuboid(Vec3::Y * y, Vec3::new(wide, 0.7, wide), PAPER);
    }
    s.cuboid(Vec3::Y * 20.3, Vec3::new(6.0, 0.6, 6.0), INK);
    s.glowing(1.0, |s| s.prism(Vec3::Y * 20.6, 2.6, (1.5, 1.5), 10, Ink(0xFFE9A8)));
    s.lathe(Vec3::Y * 23.2, &[(2.2, 0.0), (1.8, 0.7), (0.4, 1.7), (0.0, 2.3)], 10, false, INK);
}

pub fn ship(s: &mut Shape, long: f32, hull: Ink, stripe: Ink) {
    let wide = long * 0.17;
    let outline: Vec<Vec2> =
        [(-0.5, 0.50), (-0.5, -0.30), (-0.36, -0.43), (0.0, -0.52), (0.36, -0.43), (0.5, -0.30), (0.5, 0.50)]
            .map(|(x, z)| Vec2::new(x * wide, z * long))
            .to_vec();
    let tall = long * 0.075;
    s.extrude(&outline, -1.0, tall * 0.35, stripe, stripe);
    s.extrude(&outline, tall * 0.35, tall, hull, PAPER);
    for deck in 0..4 {
        let y = tall + deck as f32 * long * 0.026;
        let length = long * (0.80 - deck as f32 * 0.07);
        let centre = Vec3::new(0.0, y + long * 0.013, long * 0.02 + deck as f32 * long * 0.012);
        s.cuboid(centre, Vec3::new(wide * 0.92, long * 0.026, length), PAPER);
        s.glowing(0.55, |s| s.cuboid(centre, Vec3::new(wide * 0.94, long * 0.010, length * 0.96), GLASS));
    }
    s.taper(
        Vec3::new(0.0, tall + long * 0.145, long * 0.20),
        Vec3::new(wide * 0.4, long * 0.08, long * 0.09),
        Vec2::new(0.8, 0.7),
        stripe,
        INK,
    );
}
