use bevy::math::Vec2;

pub fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed;
    n = (n ^ (n >> 15)).wrapping_mul(0x2C1B_3C6D);
    n = (n ^ (n >> 12)).wrapping_mul(0x297A_2D39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}

pub fn smooth(at: Vec2, seed: u32) -> f32 {
    wrapped(at, seed, i32::MAX)
}

pub fn wrapped(at: Vec2, seed: u32, period: i32) -> f32 {
    let cell = at.floor();
    let t = at - cell;
    let t = t * t * (3.0 - 2.0 * t);
    let (x, y) = (cell.x as i32, cell.y as i32);
    let corner = |dx: i32, dy: i32| hash((x + dx).rem_euclid(period), (y + dy).rem_euclid(period), seed);
    let north = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * t.x;
    let south = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * t.x;
    north + (south - north) * t.y
}

pub fn cells(at: Vec2, seed: u32, period: i32) -> f32 {
    let cell = at.floor();
    let (x, y) = (cell.x as i32, cell.y as i32);
    let (mut first, mut second) = (f32::MAX, f32::MAX);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (cx, cy) = ((x + dx).rem_euclid(period), (y + dy).rem_euclid(period));
            let point =
                Vec2::new((x + dx) as f32 + hash(cx, cy, seed), (y + dy) as f32 + hash(cx, cy, seed ^ 77));
            let distance = point.distance(at);
            if distance < first {
                (first, second) = (distance, first);
            } else {
                second = second.min(distance);
            }
        }
    }
    second - first
}
