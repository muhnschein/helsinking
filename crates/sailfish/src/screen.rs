// SPDX-License-Identifier: GPL-3.0-or-later
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel, sync_channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use bevy::math::UVec2;
use bevy::prelude::*;
use glow::HasContext;
use wayland_sys::egl::{wayland_egl_handle, wl_egl_window};

use crate::context::{Context, Screen};
use crate::frame_log::{FrameLog, Pace};
use crate::present::Shared;
use crate::shell::{FrameTicker, Shell, raw_pointer};

pub const LONGEST_WAIT: Duration = Duration::from_millis(100);

#[derive(Clone, Copy)]
pub struct Fence(glow::Fence);

unsafe impl Send for Fence {}
unsafe impl Sync for Fence {}

impl Fence {
    pub fn raise(gl: &glow::Context) -> Result<Self, String> {
        unsafe {
            let fence = gl.fence_sync(glow::SYNC_GPU_COMMANDS_COMPLETE, 0)?;
            gl.flush();
            Ok(Self(fence))
        }
    }

    pub fn pass(self, gl: &glow::Context) {
        unsafe {
            gl.wait_sync(self.0, 0, glow::TIMEOUT_IGNORED);
            gl.delete_sync(self.0);
        }
    }

    pub fn sit_out(self, gl: &glow::Context, longest: Duration) {
        let nanos = i32::try_from(longest.as_nanos()).unwrap_or(i32::MAX);
        unsafe {
            gl.client_wait_sync(self.0, glow::SYNC_FLUSH_COMMANDS_BIT, nanos);
            gl.delete_sync(self.0);
        }
    }
}

pub struct Shot {
    pub index: usize,
    pub frame: u64,
    pub texture: glow::Texture,
    pub drawn: Fence,
    pub panel: UVec2,
}

pub struct Returned {
    pub index: usize,
    pub copied: Option<Fence>,
}

pub struct ScreenThread {
    shots: Option<Sender<Shot>>,
    returned: Receiver<Returned>,
    thread: Option<JoinHandle<()>>,
}

struct Window(*mut wl_egl_window);

unsafe impl Send for Window {}

struct Projector {
    context: Arc<Context>,
    screen: Screen,
    window: Window,
    panel: UVec2,
    gl: glow::Context,
    linear: Option<glow::UniformLocation>,
    offset: Option<glow::UniformLocation>,
    ticker: FrameTicker,
    shared: Shared,
    log: FrameLog,
    asked: u64,
    pace: Pace<5>,
}

impl ScreenThread {
    pub fn start(context: Arc<Context>, shell: &Shell, shared: Shared) -> Result<Self, String> {
        let panel = shell.state.panel;
        let window = Window(unsafe {
            (wayland_egl_handle().wl_egl_window_create)(
                raw_pointer(shell.surface()).cast(),
                panel.x as i32,
                panel.y as i32,
            )
        });
        if window.0.is_null() {
            return Err("wl_egl_window_create failed".into());
        }
        let screen = context.screen(window.0.cast::<c_void>())?;
        let ticker = shell.ticker();
        let (shots, incoming) = channel::<Shot>();
        let (give_back, returned) = channel();
        let (report, ready) = sync_channel(1);
        let work = move || {
            let projector = Projector::new(context, screen, window, panel, ticker, shared);
            let mut projector = match projector {
                Ok(projector) => projector,
                Err(error) => {
                    let _ = report.send(Err(error));
                    return;
                }
            };
            let _ = report.send(Ok(()));
            while let Ok(shot) = incoming.recv() {
                let (index, frame) = (shot.index, shot.frame);
                let copied = projector.copy(shot).inspect_err(|e| error!("frame not copied: {e}")).ok();
                let ready = copied.is_some();
                if give_back.send(Returned { index, copied }).is_err() {
                    break;
                }
                if ready && let Err(error) = projector.show(frame) {
                    error!("frame not shown: {error}");
                }
                projector.shared.set_shown(frame);
            }
            projector.context.release();
        };
        let thread = thread::Builder::new()
            .name("screen".into())
            .spawn(work)
            .map_err(|e| format!("screen thread: {e}"))?;
        ready.recv().map_err(|e| format!("screen thread: {e}"))??;
        Ok(Self { shots: Some(shots), returned, thread: Some(thread) })
    }

    pub fn show(&self, shot: Shot) -> Result<(), String> {
        let shots = self.shots.as_ref().ok_or("screen thread is gone")?;
        shots.send(shot).map_err(|_| "screen thread is gone".into())
    }

    pub fn take_back(&self) -> Result<Returned, String> {
        self.returned.recv().map_err(|_| "screen thread is gone".into())
    }
}

impl Drop for ScreenThread {
    fn drop(&mut self) {
        drop(self.shots.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Projector {
    fn new(
        context: Arc<Context>,
        screen: Screen,
        window: Window,
        panel: UVec2,
        ticker: FrameTicker,
        shared: Shared,
    ) -> Result<Self, String> {
        context.bind_screen(&screen)?;
        let gl = unsafe { glow::Context::from_loader_function(|name| context.function(name)) };
        let program = link(&gl)?;
        let (linear, offset) = unsafe {
            let vertices = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vertices));
            let sampler = gl.create_sampler()?;
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.sampler_parameter_i32(sampler, name, value as i32);
            }
            gl.active_texture(glow::TEXTURE0);
            gl.bind_sampler(0, Some(sampler));
            gl.use_program(Some(program));
            (gl.get_uniform_location(program, "u_linear"), gl.get_uniform_location(program, "u_offset"))
        };
        Ok(Self {
            context,
            screen,
            window,
            panel,
            gl,
            linear,
            offset,
            ticker,
            shared,
            log: FrameLog::from_env(),
            asked: 0,
            pace: Pace::from_env([
                "wait for picture",
                "copy",
                "wait for graphics",
                "wait for screen",
                "show",
            ]),
        })
    }

    fn copy(&mut self, shot: Shot) -> Result<Fence, String> {
        self.pace.step(0);
        self.resize(shot.panel);
        shot.drawn.pass(&self.gl);
        self.draw(shot.texture);
        let copied = Fence::raise(&self.gl);
        self.pace.step(1);
        copied
    }

    fn show(&mut self, frame: u64) -> Result<(), String> {
        Fence::raise(&self.gl)?.sit_out(&self.gl, LONGEST_WAIT);
        self.pace.step(2);
        self.ticker.wait_for(self.asked, LONGEST_WAIT)?;
        self.pace.step(3);
        let started = Instant::now();
        self.ticker.request(frame);
        self.asked = frame;
        self.context.show(&self.screen)?;
        if frame == 1 {
            info!("first frame shown");
        }
        self.log.shown(started);
        self.pace.step(4);
        self.pace.frame();
        Ok(())
    }

    fn draw(&self, picture: glow::Texture) {
        let m = self.shared.side().uv_transform();
        let gl = &self.gl;
        unsafe {
            gl.viewport(0, 0, self.panel.x as i32, self.panel.y as i32);
            gl.uniform_4_f32(self.linear.as_ref(), m[0], m[1], m[3], m[4]);
            gl.uniform_2_f32(self.offset.as_ref(), m[2], m[5]);
            gl.bind_texture(glow::TEXTURE_2D, Some(picture));
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
        }
    }

    fn resize(&mut self, panel: UVec2) {
        if panel != self.panel {
            self.panel = panel;
            unsafe {
                (wayland_egl_handle().wl_egl_window_resize)(
                    self.window.0,
                    panel.x as i32,
                    panel.y as i32,
                    0,
                    0,
                );
            }
        }
    }
}

fn compile(gl: &glow::Context, kind: u32, source: &str) -> Result<glow::Shader, String> {
    unsafe {
        let shader = gl.create_shader(kind)?;
        gl.shader_source(shader, source);
        gl.compile_shader(shader);
        if gl.get_shader_compile_status(shader) { Ok(shader) } else { Err(gl.get_shader_info_log(shader)) }
    }
}

fn link(gl: &glow::Context) -> Result<glow::Program, String> {
    let vertex = compile(gl, glow::VERTEX_SHADER, include_str!("present.vert.glsl"))?;
    let fragment = compile(gl, glow::FRAGMENT_SHADER, include_str!("present.frag.glsl"))?;
    unsafe {
        let program = gl.create_program()?;
        gl.attach_shader(program, vertex);
        gl.attach_shader(program, fragment);
        gl.link_program(program);
        gl.delete_shader(vertex);
        gl.delete_shader(fragment);
        if gl.get_program_link_status(program) { Ok(program) } else { Err(gl.get_program_info_log(program)) }
    }
}
