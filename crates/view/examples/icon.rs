use bevy::math::{Affine3A, EulerRot, Quat, Vec2, Vec3, Vec4};
use helsinking_sim::Racer;
use helsinking_view::models::{boat, racer};
use helsinking_view::palette::{BUOY, INK, Ink, PAPER};
use helsinking_view::portrait::{self, Pose};
use helsinking_view::shape::Shape;

const SIZE: usize = 688;
const RIDER: Vec3 = Vec3::new(0.0, 0.40, 0.45);

fn over(under: Vec4, ink: Vec4, share: f32) -> Vec4 {
    under.lerp(ink, share.clamp(0.0, 1.0))
}

fn wave(x: f32, level: f32, height: f32, turns: f32, slide: f32) -> f32 {
    level + height * (x * turns * std::f32::consts::TAU + slide).sin()
}

fn disc(at: Vec2, radius: f32) -> f32 {
    (0.5 + (radius - at.length()) * SIZE as f32).clamp(0.0, 1.0)
}

fn below(at: Vec2, line: f32) -> f32 {
    (0.5 + (at.y - line) * SIZE as f32).clamp(0.0, 1.0)
}

fn sky(at: Vec2) -> Vec4 {
    let mut color = Ink(0xFFE2A0).vec4();
    for (radius, ink) in [(0.42, Ink(0xFFD27A)), (0.33, Ink(0xFFB84A)), (0.245, PAPER)] {
        color = over(color, ink.vec4(), disc(at - Vec2::new(0.06, -0.12), radius));
    }
    color
}

fn sea(at: Vec2, under: Vec4, near: bool) -> Vec4 {
    let bands: &[(f32, f32, f32, f32, Ink)] = if near {
        &[
            (0.185, 0.018, 1.5, 0.4, PAPER),
            (0.211, 0.018, 1.5, 0.2, Ink(0x18A5C9)),
            (0.295, 0.014, 1.9, 2.2, Ink(0x0F7FAE)),
            (0.375, 0.012, 2.3, 4.0, Ink(0x0B5B8C)),
        ]
    } else {
        &[(0.02, 0.010, 1.4, 1.0, Ink(0x7FD3DD)), (0.075, 0.012, 1.7, 3.0, Ink(0x3DBBD2))]
    };
    bands.iter().fold(under, |color, &(level, height, turns, slide, ink)| {
        over(color, ink.vec4(), below(at, wave(at.x, level, height, turns, slide)))
    })
}

fn ring(at: Vec2, under: Vec4) -> Vec4 {
    let distance = at.length();
    let edge = |radius: f32| (0.5 + (distance - radius) * SIZE as f32).clamp(0.0, 1.0);
    let quarter = (at.y.atan2(at.x) / std::f32::consts::FRAC_PI_2 + 0.5).rem_euclid(1.0);
    let band = ((quarter - 0.5).abs() - 0.32) * 110.0;
    let mut ink = over(BUOY.vec4(), PAPER.vec4(), band);
    let light = -at.normalize_or_zero().dot(Vec2::new(0.45, 0.89));
    if light < -0.25 {
        ink *= Vec4::new(0.80, 0.78, 0.88, 1.0);
    }
    let color = over(under, INK.vec4(), edge(0.402) * 0.9);
    over(color, ink, edge(0.414))
}

fn main() -> std::io::Result<()> {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("usage: icon FILE.rgba");
        return Ok(());
    };
    let mut boat = Shape::new();
    boat.add(&boat::hull(boat::livery(Racer::Norppa)), Affine3A::IDENTITY);
    boat.add(&racer::racer(Racer::Norppa), Affine3A::from_translation(RIDER));
    let turn = Quat::from_euler(EulerRot::XYZ, 0.13, 2.72, 0.0);
    let pose = Pose { turn: Quat::from_rotation_z(0.10) * turn, zoom: 0.98, lift: 0.022, rim: 0.0 };
    let boat = portrait::pixels(&boat, pose, SIZE);
    let pixels: Vec<[f32; 4]> = (0..SIZE * SIZE)
        .map(|i| {
            let at = Vec2::new((i % SIZE) as f32 + 0.5, (i / SIZE) as f32 + 0.5) / SIZE as f32 - 0.5;
            let inside = disc(at, 0.408);
            let [r, g, b, a] = boat[i];
            let subject = Vec4::new(r, g, b, 1.0);
            let far = sea(at, sky(at), false);
            let framed = ring(at, far);
            let shown = if at.y < -0.12 { a } else { a * inside };
            let mut color = over(framed, subject, shown);
            color = over(color, sea(at, color, true), inside);
            let alpha = disc(at, 0.492).max(shown);
            [color.x, color.y, color.z, alpha]
        })
        .collect();
    std::fs::write(path, portrait::srgb_bytes(&pixels))
}
