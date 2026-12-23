// SPDX-License-Identifier: GPL-3.0-or-later
use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

#[derive(Default)]
pub struct Facets {
    positions: Vec<Vec3>,
    colours: Vec<[f32; 4]>,
}

impl Facets {
    pub fn triangle(&mut self, corners: [Vec3; 3], colour: Color) {
        self.positions.extend(corners);
        self.colours.extend([colour.to_linear().to_f32_array(); 3]);
    }

    pub fn quad(&mut self, [a, b, c, d]: [Vec3; 4], colour: Color) {
        self.triangle([a, b, c], colour);
        self.triangle([a, c, d], colour);
    }

    pub fn block(&mut self, centre: Vec3, size: Vec3, colour: Color) {
        let half = size / 2.0;
        let corner = |x: f32, y: f32, z: f32| centre + half * Vec3::new(x, y, z);
        let ring = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        for i in 0..4 {
            let ((ax, az), (bx, bz)) = (ring[i], ring[(i + 1) % 4]);
            self.quad(
                [corner(ax, -1.0, az), corner(ax, 1.0, az), corner(bx, 1.0, bz), corner(bx, -1.0, bz)],
                colour,
            );
        }
        for y in [-1.0, 1.0] {
            self.quad(ring.map(|(x, z)| corner(x, y, z)), colour);
        }
    }

    pub fn column(&mut self, foot: Vec3, radii: [f32; 2], height: f32, sides: u32, colour: Color) {
        let rim = |i: u32, radius: f32, up: f32| {
            let (sin, cos) = (i as f32 / sides as f32 * TAU).sin_cos();
            foot + Vec3::new(cos * radius, up, sin * radius)
        };
        for i in 0..sides {
            let low = [rim(i, radii[0], 0.0), rim(i + 1, radii[0], 0.0)];
            let high = [rim(i, radii[1], height), rim(i + 1, radii[1], height)];
            self.quad([low[0], high[0], high[1], low[1]], colour);
            self.triangle([high[0], foot + Vec3::Y * height, high[1]], colour);
        }
    }

    pub fn cliff(&mut self, outline: &[Vec2], centre: Vec2, height: f32, colours: [Color; 2]) {
        let at = |point: Vec2, up: f32| Vec3::new(point.x, up, point.y);
        for (i, &from) in outline.iter().enumerate() {
            let to = outline[(i + 1) % outline.len()];
            self.quad([at(from, -4.0), at(from, height), at(to, height), at(to, -4.0)], colours[0]);
            self.triangle([at(from, height), at(centre, height + 0.8), at(to, height)], colours[1]);
        }
    }

    pub fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
            .with_computed_flat_normals()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_faces_point_outwards() {
        let mut facets = Facets::default();
        facets.block(Vec3::ZERO, Vec3::splat(2.0), Color::WHITE);
        assert_eq!(facets.positions.len(), 36);
        for corners in facets.positions[..24].chunks(3) {
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            assert!(normal.dot(corners[0] + corners[1] + corners[2]) > 0.0);
        }
    }
}
