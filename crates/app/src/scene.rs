// SPDX-License-Identifier: GPL-3.0-or-later
use bevy::asset::RenderAssetUsages;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use helsinking_sim::track::{IslandKind, MarkColour, Track};
use helsinking_sim::{Racer, Theme};

use crate::facets::Facets;
use crate::play::Run;

const SEA_CELLS: usize = 80;
const SUN: f32 = 6_000.0;
const FOG: FogFalloff = FogFalloff::Linear { start: 110.0, end: 320.0 };

struct Look {
    sky: Color,
    land: Color,
    top: Color,
    sea: [Color; 2],
    trees: [Color; 3],
}

fn look(theme: Theme) -> Look {
    let rgb = Color::srgb_u8;
    match theme {
        Theme::SummerDay => Look {
            sky: rgb(0x9f, 0xd8, 0xf5),
            land: rgb(0xb8, 0xad, 0xa0),
            top: rgb(0xd9, 0xcf, 0xbd),
            sea: [rgb(0x0d, 0x5c, 0x86), rgb(0x3f, 0xb3, 0xc4)],
            trees: [rgb(0xf2, 0xc8, 0x79), rgb(0xe8, 0x9f, 0x71), rgb(0xd8, 0x78, 0x5e)],
        },
        Theme::AutumnMorning => Look {
            sky: rgb(0xf6, 0xcf, 0x9a),
            land: rgb(0x7b, 0x6f, 0x5a),
            top: rgb(0xb5, 0x8a, 0x3c),
            sea: [rgb(0x16, 0x4a, 0x5e), rgb(0x5f, 0x9c, 0x98)],
            trees: [rgb(0xe0, 0x8a, 0x2c), rgb(0xc9, 0x50, 0x2a), rgb(0x5c, 0x7a, 0x3c)],
        },
        Theme::MidnightSun => Look {
            sky: rgb(0xb4, 0xcc, 0xdd),
            land: rgb(0x80, 0x7a, 0x74),
            top: rgb(0x6c, 0x8a, 0x5c),
            sea: [rgb(0x12, 0x45, 0x66), rgb(0x4d, 0x92, 0xa8)],
            trees: [rgb(0x4f, 0x7a, 0x4c), rgb(0x8c, 0x81, 0x79), rgb(0x5f, 0x8a, 0x55)],
        },
        Theme::WinterNight => Look {
            sky: rgb(0x2a, 0x3c, 0x66),
            land: rgb(0x9f, 0xb4, 0xc8),
            top: rgb(0xe2, 0xec, 0xf5),
            sea: [rgb(0x0a, 0x25, 0x48), rgb(0x2f, 0x6b, 0x94)],
            trees: [rgb(0xe9, 0xf3, 0xfb), rgb(0xcf, 0xe2, 0xf0), rgb(0x7f, 0xa3, 0xb8)],
        },
    }
}

#[derive(Component)]
struct Scenery;

#[derive(Component)]
struct BoatModel(usize);

#[derive(Component)]
struct Sea;

#[derive(Component)]
struct CrateModel(usize);

#[derive(Component)]
struct RampModel(usize);

#[derive(Component)]
struct FerryModel(usize);

#[derive(Component)]
struct Hazard(usize);

#[derive(Resource)]
struct Paint {
    solid: Handle<StandardMaterial>,
    sea: Handle<Mesh>,
    colours: [Color; 2],
}

#[derive(Resource, Default)]
struct Chase {
    yaw: Option<f32>,
    eye: Vec3,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Chase>().add_systems(Startup, prepare).add_systems(
        Update,
        (build.run_if(resource_changed::<RaceId>), (move_boats, move_things, move_hazards, move_sea, chase))
            .chain(),
    );
    app.init_resource::<RaceId>().add_systems(PreUpdate, notice_race.after(bevy::input::InputSystems));
}

#[derive(Resource, Default, PartialEq)]
struct RaceId(u64);

fn notice_race(run: Res<Run>, mut id: ResMut<RaceId>) {
    id.set_if_neq(RaceId(run.seed));
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Camera3d::default(),
        Msaa::Sample4,
        Tonemapping::None,
        DebandDither::Disabled,
        DistanceFog { falloff: FOG, ..default() },
    ));
    commands.spawn((
        DirectionalLight { illuminance: SUN, ..default() },
        Transform::from_xyz(-6.0, 5.5, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight { brightness: 500.0, ..default() });
    let sea = meshes.add(sea_mesh());
    let water = materials.add(StandardMaterial { perceptual_roughness: 0.35, reflectance: 0.6, ..default() });
    commands.spawn((
        Sea,
        Mesh3d(sea.clone()),
        MeshMaterial3d(water),
        bevy::camera::visibility::NoFrustumCulling,
    ));
    let solid = materials.add(StandardMaterial {
        perceptual_roughness: 0.9,
        reflectance: 0.2,
        double_sided: true,
        cull_mode: None,
        ..default()
    });
    commands.insert_resource(Paint { solid, sea, colours: [Color::BLACK; 2] });
    for index in 0..24 {
        commands.spawn((Hazard(index), Transform::default(), Visibility::Hidden));
    }
}

fn spread(index: usize) -> f32 {
    let t = index as f32 / SEA_CELLS as f32 * 2.0 - 1.0;
    t * 70.0 + t.powi(5) * 290.0
}

fn sea_mesh() -> Mesh {
    let row = SEA_CELLS + 1;
    let mut indices = Vec::with_capacity(SEA_CELLS * SEA_CELLS * 6);
    for z in 0..SEA_CELLS {
        for x in 0..SEA_CELLS {
            let a = (z * row + x) as u32;
            let below = a + row as u32;
            indices.extend([a, below, a + 1, a + 1, below, below + 1]);
        }
    }
    let count = row * row;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0; 4]; count])
        .with_inserted_indices(Indices::U32(indices))
}

fn build(
    mut commands: Commands,
    run: Res<Run>,
    mut paint: ResMut<Paint>,
    mut chase: ResMut<Chase>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<Scenery>>,
    air: Single<(&mut DistanceFog, &mut Camera)>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    *chase = Chase::default();
    let track = &run.race.track;
    let look = look(track.theme);
    let (mut fog, mut camera) = air.into_inner();
    camera.clear_color = ClearColorConfig::Custom(look.sky);
    fog.color = look.sky;
    paint.colours = look.sea;
    let solid = MeshMaterial3d(paint.solid.clone());
    commands.spawn((Scenery, Mesh3d(meshes.add(land(track, &look))), solid.clone()));
    for (i, boat) in run.race.boats().iter().enumerate() {
        let mesh = meshes.add(boat_mesh(boat.racer));
        commands.spawn((Scenery, BoatModel(i), Mesh3d(mesh), solid.clone(), Transform::default()));
    }
    let mut box_mesh = Facets::default();
    box_mesh.block(Vec3::ZERO, Vec3::splat(1.5), Color::srgb(1.0, 0.62, 0.26));
    let box_mesh = meshes.add(box_mesh.mesh());
    for i in 0..run.race.crates().len() {
        commands.spawn((
            Scenery,
            CrateModel(i),
            Mesh3d(box_mesh.clone()),
            solid.clone(),
            Transform::default(),
        ));
    }
    for (i, ramp) in track.ramps.iter().enumerate() {
        let mesh = meshes.add(ramp_mesh(ramp.half_width, ramp.length, ramp.height));
        let turn = Quat::from_rotation_y((-ramp.forward.x).atan2(-ramp.forward.y));
        let at = Transform::from_xyz(ramp.position.x, 0.0, ramp.position.y).with_rotation(turn);
        commands.spawn((Scenery, RampModel(i), Mesh3d(mesh), solid.clone(), at));
    }
    for (i, ferry) in track.ferries.iter().enumerate() {
        let mesh = meshes.add(ferry_mesh(ferry.half_length, ferry.half_beam));
        commands.spawn((Scenery, FerryModel(i), Mesh3d(mesh), solid.clone(), Transform::default()));
    }
}

fn land(track: &Track, look: &Look) -> Mesh {
    let mut facets = Facets::default();
    let count = track.samples.len();
    let profile = [(0.0, -3.5), (0.25, 1.3), (2.4, 1.9), (9.0, 2.6)];
    let shore = |k: usize, side: f32, (out, up): (f32, f32)| {
        let sample = &track.samples[k % count];
        let at = sample.position + sample.right() * side * (sample.half_width + out);
        Vec3::new(at.x, up, at.y)
    };
    for side in [-1.0, 1.0] {
        for k in 0..count {
            for (i, pair) in profile.windows(2).enumerate() {
                let corners = [
                    shore(k, side, pair[0]),
                    shore(k + 1, side, pair[0]),
                    shore(k + 1, side, pair[1]),
                    shore(k, side, pair[1]),
                ];
                facets.quad(corners, if i == 0 { look.land } else { look.top });
            }
            if (k * 7 + (side * 3.0 + 3.0) as usize) % 5 < 2 {
                let at = shore(k, side, (5.0 + (k * 13 % 4) as f32, 0.0));
                let clear = track.samples.iter().all(|s| s.position.distance(at.xz()) > s.half_width + 3.0);
                if clear {
                    let scale = 0.8 + (k * 11 % 7) as f32 / 9.0;
                    let colour = look.trees[k % look.trees.len()];
                    tree(&mut facets, at.with_y(1.8), scale, colour, track.theme);
                }
            }
        }
    }
    for island in &track.islands {
        let colour = match island.kind {
            IslandKind::Rock => Color::srgb(0.55, 0.53, 0.5),
            IslandKind::Wooded => Color::srgb(0.37, 0.5, 0.28),
            IslandKind::IceFloe => Color::srgb(0.9, 0.95, 1.0),
        };
        facets.cliff(&island.outline, island.centre, island.height, [colour.darker(0.08), colour]);
    }
    for mark in &track.marks {
        let foot = Vec3::new(mark.position.x, -0.6, mark.position.y);
        let (radii, colour) = match mark.colour {
            MarkColour::Red => ([0.75, 0.75], Color::srgb(0.9, 0.12, 0.1)),
            MarkColour::Green => ([0.95, 0.1], Color::srgb(0.05, 0.62, 0.3)),
        };
        facets.column(foot, radii, 3.4, 10, colour);
    }
    facets.mesh()
}

fn tree(facets: &mut Facets, foot: Vec3, scale: f32, colour: Color, theme: Theme) {
    if theme == Theme::SummerDay {
        facets.block(foot + Vec3::Y * 3.0 * scale, Vec3::new(5.0, 7.0, 5.0) * scale, colour);
    } else {
        facets.column(foot, [1.8 * scale, 0.05], 5.5 * scale, 6, colour);
    }
}

fn boat_mesh(racer: Racer) -> Mesh {
    let rgb = Color::srgb_u8;
    let (paint, fur) = match racer {
        Racer::Norppa => (rgb(0xef, 0x3e, 0x36), rgb(0x8a, 0x96, 0xa3)),
        Racer::Hanhi => (rgb(0x2f, 0x80, 0xed), rgb(0xf5, 0xf1, 0xe6)),
        Racer::Orava => (rgb(0xff, 0xd2, 0x3f), rgb(0xc9, 0x60, 0x2c)),
        Racer::Kettu => (rgb(0x27, 0xae, 0x60), rgb(0xf0, 0x7b, 0x2b)),
        Racer::Karhu => (rgb(0x8e, 0x44, 0xad), rgb(0x6b, 0x4a, 0x35)),
        Racer::Siili => (rgb(0xff, 0x8f, 0xab), rgb(0xa8, 0x8b, 0x6d)),
        Racer::Hirvi => (rgb(0x16, 0xa0, 0x85), rgb(0x80, 0x5a, 0x3b)),
        Racer::Kani => (rgb(0xf2, 0xf2, 0xf2), rgb(0xd9, 0xc7, 0xb0)),
    };
    let mut facets = Facets::default();
    let rows = [
        [1.65, 0.72, 0.5, 0.5, -0.25],
        [0.8, 0.85, 0.6, 0.5, -0.32],
        [-0.4, 0.82, 0.5, 0.55, -0.3],
        [-1.25, 0.5, 0.2, 0.68, -0.18],
        [-1.8, 0.05, 0.02, 0.85, 0.15],
    ];
    let ring = |[z, top, low, up, down]: [f32; 5]| {
        [Vec3::new(-top, up, z), Vec3::new(-low, down, z), Vec3::new(low, down, z), Vec3::new(top, up, z)]
    };
    for pair in rows.windows(2) {
        let (a, b) = (ring(pair[0]), ring(pair[1]));
        for k in 0..3 {
            facets.quad([a[k], b[k], b[k + 1], a[k + 1]], paint);
        }
    }
    facets.quad(ring(rows[0]), paint);
    let wood = rgb(0xc8, 0x93, 0x56);
    facets.block(Vec3::new(0.0, 0.12, 0.3), Vec3::new(1.4, 0.06, 2.6), wood);
    facets.block(Vec3::new(0.0, 0.42, 0.35), Vec3::new(1.5, 0.1, 0.34), wood);
    facets.block(Vec3::new(0.0, 0.72, 1.78), Vec3::new(0.34, 0.62, 0.36), rgb(0x23, 0x30, 0x3a));
    facets.column(Vec3::new(0.0, 0.4, 0.45), [0.45, 0.32], 0.85, 9, rgb(0xff, 0x7a, 0x1a));
    facets.column(Vec3::new(0.0, 1.2, 0.42), [0.36, 0.3], 0.55, 9, fur);
    facets.block(Vec3::new(0.0, 1.42, 0.08), Vec3::new(0.2, 0.16, 0.3), rgb(0x2b, 0x24, 0x22));
    facets.column(Vec3::new(-0.2, 1.7, 0.42), [0.12, 0.02], 0.35, 5, fur);
    facets.column(Vec3::new(0.2, 1.7, 0.42), [0.12, 0.02], 0.35, 5, fur);
    facets.mesh()
}

fn ramp_mesh(half_width: f32, length: f32, height: f32) -> Mesh {
    let mut facets = Facets::default();
    let at =
        |x: f32, along: f32, drop: f32| Vec3::new(x * half_width, height * along - drop, -length * along);
    for band in 0..6 {
        let (from, to) = (band as f32 / 6.0, (band + 1) as f32 / 6.0);
        let colour = if band % 2 == 0 { Color::srgb(1.0, 0.82, 0.25) } else { Color::srgb(0.94, 0.25, 0.2) };
        facets.quad([at(-1.0, from, 0.0), at(1.0, from, 0.0), at(1.0, to, 0.0), at(-1.0, to, 0.0)], colour);
        for x in [-1.0, 1.0] {
            facets.quad([at(x, from, 0.0), at(x, to, 0.0), at(x, to, 6.0), at(x, from, 6.0)], colour);
        }
    }
    facets.quad([at(-1.0, 1.0, 0.0), at(1.0, 1.0, 0.0), at(1.0, 1.0, 6.0), at(-1.0, 1.0, 6.0)], Color::WHITE);
    facets.mesh()
}

fn ferry_mesh(half: f32, beam: f32) -> Mesh {
    let mut facets = Facets::default();
    facets.block(
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(beam * 2.05, 1.6, half * 2.02),
        Color::srgb(0.11, 0.37, 0.66),
    );
    facets.block(
        Vec3::new(0.0, 1.9, 0.0),
        Vec3::new(beam * 2.0, 2.2, half * 2.0),
        Color::srgb(0.95, 0.96, 0.94),
    );
    facets.block(
        Vec3::new(0.0, 4.1, 2.0),
        Vec3::new(beam * 1.5, 2.2, half * 1.1),
        Color::srgb(0.97, 0.91, 0.75),
    );
    facets.block(Vec3::new(0.0, 6.2, 4.0), Vec3::new(1.6, 2.4, 2.0), Color::srgb(0.94, 0.25, 0.2));
    facets.mesh()
}

fn move_boats(run: Res<Run>, fixed: Res<Time<Fixed>>, mut models: Query<(&BoatModel, &mut Transform)>) {
    for (model, mut transform) in &mut models {
        if let Some(boat) = run.race.boats().get(model.0) {
            let (position, rotation) = boat.interpolated(fixed.overstep_fraction());
            transform.translation = position;
            transform.rotation = rotation * Quat::from_rotation_y(boat.spin * 11.0);
        }
    }
}

type Moving<'a> = (
    Option<&'a CrateModel>,
    Option<&'a RampModel>,
    Option<&'a FerryModel>,
    &'a mut Transform,
    &'a mut Visibility,
);

fn move_things(run: Res<Run>, time: Res<Time>, mut things: Query<Moving, Without<BoatModel>>) {
    let race = &run.race;
    for (floating, ramp, ferry, mut transform, mut visibility) in &mut things {
        if let Some(floating) = floating.and_then(|c| race.crates().get(c.0)) {
            let up = race.sea.height(floating.position) + 0.7;
            transform.translation = Vec3::new(floating.position.x, up, floating.position.y);
            transform.rotate_y(time.delta_secs() * 1.4);
            let shown = if floating.respawn > 0.0 { Visibility::Hidden } else { Visibility::Inherited };
            visibility.set_if_neq(shown);
        } else if let Some(height) = ramp.and_then(|r| race.ramp_heights().get(r.0)) {
            transform.translation.y = *height;
        } else if let Some(pose) = ferry.and_then(|f| race.ferries().get(f.0)) {
            transform.translation = Vec3::new(pose.position.x, 0.0, pose.position.y);
            transform.rotation = Quat::from_rotation_y((-pose.heading.x).atan2(-pose.heading.y));
        }
    }
}

fn move_hazards(
    mut commands: Commands,
    run: Res<Run>,
    paint: Res<Paint>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut models: Local<Option<[Handle<Mesh>; 2]>>,
    mut hazards: Query<(Entity, &Hazard, &mut Transform, &mut Visibility)>,
) {
    let [flying, slick] = models.get_or_insert_with(|| {
        let mut flying = Facets::default();
        flying.block(Vec3::ZERO, Vec3::new(0.5, 0.4, 1.4), Color::srgb(0.87, 0.91, 0.93));
        flying.block(Vec3::ZERO, Vec3::new(1.9, 0.08, 0.5), Color::WHITE);
        let mut slick = Facets::default();
        slick.column(Vec3::ZERO, [1.7, 1.7], 0.25, 14, Color::srgb(0.08, 0.07, 0.1));
        [meshes.add(flying.mesh()), meshes.add(slick.mesh())]
    });
    let race = &run.race;
    let slicks = race.slicks().iter().map(|s| {
        let at = Vec3::new(s.position.x, race.sea.height(s.position), s.position.y);
        (Transform::from_translation(at), &*slick)
    });
    let shots = race.projectiles().iter().map(|p| {
        let at = Vec3::new(p.position.x, p.height + 0.3, p.position.y);
        let turn = Quat::from_rotation_y((-p.velocity.x).atan2(-p.velocity.y));
        (Transform::from_translation(at).with_rotation(turn), &*flying)
    });
    let shown: Vec<_> = slicks.chain(shots).collect();
    for (entity, hazard, mut transform, mut visibility) in &mut hazards {
        let Some((at, mesh)) = shown.get(hazard.0) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        *transform = *at;
        visibility.set_if_neq(Visibility::Inherited);
        commands.entity(entity).insert((Mesh3d((*mesh).clone()), MeshMaterial3d(paint.solid.clone())));
    }
}

fn move_sea(
    run: Res<Run>,
    paint: Res<Paint>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut sheet: Single<&mut Transform, With<Sea>>,
) {
    let race = &run.race;
    let centre = race.boats()[run.player()].position.round();
    sheet.translation = centre.with_y(0.0);
    let [low, high] = paint.colours.map(|c| c.to_linear());
    let Some(mut mesh) = meshes.get_mut(&paint.sea) else {
        return;
    };
    let row = SEA_CELLS + 1;
    let mut positions = Vec::with_capacity(row * row);
    let mut normals = Vec::with_capacity(row * row);
    let mut colours = Vec::with_capacity(row * row);
    for z in 0..row {
        for x in 0..row {
            let local = Vec2::new(spread(x), spread(z));
            let surface = race.sea.surface(centre.xz() + local);
            let steep = surface.slope.length();
            positions.push([local.x, surface.height, local.y]);
            normals.push(Vec3::new(-surface.slope.x, 1.0, -surface.slope.y).normalize().to_array());
            let lift = ((surface.height + steep * 2.0 + 0.9) / 2.8).clamp(0.0, 1.0);
            let foam = ((surface.height + steep * 2.5 - 1.3) / 1.2).clamp(0.0, 0.7);
            colours.push(low.mix(&high, lift).mix(&LinearRgba::WHITE, foam).to_f32_array());
        }
    }
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
}

fn chase(
    run: Res<Run>,
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut chase: ResMut<Chase>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    let boat = &run.race.boats()[run.player()];
    let (at, rotation) = boat.interpolated(fixed.overstep_fraction());
    let ahead = rotation * Vec3::NEG_Z;
    let heading = (-ahead.x).atan2(-ahead.z);
    let dt = time.delta_secs();
    let ease = |rate: f32| 1.0 - (-rate * dt).exp();
    let fresh = chase.yaw.is_none();
    let yaw = chase.yaw.map_or(heading, |yaw| {
        let turn =
            (heading - yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        yaw + turn * ease(5.0)
    });
    chase.yaw = Some(yaw);
    let behind = Vec3::new(yaw.sin(), 0.0, yaw.cos());
    let back = if boat.boost > 0.0 { 9.2 } else { 7.6 };
    let eye = (at + behind * back).with_y(at.y.max(-0.5) + 3.5);
    let pull = Vec3::new(ease(22.0), ease(5.0), ease(22.0));
    chase.eye = if fresh { eye } else { chase.eye + (eye - chase.eye) * pull };
    let (mut transform, mut projection) = camera.into_inner();
    let target = (at - behind * 7.0).with_y(chase.eye.y - 2.3);
    *transform = Transform::from_translation(chase.eye).looking_at(target, Vec3::Y);
    if let Projection::Perspective(lens) = &mut *projection {
        let wide = (60.0 + boat.speed().min(34.0) * 0.5).to_radians();
        lens.fov += (wide - lens.fov) * if fresh { 1.0 } else { ease(4.0) };
        lens.far = 600.0;
    }
}
