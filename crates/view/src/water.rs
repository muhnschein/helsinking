use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType, TextureFormat};
use bevy::shader::ShaderRef;
use helsinking_sim::Sea;
use helsinking_sim::sea::{CalmGrid, PACKETS, WAVES};

use crate::foam::FoamMap;
use crate::palette::{BUOY, Palette};
use crate::shore::Land;
use crate::textures::data_image;

const RINGS: [(f32, i32); 5] = [(1.0, 40), (2.0, 32), (4.0, 32), (8.0, 32), (32.0, 24)];
const SNAP: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct WaterUniform {
    waves: [Vec4; WAVES],
    sharpness: [Vec4; 2],
    packet_frames: [Vec4; PACKETS],
    packet_shapes: [Vec4; PACKETS],
    calm: Vec4,
    shore: Vec4,
    foam_map: Vec4,
    drift: Vec4,
    clock: Vec4,
    deep: Vec4,
    middle: Vec4,
    bright: Vec4,
    crest: Vec4,
    foam: Vec4,
    glint: Vec4,
    horizon: Vec4,
    zenith: Vec4,
    fog: Vec4,
    sun: Vec4,
    charge: Vec4,
}

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
pub struct WaterMaterial {
    #[uniform(0)]
    uniform: WaterUniform,
    #[texture(1, sample_type = "float", filterable = false)]
    calm: Handle<Image>,
    #[texture(2)]
    #[sampler(3)]
    shore: Handle<Image>,
    #[texture(4)]
    foam: Handle<Image>,
    #[texture(5)]
    #[sampler(6)]
    ripples: Handle<Image>,
}

impl Material for WaterMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://helsinking_view/shaders/water.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://helsinking_view/shaders/water.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Component)]
pub struct WaterSurface;

fn calm_image(grid: &CalmGrid) -> Image {
    let data = grid.values.iter().flat_map(|v| v.to_le_bytes()).collect();
    data_image(grid.width, grid.depth, TextureFormat::R32Float, data, false)
}

pub fn material(
    palette: &Palette,
    sea: &Sea,
    land: &Land,
    foam: Handle<Image>,
    ripples: Handle<Image>,
    images: &mut Assets<Image>,
) -> WaterMaterial {
    let [deep, middle, bright, crest] = palette.water.map(|ink| ink.vec4());
    let shine = palette.sun.normalize();
    let mut uniform = WaterUniform {
        calm: sea.calm.origin.extend(1.0 / sea.calm.cell).extend(0.0),
        shore: land.map_frame(),
        deep,
        middle,
        bright,
        crest,
        foam: palette.foam.vec4(),
        glint: palette.glint.vec4(),
        horizon: palette.sky[2].vec4(),
        zenith: palette.sky[0].vec4(),
        fog: palette.fog.vec4().truncate().extend(1.0 / palette.fog_reach),
        sun: shine.extend(palette.glitter),
        charge: BUOY.vec4(),
        ..default()
    };
    write_sea(&mut uniform, sea);
    WaterMaterial {
        uniform,
        calm: images.add(calm_image(&sea.calm)),
        shore: images.add(land.map_image()),
        foam,
        ripples,
    }
}

fn write_sea(uniform: &mut WaterUniform, sea: &Sea) {
    let numbers = sea.uniforms();
    uniform.waves = numbers.waves;
    uniform.sharpness = numbers.sharpness;
    uniform.packet_frames = numbers.packet_frames;
    uniform.packet_shapes = numbers.packet_shapes;
    let time = sea.time();
    let turn = |speed: f64| (time * speed).rem_euclid(1.0) as f32;
    uniform.drift = Vec4::new(turn(0.009), turn(-0.014), turn(0.031), turn(0.022));
    let lap = (time * 1.3).rem_euclid(std::f64::consts::TAU) as f32;
    let tallest: f32 = sea.waves.iter().map(|w| w.amplitude).sum::<f32>().max(0.35);
    uniform.clock = Vec4::new(lap, 0.30 / tallest, 0.0, 1.0);
}

impl WaterMaterial {
    pub fn follow(&mut self, sea: &Sea, foam: &FoamMap) {
        write_sea(&mut self.uniform, sea);
        self.uniform.foam_map = foam.frame();
    }

    pub fn tint_charge(&mut self, color: Vec4) {
        self.uniform.charge = color;
    }
}

pub fn surface_mesh() -> Mesh {
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut known: HashMap<(i32, i32), u32> = HashMap::default();
    let mut indices = Vec::new();
    let mut inner = 0.0;
    for (ring, &(cell, half)) in RINGS.iter().enumerate() {
        let outer = cell * half as f32;
        let next = RINGS.get(ring + 1).map_or(cell, |&(cell, _)| cell);
        let settle = |x: f32, z: f32| {
            let coarse = |v: f32| (v / next).floor() * next;
            match (x.abs() >= outer, z.abs() >= outer) {
                (true, false) => (x, coarse(z)),
                (false, true) => (coarse(x), z),
                _ => (x, z),
            }
        };
        let mut corner = |x: f32, z: f32| {
            let (x, z) = settle(x, z);
            *known.entry((x as i32, z as i32)).or_insert_with(|| {
                positions.push([x, 0.0, z]);
                positions.len() as u32 - 1
            })
        };
        for z in -half..half {
            for x in -half..half {
                let (x0, z0) = (x as f32 * cell, z as f32 * cell);
                let (x1, z1) = (x0 + cell, z0 + cell);
                if x0 >= -inner && x1 <= inner && z0 >= -inner && z1 <= inner {
                    continue;
                }
                let (a, b, c, d) = (corner(x0, z0), corner(x0, z1), corner(x1, z1), corner(x1, z0));
                let faces = if (x + z) & 1 == 0 { [[a, b, c], [a, c, d]] } else { [[a, b, d], [b, c, d]] };
                for face in faces {
                    if face[0] != face[1] && face[1] != face[2] && face[0] != face[2] {
                        indices.extend(face);
                    }
                }
            }
        }
        inner = outer;
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_indices(Indices::U32(indices))
}

pub fn bundle(mesh: Handle<Mesh>, material: Handle<WaterMaterial>) -> impl Bundle {
    (WaterSurface, Mesh3d(mesh), MeshMaterial3d(material), Transform::default(), NoFrustumCulling)
}

pub fn centre_for(eye: Vec3, ahead: Vec3) -> Vec3 {
    let target = eye + ahead.with_y(0.0).normalize_or_zero() * 12.0;
    Vec3::new((target.x / SNAP).round() * SNAP, 0.0, (target.z / SNAP).round() * SNAP)
}
