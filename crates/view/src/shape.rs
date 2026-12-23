use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::math::{Affine3A, Quat, Vec2, Vec3};
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};

use crate::palette::Ink;

#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<u32>,
    glow: f32,
}

pub fn at(x: f32, y: f32, z: f32) -> Affine3A {
    Affine3A::from_translation(Vec3::new(x, y, z))
}

pub fn turned(at: Vec3, yaw: f32) -> Affine3A {
    Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), at)
}

pub fn ring(count: usize, radius: f32) -> impl Iterator<Item = Vec2> {
    (0..count).map(move |i| Vec2::from_angle(i as f32 / count as f32 * TAU) * radius)
}

impl Shape {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn glowing(&mut self, glow: f32, draw: impl FnOnce(&mut Self)) {
        let before = std::mem::replace(&mut self.glow, glow);
        draw(self);
        self.glow = before;
    }

    fn vertex(&mut self, position: Vec3, normal: Vec3, ink: Ink) -> u32 {
        let [r, g, b, _] = ink.array();
        self.positions.push(position.to_array());
        self.normals.push(normal.to_array());
        self.colors.push([r, g, b, self.glow]);
        self.positions.len() as u32 - 1
    }

    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, ink: Ink) {
        let normal = (b - a).cross(c - a).normalize_or_zero();
        if normal == Vec3::ZERO {
            return;
        }
        let first = self.vertex(a, normal, ink);
        self.vertex(b, normal, ink);
        self.vertex(c, normal, ink);
        self.indices.extend([first, first + 1, first + 2]);
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, ink: Ink) {
        self.tri(a, b, c, ink);
        self.tri(a, c, d, ink);
    }

    pub fn both(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, ink: Ink) {
        self.quad(a, b, c, d, ink);
        self.quad(d, c, b, a, ink);
    }

    pub fn add(&mut self, other: &Self, place: Affine3A) {
        let base = self.positions.len() as u32;
        let flipped = place.matrix3.determinant() < 0.0;
        let turn = place.matrix3.inverse().transpose();
        self.positions.extend(other.positions.iter().map(|&p| place.transform_point3(p.into()).to_array()));
        self.normals
            .extend(other.normals.iter().map(|&n| (turn * Vec3::from(n)).normalize_or_zero().to_array()));
        self.colors.extend(&other.colors);
        for face in other.indices.chunks_exact(3) {
            let (b, c) = if flipped { (face[2], face[1]) } else { (face[1], face[2]) };
            self.indices.extend([base + face[0], base + b, base + c]);
        }
    }

    pub fn placed(&mut self, place: Affine3A, draw: impl FnOnce(&mut Self)) {
        let mut part = Self { glow: self.glow, ..Self::default() };
        draw(&mut part);
        self.add(&part, place);
    }

    pub fn cuboid(&mut self, centre: Vec3, size: Vec3, ink: Ink) {
        self.taper(centre, size, Vec2::ONE, ink, ink);
    }

    pub fn taper(&mut self, centre: Vec3, size: Vec3, top: Vec2, ink: Ink, lid: Ink) {
        let h = size / 2.0;
        let corner = |x: f32, y: f32, z: f32| {
            let s = if y > 0.0 { top } else { Vec2::ONE };
            centre + Vec3::new(x * h.x * s.x, y * h.y, z * h.z * s.y)
        };
        let bottom = [
            corner(-1.0, -1.0, 1.0),
            corner(1.0, -1.0, 1.0),
            corner(1.0, -1.0, -1.0),
            corner(-1.0, -1.0, -1.0),
        ];
        let upper =
            [corner(-1.0, 1.0, 1.0), corner(1.0, 1.0, 1.0), corner(1.0, 1.0, -1.0), corner(-1.0, 1.0, -1.0)];
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad(bottom[i], bottom[j], upper[j], upper[i], ink);
        }
        self.quad(upper[0], upper[1], upper[2], upper[3], lid);
        self.quad(bottom[3], bottom[2], bottom[1], bottom[0], ink);
    }

    pub fn prism(&mut self, base: Vec3, height: f32, radii: (f32, f32), sides: usize, ink: Ink) {
        self.lathe(base, &[(radii.0, 0.0), (radii.1, height)], sides, false, ink);
    }

    pub fn lathe(&mut self, base: Vec3, profile: &[(f32, f32)], sides: usize, smooth: bool, ink: Ink) {
        let point = |(radius, y): (f32, f32), side: usize| {
            let turn = Vec2::from_angle(side as f32 / sides as f32 * TAU);
            base + Vec3::new(turn.x * radius, y, turn.y * radius)
        };
        for pair in profile.windows(2) {
            let slope = Vec2::new(pair[1].1 - pair[0].1, pair[0].0 - pair[1].0).normalize_or_zero();
            for side in 0..sides {
                let corners = [
                    point(pair[0], side),
                    point(pair[1], side),
                    point(pair[1], side + 1),
                    point(pair[0], side + 1),
                ];
                if smooth {
                    let normal = |side: usize| {
                        let turn = Vec2::from_angle(side as f32 / sides as f32 * TAU);
                        Vec3::new(turn.x * slope.x, slope.y, turn.y * slope.x)
                    };
                    let (from, to) = (normal(side), normal(side + 1));
                    let first = self.vertex(corners[0], from, ink);
                    self.vertex(corners[1], from, ink);
                    self.vertex(corners[2], to, ink);
                    self.vertex(corners[3], to, ink);
                    self.indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
                } else {
                    self.quad(corners[0], corners[1], corners[2], corners[3], ink);
                }
            }
        }
        for (edge, up) in [(profile[0], false), (profile[profile.len() - 1], true)] {
            if edge.0 > 0.0 {
                let centre = base + Vec3::Y * edge.1;
                for side in 0..sides {
                    let (a, b) = (point(edge, side), point(edge, side + 1));
                    if up { self.tri(centre, b, a, ink) } else { self.tri(centre, a, b, ink) }
                }
            }
        }
    }

    pub fn ball(&mut self, centre: Vec3, radii: Vec3, ink: Ink) {
        self.ball_of(centre, radii, (10, 6), ink);
    }

    pub fn ball_of(&mut self, centre: Vec3, radii: Vec3, (sides, rows): (usize, usize), ink: Ink) {
        let base = self.positions.len() as u32;
        for row in 0..=rows {
            let tilt = std::f32::consts::PI * row as f32 / rows as f32;
            for side in 0..=sides {
                let turn = side as f32 / sides as f32 * TAU;
                let unit = Vec3::new(tilt.sin() * turn.cos(), tilt.cos(), tilt.sin() * turn.sin());
                self.vertex(centre + unit * radii, (unit / radii).normalize(), ink);
            }
        }
        let stride = sides as u32 + 1;
        for row in 0..rows as u32 {
            for side in 0..sides as u32 {
                let a = base + row * stride + side;
                let (b, c, d) = (a + 1, a + stride + 1, a + stride);
                if row > 0 {
                    self.indices.extend([a, b, c]);
                }
                if row + 1 < rows as u32 {
                    self.indices.extend([a, c, d]);
                }
            }
        }
    }

    pub fn rod(&mut self, from: Vec3, to: Vec3, radius: f32, sides: usize, ink: Ink) {
        let along = to - from;
        let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize_or(Vec3::Y));
        let place = Affine3A::from_rotation_translation(turn, from);
        self.placed(place, |s| s.prism(Vec3::ZERO, along.length(), (radius, radius), sides, ink));
    }

    pub fn extrude(&mut self, outline: &[Vec2], low: f32, high: f32, side: Ink, top: Ink) {
        let count = outline.len();
        let centre = outline.iter().sum::<Vec2>() / count as f32;
        let lift = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        let area: f32 = (0..count).map(|i| outline[i].perp_dot(outline[(i + 1) % count])).sum();
        for i in 0..count {
            let (mut a, mut b) = (outline[i], outline[(i + 1) % count]);
            if area < 0.0 {
                std::mem::swap(&mut a, &mut b);
            }
            self.quad(lift(a, low), lift(a, high), lift(b, high), lift(b, low), side);
            self.tri(lift(centre, high), lift(b, high), lift(a, high), top);
        }
    }

    pub fn keep(&mut self, wanted: impl Fn(Vec3) -> bool) {
        let points = &self.positions;
        let faces = self.indices.chunks_exact(3);
        self.indices = faces
            .filter(|face| face.iter().all(|&i| wanted(Vec3::from(points[i as usize]))))
            .flatten()
            .copied()
            .collect();
        let mut used = vec![false; self.positions.len()];
        for &i in &self.indices {
            used[i as usize] = true;
        }
        let Some(home) = self.indices.first().map(|&i| self.positions[i as usize]) else { return };
        for (point, used) in self.positions.iter_mut().zip(used) {
            if !used {
                *point = home;
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::PAPER;

    fn volume(shape: &Shape) -> f32 {
        shape
            .indices
            .chunks_exact(3)
            .map(|f| {
                let [a, b, c] = [f[0], f[1], f[2]].map(|i| Vec3::from(shape.positions[i as usize]));
                a.dot(b.cross(c)) / 6.0
            })
            .sum()
    }

    fn drawn(draw: impl FnOnce(&mut Shape)) -> Shape {
        let mut shape = Shape::new();
        draw(&mut shape);
        shape
    }

    #[test]
    fn closed_shapes_face_outwards() {
        let square = [Vec2::new(-1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, 1.0), Vec2::new(1.0, -1.0)];
        let mut reversed = square;
        reversed.reverse();
        let shapes = [
            drawn(|s| s.cuboid(Vec3::ZERO, Vec3::splat(2.0), PAPER)),
            drawn(|s| s.prism(Vec3::ZERO, 2.0, (1.0, 0.5), 8, PAPER)),
            drawn(|s| s.lathe(Vec3::ZERO, &[(1.0, 0.0), (1.2, 1.0), (0.0, 2.0)], 8, true, PAPER)),
            drawn(|s| s.ball(Vec3::ZERO, Vec3::ONE, PAPER)),
            drawn(|s| s.rod(Vec3::ZERO, Vec3::new(1.0, 2.0, 3.0), 0.3, 6, PAPER)),
            drawn(|s| s.extrude(&square, 0.0, 1.0, PAPER, PAPER)),
            drawn(|s| s.extrude(&reversed, 0.0, 1.0, PAPER, PAPER)),
        ];
        for (i, shape) in shapes.iter().enumerate() {
            assert!(volume(shape) > 0.1, "shape {i} has volume {}", volume(shape));
        }
    }

    #[test]
    fn mirrored_parts_still_face_outwards() {
        let cube = drawn(|s| s.cuboid(Vec3::new(3.0, 0.0, 0.0), Vec3::ONE, PAPER));
        let mirrored = drawn(|s| s.add(&cube, Affine3A::from_scale(Vec3::new(-1.0, 1.0, 1.0))));
        assert!(volume(&mirrored) > 0.9);
    }
}
