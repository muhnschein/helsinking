// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bevy::app::SubApp;
use bevy::ecs::prelude::*;
use bevy::ecs::schedule::ScheduleLabel;
use bevy::math::UVec2;
use bevy::prelude::*;
use bevy::render::pipelined_rendering::RenderAppChannels;
use bevy::render::render_resource::{Texture, TextureFormat};
use bevy::render::renderer::{RenderAdapter, RenderAdapterInfo, RenderDevice, RenderInstance, RenderQueue};
use bevy::render::settings::{RenderCreation, RenderResources};
use bevy::render::sync_world::RenderEntity;
use bevy::render::view::ExtractedWindow;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};
use bevy::window::{PrimaryWindow, RawHandleWrapper};
use wgpu::hal::api::Gles;
use wgpu::hal::gles;
use wgpu::hal::gles::TextureInner;

use crate::context::Context;
use crate::frame_log::Pace;
use crate::orientation::Landscape;
use crate::screen::{Fence, ScreenThread, Shot};
use crate::shell::Shell;

pub const PICTURE_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;
const PICTURES: usize = 2;

#[derive(Clone, Default)]
pub struct Shared(Arc<SharedState>);

#[derive(Default)]
struct SharedState {
    frames: Mutex<Frames>,
    shown: Condvar,
    side: AtomicU8,
}

#[derive(Default)]
struct Frames {
    drawing: bool,
    handed: u64,
    shown: u64,
}

impl Frames {
    fn on_the_way(&self) -> u64 {
        self.handed - self.shown + u64::from(self.drawing)
    }
}

impl Shared {
    fn frames(&self) -> MutexGuard<'_, Frames> {
        self.0.frames.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set_drawing(&self, drawing: bool) {
        self.frames().drawing = drawing;
        self.0.shown.notify_all();
    }

    fn hand_over(&self) -> u64 {
        let mut frames = self.frames();
        frames.handed += 1;
        frames.handed
    }

    pub fn set_shown(&self, frame: u64) {
        self.frames().shown = frame;
        self.0.shown.notify_all();
    }

    pub fn wait_for_screen(&self, most_on_the_way: u64, longest: Duration) {
        let behind = |frames: &mut Frames| frames.on_the_way() > most_on_the_way;
        drop(self.0.shown.wait_timeout_while(self.frames(), longest, behind));
    }

    pub fn set_side(&self, side: Landscape) {
        self.0.side.store(u8::from(side == Landscape::TopRight), Ordering::Release);
    }

    pub fn side(&self) -> Landscape {
        if self.0.side.load(Ordering::Acquire) == 0 { Landscape::TopLeft } else { Landscape::TopRight }
    }
}

pub struct Graphics {
    pub gpu: String,
    creation: RenderCreation,
    presenter: Presenter,
    context: Arc<Context>,
}

#[derive(Default)]
struct Picture {
    texture: Option<Texture>,
    copied: Option<Fence>,
}

#[derive(Resource)]
struct Presenter {
    screen: ScreenThread,
    shared: Shared,
    pictures: [Picture; PICTURES],
    fresh: Vec<usize>,
    current: Option<usize>,
    panel: UVec2,
    pace: Pace<3>,
}

unsafe impl Sync for Presenter {}

fn limits(adapter: &wgpu::Limits) -> wgpu::Limits {
    wgpu::Limits {
        max_texture_dimension_2d: adapter.max_texture_dimension_2d.min(4096),
        ..wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.clone())
    }
    .or_worse_values_from(adapter)
}

impl Graphics {
    pub fn start(shell: &Shell, shared: Shared) -> Result<Self, String> {
        let context = Arc::new(Context::new(shell.connection())?);
        let exposed =
            unsafe { gles::Adapter::new_external(|name| context.function(name), Default::default()) }
                .ok_or("no OpenGL ES 3 graphics")?;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::empty(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = unsafe { instance.create_adapter_from_hal::<Gles>(exposed) };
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
        let presenter = Presenter {
            screen: ScreenThread::start(context.clone(), shell, shared.clone())?,
            shared,
            pictures: Default::default(),
            fresh: (0..PICTURES).collect(),
            current: None,
            panel: shell.state.panel,
            pace: Pace::from_env(["wait for game", "draw", "hand over"]),
        };
        let gpu = format!("{} ({})", info.name, info.driver_info);
        let resources = RenderResources(
            device.into(),
            RenderQueue::new(queue),
            RenderAdapterInfo::new(info),
            RenderAdapter::new(adapter),
            RenderInstance::new(instance),
        );
        Ok(Self { gpu, creation: resources.into(), presenter, context })
    }

    pub fn context(&self) -> Arc<Context> {
        self.context.clone()
    }

    pub fn split(self) -> (RenderCreation, PresenterSlot) {
        (self.creation, PresenterSlot { presenter: self.presenter, context: self.context })
    }
}

pub struct PresenterSlot {
    presenter: Presenter,
    context: Arc<Context>,
}

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct WithContext;

impl PresenterSlot {
    pub fn install(self, app: &mut App) {
        let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        let shared = self.presenter.shared.clone();
        render_app.insert_resource(self.presenter).add_systems(ExtractSchedule, lend_window).add_systems(
            Render,
            (
                begin_picture.before(RenderSystems::ExtractCommands),
                prepare_picture.in_set(RenderSystems::CreateViews),
                present.after(RenderSystems::Render).before(RenderSystems::Cleanup),
            ),
        );
        lend_context(render_app, self.context, shared);
    }
}

fn lend_context(render_app: &mut SubApp, context: Arc<Context>, shared: Shared) {
    if let Some(mut extract) = render_app.take_extract() {
        let (context, shared) = (context.clone(), shared.clone());
        render_app.set_extract(move |main, render| {
            shared.set_drawing(true);
            context.bind();
            extract(main, render);
            context.release();
        });
    }
    if let Some(update) = render_app.update_schedule.replace(WithContext.intern()) {
        render_app.add_systems(WithContext, move |world: &mut World| {
            context.bind();
            let _ = world.try_run_schedule(update);
            context.release();
            shared.set_drawing(false);
        });
    }
}

pub fn drop_with_context(mut app: App, context: &Context) {
    let render = app
        .world_mut()
        .remove_resource::<RenderAppChannels>()
        .map(|mut channels| bevy::tasks::block_on(channels.recv()));
    context.bind();
    drop(render);
    drop(app);
    context.release();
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
        presenter.panel = panel.0;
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
        let index = match presenter.next(device.wgpu_device()) {
            Ok(index) => index,
            Err(error) => {
                error!("no picture to draw on: {error}");
                continue;
            }
        };
        let texture = &mut presenter.pictures[index].texture;
        if !texture.as_ref().is_some_and(|t| UVec2::new(t.width(), t.height()) == size) {
            *texture = Some(picture(&device, size));
        }
        window.swap_chain_texture_view = texture.as_ref().map(|t| t.create_view(&Default::default()));
        window.swap_chain_texture_format = Some(PICTURE_FORMAT);
        window.swap_chain_texture_view_format = Some(PICTURE_FORMAT);
    }
}

fn picture(device: &RenderDevice, size: UVec2) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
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
    })
}

fn begin_picture(mut presenter: ResMut<Presenter>) {
    presenter.pace.step(0);
}

fn present(mut presenter: ResMut<Presenter>, device: Res<RenderDevice>) {
    presenter.pace.step(1);
    if let Some(index) = presenter.current.take()
        && let Err(error) = presenter.hand_over(index, device.wgpu_device())
    {
        error!("frame not shown: {error}");
    }
    presenter.pace.step(2);
    presenter.pace.frame();
}

impl Presenter {
    fn next(&mut self, device: &wgpu::Device) -> Result<usize, String> {
        if let Some(index) = self.current {
            return Ok(index);
        }
        let index = match self.fresh.pop() {
            Some(index) => index,
            None => {
                let returned = self.screen.take_back()?;
                self.pictures[returned.index].copied = returned.copied;
                returned.index
            }
        };
        if let Some(copied) = self.pictures[index].copied.take() {
            let hal = unsafe { device.as_hal::<Gles>() }.ok_or("not an OpenGL ES device")?;
            copied.pass(&hal.context().lock());
        }
        self.current = Some(index);
        Ok(index)
    }

    fn hand_over(&self, index: usize, device: &wgpu::Device) -> Result<(), String> {
        let texture = self.pictures[index].texture.as_ref().ok_or("nothing drawn")?;
        let texture = unsafe { texture.as_hal::<Gles>() }.ok_or("not an OpenGL ES texture")?;
        let TextureInner::Texture { raw, .. } = texture.inner else {
            return Err("picture is no texture".into());
        };
        let hal = unsafe { device.as_hal::<Gles>() }.ok_or("not an OpenGL ES device")?;
        let drawn = Fence::raise(&hal.context().lock())?;
        self.screen.show(Shot {
            index,
            frame: self.shared.hand_over(),
            texture: raw,
            drawn,
            panel: self.panel,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_waits_only_while_too_many_pictures_are_on_the_way() {
        let shared = Shared::default();
        shared.wait_for_screen(0, Duration::MAX);
        assert_eq!([shared.hand_over(), shared.hand_over()], [1, 2]);
        shared.wait_for_screen(2, Duration::MAX);
        let screen = shared.clone();
        let thread = std::thread::spawn(move || screen.set_shown(1));
        shared.wait_for_screen(1, Duration::MAX);
        thread.join().expect("screen");
        shared.wait_for_screen(0, Duration::ZERO);
        assert_eq!(shared.frames().shown, 1);
    }

    #[test]
    fn picture_being_drawn_is_on_the_way_even_if_it_is_never_handed_over() {
        let shared = Shared::default();
        shared.set_drawing(true);
        assert_eq!(shared.frames().on_the_way(), 1);
        shared.hand_over();
        shared.set_drawing(false);
        assert_eq!(shared.frames().on_the_way(), 1);
        shared.set_shown(1);
        shared.set_drawing(true);
        shared.set_drawing(false);
        shared.wait_for_screen(0, Duration::MAX);
    }
}
