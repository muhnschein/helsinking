use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::math::{Affine3A, IVec2, Quat, Vec2, Vec3};
use bevy::platform::collections::HashMap;
use helsinking_sim::track::IslandKind;
use helsinking_sim::{Theme, Track};

use crate::models::{nature, things, town};
use crate::noise::{hash, smooth};
use crate::palette::{BUOY, INK, Ink, PAPER, Palette, SUN};
use crate::shape::{Shape, at, ring, turned};
use crate::shore::{CHUNK, Land};

#[derive(Default)]
struct Chunks {
    near: HashMap<IVec2, Shape>,
    far: Shape,
}

impl Chunks {
    fn here(&mut self, spot: Vec2) -> &mut Shape {
        self.near.entry((spot / CHUNK).floor().as_ivec2()).or_default()
    }
}

pub fn build(track: &Track, land: &Land, palette: &Palette) -> Vec<Shape> {
    let mut chunks = Chunks::default();
    horizon(&mut chunks.far, palette, land);
    match track.theme {
        Theme::SummerDay => market_square(&mut chunks, land, palette),
        Theme::AutumnMorning => forest(&mut chunks, land, palette),
        Theme::MidnightSun => sea_fortress(&mut chunks, track, land, palette),
        Theme::WinterNight => pack_ice(&mut chunks, track, land),
    }
    islands(&mut chunks, track, land, palette);
    turn_boards(&mut chunks, track, land);
    start_gate(&mut chunks, track, palette);
    let mut shapes: Vec<Shape> = chunks.near.into_values().filter(|s| !s.is_empty()).collect();
    shapes.push(chunks.far);
    shapes
}

fn spots(land: &Land, step: f32, seed: u32) -> impl Iterator<Item = (Vec2, f32, u32)> {
    let (low, high) = land.extent();
    let cells = ((high - low) / step).as_ivec2();
    (0..cells.y).flat_map(move |z| (0..cells.x).map(move |x| (x, z))).filter_map(move |(x, z)| {
        let shake = Vec2::new(hash(x, z, seed), hash(x, z, seed + 1));
        let spot = low + (Vec2::new(x as f32, z as f32) + shake) * step;
        let inland = land.inland(spot);
        (inland > 0.0).then(|| (spot, inland, (hash(x, z, seed + 2) * 1e6) as u32))
    })
}

fn on(land: &Land, spot: Vec2) -> Vec3 {
    Vec3::new(spot.x, land.ground(spot), spot.y)
}

fn market_square(chunks: &mut Chunks, land: &Land, palette: &Palette) {
    let (low, high) = land.bounds();
    let church = Vec2::new(low.x + 190.0, low.y - 104.0);
    let wheel = Vec2::new(low.x + 236.0, low.y - 34.0);
    let floor = 1.35;
    chunks.here(church).placed(at(church.x, floor, church.y), town::cathedral);
    chunks.here(wheel).placed(turned(Vec3::new(wheel.x, floor, wheel.y), 0.35), |s| town::wheel(s, 0.2));

    let mut x = low.x - 90.0;
    let mut plot = 0;
    while x < high.x + 60.0 {
        for row in 0..3 {
            let seed = plot * 7 + row as u32;
            let size = Vec3::new(
                13.0 + hash(plot as i32, row, 1) * 4.0,
                8.5 + hash(plot as i32, row, 2) * 6.5,
                11.0,
            );
            let spot = Vec2::new(x + size.x / 2.0, low.y - 45.0 - row as f32 * 16.0);
            let square = (spot.x - church.x).abs() < 31.0;
            if square || spot.distance(wheel) < 22.0 || land.inland(spot) < 9.0 || land.city(spot) < 1.0 {
                continue;
            }
            town::townhouse(chunks.here(spot), Vec3::new(spot.x, floor, spot.y), size, palette.lamps, seed);
        }
        x += 17.8;
        plot += 1;
    }
    for i in 0..26 {
        let along = Vec2::new(low.x + 20.0 + i as f32 * 6.4, low.y - 23.5);
        let inland = land.inland(along);
        if land.city(along) > 0.95 && (4.0..26.0).contains(&inland) && i % 7 != 6 {
            town::stall(
                chunks.here(along),
                Vec3::new(along.x, floor, along.y),
                hash(i, 1, 3) * 0.3 - 0.15,
                i as u32,
            );
        }
    }
    for i in 0..30 {
        let spot = Vec2::new(low.x - 40.0 + i as f32 * 13.0, low.y - 16.5);
        if land.city(spot) > 0.95 && land.inland(spot) > 0.8 {
            let shape = chunks.here(spot);
            let foot = Vec3::new(spot.x, floor, spot.y);
            shape.prism(foot, 4.4, (0.09, 0.06), 6, INK);
            shape.ball_of(foot + Vec3::Y * 4.5, Vec3::splat(0.28), (7, 5), PAPER);
        }
    }
    for (spot, inland, seed) in spots(land, 6.5, 100) {
        if land.city(spot) > 0.02 || inland < 2.2 {
            continue;
        }
        let ground = on(land, spot);
        let shape = chunks.here(spot);
        match seed % 100 {
            0..=33 => nature::leafy(shape, ground, 5.0 + (seed % 7) as f32 * 0.5, palette, seed),
            34..=52 => nature::pine(shape, ground, 7.0 + (seed % 9) as f32 * 0.5, palette, seed),
            53..=66 => nature::boulder(shape, ground, 0.8 + (seed % 5) as f32 * 0.3, palette, seed),
            67..=69 if inland > 6.0 => town::cottage(shape, ground, seed as f32, palette.lamps, seed),
            _ => {}
        }
    }
    let berth = Vec2::new(high.x + 135.0, low.y + 70.0);
    chunks.far.placed(turned(Vec3::new(berth.x, 0.0, berth.y), 0.25), |s| town::ship(s, 120.0, PAPER, BUOY));
    let berth = Vec2::new(low.x - 135.0, high.y - 40.0);
    chunks.far.placed(turned(Vec3::new(berth.x, 0.0, berth.y), -0.3), |s| {
        town::ship(s, 105.0, PAPER, Ink(0x1B4FA0))
    });
}

fn forest(chunks: &mut Chunks, land: &Land, palette: &Palette) {
    for (spot, inland, seed) in spots(land, 5.2, 200) {
        let ground = on(land, spot);
        let shape = chunks.here(spot);
        let grove = smooth(spot / 24.0, 71);
        let kind = seed % 100;
        if inland < 1.6 {
            if smooth(spot / 11.0, 72) > 0.45 {
                nature::reeds(shape, ground - Vec3::Y * 0.3, palette, seed);
            }
        } else if inland < 3.4 {
            if kind < 30 {
                nature::boulder(shape, ground, 0.7 + (seed % 5) as f32 * 0.25, palette, seed);
            }
        } else if kind < 3 && inland > 6.0 {
            town::cottage(shape, ground, seed as f32, true, seed);
        } else if inland < 34.0 && kind < 72 {
            if grove > 0.56 {
                nature::spruce(shape, ground, 7.0 + (seed % 11) as f32 * 0.6, palette, seed);
            } else {
                nature::leafy(shape, ground, 5.5 + (seed % 9) as f32 * 0.5, palette, seed);
            }
        }
    }
}

fn sea_fortress(chunks: &mut Chunks, track: &Track, land: &Land, palette: &Palette) {
    let stone = Ink(0xC9A296).mix(palette.rock_dark, 0.10);
    let count = track.samples.len();
    let mut walls: Vec<Vec2> = Vec::new();
    for side in [1.0, -1.0] {
        let mut run: Vec<Vec3> = Vec::new();
        for i in 0..=count {
            let sample = &track.samples[i % count];
            let spot = sample.position + sample.right() * side * (sample.half_width + 3.4);
            let deep = sample.position + sample.right() * side * (sample.half_width + 11.0);
            let wanted = smooth(Vec2::new(i as f32 / 16.0, side * 9.0 + 20.0), 81) > 0.47;
            let fits = land.inland(spot) > 2.4 && land.inland(deep) > 6.0 && sample.curvature.abs() < 0.03;
            if wanted && fits && i < count {
                if i % 3 == 0 || run.is_empty() {
                    run.push(Vec3::new(spot.x, land.height(spot, 2.0).min(1.4), spot.y));
                    walls.push(spot);
                }
            } else if run.len() > 2 {
                if side < 0.0 {
                    run.reverse();
                }
                let middle = run[run.len() / 2];
                town::fortress(chunks.here(Vec2::new(middle.x, middle.z)), &run, 4.2, stone, palette.grass);
                run.clear();
            } else {
                run.clear();
            }
        }
    }
    let clear = |spot: Vec2, reach: f32| walls.iter().all(|w| w.distance(spot) > reach);
    let best = spots(land, 9.0, 300)
        .filter(|&(spot, inland, _)| inland > 13.0 && clear(spot, 20.0))
        .min_by(|a, b| a.0.length().total_cmp(&b.0.length()));
    let church = best.map_or(Vec2::splat(1e6), |(spot, ..)| spot);
    if best.is_some() {
        let ground = on(land, church);
        chunks.here(church).placed(turned(ground - Vec3::Y * 0.8, 0.5), |s| town::church_light(s, true));
    }
    for (spot, inland, seed) in spots(land, 6.4, 400) {
        if inland < 1.8 || !clear(spot, 9.5) || spot.distance(church) < 15.0 {
            continue;
        }
        let ground = on(land, spot);
        let shape = chunks.here(spot);
        match seed % 100 {
            0..=14 => nature::pine(shape, ground, 6.0 + (seed % 9) as f32 * 0.5, palette, seed),
            15..=26 => nature::leafy(shape, ground, 4.5 + (seed % 7) as f32 * 0.4, palette, seed),
            27..=58 => nature::boulder(shape, ground, 0.8 + (seed % 6) as f32 * 0.35, palette, seed),
            59..=62 if inland > 7.0 => town::cottage(shape, ground, seed as f32, true, seed),
            _ => {}
        }
    }
}

fn pack_ice(chunks: &mut Chunks, track: &Track, land: &Land) {
    for (spot, inland, seed) in spots(land, 6.0, 500) {
        let ridge = (smooth(spot / 13.0, 33) - 0.5).abs() < 0.045;
        if inland > 2.0 && (ridge || seed % 100 < 5) && seed % 100 < 62 {
            let size = 0.7 + (seed % 9) as f32 * 0.16;
            nature::ice_block(chunks.here(spot), on(land, spot) + Vec3::Y * size * 0.25, size, seed);
        }
    }
    let count = track.samples.len();
    for i in (0..count).step_by(6) {
        let sample = &track.samples[i];
        for side in [-1.0, 1.0] {
            let spot = sample.position + sample.right() * side * (sample.half_width + 1.5);
            if land.inland(spot) < 0.8 {
                continue;
            }
            let foot = on(land, spot);
            let shape = chunks.here(spot);
            let glass = if side > 0.0 { Ink(0x6CFFB0) } else { Ink(0xFF7A5C) };
            shape.cuboid(foot + Vec3::Y * 0.25, Vec3::new(0.5, 0.5, 0.5), Ink(0xF4FBFF));
            shape.glowing(1.0, |s| s.cuboid(foot + Vec3::Y * 0.78, Vec3::new(0.36, 0.56, 0.36), glass));
            shape.taper(foot + Vec3::Y * 1.16, Vec3::new(0.52, 0.22, 0.52), Vec2::splat(0.3), INK, INK);
        }
    }
    let (low, high) = land.extent();
    let floor = 0.75;
    let far = 1500.0;
    let snow = Palette::of(Theme::WinterNight).ground.mix(Ink(0x3A4FA8), 0.12);
    let corner = |x: f32, z: f32| Vec3::new(x, floor, z);
    for (x0, z0, x1, z1) in [
        (-far, -far, far, low.y),
        (-far, high.y, far, far),
        (-far, low.y, low.x, high.y),
        (high.x, low.y, far, high.y),
    ] {
        chunks.far.quad(corner(x0, z0), corner(x0, z1), corner(x1, z1), corner(x1, z0), snow);
    }
    let berth = Vec3::new(high.x + 40.0, 0.0, (low.y + high.y) / 2.0 - 60.0);
    chunks.far.placed(turned(berth, 0.6), |s| town::ship(s, 95.0, Ink(0x18273F), SUN));
}

fn islands(chunks: &mut Chunks, track: &Track, land: &Land, palette: &Palette) {
    let rocks = track.islands.iter().filter(|i| i.kind == IslandKind::Rock);
    let biggest = rocks.map(|i| i.radius).fold(0.0, f32::max);
    for island in &track.islands {
        if island.kind == IslandKind::IceFloe {
            continue;
        }
        let shape = chunks.here(island.centre);
        let centre = Vec3::new(island.centre.x, 0.0, island.centre.y);
        shape.placed(Affine3A::from_translation(centre), |s| land.island(palette, island, s));
        let top = centre + Vec3::Y * island.height;
        if island.kind == IslandKind::Wooded {
            let trees = (island.radius * 1.2) as i32 + 1;
            for i in 0..trees {
                let turn = Vec2::from_angle(i as f32 * 2.4)
                    * island.radius
                    * 0.42
                    * (i as f32 / trees as f32).sqrt();
                let foot = top + Vec3::new(turn.x, -0.35 - turn.length() * 0.18, turn.y);
                if i % 3 == 1 {
                    nature::leafy(shape, foot, 4.6, palette, i as u32 + 5);
                } else {
                    nature::spruce(shape, foot, 6.4 + (i % 3) as f32, palette, i as u32);
                }
            }
        } else if track.theme == Theme::WinterNight && island.radius == biggest {
            shape.placed(at(top.x, top.y - 1.3, top.z), town::lighthouse);
        } else {
            shape
                .placed(at(top.x, top.y - 0.4, top.z), |s| s.add(&things::flag(palette), Affine3A::IDENTITY));
        }
    }
}

fn turn_boards(chunks: &mut Chunks, track: &Track, land: &Land) {
    let count = track.samples.len();
    let mut since = 100;
    for (i, sample) in track.samples.iter().enumerate() {
        since += 1;
        let ahead = &track.samples[(i + 3) % count];
        if sample.curvature.abs() < 0.022 || since < 4 {
            continue;
        }
        let way = sample.tangent.perp_dot(ahead.tangent).signum();
        let spot = sample.position - sample.right() * way * (sample.half_width + 1.6);
        if land.inland(spot) < 0.8 {
            continue;
        }
        since = 0;
        let facing = -sample.tangent + sample.right() * way * 0.35;
        let place = turned(on(land, spot) + Vec3::Y * 0.2, facing.x.atan2(facing.y));
        chunks.here(spot).placed(place, |s| {
            for x in [-1.0, 1.0] {
                s.prism(Vec3::new(x, -0.6, -0.08), 2.6, (0.08, 0.08), 5, INK);
            }
            s.cuboid(Vec3::Y * 1.45, Vec3::new(3.2, 1.35, 0.12), PAPER);
            for step in [-0.8, 0.25] {
                let point = |x: f32, y: f32| Vec3::new((x + step) * way, 1.45 + y, 0.08);
                let chevron = [point(0.0, 0.52), point(0.32, 0.52), point(0.72, 0.0), point(0.40, 0.0)];
                let below = [point(0.0, -0.52), point(0.32, -0.52), point(0.72, 0.0), point(0.40, 0.0)];
                for [a, b, c, d] in [chevron, below] {
                    s.both(a, b, c, d, BUOY);
                }
            }
        });
    }
}

fn start_gate(chunks: &mut Chunks, track: &Track, palette: &Palette) {
    let sample = &track.samples[0];
    let place = turned(
        Vec3::new(sample.position.x, 0.0, sample.position.y),
        helsinking_sim::boat::yaw_of(sample.tangent),
    );
    let shape = chunks.here(sample.position);
    shape.add(&things::gate(sample.half_width - 0.6), place);
    for side in [-1.0, 1.0] {
        let spot = sample.position + sample.right() * side * (sample.half_width + 4.0);
        shape.placed(turned(Vec3::new(spot.x, 1.0, spot.y), 0.6), |s| {
            s.add(&things::flag(palette), Affine3A::IDENTITY)
        });
    }
}

fn horizon(shape: &mut Shape, palette: &Palette, land: &Land) {
    let (low, high) = land.bounds();
    let centre = (low + high) / 2.0;
    for (layer, (radius, ink)) in
        [(900.0, palette.far[2]), (720.0, palette.far[1]), (560.0, palette.far[0])].into_iter().enumerate()
    {
        let steps = 260;
        let layer = layer as i32;
        let profile = |i: i32| {
            let share = i.rem_euclid(steps) as f32 / steps as f32;
            let turn = Vec2::from_angle(share * TAU);
            let land = smooth(turn * 3.1 + 7.0 * layer as f32 + 20.0, 91);
            let rise = ((land - 0.42) * 5.0).clamp(0.0, 1.0);
            let trees = hash(i.rem_euclid(steps), layer, 92) * 7.0 + 9.0;
            (turn, rise * trees * (1.0 + layer as f32 * -0.12), share)
        };
        let base = -2.0;
        shape.glowing(1.0, |s| {
            for i in 0..steps {
                let ((from, a, _), (to, b, _)) = (profile(i), profile(i + 1));
                if a + b < 0.5 {
                    continue;
                }
                let point = |turn: Vec2, y: f32| {
                    let p = centre + turn * radius;
                    Vec3::new(p.x, y, p.y)
                };
                let middle = (from + to).normalize_or_zero();
                let peak = (a + b) / 2.0 + if palette.theme == Theme::SummerDay { 1.0 } else { 5.0 };
                s.quad(
                    point(from, base),
                    point(from, a * 0.7),
                    point(middle, peak),
                    point(middle, base),
                    ink,
                );
                s.quad(point(middle, base), point(middle, peak), point(to, b * 0.7), point(to, base), ink);
            }
        });
    }
    let ink = palette.far[0].mix(INK, 0.10);
    let mut tower = |turn: f32, wide: f32, tall: f32, lamp: bool| {
        let p = centre + Vec2::from_angle(turn) * 550.0;
        let place = Affine3A::from_rotation_translation(
            Quat::from_rotation_y(FRAC_PI_2 - turn),
            Vec3::new(p.x, 0.0, p.y),
        );
        shape.placed(place, |s| {
            s.glowing(1.0, |s| {
                s.cuboid(Vec3::Y * tall / 2.0, Vec3::new(wide, tall, wide), ink);
                if lamp {
                    s.ball_of(
                        Vec3::Y * (tall + 1.5),
                        Vec3::splat(1.6),
                        (6, 4),
                        if palette.lamps { SUN } else { BUOY },
                    );
                }
            });
        });
    };
    for (turn, wide, tall, lamp) in [
        (0.4, 5.0, 62.0, true),
        (0.47, 5.0, 55.0, true),
        (2.2, 9.0, 34.0, false),
        (2.26, 13.0, 26.0, false),
        (2.35, 8.0, 42.0, false),
        (3.9, 4.0, 70.0, true),
        (PI + 1.9, 12.0, 30.0, false),
        (PI + 1.98, 10.0, 38.0, false),
    ] {
        tower(turn, wide, tall, lamp);
    }
    if palette.theme == Theme::SummerDay {
        for (i, p) in ring(9, 640.0).enumerate() {
            let size = 26.0 + hash(i as i32, 4, 7) * 30.0;
            let foot = Vec3::new(centre.x + p.x, 120.0 + hash(i as i32, 5, 7) * 90.0, centre.y + p.y);
            shape.glowing(1.0, |s| cloud(s, foot, size, i as u32));
        }
    }
}

fn cloud(s: &mut Shape, foot: Vec3, size: f32, seed: u32) {
    let inward = Vec3::new(-foot.x, 0.0, -foot.z).normalize_or_zero();
    let along = inward.cross(Vec3::Y);
    for (layer, ink) in [Ink(0xCFEAF0), PAPER].into_iter().enumerate() {
        let lift = layer as f32;
        for i in 0..5 {
            let share = i as f32 / 4.0 * 2.0 - 1.0;
            let puff = size * (0.62 - share.abs() * 0.34) * (0.8 + hash(i, 1, seed) * 0.4);
            let hub = foot + along * share * size * 1.3 + inward * lift * 4.0 + Vec3::Y * lift * size * 0.10;
            let half = 9;
            for step in 0..half {
                let rim = |k: i32| {
                    let turn = Vec2::from_angle(k as f32 / half as f32 * PI) * puff;
                    hub + along * turn.x + Vec3::Y * turn.y * 0.8
                };
                s.both(hub, rim(step), rim(step + 1), hub, ink);
            }
        }
    }
}
