// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::all, dead_code, non_camel_case_types, non_upper_case_globals, unused_imports)]
use wayland_client;
use wayland_client::protocol::wl_surface;

pub mod __interfaces {
    use wayland_client::protocol::__interfaces::{WL_SURFACE_INTERFACE, wl_surface_interface};
    wayland_scanner::generate_interfaces!("protocols/surface-extension.xml");
}
use self::__interfaces::{QT_EXTENDED_SURFACE_INTERFACE, QT_SURFACE_EXTENSION_INTERFACE};
wayland_scanner::generate_client_code!("protocols/surface-extension.xml");
