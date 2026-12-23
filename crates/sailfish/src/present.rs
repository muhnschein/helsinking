// SPDX-License-Identifier: GPL-3.0-or-later
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::time::Instant;

use bevy::ecs::prelude::*;
use bevy::math::UVec2;
use bevy::prelude::*;
use bevy::render::render_resource::{Texture, TextureFormat};
use bevy::render::renderer::{RenderAdapter, RenderAdapterInfo, RenderDevice, RenderInstance, RenderQueue};
use bevy::render::settings::{RenderCreation, RenderResources};
use bevy::render::sync_world::RenderEntity;
use bevy::render::view::ExtractedWindow;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};
use bevy::window::{PrimaryWindow, RawHandleWrapper};
use glow::HasContext;
use khronos_egl as egl;
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, RawDisplayHandle, WaylandDisplayHandle,
};
use wayland_client::Connection;
use wayland_sys::egl::{wayland_egl_handle, wl_egl_window};
use wgpu::hal::api::Gles;
use wgpu::hal::gles::TextureInner;

use crate::frame_log::{FrameLog, Pace};
use crate::orientation::Landscape;
use crate::shell::{FrameTicker, Shell, raw_pointer};

pub const PICTURE_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

#[derive(Debug)]
struct WaylandDisplay(Connection);

impl HasDisplayHandle for WaylandDisplay {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        let pointer = NonNull::new(self.0.backend().display_ptr().cast()).ok_or(HandleError::Unavailable)?;
        let raw = RawDisplayHandle::Wayland(WaylandDisplayHandle::new(pointer));
        Ok(unsafe { DisplayHandle::borrow_raw(raw) })
    }
}

#[derive(Clone, Default)]
pub struct Shared(Arc<SharedState>);

#[derive(Default)]
struct SharedState {
    presented: AtomicU64,
    side: AtomicU8,
}

impl Shared {
    pub fn presented(&self) -> u64 {
        self.0.presented.load(Ordering::Acquire)
    }

    pub fn set_side(&self, side: Landscape) {
        self.0.side.store(u8::from(side == Landscape::TopRight), Ordering::Release);
    }

    fn side(&self) -> Landscape {
        if self.0.side.load(Ordering::Acquire) == 0 { Landscape::TopLeft } else { Landscape::TopRight }
    }
}

pub struct Graphics {
    pub creation: RenderCreation,
    pub gpu: String,
    presenter: Presenter,
}

#[derive(Resource)]
struct Presenter {
    window: *mut wl_egl_window,
    surface: egl::Surface,
    context: egl::Context,
    program: glow::Program,
    linear: Option<glow::UniformLocation>,
    offset: Option<glow::UniformLocation>,
    vertices: glow::VertexArray,
    panel: UVec2,
    ticker: FrameTicker,
    shared: Shared,
    picture: Option<Texture>,
    log: FrameLog,
    pace: Pace<3>,
}

unsafe impl Send for Presenter {}
unsafe impl Sync for Presenter {}

fn limits(adapter: &wgpu::Limits) -> wgpu::Limits {
    wgpu::Limits {
        max_texture_dimension_2d: adapter.max_texture_dimension_2d.min(4096),
        ..wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.clone())
    }
    .or_worse_values_from(adapter)
}

fn claim_display(connection: &Connection) -> Result<(), String> {
    let egl = unsafe { egl::DynamicInstance::<egl::EGL1_4>::load_required() }
        .map_err(|e| format!("unable to open libEGL: {e}"))?;
    let display = connection.backend().display_ptr().cast::<c_void>();
    unsafe { egl.get_display(display) }.map(|_| ()).ok_or_else(|| "EGL refuses the Wayland display".into())
}

impl Graphics {
    pub fn start(shell: &Shell, shared: Shared) -> Result<Self, String> {
        claim_display(shell.connection())?;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::GL,
            display: Some(Box::new(WaylandDisplay(shell.connection().clone()))),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter =
            bevy::tasks::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .map_err(|e| format!("no OpenGL ES 3 graphics: {e}"))?;
        let info = adapter.get_info();
        let wanted = wgpu::Features::TEXTURE_COMPRESSION_ETC2 | wgpu::Features::TEXTURE_COMPRESSION_ASTC;
        let (device, queue) = bevy::tasks::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("helsinking"),
            required_features: adapter.features() & wanted,
            required_limits: limits(&adapter.limits()),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|e| format!("graphics device: {e}"))?;
        let config = unsafe { instance.as_hal::<Gles>() }.ok_or("not an OpenGL ES instance")?.egl_config();
        let presenter = Presenter::new(&device, config, shell, shared)?;
        let gpu = format!("{} ({})", info.name, info.driver_info);
        let resources = RenderResources(
            device.into(),
            RenderQueue::new(queue),
            RenderAdapterInfo::new(info),
            RenderAdapter::new(adapter),
            RenderInstance::new(instance),
        );
        Ok(Self { creation: resources.into(), gpu, presenter })
    }

    pub fn install(presenter: PresenterSlot, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render_app.insert_resource(presenter.0).add_systems(ExtractSchedule, lend_window).add_systems(
            Render,
            (
                begin_picture.before(RenderSystems::ExtractCommands),
                prepare_picture.in_set(RenderSystems::CreateViews),
                present.after(RenderSystems::Render).before(RenderSystems::Cleanup),
            ),
        );
    }

    pub fn split(self) -> (RenderCreation, PresenterSlot) {
        (self.creation, PresenterSlot(self.presenter))
    }
}

pub struct PresenterSlot(Presenter);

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

impl Presenter {
    fn new(
        device: &wgpu::Device,
        config: egl::Config,
        shell: &Shell,
        shared: Shared,
    ) -> Result<Self, String> {
        let hal = unsafe { device.as_hal::<Gles>() }.ok_or("not an OpenGL ES device")?;
        let gl = hal.context().lock();
        let egl = hal.context().egl_instance().ok_or("no EGL")?;
        let display = *hal.context().raw_display().ok_or("no EGL display")?;
        let context = unsafe { egl::Context::from_ptr(hal.context().raw_context()) };
        let panel = shell.state.panel;
        let window = unsafe {
            (wayland_egl_handle().wl_egl_window_create)(
                raw_pointer(shell.surface()).cast(),
                panel.x as i32,
                panel.y as i32,
            )
        };
        if window.is_null() {
            return Err("wl_egl_window_create failed".into());
        }
        let surface = unsafe { egl.create_window_surface(display, config, window.cast::<c_void>(), None) }
            .map_err(|e| format!("EGL window surface: {e}"))?;
        egl.make_current(display, Some(surface), Some(surface), Some(context))
            .map_err(|e| format!("EGL make current: {e}"))?;
        if let Err(error) = egl.swap_interval(display, 0) {
            warn!("swap interval stays at the driver's: {error}");
        }
        let program = link(&gl)?;
        let (linear, offset, vertices) = unsafe {
            (
                gl.get_uniform_location(program, "u_linear"),
                gl.get_uniform_location(program, "u_offset"),
                gl.create_vertex_array()?,
            )
        };
        Ok(Self {
            window,
            surface,
            context,
            program,
            linear,
            offset,
            vertices,
            panel,
            ticker: shell.ticker(),
            shared,
            picture: None,
            log: FrameLog::from_env(),
            pace: Pace::from_env(["wait for game", "draw", "show"]),
        })
    }

    fn draw(&self, gl: &glow::Context, picture: glow::Texture) {
        let m = self.shared.side().uv_transform();
        unsafe {
            let vertices = gl.get_parameter_vertex_array(glow::VERTEX_ARRAY_BINDING);
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::STENCIL_TEST);
            gl.disable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
            gl.color_mask(true, true, true, true);
            gl.viewport(0, 0, self.panel.x as i32, self.panel.y as i32);
            gl.use_program(Some(self.program));
            gl.uniform_4_f32(self.linear.as_ref(), m[0], m[1], m[3], m[4]);
            gl.uniform_2_f32(self.offset.as_ref(), m[2], m[5]);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_sampler(0, None);
            gl.bind_texture(glow::TEXTURE_2D, Some(picture));
            for (name, value) in [
                (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
                (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
                (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
                (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
            ] {
                gl.tex_parameter_i32(glow::TEXTURE_2D, name, value as i32);
            }
            gl.bind_vertex_array(Some(self.vertices));
            let desktop = !gl.version().is_embedded;
            if desktop {
                gl.disable(glow::FRAMEBUFFER_SRGB);
            }
            gl.draw_arrays(glow::TRIANGLES, 0, 3);
            if desktop {
                gl.enable(glow::FRAMEBUFFER_SRGB);
            }
            gl.bind_vertex_array(vertices);
            gl.bind_texture(glow::TEXTURE_2D, None);
            gl.use_program(None);
        }
    }

    fn resize(&mut self, panel: UVec2) {
        if panel != self.panel {
            self.panel = panel;
            unsafe {
                (wayland_egl_handle().wl_egl_window_resize)(
                    self.window,
                    panel.x as i32,
                    panel.y as i32,
                    0,
                    0,
                );
            }
        }
    }
}

#[derive(Component, Clone, Copy)]
pub struct Panel(pub UVec2);

type OwnWindow = (With<PrimaryWindow>, Without<RawHandleWrapper>);

fn lend_window(
    mut commands: Commands,
    mut presenter: ResMut<Presenter>,
    windows: Extract<Query<(RenderEntity, &Window, &Panel), OwnWindow>>,
    mut lent: Query<&mut ExtractedWindow>,
) {
    for (entity, window, panel) in &windows {
        presenter.resize(panel.0);
        let size = window.physical_size().max(UVec2::ONE);
        if let Ok(mut extracted) = lent.get_mut(entity) {
            extracted.size_changed = size != UVec2::new(extracted.physical_width, extracted.physical_height);
            extracted.physical_width = size.x;
            extracted.physical_height = size.y;
            continue;
        }
        commands.entity(entity).insert((
            PrimaryWindow,
            ExtractedWindow {
                physical_width: size.x,
                physical_height: size.y,
                present_mode: window.present_mode,
                desired_maximum_frame_latency: None,
                swap_chain_texture_view: None,
                swap_chain_texture: None,
                swap_chain_texture_format: None,
                swap_chain_texture_view_format: None,
                size_changed: false,
                present_mode_changed: false,
                alpha_mode: window.composite_alpha_mode,
                needs_initial_present: false,
            },
        ));
    }
}

fn prepare_picture(
    mut presenter: ResMut<Presenter>,
    device: Res<RenderDevice>,
    mut lent: Query<&mut ExtractedWindow>,
) {
    for mut window in &mut lent {
        let size = UVec2::new(window.physical_width, window.physical_height);
        let fits = |t: &Texture| UVec2::new(t.width(), t.height()) == size;
        if window.swap_chain_texture_view.is_some() && presenter.picture.as_ref().is_some_and(fits) {
            continue;
        }
        let picture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("picture"),
            size: wgpu::Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICTURE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        window.swap_chain_texture_view = Some(picture.create_view(&Default::default()));
        window.swap_chain_texture_format = Some(PICTURE_FORMAT);
        window.swap_chain_texture_view_format = Some(PICTURE_FORMAT);
        presenter.picture = Some(picture);
    }
}

fn begin_picture(mut presenter: ResMut<Presenter>) {
    presenter.pace.step(0);
}

fn present(mut presenter: ResMut<Presenter>, device: Res<RenderDevice>) {
    presenter.pace.step(1);
    let Some(picture) = &presenter.picture else {
        return;
    };
    if let Err(error) = show(&presenter, device.wgpu_device(), picture) {
        error!("frame not shown: {error}");
    }
    presenter.pace.step(2);
    presenter.pace.frame();
}

fn show(presenter: &Presenter, device: &wgpu::Device, picture: &wgpu::Texture) -> Result<(), String> {
    let started = Instant::now();
    let hal = unsafe { device.as_hal::<Gles>() }.ok_or("not an OpenGL ES device")?;
    let texture = unsafe { picture.as_hal::<Gles>() }.ok_or("not an OpenGL ES texture")?;
    let TextureInner::Texture { raw, .. } = texture.inner else {
        return Err("picture is no texture".into());
    };
    let gl = hal.context().lock();
    let egl = hal.context().egl_instance().ok_or("no EGL")?;
    let display = *hal.context().raw_display().ok_or("no EGL display")?;
    let surface = Some(presenter.surface);
    egl.make_current(display, surface, surface, Some(presenter.context))
        .map_err(|e| format!("EGL make current: {e}"))?;
    presenter.draw(&gl, raw);
    let frame = presenter.shared.presented() + 1;
    presenter.ticker.request(frame);
    egl.swap_buffers(display, presenter.surface).map_err(|e| format!("EGL swap: {e}"))?;
    if frame == 1 {
        info!("first frame shown");
    }
    presenter.shared.0.presented.store(frame, Ordering::Release);
    presenter.log.shown(started);
    Ok(())
}
