use bevy::input::touch::Touches;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use helsinking_sim::tilt::TiltSteering;
use helsinking_sim::{Event, Input};

use crate::Saved;
use crate::flow::{Pause, Screen};
use crate::stage::{Helm, Stage, StageSystems};

const BRAKE_AFTER: f32 = 0.4;
const LEVELLING: f32 = 0.85;
const STEEPEST: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    pub up: Vec3,
    pub seconds: f64,
}

#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Pilot {
    pub readings: Vec<Reading>,
    pub foreground: bool,
}

impl Default for Pilot {
    fn default() -> Self {
        Self { readings: Vec::new(), foreground: true }
    }
}

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Rumble {
    pub strength: f32,
    pub millis: u16,
}

#[derive(Resource)]
pub struct Grip {
    steering: TiltSteering,
    level: f32,
    felt: bool,
}

impl Default for Grip {
    fn default() -> Self {
        Self { steering: TiltSteering::new(default()), level: 0.0, felt: false }
    }
}

pub fn level_angle(up: Vec3) -> f32 {
    let on_screen = Vec2::new(up.x, up.y).length();
    let upright = ((on_screen / up.length().max(1e-3) - 0.2) / 0.3).clamp(0.0, 1.0);
    (up.x.atan2(up.y) * LEVELLING).clamp(-STEEPEST, STEEPEST) * upright
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Thumbs {
    left: bool,
    right: bool,
    both_for: f32,
}

impl Thumbs {
    fn hold(&mut self, left: bool, right: bool, dt: f32) {
        self.left = left;
        self.right = right;
        self.both_for = if left && right { self.both_for + dt } else { 0.0 };
    }

    fn input(&self, steer: f32, drifting: bool, brake: bool) -> Input {
        let brake = brake || self.both_for >= BRAKE_AFTER && !drifting;
        Input {
            steer,
            throttle: if brake { 0.0 } else { 1.0 },
            brake,
            drift: self.right && !brake,
            item: self.left && !brake,
        }
    }
}

pub struct HelmPlugin;

impl Plugin for HelmPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Pilot>()
            .init_resource::<Grip>()
            .add_message::<Rumble>()
            .add_systems(PreUpdate, (feel, steer).chain().after(bevy::input::InputSystems))
            .add_systems(Update, react.after(StageSystems).run_if(in_state(Screen::Race)));
    }
}

fn feel(
    mut pilot: ResMut<Pilot>,
    mut grip: ResMut<Grip>,
    saved: Res<Saved>,
    stage: Option<ResMut<Stage>>,
    time: Res<Time>,
) {
    if saved.is_changed() {
        grip.steering.settings = saved.0.tilt;
    }
    if pilot.readings.is_empty() {
        return;
    }
    let mut wanted = grip.level;
    for reading in std::mem::take(&mut pilot.readings) {
        grip.steering.update(reading.up, reading.seconds);
        wanted = level_angle(reading.up);
    }
    grip.felt = true;
    grip.level += (wanted - grip.level) * (1.0 - (-12.0 * time.delta_secs()).exp());
    if let Some(mut stage) = stage {
        stage.tilt = grip.level;
    }
}

#[expect(clippy::too_many_arguments, reason = "Bevy systems take what they touch as arguments")]
fn steer(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    touches: Option<Res<Touches>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    grip: Res<Grip>,
    screen: Res<State<Screen>>,
    stage: Option<Res<Stage>>,
    mut thumbs: Local<Thumbs>,
    mut helm: ResMut<Helm>,
) {
    if *screen.get() != Screen::Race {
        *thumbs = Thumbs::default();
        helm.0 = Input::default();
        return;
    }
    let (mut left, mut right) = (keys.pressed(KeyCode::KeyE), keys.pressed(KeyCode::Space));
    if let (Some(touches), Some(window)) = (touches, window) {
        let middle = window.width() / 2.0;
        for touch in touches.iter().chain(touches.iter_just_pressed()) {
            if touch.start_position().x < middle {
                left = true;
            } else {
                right = true;
            }
        }
    }
    thumbs.hold(left, right, time.delta_secs());
    let way = |a: KeyCode, b: KeyCode| f32::from(u8::from(keys.pressed(a) || keys.pressed(b)));
    let keyed = way(KeyCode::ArrowRight, KeyCode::KeyD) - way(KeyCode::ArrowLeft, KeyCode::KeyA);
    let steer = if keyed == 0.0 && grip.felt { grip.steering.steer() } else { keyed };
    let drifting = stage
        .and_then(|stage| stage.race.player.map(|player| stage.race.boats()[player].drift.is_some()))
        .unwrap_or(false);
    helm.0 = thumbs.input(steer, drifting, keys.pressed(KeyCode::ArrowDown));
}

fn react(stage: Res<Stage>, pause: Res<Pause>, mut grip: ResMut<Grip>, mut rumble: MessageWriter<Rumble>) {
    let Some(player) = stage.race.player else { return };
    if pause.0 {
        return;
    }
    if stage.news.contains(&Event::Countdown(1)) {
        grip.steering.calibrate();
    }
    if let Some(strength) = stage.news.iter().filter_map(|event| event.rumble(player)).reduce(f32::max) {
        rumble.write(Rumble { strength, millis: 20 + (strength * 90.0) as u16 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_thumbs_brake_only_after_a_while_and_never_in_a_drift() {
        let mut thumbs = Thumbs::default();
        thumbs.hold(true, true, 0.1);
        let quick = thumbs.input(0.5, false, false);
        assert!(quick.item && quick.drift && !quick.brake && quick.throttle == 1.0);
        thumbs.hold(true, true, 0.4);
        assert!(thumbs.input(0.5, true, false).drift);
        let slow = thumbs.input(0.5, false, false);
        assert!(slow.brake && !slow.drift && !slow.item && slow.throttle == 0.0);
        thumbs.hold(false, true, 0.1);
        assert!(!thumbs.input(0.5, false, false).brake);
    }

    #[test]
    fn horizon_leans_against_the_phone_and_rests_when_the_phone_lies_flat() {
        let turned_right = Vec3::new(-0.3, 0.7, 0.6) * 9.8;
        assert!(level_angle(turned_right) < -0.2);
        assert_eq!(level_angle(Vec3::new(0.0, 7.0, 7.0)), 0.0);
        assert_eq!(level_angle(Vec3::new(-0.5, 0.2, 9.8)), 0.0);
    }
}
