// SPDX-License-Identifier: GPL-3.0-or-later
#[cfg(feature = "device")]
mod device;
mod orientation;
mod present;
#[cfg(feature = "device")]
mod pulse;
mod shell;
mod sound;
mod surface_extension;

use std::path::Path;
use std::time::{Duration, Instant};

use bevy::app::{AppExit, PluginsState};
use bevy::input::touch::{TouchInput, TouchPhase as BevyPhase};
use bevy::math::Vec3;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::window::{PrimaryWindow, WindowOccluded, WindowResized, WindowResolution};

pub use orientation::Landscape;
use orientation::render_size;
use present::{Graphics, Panel, Shared};
use shell::{Shell, TouchPhase};
pub use sound::{CHANNELS, RATE, Synth};

const HIDDEN_AFTER: Duration = Duration::from_millis(400);
const HIDDEN_POLL: Duration = Duration::from_secs(3600);

#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub scale: f32,
    pub side: Landscape,
    pub side_locked: bool,
}

impl Default for Display {
    fn default() -> Self {
        Self { scale: 0.75, side: Landscape::default(), side_locked: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltSample {
    pub screen: Vec3,
    pub at: Duration,
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Tilt {
    pub samples: Vec<TiltSample>,
}

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Haptics;

impl Haptics {
    #[cfg_attr(not(feature = "device"), allow(unused_variables))]
    pub fn buzz(&self, strength: f32, millis: u16) {
        #[cfg(feature = "device")]
        device::buzz(strength, millis);
    }
}

#[derive(Default)]
struct Hardware {
    #[cfg(feature = "device")]
    tilt: Option<std::sync::mpsc::Receiver<(Vec3, u64)>>,
    #[cfg(feature = "device")]
    player: Option<sound::Player>,
    #[cfg(feature = "device")]
    active: Option<bool>,
}

#[cfg(feature = "device")]
impl Hardware {
    fn start(qml: &Path, synth: Box<dyn Synth>) -> Self {
        let tilt = device::start(qml).inspect_err(|e| warn!("{e}")).ok();
        let player = sound::Player::start(synth).inspect_err(|e| warn!("{e}")).ok();
        Self { tilt, player, active: None }
    }

    fn set_active(&mut self, active: bool) {
        if self.active != Some(active) {
            if let Some(player) = &self.player {
                player.set_playing(active);
            }
            if device::set_active(active) {
                self.active = Some(active);
            }
        }
    }

    fn samples(&self) -> Vec<(Vec3, u64)> {
        self.tilt.iter().flat_map(|receiver| receiver.try_iter()).collect()
    }
}

#[cfg(not(feature = "device"))]
impl Hardware {
    fn start(_: &Path, _: Box<dyn Synth>) -> Self {
        Self::default()
    }

    fn set_active(&mut self, _: bool) {}

    fn samples(&self) -> Vec<(Vec3, u64)> {
        Vec::new()
    }
}

pub struct Phone {
    shell: Shell,
    graphics: Graphics,
    shared: Shared,
    hardware: Hardware,
}

impl Phone {
    pub fn open(title: &str, app_id: &str, share: &Path, synth: Box<dyn Synth>) -> Result<Self, String> {
        let shell = Shell::open(title, app_id)?;
        let shared = Shared::default();
        let graphics = Graphics::start(&shell, shared.clone())?;
        let hardware = Hardware::start(&share.join("qml/device.qml"), synth);
        Ok(Self { shell, graphics, shared, hardware })
    }

    pub fn build(self, title: &str, plugins: impl FnOnce(&mut App)) -> App {
        let Self { shell, graphics, shared, hardware } = self;
        let gpu = graphics.gpu.clone();
        let (creation, presenter) = graphics.split();
        let display = Display::default();
        let size = render_size(shell.state.panel, display.scale);
        let mut app = App::new();
        app.insert_resource(display).init_resource::<Tilt>().init_resource::<Haptics>().add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: title.into(),
                        resolution: WindowResolution::new(size.x, size.y).with_scale_factor_override(1.0),
                        ..default()
                    }),
                    ..default()
                })
                .set(RenderPlugin { render_creation: creation, ..default() }),
        );
        info!("graphics: {gpu}, panel {}", shell.state.panel);
        Graphics::install(presenter, &mut app);
        plugins(&mut app);
        app.set_runner(move |app| run(app, shell, shared, hardware));
        app
    }
}

fn phase(phase: TouchPhase) -> BevyPhase {
    match phase {
        TouchPhase::Down => BevyPhase::Started,
        TouchPhase::Move => BevyPhase::Moved,
        TouchPhase::Up => BevyPhase::Ended,
        TouchPhase::Cancel => BevyPhase::Canceled,
    }
}

fn run(mut app: App, mut shell: Shell, shared: Shared, mut hardware: Hardware) -> AppExit {
    while app.plugins_state() == PluginsState::Adding {
        bevy::tasks::tick_global_task_pools_on_main_thread();
    }
    app.finish();
    app.cleanup();
    let mut windows = app.world_mut().query_filtered::<Entity, With<PrimaryWindow>>();
    let Ok(window) = windows.single(app.world()) else {
        return AppExit::error();
    };
    let mut visible = true;
    let mut side = None;
    loop {
        if let Err(error) = await_turn(&mut shell, &shared) {
            error!("{error}");
            return AppExit::error();
        }
        hardware.set_active(shell.state.visible);
        let display = tilt(&mut app, hardware.samples());
        if side != Some(display.side) {
            side = Some(display.side);
            shared.set_side(display.side);
            shell.announce(display.side);
        }
        feed(&mut app, window, &mut shell, display);
        if shell.state.visible != visible {
            visible = shell.state.visible;
            app.world_mut().write_message(WindowOccluded { window, occluded: !visible });
        }
        if shell.state.closed {
            app.world_mut().write_message(AppExit::Success);
        }
        app.update();
        if let Some(exit) = app.should_exit() {
            return exit;
        }
        if !visible {
            while !shell.state.visible && !shell.state.closed {
                if let Err(error) = shell.wait(HIDDEN_POLL) {
                    error!("{error}");
                    return AppExit::error();
                }
            }
        }
    }
}

fn tilt(app: &mut App, raw: Vec<(Vec3, u64)>) -> Display {
    let world = app.world_mut();
    let mut display = *world.resource::<Display>();
    let mut samples = Vec::with_capacity(raw.len());
    for (device, micros) in raw {
        if !display.side_locked {
            display.side = display.side.from_device(device);
        }
        samples
            .push(TiltSample { screen: display.side.to_screen(device), at: Duration::from_micros(micros) });
    }
    world.resource_mut::<Display>().set_if_neq(display);
    world.resource_mut::<Tilt>().samples = samples;
    display
}

fn await_turn(shell: &mut Shell, shared: &Shared) -> Result<(), String> {
    let deadline = Instant::now() + HIDDEN_AFTER;
    shell.wait(Duration::ZERO)?;
    while shell.state.visible && !shell.state.closed && shell.state.frames_shown < shared.presented() {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        shell.wait(left)?;
    }
    Ok(())
}

fn feed(app: &mut App, window: Entity, shell: &mut Shell, display: Display) {
    let panel = shell.state.panel;
    let size = render_size(panel, display.scale);
    let touches = std::mem::take(&mut shell.state.touches);
    let world = app.world_mut();
    if world.get::<Panel>(window).map(|p| p.0) != Some(panel) {
        world.entity_mut(window).insert(Panel(panel));
    }
    let resized = world
        .get_mut::<Window>(window)
        .filter(|w| w.physical_size() != size)
        .map(|mut w| w.resolution.set_physical_resolution(size.x, size.y));
    if resized.is_some() {
        world.write_message(WindowResized { window, width: size.x as f32, height: size.y as f32 });
    }
    for touch in touches {
        world.write_message(TouchInput {
            phase: phase(touch.phase),
            position: display.side.touch(touch.panel, panel, size.as_vec2()),
            window,
            force: None,
            id: u64::from(touch.finger.unsigned_abs()),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(side_locked: bool) -> App {
        let mut app = App::new();
        app.insert_resource(Display { side_locked, ..default() }).init_resource::<Tilt>();
        app
    }

    #[test]
    fn turning_the_phone_over_keeps_up_pointing_up() {
        let mut app = app(false);
        let display =
            tilt(&mut app, vec![(Vec3::new(9.8, 0.0, 0.0), 1_000), (Vec3::new(-9.8, 0.0, 0.0), 2_000)]);
        assert_eq!(display.side, Landscape::TopRight);
        let samples = &app.world().resource::<Tilt>().samples;
        assert!(samples.iter().all(|s| s.screen.abs_diff_eq(Vec3::new(0.0, 9.8, 0.0), 1e-5)));
        assert_eq!(samples[1].at, Duration::from_millis(2));
    }

    #[test]
    fn locked_side_survives_a_flip_and_old_samples_go() {
        let mut app = app(true);
        tilt(&mut app, vec![(Vec3::X, 1)]);
        let display = tilt(&mut app, vec![(-Vec3::X, 2)]);
        assert_eq!(display.side, Landscape::TopLeft);
        assert_eq!(app.world().resource::<Tilt>().samples.len(), 1);
        tilt(&mut app, Vec::new());
        assert!(app.world().resource::<Tilt>().samples.is_empty());
    }
}
