// SPDX-License-Identifier: GPL-3.0-or-later
use std::io;
use std::os::fd::{AsFd, AsRawFd};
use std::time::{Duration, Instant};

use bevy::math::{UVec2, Vec2};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
    wl_callback, wl_compositor, wl_keyboard, wl_output, wl_registry, wl_seat, wl_shell, wl_shell_surface,
    wl_surface, wl_touch,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

use crate::orientation::Landscape;
use crate::surface_extension::{qt_extended_surface, qt_surface_extension};

const FIRST_CONFIGURE: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub finger: i32,
    pub phase: TouchPhase,
    pub panel: Vec2,
}

#[derive(Debug, Default)]
pub struct ShellState {
    pub panel: UVec2,
    pub touches: Vec<Touch>,
    visible: bool,
    focused: Option<bool>,
    pub closed: bool,
    configured: bool,
    tells_visibility: bool,
    fingers: Vec<(i32, Vec2)>,
    pending: UVec2,
}

impl ShellState {
    fn resize(&mut self, width: i32, height: i32) {
        if let (Ok(width), Ok(height)) = (u32::try_from(width), u32::try_from(height))
            && width > 0
            && height > 0
        {
            self.panel = UVec2::new(width, height);
        }
    }

    fn finger_down(&mut self, finger: i32, panel: Vec2) {
        self.fingers.retain(|(id, _)| *id != finger);
        self.fingers.push((finger, panel));
        self.push(finger, TouchPhase::Down, panel);
    }

    fn finger_move(&mut self, finger: i32, panel: Vec2) {
        if let Some(entry) = self.fingers.iter_mut().find(|(id, _)| *id == finger) {
            entry.1 = panel;
            self.push(finger, TouchPhase::Move, panel);
        }
    }

    fn finger_up(&mut self, finger: i32) {
        if let Some(index) = self.fingers.iter().position(|(id, _)| *id == finger) {
            let (_, panel) = self.fingers.swap_remove(index);
            self.push(finger, TouchPhase::Up, panel);
        }
    }

    fn cancel_fingers(&mut self) {
        for (finger, panel) in std::mem::take(&mut self.fingers) {
            self.push(finger, TouchPhase::Cancel, panel);
        }
    }

    fn push(&mut self, finger: i32, phase: TouchPhase, panel: Vec2) {
        self.touches.push(Touch { finger, phase, panel });
    }

    pub fn in_front(&self) -> bool {
        self.visible && self.focused.unwrap_or(true)
    }

    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.let_go_in_background();
    }

    fn set_focused(&mut self, focused: bool) {
        self.focused = Some(focused);
        self.let_go_in_background();
    }

    fn let_go_in_background(&mut self) {
        if !self.in_front() {
            self.cancel_fingers();
        }
    }
}

pub struct FrameTicker {
    connection: Connection,
    queue: EventQueue<Ticks>,
    surface: wl_surface::WlSurface,
    ticks: Ticks,
}

#[derive(Default)]
struct Ticks {
    last: u64,
}

struct FrameNumber(u64);

impl FrameTicker {
    pub fn request(&self, frame: u64) {
        self.surface.frame(&self.queue.handle(), FrameNumber(frame));
    }

    pub fn wait_for(&mut self, frame: u64, longest: Duration) -> Result<(), String> {
        let deadline = Instant::now() + longest;
        while self.ticks.last < frame {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            pump(&self.connection, &mut self.queue, &mut self.ticks, left)?;
        }
        Ok(())
    }
}

fn pump<S>(
    connection: &Connection,
    queue: &mut EventQueue<S>,
    state: &mut S,
    longest: Duration,
) -> Result<(), String> {
    let lost = |e: &dyn std::fmt::Display| format!("Wayland connection lost: {e}");
    if queue.dispatch_pending(state).map_err(|e| lost(&e))? > 0 {
        return Ok(());
    }
    queue.flush().map_err(|e| lost(&e))?;
    if let Some(guard) = queue.prepare_read() {
        let mut poll = libc::pollfd { fd: connection.as_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let millis = i32::try_from(longest.as_micros().div_ceil(1000)).unwrap_or(i32::MAX);
        let ready = unsafe { libc::poll(&mut poll, 1, millis) };
        if ready < 0 {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::Interrupted {
                return Err(lost(&error));
            }
        } else if ready > 0 {
            guard.read().map_err(|e| lost(&e))?;
        }
    }
    queue.dispatch_pending(state).map(|_| ()).map_err(|e| lost(&e))
}

pub struct Shell {
    connection: Connection,
    queue: EventQueue<ShellState>,
    surface: wl_surface::WlSurface,
    sailfish: Option<qt_extended_surface::QtExtendedSurface>,
    pub state: ShellState,
}

impl Shell {
    pub fn open(title: &str, app_id: &str) -> Result<Self, String> {
        let connection = Connection::connect_to_env().map_err(|e| format!("no Wayland compositor: {e}"))?;
        let (globals, queue) =
            registry_queue_init::<ShellState>(&connection).map_err(|e| format!("Wayland registry: {e}"))?;
        let handle = queue.handle();
        let compositor: wl_compositor::WlCompositor =
            globals.bind(&handle, 1..=4, ()).map_err(|e| format!("wl_compositor: {e}"))?;
        let _output: Option<wl_output::WlOutput> = globals.bind(&handle, 1..=2, ()).ok();
        let _seat: Option<wl_seat::WlSeat> = globals.bind(&handle, 1..=5, ()).ok();
        let extension: Option<qt_surface_extension::QtSurfaceExtension> =
            globals.bind(&handle, 1..=1, ()).ok();
        let surface = compositor.create_surface(&handle, ());
        let sailfish = extension.map(|e| e.get_extended_surface(&surface, &handle, ()));
        let needs_configure = if let Ok(shell) = globals.bind::<wl_shell::WlShell, _, _>(&handle, 1..=1, ()) {
            let window = shell.get_shell_surface(&surface, &handle, ());
            window.set_title(title.into());
            window.set_class(app_id.into());
            window.set_fullscreen(wl_shell_surface::FullscreenMethod::Default, 0, None);
            false
        } else {
            let shell: xdg_wm_base::XdgWmBase = globals
                .bind(&handle, 1..=2, ())
                .map_err(|e| format!("neither wl_shell nor xdg_wm_base: {e}"))?;
            let window = shell.get_xdg_surface(&surface, &handle, ());
            let toplevel = window.get_toplevel(&handle, ());
            toplevel.set_title(title.into());
            toplevel.set_app_id(app_id.into());
            toplevel.set_fullscreen(None);
            surface.commit();
            true
        };
        let state = ShellState { visible: true, tells_visibility: sailfish.is_some(), ..Default::default() };
        let mut shell = Self { connection, queue, surface, sailfish, state };
        shell.queue.roundtrip(&mut shell.state).map_err(|e| format!("Wayland: {e}"))?;
        let deadline = Instant::now() + FIRST_CONFIGURE;
        while needs_configure && !shell.state.configured {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("compositor never configured the window".into());
            }
            shell.wait(left)?;
        }
        if shell.state.panel == UVec2::ZERO {
            return Err("compositor announced no screen size".into());
        }
        Ok(shell)
    }

    pub fn wait(&mut self, longest: Duration) -> Result<(), String> {
        pump(&self.connection, &mut self.queue, &mut self.state, longest)
    }

    pub fn ticker(&self) -> FrameTicker {
        FrameTicker {
            connection: self.connection.clone(),
            queue: self.connection.new_event_queue(),
            surface: self.surface.clone(),
            ticks: Ticks::default(),
        }
    }

    pub fn connection(&self) -> &Connection {
        &self.connection
    }

    pub fn surface(&self) -> &wl_surface::WlSurface {
        &self.surface
    }

    pub fn hold_edges(&self, held: bool) {
        if let Some(extended) = &self.sailfish {
            let flags =
                if held { qt_extended_surface::Windowflag::OverridesSystemGestures as i32 } else { 0 };
            extended.set_window_flags(flags);
        }
    }

    pub fn announce(&self, side: Landscape) {
        if let Some(extended) = &self.sailfish {
            let (orientation, transform) = match side {
                Landscape::TopLeft => {
                    (qt_extended_surface::Orientation::LandscapeOrientation, wl_output::Transform::_270)
                }
                Landscape::TopRight => (
                    qt_extended_surface::Orientation::InvertedLandscapeOrientation,
                    wl_output::Transform::_90,
                ),
            };
            extended.set_content_orientation_mask(orientation as i32);
            self.surface.set_buffer_transform(transform);
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for ShellState {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_output::WlOutput, ()> for ShellState {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Mode { flags: WEnum::Value(flags), width, height, refresh } = event
            && flags.contains(wl_output::Mode::Current)
        {
            bevy::log::info!("screen mode {width}x{height}, {refresh} mHz");
            if !state.configured {
                state.resize(width, height);
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for ShellState {
    fn event(
        _: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        queue: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities { capabilities: WEnum::Value(capabilities) } = event {
            if capabilities.contains(wl_seat::Capability::Touch) {
                seat.get_touch(queue, ());
            }
            if capabilities.contains(wl_seat::Capability::Keyboard) {
                seat.get_keyboard(queue, ());
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for ShellState {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter { .. } => state.set_focused(true),
            wl_keyboard::Event::Leave { .. } => state.set_focused(false),
            _ => {}
        }
    }
}

impl Dispatch<wl_touch::WlTouch, ()> for ShellState {
    fn event(
        state: &mut Self,
        _: &wl_touch::WlTouch,
        event: wl_touch::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_touch::Event::Down { id, x, y, .. } => state.finger_down(id, Vec2::new(x as f32, y as f32)),
            wl_touch::Event::Motion { id, x, y, .. } => state.finger_move(id, Vec2::new(x as f32, y as f32)),
            wl_touch::Event::Up { id, .. } => state.finger_up(id),
            wl_touch::Event::Cancel => state.cancel_fingers(),
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, FrameNumber> for Ticks {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        frame: &FrameNumber,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.last = state.last.max(frame.0);
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for ShellState {
    fn event(
        _: &mut Self,
        shell: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            shell.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for ShellState {
    fn event(
        state: &mut Self,
        window: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            window.ack_configure(serial);
            if state.pending != UVec2::ZERO {
                state.panel = state.pending;
            }
            state.configured = true;
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for ShellState {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, states } => {
                state.pending = UVec2::new(width.max(0) as u32, height.max(0) as u32);
                let activated = (xdg_toplevel::State::Activated as u32).to_ne_bytes();
                if state.tells_visibility {
                    state.set_visible(states.as_chunks::<4>().0.contains(&activated));
                }
            }
            xdg_toplevel::Event::Close => state.closed = true,
            _ => {}
        }
    }
}

impl Dispatch<wl_shell_surface::WlShellSurface, ()> for ShellState {
    fn event(
        state: &mut Self,
        window: &wl_shell_surface::WlShellSurface,
        event: wl_shell_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_shell_surface::Event::Ping { serial } => window.pong(serial),
            wl_shell_surface::Event::Configure { width, height, .. } => {
                state.resize(width, height);
                state.configured = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<qt_extended_surface::QtExtendedSurface, ()> for ShellState {
    fn event(
        state: &mut Self,
        _: &qt_extended_surface::QtExtendedSurface,
        event: qt_extended_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            qt_extended_surface::Event::OnscreenVisibility { visible } => state.set_visible(visible != 0),
            qt_extended_surface::Event::Close => state.closed = true,
            _ => {}
        }
    }
}

delegate_noop!(ShellState: ignore wl_compositor::WlCompositor);
delegate_noop!(ShellState: ignore wl_surface::WlSurface);
delegate_noop!(ShellState: ignore wl_shell::WlShell);
delegate_noop!(ShellState: ignore qt_surface_extension::QtSurfaceExtension);

pub fn raw_pointer(proxy: &impl Proxy) -> *mut std::ffi::c_void {
    proxy.id().as_ptr().cast()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn phases(state: &ShellState) -> Vec<(i32, TouchPhase)> {
        state.touches.iter().map(|t| (t.finger, t.phase)).collect()
    }

    #[test]
    fn lifted_finger_reports_where_it_last_was() {
        let mut state = ShellState::default();
        state.finger_down(3, Vec2::new(1.0, 2.0));
        state.finger_move(3, Vec2::new(5.0, 6.0));
        state.finger_up(3);
        assert_eq!(phases(&state), [(3, TouchPhase::Down), (3, TouchPhase::Move), (3, TouchPhase::Up)]);
        assert_eq!(state.touches[2].panel, Vec2::new(5.0, 6.0));
    }

    #[test]
    fn going_to_background_lets_every_finger_go_once() {
        let mut state = ShellState { visible: true, ..Default::default() };
        state.finger_down(0, Vec2::ZERO);
        state.finger_down(1, Vec2::ONE);
        state.touches.clear();
        state.set_visible(false);
        assert_eq!(phases(&state), [(0, TouchPhase::Cancel), (1, TouchPhase::Cancel)]);
        assert!(!state.in_front());
        state.touches.clear();
        state.finger_up(0);
        state.finger_move(1, Vec2::ZERO);
        assert!(state.touches.is_empty());
    }

    #[test]
    fn cover_on_the_home_screen_is_not_in_front_though_it_is_visible() {
        let mut state = ShellState { visible: true, ..Default::default() };
        assert!(state.in_front());
        state.set_focused(true);
        state.finger_down(0, Vec2::ZERO);
        state.set_focused(false);
        assert!(state.visible && !state.in_front());
        assert_eq!(phases(&state), [(0, TouchPhase::Down), (0, TouchPhase::Cancel)]);
        state.set_focused(true);
        assert!(state.in_front());
        state.set_visible(false);
        assert!(!state.in_front());
    }

    #[test]
    fn empty_configure_keeps_known_size() {
        let mut state = ShellState { panel: UVec2::new(1080, 2400), ..Default::default() };
        state.resize(0, 0);
        state.resize(-1, 5);
        assert_eq!(state.panel, UVec2::new(1080, 2400));
        state.resize(720, 1600);
        assert_eq!(state.panel, UVec2::new(720, 1600));
    }
}
