use std::f32::consts::TAU;

use bevy::asset::RenderAssetUsages;
use bevy::math::{Mat3, Vec2, Vec3};
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};

use crate::palette::Ink;

pub const CAPACITY: usize = 520;
const CORNERS: usize = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drop {
    Water,
    Mist,
    Spark,
    Confetti,
}

#[derive(Clone, Copy, Debug)]
pub struct Puff {
    pub position: Vec3,
    pub velocity: Vec3,
    pub size: f32,
    pub life: f32,
    pub ink: Ink,
    pub drop: Drop,
}

#[derive(Clone, Copy, Debug)]
struct Flying {
    puff: Puff,
    age: f32,
}

#[derive(Clone, Debug)]
pub struct Spray {
    flying: Vec<Flying>,
    next: usize,
    dice: u32,
}

impl Default for Spray {
    fn default() -> Self {
        Self { flying: Vec::with_capacity(CAPACITY), next: 0, dice: 1 }
    }
}

impl Spray {
    pub fn clear(&mut self) {
        self.flying.clear();
        self.next = 0;
    }

    pub fn len(&self) -> usize {
        self.flying.len()
    }

    pub fn is_empty(&self) -> bool {
        self.flying.is_empty()
    }

    pub fn roll(&mut self) -> f32 {
        self.dice = self.dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.dice >> 8) as f32 / (1 << 24) as f32
    }

    pub fn wobble(&mut self) -> Vec3 {
        Vec3::new(self.roll(), self.roll(), self.roll()) * 2.0 - 1.0
    }

    pub fn emit(&mut self, puff: Puff) {
        let flying = Flying { puff, age: 0.0 };
        if self.flying.len() < CAPACITY {
            self.flying.push(flying);
        } else {
            self.next = (self.next + 1) % CAPACITY;
            self.flying[self.next] = flying;
        }
    }

    pub fn step(&mut self, dt: f32) {
        for flying in &mut self.flying {
            flying.age += dt;
            let puff = &mut flying.puff;
            let (gravity, drag) = match puff.drop {
                Drop::Water => (13.0, 0.5),
                Drop::Mist => (-0.6, 2.4),
                Drop::Spark => (7.0, 1.6),
                Drop::Confetti => (2.6, 1.9),
            };
            puff.velocity.y -= gravity * dt;
            puff.velocity *= (-drag * dt).exp();
            puff.position += puff.velocity * dt;
        }
        self.flying.retain(|f| f.age < f.puff.life);
        self.next = 0;
    }

    pub fn mesh(&self, view: Mat3, weather: &[(Vec3, f32, Ink)]) -> Mesh {
        let count = CAPACITY + weather.len();
        let mut positions = Vec::with_capacity(count * CORNERS);
        let mut colors = Vec::with_capacity(count * CORNERS);
        let (right, up) = (view.x_axis, view.y_axis);
        let mut blob = |centre: Vec3, stretch: Vec3, size: f32, ink: Ink, turn: f32| {
            let [r, g, b, _] = ink.array();
            for corner in 0..CORNERS {
                let offset = Vec2::from_angle(turn + corner as f32 / CORNERS as f32 * TAU) * size;
                let point =
                    centre + right * offset.x + up * offset.y + stretch * offset.dot(Vec2::Y).signum() * 0.5;
                positions.push(point.to_array());
                let tone = if offset.y < -size * 0.35 { 0.80 } else { 1.0 };
                colors.push([r * tone, g * tone, b * tone.sqrt(), 1.0]);
            }
        };
        for flying in &self.flying {
            let share = flying.age / flying.puff.life;
            let swell = match flying.puff.drop {
                Drop::Mist => (0.45 + share * 1.1) * (1.0 - share * share * share),
                Drop::Water => (0.7 + share * 0.5) * (1.0 - share * share),
                _ => 1.0 - share * share,
            };
            let stretch =
                if flying.puff.drop == Drop::Spark { flying.puff.velocity * 0.035 } else { Vec3::ZERO };
            let turn = flying.puff.size * 90.0 + share * 2.0;
            blob(flying.puff.position, stretch, flying.puff.size * swell, flying.puff.ink, turn);
        }
        for &(at, size, ink) in weather {
            blob(at, Vec3::ZERO, size, ink, at.y);
        }
        positions.resize(count * CORNERS, [0.0, -50.0, 0.0]);
        colors.resize(count * CORNERS, [0.0; 4]);
        let normals = vec![[0.0, 1.0, 0.0]; count * CORNERS];
        let fan =
            |i: usize| (1..CORNERS - 1).flat_map(move |k| [0, k, k + 1].map(|c| (i * CORNERS + c) as u32));
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32((0..count).flat_map(fan).collect()))
    }
}
