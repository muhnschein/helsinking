// SPDX-License-Identifier: GPL-3.0-or-later
mod context;
mod cores;
#[cfg(feature = "device")]
mod device;
mod frame_log;
mod orientation;
mod present;
#[cfg(feature = "device")]
mod pulse;
mod record;
mod screen;
mod shell;
mod sound;
mod surface_extension;

use std::path::Path;
use std::time::{Duration, Instant};

use bevy::app::{AppExit, PluginsState};
use bevy::ecs::schedule::{Schedules, SingleThreadedExecutor};
use bevy::input::touch::{TouchInput, TouchPhase as BevyPhase};
use bevy::log::{DEFAULT_FILTER, LogPlugin};
use bevy::math::Vec3;
use bevy::prelude::*;
use bevy::render::error_handler::{ErrorType, RenderError, RenderErrorHandler, RenderErrorPolicy};
use bevy::render::{RenderApp, RenderPlugin};
use bevy::window::{PrimaryWindow, WindowOccluded, WindowResized, WindowResolution};

use context::Context;
use frame_log::Pace;
pub use orientation::Landscape;
use orientation::render_size;
use present::{Graphics, Panel, Shared, drop_with_context};
pub use record::keep_record;
use shell::{Shell, ShellState, TouchPhase};
pub use sound::{CHANNELS, RATE, Synth};

const HIDDEN_AFTER: Duration = Duration::from_millis(400);
const QUIET: &str = "wgpu_hal::gles=off";
const IN_FLIGHT: u64 = 1;
const FAULTS_TO_QUIT: u32 = 300;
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

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Racing(pub bool);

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
    active: Option<(bool, bool)>,
}

#[cfg(feature = "device")]
impl Hardware {
    fn start(qml: &Path, synth: Box<dyn Synth>) -> Self {
        let tilt = device::start(qml).inspect_err(|e| warn!("{e}")).ok();
        let player = sound::Player::start(synth).inspect_err(|e| warn!("{e}")).ok();
        Self { tilt, player, active: None }
    }

    fn set_active(&mut self, active: bool, awake: bool) {
        if self.active != Some((active, awake)) {
            if let Some(player) = &self.player {
                player.set_playing(active);
            }
            if device::set_active(active, awake) {
                self.active = Some((active, awake));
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

    fn set_active(&mut self, _: bool, _: bool) {}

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
        match cores::use_fast_cores() {
            Ok(cores) if cores.is_empty() => {}
            Ok(cores) => eprintln!("running on processor cores {cores:?}"),
            Err(error) => eprintln!("{error}"),
        }
        eprintln!("opening the window");
        let shell = Shell::open(title, app_id)?;
        eprintln!("starting graphics for {}", shell.state.panel);
        let shared = Shared::default();
        let graphics = Graphics::start(&shell, shared.clone())?;
        eprintln!("{} is ready, starting sensors and sound", graphics.gpu);
        let hardware = Hardware::start(&share.join("qml/device.qml"), synth);
        Ok(Self { shell, graphics, shared, hardware })
    }

    pub fn build(self, title: &str, plugins: impl FnOnce(&mut App)) -> App {
        let Self { shell, graphics, shared, hardware } = self;
        let gpu = graphics.gpu.clone();
        let context = graphics.context();
        let (creation, presenter) = graphics.split();
        let display = Display::default();
        let size = render_size(shell.state.panel, display.scale);
        let mut app = App::new();
        app.insert_resource(display)
            .init_resource::<Tilt>()
            .init_resource::<Haptics>()
            .init_resource::<Racing>()
            .add_plugins(
                DefaultPlugins
                    .set(WindowPlugin {
                        primary_window: Some(Window {
                            title: title.into(),
                            resolution: WindowResolution::new(size.x, size.y).with_scale_factor_override(1.0),
                            ..default()
                        }),
                        ..default()
                    })
                    .set(LogPlugin { filter: format!("{DEFAULT_FILTER},{QUIET}"), ..default() })
                    .set(RenderPlugin {
                        render_creation: creation,
                        synchronous_pipeline_compilation: true,
                        ..default()
                    }),
            );
        app.insert_resource(RenderErrorHandler(survive));
        info!("graphics: {gpu}, panel {}", shell.state.panel);
        presenter.install(&mut app);
        plugins(&mut app);
        app.init_resource::<Updated>().add_systems(Last, note_updated);
        app.set_runner(move |app| run(app, shell, shared, hardware, &context));
        app
    }
}

#[derive(Resource)]
struct Updated(Instant);

impl Default for Updated {
    fn default() -> Self {
        Self(Instant::now())
    }
}

fn note_updated(mut updated: ResMut<Updated>) {
    updated.0 = Instant::now();
}

#[derive(Resource, Default)]
struct Faults(u32);

fn survive(error: &RenderError, world: &mut World, _: &mut World) -> RenderErrorPolicy {
    let mut faults = world.get_resource_or_init::<Faults>();
    faults.0 += 1;
    let bearable = matches!(error.ty, ErrorType::Internal | ErrorType::Validation);
    if bearable && faults.0 < FAULTS_TO_QUIT {
        return RenderErrorPolicy::Ignore;
    }
    error!("graphics gave up after {} errors", faults.0);
    world.write_message(AppExit::error());
    RenderErrorPolicy::StopRendering
}

fn phase(phase: TouchPhase) -> BevyPhase {
    match phase {
        TouchPhase::Down => BevyPhase::Started,
        TouchPhase::Move => BevyPhase::Moved,
        TouchPhase::Up => BevyPhase::Ended,
        TouchPhase::Cancel => BevyPhase::Canceled,
    }
}

fn keep_schedules_on_their_thread(app: &mut App) {
    let render = app.get_sub_app_mut(RenderApp).map(|render| calm(render.world_mut()));
    debug!("schedules on one thread: {}, render {render:?}", calm(app.world_mut()));
}

fn calm(world: &mut World) -> usize {
    let Some(mut schedules) = world.get_resource_mut::<Schedules>() else {
        return 0;
    };
    schedules.iter_mut().map(|(_, schedule)| schedule.set_executor(SingleThreadedExecutor::new())).count()
}

fn run(mut app: App, mut shell: Shell, shared: Shared, mut hardware: Hardware, context: &Context) -> AppExit {
    while app.plugins_state() == PluginsState::Adding {
        bevy::tasks::tick_global_task_pools_on_main_thread();
    }
    app.finish();
    keep_schedules_on_their_thread(&mut app);
    app.cleanup();
    context.release();
    let exit = play(&mut app, &mut shell, &shared, &mut hardware);
    drop_with_context(app, context);
    exit
}

fn play(app: &mut App, shell: &mut Shell, shared: &Shared, hardware: &mut Hardware) -> AppExit {
    let mut windows = app.world_mut().query_filtered::<Entity, With<PrimaryWindow>>();
    let Ok(window) = windows.single(app.world()) else {
        return AppExit::error();
    };
    let mut visible = true;
    let mut side = None;
    let mut racing = Racing(false);
    let mut pace = Pace::from_env(["wait for screen", "update", "wait for render"]);
    loop {
        if let Err(error) = await_turn(shell, shared) {
            error!("{error}");
            return AppExit::error();
        }
        pace.step(0);
        let now = *app.world().resource::<Racing>();
        if now != racing {
            racing = now;
            shell.hold_edges(racing.0);
        }
        hardware.set_active(shell.state.visible, shell.state.visible && racing.0);
        let display = tilt(app, hardware.samples());
        if side != Some(display.side) {
            side = Some(display.side);
            shared.set_side(display.side);
            shell.announce(display.side);
        }
        feed(app, window, &mut shell.state, display);
        if shell.state.visible != visible {
            visible = shell.state.visible;
            app.world_mut().write_message(WindowOccluded { window, occluded: !visible });
        }
        if shell.state.closed {
            app.world_mut().write_message(AppExit::Success);
        }
        app.update();
        pace.until(1, app.world().resource::<Updated>().0);
        pace.step(2);
        pace.frame();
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
    while shell.state.visible
        && !shell.state.closed
        && shell.state.frames_shown + IN_FLIGHT < shared.presented()
    {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        shell.wait(left)?;
    }
    Ok(())
}

fn feed(app: &mut App, window: Entity, state: &mut ShellState, display: Display) {
    let panel = state.panel;
    let size = render_size(panel, display.scale);
    let touches = std::mem::take(&mut state.touches);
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
    use bevy::ecs::message::MessageCursor;
    use bevy::math::{UVec2, Vec2};

    use super::*;
    use crate::shell::Touch;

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

    fn errors_until_exit(ty: ErrorType) -> u32 {
        let mut world = World::new();
        world.init_resource::<Messages<AppExit>>();
        let error = RenderError { ty, description: String::new(), source: None };
        let mut errors = 0;
        while world.resource::<Messages<AppExit>>().is_empty() {
            survive(&error, &mut world, &mut World::new());
            errors += 1;
        }
        errors
    }

    #[test]
    fn refused_shader_is_survived_but_not_an_endless_run_of_errors() {
        assert_eq!(errors_until_exit(ErrorType::Internal), FAULTS_TO_QUIT);
        assert_eq!(errors_until_exit(ErrorType::Validation), FAULTS_TO_QUIT);
    }

    #[test]
    fn lost_device_and_exhausted_memory_end_the_game_at_once() {
        assert_eq!(errors_until_exit(ErrorType::DeviceLost), 1);
        assert_eq!(errors_until_exit(ErrorType::OutOfMemory), 1);
    }

    fn read<M: Message + Clone>(app: &App) -> Vec<M> {
        let messages = app.world().resource::<Messages<M>>();
        MessageCursor::default().read(messages).cloned().collect()
    }

    #[test]
    fn game_sees_landscape_window_and_touches() {
        let mut app = app(true);
        app.add_message::<WindowResized>().add_message::<TouchInput>();
        let window = app.world_mut().spawn(Window::default()).id();
        let corner = Vec2::new(0.0, 2400.0);
        let phases = [TouchPhase::Down, TouchPhase::Move, TouchPhase::Up, TouchPhase::Cancel];
        let touches = phases.map(|phase| Touch { finger: 7, phase, panel: corner }).to_vec();
        let mut state = ShellState::default();
        state.panel = UVec2::new(1080, 2400);
        state.touches = touches;
        let display = Display { scale: 0.5, side_locked: true, ..default() };
        feed(&mut app, window, &mut state, display);
        feed(&mut app, window, &mut state, display);

        let resized: Vec<_> = read::<WindowResized>(&app).iter().map(|r| (r.width, r.height)).collect();
        assert_eq!(resized, [(1200.0, 540.0)]);
        let seen = read::<TouchInput>(&app);
        let expected = [BevyPhase::Started, BevyPhase::Moved, BevyPhase::Ended, BevyPhase::Canceled];
        assert_eq!(seen.iter().map(|t| t.phase).collect::<Vec<_>>(), expected);
        let at = seen[0].position;
        assert_eq!(at, display.side.touch(corner, state.panel, Vec2::new(1200.0, 540.0)));
        assert!([0.0, 1200.0].contains(&at.x) && [0.0, 540.0].contains(&at.y));
    }
}
