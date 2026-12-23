// SPDX-License-Identifier: GPL-3.0-or-later
use std::ffi::c_void;
use std::ptr;

use bevy::prelude::*;
use khronos_egl as egl;
use wayland_client::Connection;

type Library = egl::DynamicInstance<egl::EGL1_4>;

const CHANNEL_BITS: egl::Int = 8;
const OPENGL_ES3_BIT: egl::Int = 0x40;
const MOST_CONFIGS: usize = 512;
const CONTEXT: [egl::Int; 3] = [egl::CONTEXT_CLIENT_VERSION, 3, egl::NONE];

pub struct Context {
    library: Library,
    display: egl::Display,
    config: egl::Config,
    raw: egl::Context,
    idle: Option<egl::Surface>,
}

unsafe impl Send for Context {}
unsafe impl Sync for Context {}

pub struct Screen {
    surface: egl::Surface,
    raw: egl::Context,
}

unsafe impl Send for Screen {}

impl Context {
    pub fn new(connection: &Connection) -> Result<Self, String> {
        let library =
            unsafe { Library::load_required() }.map_err(|e| format!("unable to open libEGL: {e}"))?;
        let native = connection.backend().display_ptr().cast::<c_void>();
        let display = unsafe { library.get_display(native) }.ok_or("EGL refuses the Wayland display")?;
        library.initialize(display).map_err(|e| format!("EGL start: {e}"))?;
        library.bind_api(egl::OPENGL_ES_API).map_err(|e| format!("no OpenGL ES: {e}"))?;
        let extensions = library.query_string(Some(display), egl::EXTENSIONS).map_err(|e| e.to_string())?;
        let surfaceless = extensions.to_string_lossy().contains("EGL_KHR_surfaceless_context");
        let kind = if surfaceless { egl::WINDOW_BIT } else { egl::WINDOW_BIT | egl::PBUFFER_BIT };
        let config = choose_config(&library, display, kind)?;
        let raw = library
            .create_context(display, config, None, &CONTEXT)
            .map_err(|e| format!("no OpenGL ES 3 graphics: {e}"))?;
        let idle = if surfaceless {
            None
        } else {
            let smallest = [egl::WIDTH, 1, egl::HEIGHT, 1, egl::NONE];
            let surface = library.create_pbuffer_surface(display, config, &smallest);
            Some(surface.map_err(|e| format!("EGL idle surface: {e}"))?)
        };
        let context = Self { library, display, config, raw, idle };
        context.make_current(idle, raw)?;
        Ok(context)
    }

    pub fn bind(&self) {
        if let Err(error) = self.make_current(self.idle, self.raw) {
            error!("{error}");
        }
    }

    pub fn release(&self) {
        if let Err(error) = self.library.make_current(self.display, None, None, None) {
            error!("EGL release: {error}");
        }
    }

    pub fn function(&self, name: &str) -> *const c_void {
        self.library.get_proc_address(name).map_or(ptr::null(), |function| function as *const c_void)
    }

    pub fn screen(&self, window: *mut c_void) -> Result<Screen, String> {
        let surface = unsafe { self.library.create_window_surface(self.display, self.config, window, None) }
            .map_err(|e| format!("EGL window surface: {e}"))?;
        let raw = self
            .library
            .create_context(self.display, self.config, Some(self.raw), &CONTEXT)
            .map_err(|e| format!("EGL screen context: {e}"))?;
        Ok(Screen { surface, raw })
    }

    pub fn bind_screen(&self, screen: &Screen) -> Result<(), String> {
        self.make_current(Some(screen.surface), screen.raw)?;
        if let Err(error) = self.library.swap_interval(self.display, 0) {
            warn!("swap interval stays at the driver's: {error}");
        }
        Ok(())
    }

    pub fn show(&self, screen: &Screen) -> Result<(), String> {
        self.library.swap_buffers(self.display, screen.surface).map_err(|e| format!("EGL swap: {e}"))
    }

    fn make_current(&self, surface: Option<egl::Surface>, context: egl::Context) -> Result<(), String> {
        self.library
            .make_current(self.display, surface, surface, Some(context))
            .map_err(|e| format!("EGL make current: {e}"))
    }
}

fn choose_config(library: &Library, display: egl::Display, kind: egl::Int) -> Result<egl::Config, String> {
    let channels = [egl::RED_SIZE, egl::GREEN_SIZE, egl::BLUE_SIZE, egl::ALPHA_SIZE];
    let mut wanted = vec![egl::SURFACE_TYPE, kind, egl::RENDERABLE_TYPE, OPENGL_ES3_BIT];
    wanted.extend(channels.iter().flat_map(|&channel| [channel, CHANNEL_BITS]));
    wanted.push(egl::NONE);
    let mut configs = Vec::with_capacity(MOST_CONFIGS);
    library
        .choose_config(display, &wanted, &mut configs)
        .map_err(|e| format!("no OpenGL ES 3 graphics: {e}"))?;
    let exact = |config: &egl::Config| {
        channels
            .iter()
            .all(|&channel| library.get_config_attrib(display, *config, channel) == Ok(CHANNEL_BITS))
    };
    let best = configs.iter().copied().find(exact).or(configs.first().copied());
    best.ok_or_else(|| "no OpenGL ES 3 graphics: no picture format fits".into())
}
