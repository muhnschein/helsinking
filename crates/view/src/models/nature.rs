use std::f32::consts::{PI, TAU};

use bevy::math::{Vec2, Vec3};

use crate::noise::hash;
use crate::palette::{Ink, Palette};
use crate::shape::{Shape, ring};

pub fn spruce(s: &mut Shape, at: Vec3, tall: f32, palette: &Palette, seed: u32) {
    let shake = |i: i32| hash(i, 3, seed);
    s.prism(at - Vec3::Y * 0.3, tall * 0.22 + 0.3, (0.16, 0.12), 5, palette.rock_dark);
    let snowy = palette.lamps && palette.ground.0 == 0xEAF4FC;
    for i in 0..4 {
        let share = i as f32 / 4.0;
        let radius = tall * (0.27 - share * 0.20) * (0.88 + shake(i) * 0.24);
        let base = at + Vec3::Y * tall * (0.13 + share * 0.80);
        let ink = palette.spruce.mix(palette.leaves[2], share * 0.35);
        s.prism(base, tall * 0.34, (radius, 0.0), 7, ink);
        if snowy {
            s.prism(base + Vec3::Y * tall * 0.10, tall * 0.25, (radius * 0.72, 0.0), 7, palette.ground);
        }
    }
}

pub fn pine(s: &mut Shape, at: Vec3, tall: f32, palette: &Palette, seed: u32) {
    let lean = Vec3::new(hash(1, 0, seed) - 0.5, 0.0, hash(2, 0, seed) - 0.5) * tall * 0.22;
    let crown = at + Vec3::Y * tall * 0.80 + lean;
    s.rod(at - Vec3::Y * 0.3, crown, 0.15, 5, Ink(0xC26A3E).mix(palette.shade, 0.15));
    for i in 0..3 {
        let turn = Vec2::from_angle(i as f32 * 2.1 + hash(i, 5, seed) * 2.0) * tall * 0.17;
        let up = tall * (0.05 + 0.10 * hash(i, 6, seed));
        let size = tall * (0.17 + 0.07 * hash(i, 7, seed));
        s.ball_of(
            crown + Vec3::new(turn.x, up, turn.y),
            Vec3::new(size, size * 0.52, size),
            (7, 4),
            palette.spruce,
        );
    }
}

pub fn leafy(s: &mut Shape, at: Vec3, tall: f32, palette: &Palette, seed: u32) {
    let ink = palette.leaves[(hash(9, 9, seed) * 2.99) as usize];
    let crown = at + Vec3::Y * tall * 0.66;
    s.rod(at - Vec3::Y * 0.3, crown, 0.11, 5, palette.trunk);
    let wide = tall * 0.27;
    s.ball_of(crown, Vec3::new(wide, tall * 0.36, wide), (8, 5), ink);
    let turn = Vec2::from_angle(hash(4, 4, seed) * TAU) * wide * 0.7;
    s.ball_of(
        crown + Vec3::new(turn.x, -tall * 0.10, turn.y),
        Vec3::splat(wide * 0.72),
        (7, 4),
        ink.mix(palette.leaves[1], 0.4),
    );
}

pub fn boulder(s: &mut Shape, at: Vec3, size: f32, palette: &Palette, seed: u32) {
    let count = 6 + (hash(1, 1, seed) * 3.0) as usize;
    let outline: Vec<Vec2> = ring(count, size)
        .enumerate()
        .map(|(i, p)| Vec2::new(at.x, at.z) + p * (0.75 + 0.5 * hash(i as i32, 2, seed)))
        .collect();
    let shift = Vec2::new(hash(3, 1, seed) - 0.5, hash(4, 1, seed) - 0.5) * size * 0.5;
    let top: Vec<Vec3> = outline
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let p = Vec2::new(at.x, at.z) + (*p - Vec2::new(at.x, at.z)) * 0.62 + shift;
            Vec3::new(p.x, at.y + size * (0.45 + 0.4 * hash(i as i32, 8, seed)), p.y)
        })
        .collect();
    let ink = palette.rock.mix(palette.rock_dark, hash(5, 5, seed) * 0.4);
    let hub = top.iter().sum::<Vec3>() / count as f32 + Vec3::Y * size * 0.12;
    for i in 0..count {
        let j = (i + 1) % count;
        let foot = |i: usize| Vec3::new(outline[i].x, at.y - 0.6, outline[i].y);
        s.quad(foot(i), top[i], top[j], foot(j), ink);
        s.tri(hub, top[j], top[i], ink.mix(palette.light, 0.12));
    }
}

pub fn reeds(s: &mut Shape, at: Vec3, palette: &Palette, seed: u32) {
    let ink = palette.grass.mix(palette.leaves[2], 0.45);
    for i in 0..9 {
        let spot = Vec3::new(hash(i, 1, seed) - 0.5, 0.0, hash(i, 2, seed) - 0.5) * 2.6;
        let tall = 1.1 + hash(i, 3, seed) * 1.1;
        let lean = Vec3::new(hash(i, 4, seed) - 0.5, 0.0, hash(i, 5, seed) - 0.5) * 0.5;
        let turn = Vec2::from_angle(hash(i, 6, seed) * PI) * 0.07;
        let side = Vec3::new(turn.x, 0.0, turn.y);
        let foot = at + spot;
        let tip = foot + lean + Vec3::Y * tall;
        s.both(foot - side, foot + side, tip + side * 0.4, tip - side * 0.4, ink);
        s.rod(tip - Vec3::Y * 0.12, tip + Vec3::Y * 0.22, 0.055, 4, Ink(0x7A4A2A));
    }
}

pub fn ice_block(s: &mut Shape, at: Vec3, size: f32, seed: u32) {
    let turn = hash(1, 2, seed) * TAU;
    let tilt = 0.25 + hash(2, 2, seed) * 0.6;
    let place = bevy::math::Affine3A::from_rotation_translation(
        bevy::math::Quat::from_rotation_y(turn) * bevy::math::Quat::from_rotation_x(tilt),
        at,
    );
    s.placed(place, |s| {
        s.cuboid(Vec3::ZERO, Vec3::new(size * 1.5, size * 0.28, size), Ink(0x9ED8F0));
        s.cuboid(Vec3::Y * size * 0.15, Vec3::new(size * 1.5, size * 0.05, size), Ink(0xF4FBFF));
    });
}
