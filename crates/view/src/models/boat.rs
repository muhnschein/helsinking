use bevy::math::{Vec2, Vec3};
use helsinking_sim::Racer;

use crate::palette::{BUOY, INK, Ink, PAPER, SUN};
use crate::shape::Shape;

const WOOD: Ink = Ink(0xE0A25C);
const WOOD_DARK: Ink = Ink(0xA9683A);
const STATIONS: [Station; 8] = [
    Station { z: 1.45, beam: 0.64, sheer: 0.50, keel: -0.16 },
    Station { z: 0.90, beam: 0.77, sheer: 0.47, keel: -0.22 },
    Station { z: 0.20, beam: 0.82, sheer: 0.47, keel: -0.24 },
    Station { z: -0.45, beam: 0.76, sheer: 0.53, keel: -0.23 },
    Station { z: -1.00, beam: 0.58, sheer: 0.64, keel: -0.16 },
    Station { z: -1.40, beam: 0.36, sheer: 0.76, keel: 0.00 },
    Station { z: -1.66, beam: 0.15, sheer: 0.86, keel: 0.26 },
    Station { z: -1.80, beam: 0.03, sheer: 0.93, keel: 0.62 },
];
const STRAKES: [(f32, f32); 5] = [(1.0, 1.0), (1.0, 0.76), (0.94, 0.48), (0.74, 0.20), (0.08, 0.0)];

#[derive(Clone, Copy)]
struct Station {
    z: f32,
    beam: f32,
    sheer: f32,
    keel: f32,
}

impl Station {
    fn outer(self, strake: usize, side: f32) -> Vec3 {
        let (wide, high) = STRAKES[strake];
        Vec3::new(side * self.beam * wide, self.keel + (self.sheer - self.keel) * high, self.z)
    }

    fn inner(self, high: bool, side: f32) -> Vec3 {
        let beam = (self.beam - 0.075).max(0.01);
        let y = if high { self.sheer } else { (self.keel + 0.24).min(self.sheer - 0.05) };
        Vec3::new(side * beam * if high { 1.0 } else { 0.82 }, y, self.z)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Livery {
    pub hull: Ink,
    pub stripe: Ink,
    pub motor: Ink,
}

pub const GHOST: Livery = Livery { hull: Ink(0xBFF0FF), stripe: PAPER, motor: PAPER };

pub fn livery(racer: Racer) -> Livery {
    let (hull, stripe, motor) = match racer {
        Racer::Norppa => (BUOY, PAPER, INK),
        Racer::Hanhi => (Ink(0xFFF9EC), INK, BUOY),
        Racer::Orava => (Ink(0x23C2A0), PAPER, BUOY),
        Racer::Kettu => (Ink(0x7B4FD6), SUN, PAPER),
        Racer::Karhu => (SUN, INK, INK),
        Racer::Siili => (Ink(0xFF7BA5), PAPER, Ink(0x23C2A0)),
        Racer::Hirvi => (Ink(0x188C5C), SUN, PAPER),
        Racer::Kani => (Ink(0x2F9BF0), PAPER, SUN),
    };
    Livery { hull, stripe, motor }
}

pub fn hull(paint: Livery) -> Shape {
    let mut s = Shape::new();
    let strakes = [paint.stripe, paint.hull, paint.hull.mix(INK, 0.16), Ink(0x7A2F2B)];
    for pair in STATIONS.windows(2) {
        let (aft, fore) = (pair[0], pair[1]);
        for side in [-1.0, 1.0] {
            let mut face = |a: Vec3, b: Vec3, c: Vec3, d: Vec3, ink: Ink| {
                if side > 0.0 { s.quad(a, b, c, d, ink) } else { s.quad(d, c, b, a, ink) }
            };
            for (i, ink) in strakes.into_iter().enumerate() {
                face(
                    aft.outer(i, side),
                    aft.outer(i + 1, side),
                    fore.outer(i + 1, side),
                    fore.outer(i, side),
                    ink,
                );
            }
            face(
                fore.inner(true, side),
                aft.inner(true, side),
                aft.outer(0, side),
                fore.outer(0, side),
                WOOD,
            );
            face(
                aft.inner(true, side),
                fore.inner(true, side),
                fore.inner(false, side),
                aft.inner(false, side),
                WOOD_DARK,
            );
        }
        s.quad(
            aft.inner(false, -1.0),
            aft.inner(false, 1.0),
            fore.inner(false, 1.0),
            fore.inner(false, -1.0),
            WOOD,
        );
    }
    let stern = STATIONS[0];
    for i in 0..STRAKES.len() - 1 {
        let ink = if i == 0 { paint.stripe } else { paint.hull.mix(INK, 0.08) };
        s.quad(
            stern.outer(i, -1.0),
            stern.outer(i + 1, -1.0),
            stern.outer(i + 1, 1.0),
            stern.outer(i, 1.0),
            ink,
        );
    }
    s.cuboid(Vec3::new(0.0, 0.40, 1.38), Vec3::new(1.16, 0.22, 0.10), WOOD);
    for (z, wide) in [(0.62, 1.46), (-0.55, 1.30)] {
        s.cuboid(Vec3::new(0.0, 0.34, z), Vec3::new(wide, 0.07, 0.30), WOOD.mix(PAPER, 0.15));
    }
    s.prism(Vec3::new(0.0, 0.80, -1.55), 0.20, (0.05, 0.07), 6, INK);
    s.ball(Vec3::new(0.0, 0.42, -1.12), Vec3::new(0.17, 0.12, 0.17), BUOY);
    for side in [-1.0, 1.0] {
        for z in [0.75, -0.25] {
            s.ball_of(Vec3::new(side * 0.88, 0.22, z), Vec3::new(0.09, 0.17, 0.09), (6, 4), PAPER);
        }
    }
    s
}

pub fn motor(paint: Livery) -> Shape {
    let mut s = Shape::new();
    s.taper(
        Vec3::new(0.0, 0.42, 0.16),
        Vec3::new(0.34, 0.36, 0.46),
        Vec2::new(0.82, 0.78),
        paint.motor,
        paint.motor,
    );
    s.cuboid(Vec3::new(0.0, 0.34, 0.16), Vec3::new(0.36, 0.07, 0.48), paint.stripe);
    s.cuboid(Vec3::new(0.0, -0.08, 0.12), Vec3::new(0.12, 0.70, 0.18), INK);
    s.cuboid(Vec3::new(0.0, -0.40, 0.18), Vec3::new(0.10, 0.12, 0.42), INK);
    s.rod(Vec3::new(0.0, 0.34, -0.06), Vec3::new(0.10, 0.40, -0.66), 0.035, 5, INK);
    s
}

pub fn icebreaker() -> Shape {
    const HULL: Ink = Ink(0x16263F);
    const HOUSE: Ink = Ink(0xF7EBD0);
    let mut s = Shape::new();
    let outline = |scale: f32| -> Vec<Vec2> {
        [
            (-0.95, 1.9),
            (-1.12, 0.6),
            (-1.08, -0.7),
            (-0.7, -1.7),
            (0.0, -2.3),
            (0.7, -1.7),
            (1.08, -0.7),
            (1.12, 0.6),
            (0.95, 1.9),
        ]
        .map(|(x, z)| Vec2::new(x * scale, z * scale))
        .to_vec()
    };
    s.extrude(&outline(0.94), -0.35, 0.15, BUOY, BUOY);
    s.extrude(&outline(1.0), 0.15, 0.95, HULL, Ink(0x2C8C77));
    s.extrude(&outline(1.03), 0.86, 0.98, SUN, Ink(0x2C8C77));
    s.cuboid(Vec3::new(0.0, 1.35, 0.35), Vec3::new(1.45, 0.75, 1.9), HOUSE);
    s.cuboid(Vec3::new(0.0, 1.98, 0.10), Vec3::new(1.65, 0.55, 1.1), HOUSE);
    s.cuboid(Vec3::new(0.0, 2.04, -0.46), Vec3::new(1.50, 0.24, 0.06), INK);
    s.prism(Vec3::new(0.0, 2.0, 0.95), 1.0, (0.34, 0.30), 8, SUN);
    s.prism(Vec3::new(0.0, 2.68, 0.95), 0.2, (0.325, 0.31), 8, INK);
    s.rod(Vec3::new(0.0, 2.2, -0.1), Vec3::new(0.0, 3.3, -0.1), 0.04, 5, INK);
    s.rod(Vec3::new(-0.35, 2.9, -0.1), Vec3::new(0.35, 2.9, -0.1), 0.03, 4, INK);
    s
}
