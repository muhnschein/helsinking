use bevy::math::{Affine3A, EulerRot, Quat, Vec2, Vec3};
use helsinking_sim::Racer;

use crate::palette::{BUOY, INK, Ink, PAPER, SUN};
use crate::shape::Shape;

const VEST: Ink = Ink(0xFF6A1F);

struct Coat {
    fur: Ink,
    pale: Ink,
    head: Vec3,
    bulk: f32,
}

fn coat(racer: Racer) -> Coat {
    let (fur, pale, head, bulk) = match racer {
        Racer::Norppa => (0x6F8298, 0xD9E0E3, Vec3::new(0.32, 0.29, 0.32), 1.05),
        Racer::Hanhi => (0x1E2430, 0xFBF6EC, Vec3::new(0.19, 0.19, 0.22), 0.95),
        Racer::Orava => (0xD9571E, 0xFFEBD0, Vec3::new(0.27, 0.26, 0.27), 0.82),
        Racer::Kettu => (0xF07A24, 0xFFF3E2, Vec3::new(0.30, 0.26, 0.28), 0.92),
        Racer::Karhu => (0x6B4027, 0xC99A6B, Vec3::new(0.38, 0.34, 0.34), 1.28),
        Racer::Siili => (0x5C4434, 0xEBCBA0, Vec3::new(0.29, 0.28, 0.28), 0.92),
        Racer::Hirvi => (0x7A5136, 0xC4A07C, Vec3::new(0.25, 0.27, 0.27), 1.18),
        Racer::Kani => (0x9C8F86, 0xF6EFE6, Vec3::new(0.27, 0.26, 0.26), 0.86),
    };
    Coat { fur: Ink(fur), pale: Ink(pale), head, bulk }
}

fn sides(mut draw: impl FnMut(f32)) {
    draw(-1.0);
    draw(1.0);
}

fn eyes(s: &mut Shape, head: Vec3, radii: Vec3) {
    sides(|side| {
        let at = head + Vec3::new(side * radii.x * 0.50, radii.y * 0.22, -radii.z * 0.86);
        s.ball_of(at, Vec3::new(0.058, 0.072, 0.045), (8, 5), INK);
        s.glowing(1.0, |s| {
            s.ball_of(at + Vec3::new(0.012, 0.028, -0.036), Vec3::splat(0.017), (5, 4), PAPER)
        });
    });
}

pub fn racer(racer: Racer) -> Shape {
    let Coat { fur, pale, head: radii, bulk } = coat(racer);
    let mut s = Shape::new();
    let tall = 0.26 + 0.20 * bulk;
    s.ball(Vec3::new(0.0, 0.26 * bulk, 0.0), Vec3::new(0.30, 0.32, 0.27) * bulk, fur);
    s.lathe(
        Vec3::ZERO,
        &[
            (0.26 * bulk, 0.08),
            (0.34 * bulk, 0.24 * bulk),
            (0.33 * bulk, 0.40 * bulk),
            (0.20 * bulk, tall + 0.10),
        ],
        10,
        true,
        VEST,
    );
    s.lathe(Vec3::ZERO, &[(0.352 * bulk, 0.27 * bulk), (0.350 * bulk, 0.34 * bulk)], 10, true, PAPER);
    s.cuboid(Vec3::new(0.0, 0.30 * bulk, -0.33 * bulk), Vec3::new(0.05, 0.34 * bulk, 0.05), SUN);
    sides(|side| {
        let shoulder = Vec3::new(side * 0.29 * bulk, 0.38 * bulk, -0.02);
        let hand = if side > 0.0 { Vec3::new(0.24, 0.16, 0.42) } else { Vec3::new(-0.36, 0.13, -0.30) };
        s.rod(shoulder, hand, 0.085 * bulk, 7, fur);
        s.ball_of(shoulder, Vec3::splat(0.115 * bulk), (8, 5), fur);
        s.ball_of(hand, Vec3::splat(0.10 * bulk), (8, 5), if racer == Racer::Kettu { INK } else { fur });
        s.ball(Vec3::new(side * 0.17, 0.06, -0.34), Vec3::new(0.11, 0.10, 0.22), fur);
    });
    let head = Vec3::new(0.0, tall + 0.10 + radii.y * 0.92, -0.05);
    if racer != Racer::Hanhi {
        s.ball_of(head, radii, (14, 9), fur);
        eyes(&mut s, head, radii);
    }
    match racer {
        Racer::Norppa => seal(&mut s, head, radii, pale),
        Racer::Hanhi => goose(&mut s, head, fur, pale),
        Racer::Orava => squirrel(&mut s, head, radii, fur, pale),
        Racer::Kettu => fox(&mut s, head, radii, fur, pale),
        Racer::Karhu => bear(&mut s, head, radii, fur, pale),
        Racer::Siili => hedgehog(&mut s, head, radii, fur, pale),
        Racer::Hirvi => moose(&mut s, head, radii, fur, pale),
        Racer::Kani => rabbit(&mut s, head, radii, fur, pale),
    }
    s
}

fn muzzle(s: &mut Shape, head: Vec3, radii: Vec3, reach: f32, size: Vec3, pale: Ink) {
    let at = head + Vec3::new(0.0, -radii.y * 0.28, -radii.z * reach);
    s.ball(at, size, pale);
    s.ball_of(at + Vec3::new(0.0, size.y * 0.55, -size.z * 0.86), Vec3::new(0.06, 0.045, 0.05), (8, 5), INK);
}

fn cone(s: &mut Shape, from: Vec3, to: Vec3, radius: f32, sides: usize, ink: Ink) {
    let along = to - from;
    let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
    s.placed(Affine3A::from_rotation_translation(turn, from), |s| {
        s.prism(Vec3::ZERO, along.length(), (radius, 0.0), sides, ink);
    });
}

fn seal(s: &mut Shape, head: Vec3, radii: Vec3, pale: Ink) {
    let snout = head + Vec3::new(0.0, -radii.y * 0.25, -radii.z * 0.80);
    sides(|side| {
        s.ball(snout + Vec3::new(side * 0.075, 0.0, 0.0), Vec3::new(0.11, 0.095, 0.12), pale);
        for lift in [-0.035, 0.0, 0.035] {
            let root = snout + Vec3::new(side * 0.13, lift, -0.05);
            s.rod(root, root + Vec3::new(side * 0.17, lift * 1.4, 0.03), 0.008, 4, PAPER);
        }
    });
    s.ball_of(snout + Vec3::new(0.0, 0.06, -0.09), Vec3::new(0.055, 0.04, 0.05), (8, 5), INK);
    for (turn, tilt) in
        [(2.3, 0.75), (3.1, 0.25), (3.9, 0.85), (2.75, 1.25), (3.65, -0.15), (1.75, 0.35), (4.55, 0.45)]
    {
        let (turn, tilt): (f32, f32) = (turn, tilt);
        let out = Vec3::new(turn.sin() * tilt.cos(), tilt.sin(), -turn.cos() * tilt.cos());
        let turn = Quat::from_rotation_arc(Vec3::Y, out);
        s.placed(Affine3A::from_rotation_translation(turn, head + out * radii * 0.985), |s| {
            s.lathe(
                Vec3::ZERO,
                &[(0.082, -0.03), (0.075, 0.016), (0.045, 0.016), (0.040, -0.03)],
                9,
                false,
                pale,
            );
        });
    }
    s.ball(Vec3::new(0.0, 0.10, 0.42), Vec3::new(0.24, 0.05, 0.16), Ink(0x5D6E82));
}

fn goose(s: &mut Shape, head: Vec3, fur: Ink, pale: Ink) {
    let top = head + Vec3::Y * 0.36;
    s.lathe(Vec3::new(0.0, 0.40, -0.02), &[(0.17, 0.0), (0.115, 0.18), (0.105, top.y - 0.44)], 10, true, fur);
    s.ball_of(top, Vec3::new(0.185, 0.18, 0.21), (12, 8), pale);
    s.ball_of(top + Vec3::new(0.0, 0.055, 0.045), Vec3::new(0.178, 0.165, 0.20), (12, 8), fur);
    eyes(s, top, Vec3::new(0.20, 0.17, 0.19));
    cone(s, top + Vec3::new(0.0, -0.02, -0.14), top + Vec3::new(0.0, -0.05, -0.44), 0.085, 7, Ink(0xFF8A1F));
    sides(|side| {
        s.placed(
            Affine3A::from_rotation_translation(
                Quat::from_euler(EulerRot::YXZ, side * 0.25, 0.25, side * -0.35),
                Vec3::new(side * 0.33, 0.30, 0.10),
            ),
            |s| s.ball(Vec3::ZERO, Vec3::new(0.09, 0.20, 0.32), Ink(0x9AA7B4)),
        );
    });
    s.ball(Vec3::new(0.0, 0.18, 0.36), Vec3::new(0.16, 0.10, 0.18), pale);
}

fn squirrel(s: &mut Shape, head: Vec3, radii: Vec3, fur: Ink, pale: Ink) {
    muzzle(s, head, radii, 0.72, Vec3::new(0.13, 0.10, 0.12), pale);
    sides(|side| {
        let root = head + Vec3::new(side * 0.16, radii.y * 0.70, 0.02);
        cone(s, root, root + Vec3::new(side * 0.07, 0.24, 0.02), 0.085, 6, fur);
        cone(
            s,
            root + Vec3::new(side * 0.045, 0.15, 0.01),
            root + Vec3::new(side * 0.12, 0.38, 0.05),
            0.04,
            5,
            Ink(0x8E3210),
        );
    });
    for (y, z, r) in
        [(0.12, 0.40, 0.15), (0.36, 0.52, 0.20), (0.64, 0.55, 0.235), (0.92, 0.50, 0.22), (1.10, 0.62, 0.15)]
    {
        s.ball(
            Vec3::new(0.0, y, z),
            Vec3::new(r * 0.85, r * 1.05, r),
            fur.mix(Ink(0x8E3210), (y * 0.4).min(0.4)),
        );
    }
}

fn fox(s: &mut Shape, head: Vec3, radii: Vec3, fur: Ink, pale: Ink) {
    let snout = head + Vec3::new(0.0, -radii.y * 0.22, -radii.z * 0.65);
    cone(s, snout, snout + Vec3::new(0.0, -0.05, -0.34), 0.15, 8, pale);
    s.ball_of(snout + Vec3::new(0.0, -0.035, -0.31), Vec3::splat(0.05), (8, 5), INK);
    sides(|side| {
        s.ball(head + Vec3::new(side * 0.19, -0.10, -0.12), Vec3::new(0.13, 0.12, 0.14), pale);
        let root = head + Vec3::new(side * 0.18, radii.y * 0.62, 0.02);
        cone(s, root, root + Vec3::new(side * 0.06, 0.32, 0.03), 0.12, 5, fur);
        cone(
            s,
            root + Vec3::new(side * 0.037, 0.19, 0.018),
            root + Vec3::new(side * 0.064, 0.345, 0.035),
            0.055,
            5,
            INK,
        );
    });
    for (x, y, z, r) in [(0.05, 0.10, 0.42, 0.11), (0.16, 0.20, 0.60, 0.16), (0.27, 0.36, 0.74, 0.18)] {
        s.ball(Vec3::new(-x, y, z), Vec3::splat(r), fur);
    }
    s.ball(Vec3::new(-0.34, 0.54, 0.82), Vec3::new(0.13, 0.17, 0.13), pale);
}

fn bear(s: &mut Shape, head: Vec3, radii: Vec3, fur: Ink, pale: Ink) {
    muzzle(s, head, radii, 0.80, Vec3::new(0.17, 0.13, 0.16), pale);
    sides(|side| {
        let at = head + Vec3::new(side * 0.27, radii.y * 0.78, 0.03);
        s.ball(at, Vec3::new(0.13, 0.13, 0.08), fur);
        s.ball(at + Vec3::new(0.0, -0.01, -0.045), Vec3::new(0.08, 0.08, 0.05), pale);
    });
    s.ball(Vec3::new(0.0, 0.20, 0.40), Vec3::splat(0.10), fur);
}

fn hedgehog(s: &mut Shape, head: Vec3, radii: Vec3, fur: Ink, pale: Ink) {
    s.ball(head + Vec3::new(0.0, -0.05, -0.08), Vec3::new(0.25, 0.23, 0.24), pale);
    let snout = head + Vec3::new(0.0, -0.08, -0.22);
    cone(s, snout, snout + Vec3::new(0.0, 0.02, -0.26), 0.11, 8, pale);
    s.ball_of(snout + Vec3::new(0.0, 0.02, -0.26), Vec3::splat(0.052), (8, 5), INK);
    eyes(s, head + Vec3::new(0.0, 0.0, -0.05), Vec3::new(0.24, 0.24, 0.27));
    let mut spikes = |centre: Vec3, radii: Vec3, count: i32, back: f32| {
        for i in 0..count {
            let y = 1.0 - (i as f32 + 0.5) / count as f32 * 1.5;
            let turn = i as f32 * 2.399_963;
            let flat = (1.0 - y * y).max(0.0).sqrt();
            let out = Vec3::new(turn.cos() * flat, y, turn.sin() * flat);
            if out.z < back {
                continue;
            }
            let root = centre + out * radii * 0.88;
            let tip = root + (out + Vec3::new(0.0, 0.1, 0.35)).normalize() * 0.21;
            cone(s, root, tip, 0.062, 4, fur.mix(PAPER, if i % 3 == 0 { 0.35 } else { 0.0 }));
        }
    };
    spikes(head, radii, 74, -0.30);
    spikes(Vec3::new(0.0, 0.26, 0.06), Vec3::new(0.32, 0.30, 0.34), 60, 0.35);
}

fn moose(s: &mut Shape, head: Vec3, radii: Vec3, fur: Ink, pale: Ink) {
    s.ball(head + Vec3::new(0.0, -0.13, -0.32), Vec3::new(0.17, 0.17, 0.26), fur.mix(pale, 0.25));
    s.ball(head + Vec3::new(0.0, -0.18, -0.50), Vec3::new(0.16, 0.13, 0.13), pale);
    s.ball(head + Vec3::new(0.0, -0.42, -0.16), Vec3::new(0.05, 0.14, 0.05), fur);
    let antler = [
        Vec2::new(0.02, 0.00),
        Vec2::new(0.20, 0.02),
        Vec2::new(0.42, 0.00),
        Vec2::new(0.60, 0.14),
        Vec2::new(0.52, 0.17),
        Vec2::new(0.64, 0.34),
        Vec2::new(0.51, 0.29),
        Vec2::new(0.53, 0.48),
        Vec2::new(0.41, 0.35),
        Vec2::new(0.37, 0.50),
        Vec2::new(0.29, 0.31),
        Vec2::new(0.18, 0.12),
        Vec2::new(0.02, 0.07),
    ];
    sides(|side| {
        s.ball(head + Vec3::new(side * 0.29, 0.12, 0.04), Vec3::new(0.14, 0.06, 0.06), fur);
        let root = head + Vec3::new(side * 0.09, radii.y * 0.72, 0.0);
        let place = Affine3A::from_scale_rotation_translation(
            Vec3::new(side * 1.15, 1.15, 1.0),
            Quat::from_rotation_y(side * -0.30),
            root,
        );
        s.placed(place, |s| {
            for i in 1..antler.len() - 1 {
                let half = antler.len() / 2;
                let (a, b) = (antler[i], antler[i + 1]);
                let hub = antler[if i < half { 11 } else { 1 }].lerp(antler[2], 0.35);
                let point = |p: Vec2, z: f32| Vec3::new(p.x, p.y, z);
                s.both(point(hub, 0.05), point(a, 0.0), point(b, 0.0), point(hub, -0.05), Ink(0xE3C79C));
            }
            s.rod(Vec3::ZERO, Vec3::new(0.24, 0.10, 0.0), 0.045, 6, Ink(0xE3C79C));
        });
    });
    s.ball(Vec3::new(0.0, 0.24, 0.36), Vec3::new(0.07, 0.10, 0.07), fur);
}

fn rabbit(s: &mut Shape, head: Vec3, radii: Vec3, fur: Ink, pale: Ink) {
    muzzle(s, head, radii, 0.74, Vec3::new(0.13, 0.10, 0.11), pale);
    sides(|side| {
        s.placed(
            Affine3A::from_rotation_translation(
                Quat::from_euler(EulerRot::XYZ, 0.28, 0.0, side * -0.20),
                head + Vec3::new(side * 0.11, radii.y * 0.72, 0.03),
            ),
            |s| {
                s.ball(Vec3::new(0.0, 0.28, 0.0), Vec3::new(0.085, 0.33, 0.055), fur);
                s.ball(Vec3::new(0.0, 0.27, -0.035), Vec3::new(0.05, 0.25, 0.035), Ink(0xF2A9A4));
            },
        );
    });
    s.cuboid(head + Vec3::new(0.0, -0.17, -0.33), Vec3::new(0.06, 0.07, 0.02), PAPER);
    s.ball(Vec3::new(0.0, 0.16, 0.36), Vec3::splat(0.13), pale);
}

pub fn accent(racer: Racer) -> Ink {
    match racer {
        Racer::Hanhi => BUOY,
        other => super::boat::livery(other).hull,
    }
}
