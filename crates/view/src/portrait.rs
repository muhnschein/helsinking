use bevy::image::Image;
use bevy::math::{Quat, Vec3, Vec4};
use bevy::render::render_resource::TextureFormat;

use crate::palette::{Ink, PAPER};
use crate::shape::Shape;
use crate::textures::data_image;

const FINE: usize = 3;

#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub turn: Quat,
    pub zoom: f32,
    pub lift: f32,
    pub rim: f32,
}

impl Pose {
    pub fn three_quarter(yaw: f32, pitch: f32) -> Self {
        Self {
            turn: Quat::from_rotation_x(pitch) * Quat::from_rotation_y(yaw),
            zoom: 0.0,
            lift: 0.0,
            rim: 0.035,
        }
    }
}

pub fn pixels(shape: &Shape, pose: Pose, size: usize) -> Vec<[f32; 4]> {
    let wide = size * FINE;
    let points: Vec<Vec3> = shape.positions.iter().map(|&p| pose.turn * Vec3::from(p)).collect();
    let (low, high) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), &p| (low.min(p), high.max(p)));
    let span = (high - low).truncate().max_element().max(1e-3);
    let scale = if pose.zoom > 0.0 { pose.zoom } else { 1.0 - pose.rim * 2.6 } / span * wide as f32;
    let middle = (low + high) / 2.0;
    let place = |p: Vec3| {
        let half = wide as f32 / 2.0;
        Vec3::new(half + (p.x - middle.x) * scale, half - (p.y - middle.y + pose.lift * span) * scale, p.z)
    };
    let sun = Vec3::new(-0.45, 0.75, 0.6).normalize();
    let shade = Vec4::from(Ink(0x7C86C8).array());
    let mut depth = vec![f32::MIN; wide * wide];
    let mut paint = vec![Vec4::ZERO; wide * wide];
    for face in shape.indices.chunks_exact(3) {
        let [ia, ib, ic] = [face[0] as usize, face[1] as usize, face[2] as usize];
        let (a, b, c) = (place(points[ia]), place(points[ib]), place(points[ic]));
        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
        if area >= 0.0 {
            continue;
        }
        let normals = [ia, ib, ic].map(|i| pose.turn * Vec3::from(shape.normals[i]));
        let color = Vec4::from(shape.colors[ia]);
        let (x0, x1) = (a.x.min(b.x).min(c.x).max(0.0), a.x.max(b.x).max(c.x).min(wide as f32 - 1.0));
        let (y0, y1) = (a.y.min(b.y).min(c.y).max(0.0), a.y.max(b.y).max(c.y).min(wide as f32 - 1.0));
        for y in y0 as usize..=y1.max(0.0) as usize {
            for x in x0 as usize..=x1.max(0.0) as usize {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let u = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) / area;
                let v = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) / area;
                let w = 1.0 - u - v;
                if u < 0.0 || v < 0.0 || w < 0.0 {
                    continue;
                }
                let z = a.z * u + b.z * v + c.z * w;
                let spot = y * wide + x;
                if z <= depth[spot] {
                    continue;
                }
                depth[spot] = z;
                let facing = (normals[0] * u + normals[1] * v + normals[2] * w).normalize_or_zero().dot(sun);
                let light = match facing {
                    f if f > 0.55 => Vec4::splat(1.05),
                    f if f > 0.05 => shade.lerp(Vec4::ONE, 0.62),
                    _ => shade * 0.95,
                };
                let lit = if color.w > 0.5 { color } else { color * light };
                paint[spot] = lit.truncate().extend(1.0);
            }
        }
    }
    sticker(&mut paint, wide, (pose.rim * wide as f32) as i32);
    (0..size * size)
        .map(|i| {
            let (x, y) = (i % size * FINE, i / size * FINE);
            let mut sum = Vec4::ZERO;
            for dy in 0..FINE {
                for dx in 0..FINE {
                    let texel = paint[(y + dy) * wide + x + dx];
                    sum += (texel.truncate() * texel.w).extend(texel.w);
                }
            }
            let alpha = sum.w / (FINE * FINE) as f32;
            let color = sum.truncate() / sum.w.max(1e-3);
            [color.x, color.y, color.z, alpha]
        })
        .collect()
}

fn sticker(paint: &mut [Vec4], wide: usize, reach: i32) {
    if reach == 0 {
        return;
    }
    let solid: Vec<bool> = paint.iter().map(|p| p.w > 0.0).collect();
    let rim = Vec4::from(PAPER.array()).truncate().extend(1.0);
    let size = wide as i32;
    let filled =
        |x: i32, y: i32| (0..size).contains(&x) && (0..size).contains(&y) && solid[(y * size + x) as usize];
    for y in 0..size {
        for x in 0..size {
            if !filled(x, y)
                || [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().all(|(dx, dy)| filled(x + dx, y + dy))
            {
                continue;
            }
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (tx, ty) = (x + dx, y + dy);
                    let inside = (0..size).contains(&tx) && (0..size).contains(&ty);
                    if inside && dx * dx + dy * dy <= reach * reach {
                        let spot = &mut paint[(ty * size + tx) as usize];
                        if spot.w == 0.0 {
                            *spot = rim;
                        }
                    }
                }
            }
        }
    }
}

pub fn srgb_bytes(pixels: &[[f32; 4]]) -> Vec<u8> {
    let encode = |v: f32| {
        let v = v.clamp(0.0, 1.0);
        let v = if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0).round() as u8
    };
    pixels
        .iter()
        .flat_map(|&[r, g, b, a]| [encode(r), encode(g), encode(b), (a * 255.0).round() as u8])
        .collect()
}

pub fn image(shape: &Shape, pose: Pose, size: usize) -> Image {
    data_image(size, size, TextureFormat::Rgba8UnormSrgb, srgb_bytes(&pixels(shape, pose, size)), false)
}
