use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use helsinking_sim::Theme;

use crate::palette::Palette;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct SkyUniform {
    bands: [Vec4; 4],
    fog: Vec4,
    sun: Vec4,
    disc: Vec4,
    clock: Vec4,
}

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
pub struct SkyMaterial {
    #[uniform(0)]
    uniform: SkyUniform,
    #[texture(1)]
    #[sampler(2)]
    ripples: Handle<Image>,
}

impl SkyMaterial {
    pub fn new(palette: &Palette, ripples: Handle<Image>) -> Self {
        let (size, rings, halo, warm) = match palette.theme {
            Theme::SummerDay => (0.055, 0.35, 0.7, 1.0),
            Theme::AutumnMorning => (0.075, 0.8, 0.9, 1.0),
            Theme::MidnightSun => (0.115, 1.3, 1.0, 1.0),
            Theme::WinterNight => (0.045, 0.0, 0.35, 0.0),
        };
        Self {
            uniform: SkyUniform {
                bands: palette.sky.map(|ink| ink.vec4()),
                fog: palette.fog.vec4().truncate().extend(0.55),
                sun: palette.sun.normalize().extend(0.0),
                disc: Vec4::new(size, rings, halo, warm),
                clock: Vec4::new(0.0, if palette.theme == Theme::WinterNight { 0.85 } else { 0.0 }, 0.0, 0.0),
            },
            ripples,
        }
    }

    pub fn advance(&mut self, time: f64) {
        self.uniform.clock.x = (time * 0.012).rem_euclid(1.0) as f32;
    }
}

impl Material for SkyMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://helsinking_view/shaders/sky.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://helsinking_view/shaders/sky.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

pub fn dome_mesh() -> Mesh {
    let (sides, rows) = (24_u32, 7_u32);
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    for row in 0..=rows {
        let tilt = -0.35 + (std::f32::consts::FRAC_PI_2 + 0.35) * row as f32 / rows as f32;
        for side in 0..=sides {
            let turn = side as f32 / sides as f32 * std::f32::consts::TAU;
            positions.push([tilt.cos() * turn.cos(), tilt.sin(), tilt.cos() * turn.sin()].map(|v| v * 50.0));
        }
    }
    for row in 0..rows {
        for side in 0..sides {
            let a = row * (sides + 1) + side;
            let (b, c, d) = (a + 1, a + sides + 2, a + sides + 1);
            indices.extend([a, b, c, a, c, d]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_indices(Indices::U32(indices))
}

pub fn bundle(mesh: Handle<Mesh>, material: Handle<SkyMaterial>) -> impl Bundle {
    (Mesh3d(mesh), MeshMaterial3d(material), Transform::default(), NoFrustumCulling)
}
