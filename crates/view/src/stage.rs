use bevy::camera::visibility::NoFrustumCulling;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::math::Mat3;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use helsinking_sim::boat::yaw_of;
use helsinking_sim::track::{IslandKind, MarkColour};
use helsinking_sim::{
    Boat, BoatEvent, Event, Input, Item, Phase, ProjectileKind, Race, RaceConfig, Racer, STEP, Theme,
};

use crate::camera::{Chase, Subject};
use crate::foam::{FoamMap, TEXELS};
use crate::ink::InkMaterial;
use crate::models::{boat, racer, things};
use crate::palette::{BUOY, FAIRWAY, Ink, PAPER, Palette, SUN};
use crate::scenery;
use crate::shore::Land;
use crate::sky::{self, SkyMaterial};
use crate::spray::{Drop, Puff, Spray};
use crate::textures::{data_image, ripples};
use crate::water::{self, WaterMaterial, WaterSurface};
use crate::{Canvas, Quality};

const LONGEST_FRAME: f32 = 0.1;
const CHARGE_INKS: [Ink; 4] = [PAPER, Ink(0x5CD0FF), Ink(0xFFB52E), Ink(0xFF4FA0)];

#[derive(Resource)]
pub struct Models {
    water: Handle<Mesh>,
    dome: Handle<Mesh>,
    hulls: Vec<Handle<Mesh>>,
    motors: Vec<Handle<Mesh>>,
    racers: Vec<Handle<Mesh>>,
    icebreaker: Handle<Mesh>,
    life_ring: Handle<Mesh>,
    crate_box: Handle<Mesh>,
    marks: [Handle<Mesh>; 2],
    herring: Handle<Mesh>,
    gulls: [Handle<Mesh>; 2],
    slick: Handle<Mesh>,
    ripples: Handle<Image>,
}

impl Models {
    pub fn hull(&self, racer: Racer) -> Handle<Mesh> {
        self.hulls[racer as usize].clone()
    }

    pub fn motor(&self, racer: Racer) -> Handle<Mesh> {
        self.motors[racer as usize].clone()
    }

    pub fn racer(&self, racer: Racer) -> Handle<Mesh> {
        self.racers[racer as usize].clone()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    Chase,
    Orbit { turn: f32, reach: f32, lift: f32 },
    Tour,
    Garage,
}

#[derive(Resource)]
pub struct Stage {
    pub race: Race,
    pub config: RaceConfig,
    pub watched: usize,
    pub view: View,
    pub tilt: f32,
    pub running: bool,
    pub costume: Option<Racer>,
    pub ghost: Option<(Vec3, Quat)>,
    pub news: Vec<Event>,
    land: Land,
    palette: Palette,
    foam: FoamMap,
    spray: Spray,
    chase: Chase,
    behind: f32,
    alpha: f32,
    clock: f32,
    foam_image: Handle<Image>,
    spray_mesh: Handle<Mesh>,
    flying: HashMap<u32, Entity>,
    ink: Handle<InkMaterial>,
    fading_ink: Handle<InkMaterial>,
}

impl Stage {
    pub fn theme(&self) -> Theme {
        self.palette.theme
    }

    pub fn palette(&self) -> &Palette {
        &self.palette
    }

    fn subject(&self) -> Subject {
        let boat = &self.race.boats()[self.watched];
        let (position, _) = boat.interpolated(self.alpha);
        Subject {
            position,
            yaw: boat.yaw,
            velocity: boat.velocity,
            cruising: boat.cruising_speed(),
            boost: boat.boost,
            steer: boat.steer,
        }
    }

    pub fn cut(&mut self) {
        self.chase = Chase::behind(&self.subject());
    }

    pub fn eye(&self) -> Transform {
        self.chase.place
    }
}

#[derive(Message, Clone, Debug)]
pub struct Raise {
    pub config: RaceConfig,
    pub view: View,
    pub running: bool,
}

#[derive(Resource, Default)]
pub struct Helm(pub Input);

#[derive(Component)]
pub struct OnStage;

#[derive(Component)]
pub struct MainCamera;

#[derive(Component)]
struct BoatBody(usize);

#[derive(Component)]
enum BoatPart {
    Dinghy,
    Motor,
    Rider,
    LifeRing,
    Icebreaker,
}

#[derive(Component)]
enum Prop {
    Crate(usize),
    Mark(usize),
    Ramp(usize),
    Ferry(usize),
    Floe(usize),
}

#[derive(Component)]
struct GhostBoat;

#[derive(Component)]
struct Projectile(ProjectileKind);

pub struct StagePlugin;

impl Plugin for StagePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Raise>().init_resource::<Helm>().add_systems(Startup, prepare).add_systems(
            Update,
            (
                raise,
                (
                    advance,
                    stir_foam,
                    place_boats,
                    place_ghost,
                    place_props,
                    place_projectiles,
                    follow,
                    paint_water,
                    draw_spray,
                )
                    .chain()
                    .run_if(resource_exists::<Stage>),
            )
                .chain()
                .in_set(StageSystems),
        );
    }
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct StageSystems;

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    canvas: Res<Canvas>,
) {
    commands.insert_resource(Models {
        water: meshes.add(water::surface_mesh()),
        dome: meshes.add(sky::dome_mesh()),
        hulls: Racer::ALL.map(|r| meshes.add(boat::hull(boat::livery(r)).mesh())).to_vec(),
        motors: Racer::ALL.map(|r| meshes.add(boat::motor(boat::livery(r)).mesh())).to_vec(),
        racers: Racer::ALL.map(|r| meshes.add(racer::racer(r).mesh())).to_vec(),
        icebreaker: meshes.add(boat::icebreaker().mesh()),
        life_ring: meshes.add(things::life_ring().mesh()),
        crate_box: meshes.add(things::crate_box().mesh()),
        marks: [MarkColour::Red, MarkColour::Green].map(|c| meshes.add(things::mark(c).mesh())),
        herring: meshes.add(things::herring().mesh()),
        gulls: [-0.6, 1.0].map(|flap| meshes.add(things::gull(flap).mesh())),
        slick: meshes.add(things::slick().mesh()),
        ripples: images.add(ripples()),
    });
    let mut camera = commands.spawn((
        MainCamera,
        IsDefaultUiCamera,
        Camera3d::default(),
        Tonemapping::None,
        DebandDither::Disabled,
        Msaa::Sample4,
        Projection::Perspective(PerspectiveProjection { near: 0.15, far: 1600.0, ..default() }),
    ));
    if let Some(target) = &canvas.0 {
        camera.insert(target.clone());
    }
}

#[expect(clippy::too_many_arguments, reason = "Bevy systems take what they touch as arguments")]
fn raise(
    mut commands: Commands,
    mut calls: MessageReader<Raise>,
    old: Query<Entity, With<OnStage>>,
    models: Res<Models>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut inks: ResMut<Assets<InkMaterial>>,
    mut waters: ResMut<Assets<WaterMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
) {
    let Some(Raise { config, view, running }) = calls.read().last().cloned() else { return };
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let race = Race::new(&config);
    let track = race.track.clone();
    let palette = Palette::of(track.theme);
    let land = Land::new(&track);
    let ink = inks.add(InkMaterial::new(&palette));
    let blank = vec![0; TEXELS * TEXELS * 4];
    let foam_image = images.add(data_image(TEXELS, TEXELS, TextureFormat::Rgba8Unorm, blank, true));
    let sea =
        water::material(&palette, &race.sea, &land, foam_image.clone(), models.ripples.clone(), &mut images);

    commands.spawn((OnStage, water::bundle(models.water.clone(), waters.add(sea))));
    let heavens = skies.add(SkyMaterial::new(&palette, models.ripples.clone()));
    commands.spawn((OnStage, sky::bundle(models.dome.clone(), heavens)));
    for shape in land.terrain(&palette).into_iter().chain(scenery::build(&track, &land, &palette)) {
        commands.spawn((OnStage, Mesh3d(meshes.add(shape.mesh())), MeshMaterial3d(ink.clone())));
    }

    let mut prop = |prop: Prop, mesh: Handle<Mesh>| {
        commands.spawn((OnStage, prop, Mesh3d(mesh), MeshMaterial3d(ink.clone())));
    };
    for i in 0..track.crates.len() {
        prop(Prop::Crate(i), models.crate_box.clone());
    }
    for (i, mark) in track.marks.iter().enumerate() {
        prop(Prop::Mark(i), models.marks[usize::from(mark.colour == MarkColour::Green)].clone());
    }
    for (i, ramp) in track.ramps.iter().enumerate() {
        prop(Prop::Ramp(i), meshes.add(things::ramp(ramp, track.theme == Theme::WinterNight).mesh()));
    }
    for (i, ferry) in track.ferries.iter().enumerate() {
        prop(Prop::Ferry(i), meshes.add(things::ferry(ferry).mesh()));
    }
    for (i, island) in track.islands.iter().enumerate() {
        if island.kind == IslandKind::IceFloe {
            let mut shape = crate::shape::Shape::new();
            land.island(&palette, island, &mut shape);
            prop(Prop::Floe(i), meshes.add(shape.mesh()));
        }
    }

    let fading_ink = inks.add(InkMaterial::new(&palette).fading_near_the_eye());
    for (i, boat) in race.boats().iter().enumerate() {
        let part = |part: BoatPart, mesh: Handle<Mesh>, place: Transform| {
            (part, Mesh3d(mesh), MeshMaterial3d(ink.clone()), place)
        };
        commands.spawn((
            OnStage,
            BoatBody(i),
            Transform::from_translation(boat.position),
            Visibility::default(),
            children![
                part(BoatPart::Dinghy, models.hull(boat.racer), Transform::default()),
                part(BoatPart::Motor, models.motor(boat.racer), motor_place(0.0)),
                part(BoatPart::Rider, models.racer(boat.racer), rider_place(Quat::IDENTITY, 0.0)),
                part(BoatPart::LifeRing, models.life_ring.clone(), Transform::from_xyz(0.0, 0.35, 0.0)),
                part(BoatPart::Icebreaker, models.icebreaker.clone(), Transform::default()),
            ],
        ));
    }

    if race.boats().len() == 1 {
        let pale = InkMaterial::new(&Palette { light: Ink(0xDDF6FF), shade: Ink(0xAEE4F5), ..palette });
        let pale = inks.add(pale);
        let racer = race.boats()[0].racer;
        commands.spawn((
            OnStage,
            GhostBoat,
            Transform::default(),
            Visibility::Hidden,
            children![
                (Mesh3d(meshes.add(boat::hull(boat::GHOST).mesh())), MeshMaterial3d(pale.clone())),
                (Mesh3d(models.racer(racer)), MeshMaterial3d(pale), rider_place(Quat::IDENTITY, 0.0)),
            ],
        ));
    }

    let watched = race.player.unwrap_or(0);
    let spray_mesh = meshes.add(Spray::default().mesh(Mat3::IDENTITY, &[]));
    commands.spawn((OnStage, Mesh3d(spray_mesh.clone()), MeshMaterial3d(ink.clone()), NoFrustumCulling));
    let boat = &race.boats()[watched];
    let chase = Chase::behind(&Subject {
        position: boat.position,
        yaw: boat.yaw,
        velocity: Vec3::ZERO,
        cruising: boat.cruising_speed(),
        boost: 0.0,
        steer: 0.0,
    });
    commands.insert_resource(Stage {
        race,
        config,
        watched,
        view,
        tilt: 0.0,
        running,
        costume: None,
        ghost: None,
        news: Vec::new(),
        land,
        palette,
        foam: FoamMap::default(),
        spray: Spray::default(),
        chase,
        behind: 0.0,
        alpha: 1.0,
        clock: 0.0,
        foam_image,
        spray_mesh,
        flying: HashMap::default(),
        ink,
        fading_ink,
    });
}

fn motor_place(steer: f32) -> Transform {
    Transform::from_xyz(0.0, 0.30, 1.52).with_rotation(Quat::from_rotation_y(steer * 0.5))
}

fn rider_place(turn: Quat, bounce: f32) -> Transform {
    Transform::from_xyz(0.0, 0.40 + bounce, 0.58).with_rotation(turn)
}

fn advance(time: Res<Time>, helm: Res<Helm>, mut stage: ResMut<Stage>) {
    let stage = &mut *stage;
    stage.news.clear();
    if !stage.running {
        return;
    }
    let dt = time.delta_secs().min(LONGEST_FRAME);
    stage.clock += dt;
    stage.behind += dt;
    while stage.behind >= STEP {
        stage.behind -= STEP;
        stage.race.step(helm.0);
        stage.news.extend_from_slice(stage.race.events());
    }
    stage.alpha = stage.behind / STEP;
    let news = std::mem::take(&mut stage.news);
    for event in &news {
        celebrate(stage, event);
    }
    stage.news = news;
}

fn burst(stage: &mut Stage, at: Vec3, count: usize, force: f32, drop: Drop, inks: &[Ink]) {
    if at.distance(stage.chase.place.translation) > 90.0 {
        return;
    }
    for i in 0..count {
        let toss = stage.spray.wobble();
        let velocity =
            Vec3::new(toss.x, toss.y.abs() * 0.8 + 0.5, toss.z) * force * (0.5 + stage.spray.roll() * 0.7);
        let size =
            (0.10 + 0.16 * stage.spray.roll()) * if drop == Drop::Water { 1.0 + force * 0.06 } else { 1.0 };
        let life = 0.5 + stage.spray.roll() * 0.6 + if drop == Drop::Confetti { 1.2 } else { 0.0 };
        stage.spray.emit(Puff {
            position: at + toss * 0.4,
            velocity,
            size,
            life,
            ink: inks[i % inks.len()],
            drop,
        });
    }
}

fn celebrate(stage: &mut Stage, event: &Event) {
    let foam = stage.palette.foam;
    let water = [foam, foam, stage.palette.water[3]];
    let place = |stage: &Stage, boat: usize| stage.race.boats()[boat].position;
    match *event {
        Event::Boat { boat, event: BoatEvent::Landing { impact, clean } } => {
            let at = place(stage, boat);
            let force = (impact / 12.0).clamp(0.15, 1.3);
            burst(stage, at, (8.0 + force * 26.0) as usize, 2.2 + force * 5.5, Drop::Water, &water);
            stage.foam.splash(Vec2::new(at.x, at.z), 1.2 + force * 2.4, 1.0, 0.0);
            if clean {
                burst(stage, at, 8, 5.0, Drop::Spark, &[SUN, PAPER]);
            }
            if boat == stage.watched {
                stage.chase.jolt(force * 0.8);
            }
        }
        Event::Boat { boat, event: BoatEvent::Launch } => {
            let at = place(stage, boat);
            burst(stage, at, 10, 3.0, Drop::Water, &water);
        }
        Event::Boat { boat, event: BoatEvent::DriftTier(tier) } => {
            let at = place(stage, boat);
            burst(stage, at, 9, 5.0, Drop::Spark, &[CHARGE_INKS[usize::from(tier.min(3))]]);
        }
        Event::Boat { boat, event: BoatEvent::Trick } => {
            let at = place(stage, boat);
            burst(stage, at, 14, 5.5, Drop::Confetti, &[SUN, BUOY, PAPER, FAIRWAY]);
        }
        Event::WallHit { boat, strength } => {
            let at = place(stage, boat);
            burst(stage, at, 12, 3.0 + strength * 4.0, Drop::Water, &water);
            if boat == stage.watched {
                stage.chase.jolt(strength);
            }
        }
        Event::Bump { boats, strength } => {
            let at = (place(stage, boats[0]) + place(stage, boats[1])) / 2.0;
            burst(stage, at, 8, 3.0 + strength * 3.0, Drop::Water, &water);
            if boats.contains(&stage.watched) {
                stage.chase.jolt(strength * 0.6);
            }
        }
        Event::CrateTaken { boat, .. } => {
            let at = place(stage, boat) + Vec3::Y * 0.8;
            burst(stage, at, 16, 5.0, Drop::Confetti, &[Ink(0xF0B25A), BUOY, PAPER]);
        }
        Event::Hit { boat, .. } => {
            let at = place(stage, boat) + Vec3::Y * 0.5;
            burst(stage, at, 26, 7.0, Drop::Water, &water);
            burst(stage, at, 10, 6.0, Drop::Spark, &[BUOY, SUN]);
            if boat == stage.watched {
                stage.chase.jolt(1.0);
            }
        }
        Event::Blocked { boat } => {
            let at = place(stage, boat) + Vec3::Y * 0.5;
            burst(stage, at, 16, 6.0, Drop::Confetti, &[BUOY, PAPER]);
        }
        Event::ItemUsed { boat, item: Item::Coffee | Item::CoffeePot } => {
            let at = place(stage, boat) + Vec3::Y * 0.6;
            burst(stage, at, 10, 2.5, Drop::Mist, &[PAPER, Ink(0xE0C3A0)]);
        }
        Event::MarkPassed { boat, .. } if boat == stage.watched => {
            let at = place(stage, boat) + Vec3::Y * 0.4;
            burst(stage, at, 6, 4.0, Drop::Spark, &[FAIRWAY, PAPER]);
        }
        Event::Finished { boat, .. } | Event::FinalLap { boat } if boat == stage.watched => {
            let at = place(stage, boat) + Vec3::Y * 2.0;
            burst(stage, at, 60, 9.0, Drop::Confetti, &[BUOY, SUN, PAPER, FAIRWAY, Ink(0x2F9BF0)]);
        }
        _ => {}
    }
}

fn wash(spray: &mut Spray, foam: &mut FoamMap, boat: &Boat, foam_ink: Ink, near: bool, dt: f32) {
    let at = boat.at();
    let forward = boat.forward();
    let right = helsinking_sim::track::right_of(forward);
    let speed = boat.speed();
    let share = (speed / 22.0).min(1.5);
    let stern = at - forward * 1.3;
    if boat.airborne {
        return;
    }
    let glow =
        boat.drift.map_or(0.0, |d| f32::from(d.tier) * 0.33).max(if boat.boost > 0.0 { 0.9 } else { 0.0 });
    let wide = 0.42 + share * 0.34 + if boat.icebreaker > 0.0 { 1.2 } else { 0.0 };
    foam.splash(stern, wide, 0.40 + share * 0.34, glow);
    foam.splash(stern - forward * 1.0, wide * 0.8, 0.32 + share * 0.30, glow);
    if speed > 4.0 {
        for side in [-1.0, 1.0] {
            foam.splash(at + right * side * 0.95 - forward * 0.3, 0.5, share * 0.46, 0.0);
        }
    }
    if !near || speed < 5.0 {
        return;
    }
    let base = boat.position;
    let carry = Vec3::new(boat.velocity.x, boat.velocity.y * 0.3, boat.velocity.z);
    let boosted = boat.boost > 0.0;
    let lift = |v: Vec2, y: f32| Vec3::new(v.x, y, v.y);
    let tier = boat.drift.map_or(0, |d| usize::from(d.tier));
    let mut chance = |rate: f32| {
        let expected = rate * dt;
        expected as usize + usize::from(spray.roll() < expected.fract())
    };
    let tail = chance(if boosted { 95.0 } else { 42.0 * share });
    let sheets = chance(if boat.drift.is_some() { 85.0 } else { 26.0 * share + 34.0 * boat.steer.abs() });
    for _ in 0..tail {
        let toss = spray.wobble();
        let position = base + lift(-forward * 1.65 + right * toss.x * 0.28, 0.0);
        let up = if boosted { 5.4 } else { 2.2 + share * 2.0 };
        let velocity = carry * 0.52 + lift(right * toss.z * 1.1, up * (0.6 + spray.roll() * 0.6));
        let ink = if boosted && spray.roll() < 0.5 { SUN } else { foam_ink };
        let size = 0.13 + spray.roll() * 0.17;
        let life = 0.42 + spray.roll() * 0.30;
        spray.emit(Puff { position, velocity, size, life, ink, drop: Drop::Water });
    }
    for i in 0..sheets {
        let leaning = boat.drift.map_or(boat.steer, |d| d.side);
        let outside = if leaning.abs() > 0.1 && i % 4 != 0 {
            -leaning.signum()
        } else if i % 2 == 0 {
            1.0
        } else {
            -1.0
        };
        let toss = spray.wobble();
        let position = base + lift(right * outside * 0.82 - forward * (toss.x * 0.9 - 0.2), 0.05);
        let out = 2.4 + share * 1.4 + spray.roll() * 2.0;
        let velocity = carry * 0.70 + lift(right * outside * out, 1.7 + spray.roll() * 2.2);
        let ink = if tier > 0 && spray.roll() < 0.55 { CHARGE_INKS[tier.min(3)] } else { foam_ink };
        let size = 0.10 + spray.roll() * 0.15;
        let life = 0.35 + spray.roll() * 0.35;
        spray.emit(Puff { position, velocity, size, life, ink, drop: Drop::Water });
    }
}

fn stir_foam(time: Res<Time>, mut stage: ResMut<Stage>, mut images: ResMut<Assets<Image>>) {
    let stage = &mut *stage;
    let dt = if stage.running { time.delta_secs().min(LONGEST_FRAME) } else { 0.0 };
    let eye = stage.chase.place;
    let ahead = eye.translation + eye.forward().with_y(0.0).normalize_or_zero() * 45.0;
    stage.foam.move_to(Vec2::new(ahead.x, ahead.z));
    stage.foam.fade(dt);
    stage.spray.step(dt);
    for boat in stage.race.boats() {
        let near = boat.position.distance(eye.translation) < 55.0;
        if dt > 0.0 {
            wash(&mut stage.spray, &mut stage.foam, boat, stage.palette.foam, near, dt);
        }
        let lift = (boat.position.y - stage.race.sea.height(boat.at())).max(0.0);
        let half = Vec2::new(1.9, 1.05) * (1.0 + lift * 0.10);
        stage.foam.shadow(boat.at(), boat.forward(), half, 0.95 / (1.0 + lift * 0.12));
    }
    for ferry in stage.race.ferries() {
        for along in [-1.0, -0.5, 0.0, 0.5, 1.0] {
            stage.foam.splash(ferry.position + ferry.heading * along * 9.0, 5.0, 0.9 * ferry.under_way, 0.0);
        }
    }
    if let Some(mut image) = images.get_mut(&stage.foam_image)
        && let Some(data) = image.data.as_mut()
    {
        stage.foam.write(data);
    }
}

type PartLook = (
    &'static BoatPart,
    &'static mut Transform,
    &'static mut Visibility,
    &'static mut Mesh3d,
    &'static mut MeshMaterial3d<InkMaterial>,
);

fn place_boats(
    stage: Res<Stage>,
    models: Res<Models>,
    mut bodies: Query<(&BoatBody, &mut Transform, &Children)>,
    mut parts: Query<PartLook, Without<BoatBody>>,
) {
    for (&BoatBody(i), mut place, children) in &mut bodies {
        let boat = &stage.race.boats()[i];
        let (position, rotation) = boat.interpolated(stage.alpha);
        *place = Transform::from_translation(position).with_rotation(rotation);
        let share = boat.speed_share();
        let putter = (stage.clock * (24.0 + share * 38.0) + i as f32).sin();
        let shown = |on: bool| if on { Visibility::Inherited } else { Visibility::Hidden };
        let big = boat.icebreaker > 0.0;
        for &child in children {
            let Ok((part, mut local, mut visibility, mut mesh, mut ink)) = parts.get_mut(child) else {
                continue;
            };
            let wanted = if i == stage.watched { &stage.ink } else { &stage.fading_ink };
            if ink.0 != *wanted {
                ink.0 = wanted.clone();
            }
            if let Some(racer) = stage.costume.filter(|_| i == stage.watched) {
                let wanted = match part {
                    BoatPart::Dinghy => Some(models.hull(racer)),
                    BoatPart::Motor => Some(models.motor(racer)),
                    BoatPart::Rider => Some(models.racer(racer)),
                    BoatPart::LifeRing | BoatPart::Icebreaker => None,
                };
                if let Some(wanted) = wanted {
                    mesh.set_if_neq(Mesh3d(wanted));
                }
            }
            match part {
                BoatPart::Dinghy => visibility.set_if_neq(shown(!big)),
                BoatPart::Motor => {
                    *local = motor_place(-boat.steer);
                    local.translation.y += putter * 0.012;
                    visibility.set_if_neq(shown(!big))
                }
                BoatPart::Rider => {
                    let leaning = boat.drift.map_or(boat.steer * 0.55, |d| d.side);
                    let duck = if boat.boost > 0.0 { -0.28 } else { 0.0 };
                    let cheer =
                        if boat.trick { (boat.air_time * 9.0).min(std::f32::consts::TAU) } else { 0.0 };
                    let turn = Quat::from_rotation_y(cheer - leaning * 0.30)
                        * Quat::from_rotation_z(-leaning * 0.34)
                        * Quat::from_rotation_x(duck);
                    let hop = if boat.airborne { 0.12 } else { 0.0 };
                    *local = rider_place(turn, putter * 0.008 + hop);
                    if big {
                        local.translation = Vec3::new(0.0, 2.2, 0.0);
                    }
                    false
                }
                BoatPart::LifeRing => {
                    local.rotation = Quat::from_rotation_y(stage.clock * 1.6);
                    visibility.set_if_neq(shown(boat.shield))
                }
                BoatPart::Icebreaker => visibility.set_if_neq(shown(big)),
            };
        }
    }
}

fn place_ghost(stage: Res<Stage>, ghost: Option<Single<(&mut Transform, &mut Visibility), With<GhostBoat>>>) {
    let Some(ghost) = ghost else { return };
    let (mut place, mut visibility) = ghost.into_inner();
    let clear = |at: Vec3| at.distance(stage.race.boats()[stage.watched].position) > 2.0;
    match stage.ghost.filter(|&(at, _)| clear(at)) {
        Some((at, turn)) => {
            *place = Transform::from_translation(at).with_rotation(turn);
            visibility.set_if_neq(Visibility::Inherited);
        }
        None => {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}

fn place_props(stage: Res<Stage>, mut props: Query<(&Prop, &mut Transform, &mut Visibility)>) {
    let (race, sea, clock) = (&stage.race, &stage.race.sea, stage.clock);
    let float = |at: Vec2, lift: f32, sway: f32| {
        let surface = sea.surface(at);
        let normal = Vec3::new(-surface.slope.x * sway, 1.0, -surface.slope.y * sway).normalize();
        Transform::from_xyz(at.x, surface.height + lift, at.y)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, normal))
    };
    for (prop, mut place, mut visibility) in &mut props {
        match *prop {
            Prop::Crate(i) => {
                let Some(item) = race.crates().get(i) else { continue };
                visibility.set_if_neq(if item.respawn > 0.0 {
                    Visibility::Hidden
                } else {
                    Visibility::Inherited
                });
                let bob = (clock * 2.1 + i as f32 * 1.3).sin() * 0.07;
                *place = float(item.position, 0.72 + bob, 0.8);
                place.rotate_local_y(clock * 0.9 + i as f32);
            }
            Prop::Mark(i) => *place = float(race.track.marks[i].position, 0.0, 0.9),
            Prop::Ramp(i) => {
                let ramp = &race.track.ramps[i];
                *place = Transform::from_xyz(ramp.position.x, race.ramp_heights()[i], ramp.position.y)
                    .with_rotation(Quat::from_rotation_y(yaw_of(ramp.forward)));
            }
            Prop::Ferry(i) => {
                let Some(ferry) = race.ferries().get(i) else { continue };
                let height = sea.height(ferry.position) * 0.4;
                *place = Transform::from_xyz(ferry.position.x, height, ferry.position.y)
                    .with_rotation(Quat::from_rotation_y(yaw_of(ferry.heading)));
            }
            Prop::Floe(i) => *place = float(race.track.islands[i].centre, 0.0, 0.35),
        }
    }
}

fn place_projectiles(
    mut commands: Commands,
    mut stage: ResMut<Stage>,
    models: Res<Models>,
    mut placed: Query<(&mut Transform, &mut Mesh3d, Option<&Projectile>)>,
) {
    let stage = &mut *stage;
    let mut alive: Vec<(u32, Transform, Option<ProjectileKind>)> = Vec::new();
    for shot in stage.race.projectiles() {
        let at = Vec3::new(shot.position.x, shot.height, shot.position.y);
        let along = shot.velocity.normalize_or(Vec2::NEG_Y);
        let mut place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(yaw_of(along)));
        if shot.kind == ProjectileKind::Herring {
            place.rotate_local_y((stage.clock * 22.0).sin() * 0.35);
        }
        alive.push((shot.id, place, Some(shot.kind)));
    }
    for slick in stage.race.slicks() {
        let surface = stage.race.sea.surface(slick.position);
        let normal = Vec3::new(-surface.slope.x, 1.0, -surface.slope.y).normalize();
        let place = Transform::from_xyz(slick.position.x, surface.height + 0.06, slick.position.y)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, normal));
        alive.push((slick.id | 1 << 31, place, None));
    }
    stage.flying.retain(|id, entity| {
        let keep = alive.iter().any(|(other, ..)| other == id);
        if !keep {
            commands.entity(*entity).despawn();
        }
        keep
    });
    let wing = usize::from((stage.clock * 7.0).fract() > 0.5);
    for (id, place, kind) in alive {
        let mesh = match kind {
            Some(ProjectileKind::Herring) => &models.herring,
            Some(ProjectileKind::Gull { .. }) => &models.gulls[wing],
            None => &models.slick,
        };
        if let Some(&entity) = stage.flying.get(&id) {
            if let Ok((mut transform, mut shown, kind)) = placed.get_mut(entity) {
                *transform = place;
                if matches!(kind, Some(Projectile(ProjectileKind::Gull { .. }))) {
                    shown.set_if_neq(Mesh3d(mesh.clone()));
                }
            }
            continue;
        }
        let mut spawned =
            commands.spawn((OnStage, place, Mesh3d(mesh.clone()), MeshMaterial3d(stage.ink.clone())));
        if let Some(kind) = kind {
            spawned.insert(Projectile(kind));
        }
        stage.flying.insert(id, spawned.id());
    }
}

fn follow(
    time: Res<Time>,
    mut stage: ResMut<Stage>,
    camera: Single<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let stage = &mut *stage;
    let (mut place, mut projection) = camera.into_inner();
    let subject = stage.subject();
    let eye = stage.chase.place.translation;
    let spot = Vec2::new(eye.x, eye.z);
    let inland = stage.land.inland(spot);
    let ground = if inland > 0.0 { stage.land.height(spot, inland) } else { -5.0 };
    let floor = stage.race.sea.height(spot).max(ground);
    let mut fov = stage.chase.fov;
    match stage.view {
        View::Chase => {
            let dt = if stage.running { time.delta_secs().min(LONGEST_FRAME) } else { 0.0 };
            stage.chase.follow(&subject, stage.tilt, floor, dt);
            if let Phase::Countdown { left } = stage.race.phase {
                let share = ((3.0 - left) / 1.9).clamp(0.0, 1.0);
                let share = share * share * (3.0 - 2.0 * share);
                let front = Chase::orbit(subject.position, -subject.yaw - 1.1 + share * 2.6, 5.2, 1.5);
                stage.chase.show(front, share);
            }
        }
        View::Orbit { turn, reach, lift } => {
            stage.chase.place = Chase::orbit(subject.position, turn, reach, lift);
            fov = 0.80;
        }
        View::Garage => {
            let turn = -subject.yaw - 1.05 + (stage.clock * 0.35).sin() * 0.28;
            stage.chase.place = Chase::orbit(subject.position.with_y(0.35), turn, 5.3, 1.35);
            stage.chase.place.rotate_y(-0.15);
            fov = 0.95;
        }
        View::Tour => {
            let sweep = stage.clock * 0.10;
            let turn = -subject.yaw + sweep.sin() * 1.1 + std::f32::consts::FRAC_PI_2;
            stage.chase.place =
                Chase::orbit(subject.position + Vec3::Y * 0.8, turn, 11.0, 3.4 + sweep.cos() * 1.2);
            stage.chase.place.translation.y = stage.chase.place.translation.y.max(floor + 1.2);
            fov = 0.95;
        }
    }
    *place = stage.chase.place;
    if let Projection::Perspective(lens) = &mut *projection {
        lens.fov = fov;
    }
}

fn paint_water(
    stage: Res<Stage>,
    surface: Single<(&mut Transform, &MeshMaterial3d<WaterMaterial>), With<WaterSurface>>,
    mut waters: ResMut<Assets<WaterMaterial>>,
    mut skies: ResMut<Assets<SkyMaterial>>,
) {
    let (mut place, material) = surface.into_inner();
    let eye = stage.chase.place;
    place.translation = water::centre_for(eye.translation, *eye.forward());
    if let Some(mut water) = waters.get_mut(&material.0) {
        water.follow(&stage.race.sea, &stage.foam);
        let boat = &stage.race.boats()[stage.watched];
        let ink = if boat.boost > 0.0 {
            SUN
        } else {
            CHARGE_INKS[usize::from(boat.drift.map_or(0, |d| d.tier).min(3))]
        };
        water.tint_charge(ink.vec4());
    }
    if stage.theme() == Theme::WinterNight {
        for (_, sky) in skies.iter_mut() {
            sky.advance(stage.race.sea.time());
        }
    }
}

fn weather(stage: &Stage, quality: Quality) -> Vec<(Vec3, f32, Ink)> {
    let (count, fall, inks, size): (i32, f32, [Ink; 2], f32) = match stage.theme() {
        Theme::WinterNight => (150, 1.7, [PAPER, Ink(0xCFE8F8)], 0.035),
        Theme::AutumnMorning => (46, 0.9, [stage.palette.leaves[0], stage.palette.leaves[2]], 0.085),
        _ => return Vec::new(),
    };
    let count = if quality == Quality::Low { count / 3 } else { count };
    let eye = stage.chase.place.translation + stage.chase.place.forward() * 9.0;
    let span = Vec3::new(28.0, 14.0, 28.0);
    (0..count)
        .map(|i| {
            let roll = |k: i32| crate::noise::hash(i, k, 19);
            let sway = Vec3::new(
                (stage.clock * 0.9 + roll(4) * 6.0).sin(),
                0.0,
                (stage.clock * 0.7 + roll(5) * 6.0).cos(),
            );
            let drift = Vec3::new(1.6, -fall * (0.7 + roll(6) * 0.6), 0.7) * stage.clock;
            let spot = Vec3::new(roll(1), roll(2), roll(3)) * span + drift + sway * 0.5;
            let low = eye - span / 2.0;
            (low + (spot - low).rem_euclid(span), size * (0.7 + roll(7) * 0.8), inks[i as usize % 2])
        })
        .collect()
}

fn draw_spray(stage: Res<Stage>, quality: Res<Quality>, mut meshes: ResMut<Assets<Mesh>>) {
    let view = Mat3::from_quat(stage.chase.place.rotation);
    let mesh = stage.spray.mesh(view, &weather(&stage, *quality));
    if let Err(error) = meshes.insert(&stage.spray_mesh, mesh) {
        warn_once!("spray is not drawn: {error}");
    }
}

pub fn counting_down(stage: &Stage) -> bool {
    matches!(stage.race.phase, Phase::Countdown { .. })
}
