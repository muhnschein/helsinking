// SPDX-License-Identifier: GPL-3.0-or-later
use bevy::input::touch::Touches;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use helsinking_sim::tilt::{TiltSettings, TiltSteering};
use helsinking_sim::{Class, Event, Input, Phase, Race, RaceConfig, Racer, TrackId};

const START: &str = "HELSINKING_START";
const BRAKE_AFTER: f32 = 0.4;
const PLAYER: Racer = Racer::Norppa;
const MENU_CORNER: Vec2 = Vec2::new(0.14, 0.2);

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Choosing,
    Racing,
}

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub track: usize,
    pub class: usize,
}

impl Choice {
    pub fn track(self) -> TrackId {
        TrackId::ALL[self.track % TrackId::ALL.len()]
    }

    pub fn class(self) -> Class {
        Class::ALL[self.class % Class::ALL.len()]
    }
}

#[derive(Resource)]
pub struct Run {
    pub race: Race,
    pub seed: u64,
}

impl Run {
    fn new(choice: Choice, seed: u64) -> Self {
        let race = Race::new(&RaceConfig::against_rivals(choice.track(), choice.class(), PLAYER, seed));
        Self { race, seed }
    }

    pub fn player(&self) -> usize {
        self.race.player.unwrap_or(0)
    }
}

#[derive(Resource)]
pub struct Grip(pub TiltSteering);

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Helm {
    pub steer: f32,
    left: bool,
    right: bool,
    both_for: f32,
}

impl Helm {
    fn input(&self, drifting: bool) -> Input {
        let brake = self.both_for >= BRAKE_AFTER && !drifting;
        Input {
            steer: self.steer,
            throttle: if brake { 0.0 } else { 1.0 },
            brake,
            drift: self.right && !brake,
            item: self.left && !brake,
        }
    }

    fn hold(&mut self, left: bool, right: bool, dt: f32) {
        self.left = left;
        self.right = right;
        self.both_for = if left && right { self.both_for + dt } else { 0.0 };
    }
}

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Rumble {
    pub strength: f32,
    pub millis: u16,
}

fn asked_to_start(wanted: &str) -> Option<Choice> {
    let (track, class) = wanted.split_once(',')?;
    Some(Choice { track: track.parse().ok()?, class: class.parse().ok()? })
}

pub fn plugin(app: &mut App) {
    let wanted = std::env::var(START).ok().and_then(|wanted| asked_to_start(&wanted));
    let choice = wanted.unwrap_or(Choice { track: 0, class: 0 });
    let stage = if wanted.is_some() { Stage::Racing } else { Stage::Choosing };
    app.insert_resource(Time::<Fixed>::from_hz(60.0))
        .insert_resource(choice)
        .insert_resource(Run::new(choice, 1))
        .insert_resource(Grip(TiltSteering::new(TiltSettings::default())))
        .insert_resource(stage)
        .init_resource::<Helm>()
        .add_message::<Rumble>()
        .add_systems(PreUpdate, (choose, take_helm).chain().after(bevy::input::InputSystems))
        .add_systems(FixedUpdate, step.run_if(resource_equals(Stage::Racing)));
}

pub fn choose(
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut stage: ResMut<Stage>,
    mut choice: ResMut<Choice>,
    mut run: ResMut<Run>,
) {
    let tap = touches.iter_just_pressed().next().map(|touch| touch.position() / window.size());
    let in_corner = tap.is_some_and(|at| at.x > 1.0 - MENU_CORNER.x && at.y < MENU_CORNER.y);
    match *stage {
        Stage::Racing => {
            let over = run.race.phase == Phase::Finished;
            if in_corner || keys.just_pressed(KeyCode::Escape) || over && tap.is_some() {
                *stage = Stage::Choosing;
            }
        }
        Stage::Choosing => {
            let third = tap.map(|at| (at.x * 3.0) as i32);
            if third == Some(0) || keys.just_pressed(KeyCode::KeyT) {
                choice.track = (choice.track + 1) % TrackId::ALL.len();
                *run = Run::new(*choice, run.seed + 1);
            } else if third == Some(2) || keys.just_pressed(KeyCode::KeyC) {
                choice.class = (choice.class + 1) % Class::ALL.len();
                *run = Run::new(*choice, run.seed + 1);
            } else if third == Some(1) || keys.just_pressed(KeyCode::Enter) {
                *run = Run::new(*choice, run.seed + 1);
                *stage = Stage::Racing;
            }
        }
    }
}

fn take_helm(
    time: Res<Time>,
    touches: Res<Touches>,
    keys: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    grip: Res<Grip>,
    mut helm: ResMut<Helm>,
) {
    let middle = window.width() / 2.0;
    let left = touches.iter().any(|touch| touch.start_position().x < middle);
    let right = touches.iter().any(|touch| touch.start_position().x >= middle);
    let item = left || keys.pressed(KeyCode::KeyE);
    let drift = right || keys.pressed(KeyCode::Space);
    helm.hold(item, drift, time.delta_secs());
    let pressed = |key: KeyCode| f32::from(u8::from(keys.pressed(key)));
    let keyed = pressed(KeyCode::ArrowRight) - pressed(KeyCode::ArrowLeft);
    helm.steer = if keyed == 0.0 { grip.0.steer() } else { keyed };
}

fn step(mut run: ResMut<Run>, mut grip: ResMut<Grip>, helm: Res<Helm>, mut rumble: MessageWriter<Rumble>) {
    let player = run.player();
    let drifting = run.race.boats()[player].drift.is_some();
    run.race.step(helm.input(drifting));
    if run.race.events().contains(&Event::Countdown(1)) {
        grip.0.calibrate();
    }
    let strongest = run.race.events().iter().filter_map(|event| event.rumble(player)).reduce(f32::max);
    if let Some(strength) = strongest {
        rumble.write(Rumble { strength, millis: 20 + (strength * 90.0) as u16 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_thumbs_brake_only_after_a_while_and_never_in_a_drift() {
        let mut helm = Helm { steer: 0.5, ..default() };
        helm.hold(true, true, 0.1);
        let quick = helm.input(false);
        assert!(quick.item && quick.drift && !quick.brake && quick.throttle == 1.0);
        helm.hold(true, true, 0.4);
        assert!(helm.input(true).drift && !helm.input(true).brake);
        let slow = helm.input(false);
        assert!(slow.brake && !slow.drift && !slow.item && slow.throttle == 0.0);
        helm.hold(false, true, 0.1);
        assert!(!helm.input(false).brake);
    }

    #[test]
    fn harness_can_pick_a_race() {
        assert_eq!(asked_to_start("3,2"), Some(Choice { track: 3, class: 2 }));
        assert_eq!(asked_to_start("yes"), None);
    }

    #[test]
    fn player_is_always_in_the_race() {
        for track in 0..TrackId::ALL.len() {
            let run = Run::new(Choice { track, class: 2 }, 7);
            assert_eq!(run.race.boats()[run.player()].racer, PLAYER);
        }
    }
}
