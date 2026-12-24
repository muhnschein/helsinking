use bevy::math::{Affine3A, Quat, Vec2, Vec3};
use helsinking_sim::Item;
use helsinking_sim::track::{Ferry, MarkColour, Ramp};

use crate::palette::{BUOY, FAIRWAY, INK, Ink, PAPER, Palette, SUN};
use crate::shape::{Shape, ring};

pub fn mark(colour: MarkColour) -> Shape {
    let mut s = Shape::new();
    let ink = match colour {
        MarkColour::Red => BUOY,
        MarkColour::Green => FAIRWAY,
    };
    s.lathe(Vec3::ZERO, &[(0.5, -0.7), (0.72, -0.1), (0.72, 0.30), (0.42, 0.55)], 10, false, ink);
    s.lathe(Vec3::ZERO, &[(0.735, 0.02), (0.735, 0.17)], 10, false, PAPER);
    s.prism(Vec3::Y * 0.5, 2.3, (0.19, 0.13), 8, ink);
    s.prism(Vec3::Y * 1.45, 0.42, (0.185, 0.175), 8, PAPER);
    match colour {
        MarkColour::Red => s.cuboid(Vec3::Y * 3.05, Vec3::new(0.52, 0.56, 0.52), ink),
        MarkColour::Green => s.prism(Vec3::Y * 2.75, 0.72, (0.42, 0.0), 8, ink),
    }
    s.glowing(1.0, |s| s.ball_of(Vec3::Y * 3.52, Vec3::splat(0.12), (6, 4), Ink(0xFFF2B8)));
    s
}

pub fn crate_box() -> Shape {
    let mut s = Shape::new();
    let wood = Ink(0xF0B25A);
    let half = 0.62;
    s.cuboid(Vec3::ZERO, Vec3::splat(half * 1.9), wood.mix(INK, 0.18));
    for y in [-1.0_f32, 0.0, 1.0] {
        s.cuboid(Vec3::Y * y * half * 0.72, Vec3::new(half * 2.04, half * 0.50, half * 2.04), wood);
    }
    for x in [-1.0, 1.0] {
        for z in [-1.0, 1.0] {
            s.cuboid(Vec3::new(x, 0.0, z) * half * 0.92, Vec3::new(0.22, half * 2.16, 0.22), BUOY);
        }
    }
    let anchor = |s: &mut Shape| {
        let z = half * 1.06;
        s.cuboid(Vec3::new(0.0, 0.0, z), Vec3::new(0.12, 0.72, 0.05), PAPER);
        s.cuboid(Vec3::new(0.0, 0.18, z), Vec3::new(0.40, 0.10, 0.05), PAPER);
        for side in [-1.0, 1.0] {
            s.rod(Vec3::new(0.0, -0.34, z), Vec3::new(side * 0.30, -0.12, z), 0.055, 4, PAPER);
        }
    };
    for quarter in 0..4 {
        s.placed(Affine3A::from_rotation_y(quarter as f32 * std::f32::consts::FRAC_PI_2), anchor);
    }
    s
}

pub fn ramp(ramp: &Ramp, icy: bool) -> Shape {
    let mut s = Shape::new();
    let (wide, long, tall) = (ramp.half_width, ramp.length / 2.0, ramp.height);
    let (deck, dark, edge) = if icy {
        (Ink(0xEAF6FD), Ink(0x7FC6E8), Ink(0xBFE6F6))
    } else {
        (Ink(0xE8B06A), Ink(0x8E5A34), PAPER)
    };
    let steps = if icy { 3 } else { 8 };
    let point = |x: f32, t: f32, drop: f32| Vec3::new(x * wide, tall * t - drop, long - 2.0 * long * t);
    for i in 0..steps {
        let (a, b) = (i as f32 / steps as f32, (i + 1) as f32 / steps as f32);
        let ink = if i % 2 == 0 { deck } else { deck.mix(dark, if icy { 0.10 } else { 0.22 }) };
        s.quad(point(-1.0, a, 0.0), point(1.0, a, 0.0), point(1.0, b, 0.0), point(-1.0, b, 0.0), ink);
        for side in [-1.0, 1.0] {
            s.both(
                point(side, a, 2.0),
                point(side, b, 2.0 + tall),
                point(side, b, 0.0),
                point(side, a, 0.0),
                dark,
            );
        }
    }
    s.both(
        point(-1.0, 1.0, tall + 1.0),
        point(1.0, 1.0, tall + 1.0),
        point(1.0, 1.0, 0.0),
        point(-1.0, 1.0, 0.0),
        dark,
    );
    for side in [-1.0, 1.0] {
        s.rod(point(side, 0.0, -0.06), point(side, 1.0, -0.06), 0.13, 5, edge);
    }
    for t in [0.24, 0.48, 0.72] {
        let lift = Vec3::Y * 0.03;
        let tip = point(0.0, t + 0.16, 0.0) + lift;
        for side in [-0.62, 0.62] {
            let (low, high) = (point(side, t, 0.0) + lift, point(side, t + 0.09, 0.0) + lift);
            if side < 0.0 {
                s.quad(low, point(0.0, t + 0.07, 0.0) + lift, tip, high, BUOY)
            } else {
                s.quad(point(0.0, t + 0.07, 0.0) + lift, low, high, tip, BUOY)
            }
        }
    }
    s
}

pub fn ferry(ferry: &Ferry) -> Shape {
    let mut s = Shape::new();
    let (long, wide) = (ferry.half_length, ferry.half_beam);
    let outline = |scale: f32| -> Vec<Vec2> {
        [
            (-0.55, 1.0),
            (-1.0, 0.72),
            (-1.0, -0.72),
            (-0.55, -1.0),
            (0.55, -1.0),
            (1.0, -0.72),
            (1.0, 0.72),
            (0.55, 1.0),
        ]
        .map(|(x, z)| Vec2::new(x * wide * scale, z * long * scale))
        .to_vec()
    };
    s.extrude(&outline(0.98), -0.8, 0.7, Ink(0x1C6E57), Ink(0x1C6E57));
    s.extrude(&outline(1.0), 0.7, 1.7, PAPER, Ink(0xC98A5A));
    s.extrude(&outline(1.02), 0.62, 0.86, SUN, SUN);
    let house = Vec3::new(wide * 1.5, 2.2, long * 1.15);
    s.cuboid(Vec3::Y * 2.8, house, PAPER);
    s.glowing(0.7, |s| {
        s.cuboid(Vec3::Y * 3.0, Vec3::new(house.x + 0.08, 0.9, house.z * 0.94), Ink(0xFFDF9A))
    });
    s.cuboid(Vec3::Y * 4.05, Vec3::new(house.x + 0.5, 0.3, house.z + 0.5), Ink(0x1C6E57));
    for z in [-0.34, 0.34] {
        s.cuboid(Vec3::new(0.0, 4.9, z * long), Vec3::new(wide * 0.9, 1.5, 2.0), PAPER);
        s.cuboid(Vec3::new(0.0, 5.05, z * long), Vec3::new(wide * 0.93, 0.7, 2.06), INK);
    }
    s.prism(Vec3::Y * 4.1, 2.2, (0.7, 0.6), 8, SUN);
    s
}

pub fn gate(half: f32) -> Shape {
    let mut s = Shape::new();
    let tall = 7.5;
    for side in [-1.0, 1.0] {
        s.prism(Vec3::new(side * half, -2.0, 0.0), tall + 2.6, (0.42, 0.30), 8, BUOY);
        for y in [1.2, 3.0, 4.8] {
            s.prism(Vec3::new(side * half, y, 0.0), 0.8, (0.43, 0.41), 8, PAPER);
        }
        s.ball(Vec3::new(side * half, tall + 0.9, 0.0), Vec3::splat(0.6), SUN);
    }
    let cells = (half * 2.0 / 0.9) as i32;
    let step = half * 2.0 / cells as f32;
    let sag = |x: f32| tall - 0.9 * (1.0 - (x / half) * (x / half));
    for i in 0..cells {
        let (x0, x1) = (-half + i as f32 * step, -half + (i + 1) as f32 * step);
        for row in 0..2 {
            let ink = if (i + row) % 2 == 0 { INK } else { PAPER };
            let (top, bottom) = (row as f32 * 0.85, (row + 1) as f32 * 0.85);
            let corner = |x: f32, down: f32| Vec3::new(x, sag(x) - down, 0.0);
            s.both(corner(x0, bottom), corner(x1, bottom), corner(x1, top), corner(x0, top), ink);
        }
    }
    s
}

pub fn life_ring() -> Shape {
    let mut s = Shape::new();
    let (big, small) = (1.75, 0.22);
    let count = 24;
    for i in 0..count {
        let ink = if i / 3 % 2 == 0 { BUOY } else { PAPER };
        let (a, b) = (i as f32, (i + 1) as f32);
        let place = |t: f32| Vec2::from_angle(t / count as f32 * std::f32::consts::TAU) * big;
        let (a, b) = (place(a), place(b));
        s.rod(Vec3::new(a.x, 0.0, a.y), Vec3::new(b.x, 0.0, b.y), small, 7, ink);
    }
    s
}

pub fn herring() -> Shape {
    let mut s = Shape::new();
    let (back, belly) = (Ink(0x2F6FA8), Ink(0xE4F1F5));
    s.ball(Vec3::ZERO, Vec3::new(0.20, 0.32, 0.80), belly);
    s.ball(Vec3::Y * 0.07, Vec3::new(0.19, 0.30, 0.79), back);
    for side in [-1.0, 1.0] {
        s.both(
            Vec3::new(0.0, 0.0, 0.70),
            Vec3::new(0.0, side * 0.42, 1.22),
            Vec3::new(0.0, side * 0.14, 1.05),
            Vec3::new(0.0, 0.0, 0.95),
            back,
        );
        s.ball_of(Vec3::new(side * 0.15, 0.08, -0.52), Vec3::splat(0.07), (6, 4), INK);
    }
    s
}

pub fn gull(flap: f32) -> Shape {
    let mut s = Shape::new();
    s.ball(Vec3::ZERO, Vec3::new(0.20, 0.19, 0.52), PAPER);
    s.ball(Vec3::new(0.0, 0.14, -0.48), Vec3::splat(0.17), PAPER);
    s.taper(Vec3::new(0.0, 0.11, -0.70), Vec3::new(0.08, 0.07, 0.22), Vec2::ONE, SUN, SUN);
    for side in [-1.0, 1.0] {
        let elbow = Vec3::new(side * 0.75, 0.10 + flap * 0.45, -0.05);
        let tip = Vec3::new(side * 1.55, 0.05 - flap * 0.25, 0.25);
        let root = Vec3::new(side * 0.12, 0.08, 0.0);
        let chord = Vec3::Z * 0.24;
        s.both(root - chord, elbow - chord, elbow + chord, root + chord, Ink(0xAFC0CF));
        s.both(elbow - chord, tip, tip + Vec3::Z * 0.10, elbow + chord, INK);
        s.ball_of(Vec3::new(side * 0.12, 0.19, -0.57), Vec3::splat(0.035), (5, 4), INK);
    }
    s.taper(Vec3::new(0.0, 0.0, 0.58), Vec3::new(0.34, 0.04, 0.32), Vec2::ONE, PAPER, PAPER);
    s
}

pub fn slick() -> Shape {
    let mut s = Shape::new();
    let outline: Vec<Vec2> =
        ring(14, 1.7).enumerate().map(|(i, p)| p * (0.86 + 0.18 * ((i * 7 % 5) as f32 / 4.0))).collect();
    s.extrude(&outline, -0.05, 0.05, INK, Ink(0x1A1620));
    for (x, z, turn) in [(0.0, 0.0, 0.3_f32), (0.75, 0.45, 1.1), (-0.65, 0.55, 2.0)] {
        s.placed(
            Affine3A::from_rotation_translation(Quat::from_rotation_y(turn), Vec3::new(x, 0.12, z)),
            salmiakki,
        );
    }
    s
}

fn salmiakki(s: &mut Shape) {
    let diamond = [Vec2::new(-0.50, 0.0), Vec2::new(0.0, 0.32), Vec2::new(0.50, 0.0), Vec2::new(0.0, -0.32)];
    s.extrude(&diamond, -0.10, 0.12, INK, Ink(0x3A3144));
}

fn mug(s: &mut Shape, ink: Ink) {
    s.lathe(Vec3::Y * -0.35, &[(0.30, 0.0), (0.34, 0.62)], 12, true, ink);
    s.lathe(Vec3::Y * 0.27, &[(0.34, 0.0), (0.27, 0.0)], 12, false, ink);
    s.prism(Vec3::Y * 0.16, 0.04, (0.29, 0.29), 12, Ink(0x4A2A1A));
    for (a, b) in
        [((0.32, 0.16), (0.52, 0.10)), ((0.52, 0.10), (0.52, -0.12)), ((0.52, -0.12), (0.31, -0.20))]
    {
        s.rod(Vec3::new(a.0, a.1, 0.0), Vec3::new(b.0, b.1, 0.0), 0.05, 6, ink);
    }
}

pub fn item(item: Item) -> Shape {
    let mut s = Shape::new();
    match item {
        Item::Coffee => mug(&mut s, BUOY),
        Item::CoffeePot => {
            s.lathe(
                Vec3::Y * -0.45,
                &[(0.40, 0.0), (0.42, 0.45), (0.26, 0.85), (0.28, 0.92)],
                12,
                true,
                Ink(0x2F9BF0),
            );
            s.prism(Vec3::Y * 0.47, 0.10, (0.27, 0.05), 12, INK);
            s.rod(Vec3::new(-0.34, -0.10, 0.0), Vec3::new(-0.62, 0.32, 0.0), 0.07, 6, Ink(0x2F9BF0));
            s.rod(Vec3::new(0.36, 0.25, 0.0), Vec3::new(0.62, 0.15, 0.0), 0.05, 6, INK);
            s.rod(Vec3::new(0.62, 0.15, 0.0), Vec3::new(0.42, -0.22, 0.0), 0.05, 6, INK);
        }
        Item::Salmiakki => {
            s.placed(Affine3A::from_rotation_x(std::f32::consts::FRAC_PI_2), |s| {
                s.placed(Affine3A::from_scale(Vec3::splat(1.3)), salmiakki);
            });
        }
        Item::Herring => s.placed(Affine3A::from_rotation_y(-1.2), |s| {
            s.add(&herring(), Affine3A::from_scale(Vec3::splat(0.7)))
        }),
        Item::Gull => s.placed(Affine3A::from_rotation_y(-0.5), |s| {
            s.add(&gull(0.7), Affine3A::from_scale(Vec3::splat(0.55)))
        }),
        Item::LifeRing => s.placed(Affine3A::from_rotation_x(1.2), |s| {
            s.add(&life_ring(), Affine3A::from_scale(Vec3::new(0.34, 0.75, 0.34)));
        }),
        Item::BigWave => {
            for i in 0..9 {
                let x = -0.6 + i as f32 * 0.14;
                let tall = [0.18, 0.26, 0.38, 0.54, 0.72, 0.86, 0.80, 0.52, 0.30][i];
                s.cuboid(Vec3::new(x, tall / 2.0 - 0.42, 0.0), Vec3::new(0.15, tall, 0.4), Ink(0x1C9AD6));
                s.cuboid(Vec3::new(x, tall - 0.40, 0.0), Vec3::new(0.15, 0.10, 0.44), PAPER);
            }
        }
        Item::Icebreaker => s.placed(Affine3A::from_rotation_y(-0.9), |s| {
            s.add(
                &super::boat::icebreaker(),
                Affine3A::from_scale_rotation_translation(Vec3::splat(0.28), Quat::IDENTITY, Vec3::Y * -0.35),
            );
        }),
    }
    s
}

pub fn flag(palette: &Palette) -> Shape {
    let mut s = Shape::new();
    s.prism(Vec3::ZERO, 7.0, (0.09, 0.05), 6, PAPER.mix(palette.shade, 0.1));
    let cell = |s: &mut Shape, x0: f32, x1: f32, y0: f32, y1: f32, ink: Ink| {
        let corner = |x: f32, y: f32| Vec3::new(x, y, (x * 1.9).sin() * 0.16);
        s.both(corner(x0, y0), corner(x1, y0), corner(x1, y1), corner(x0, y1), ink);
    };
    let blue = Ink(0x1B4FA0);
    for (x0, x1, column_blue) in [(0.0, 0.75, false), (0.75, 1.2, true), (1.2, 1.9, false), (1.9, 2.6, false)]
    {
        cell(&mut s, x0, x1, 5.2, 5.75, if column_blue { blue } else { PAPER });
        cell(&mut s, x0, x1, 5.75, 6.2, blue);
        cell(&mut s, x0, x1, 6.2, 6.75, if column_blue { blue } else { PAPER });
    }
    s
}
