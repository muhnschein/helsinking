// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::all, dead_code, non_camel_case_types, non_upper_case_globals, unused_imports)]
use wayland_client;
use wayland_client::protocol::*;

pub mod __interfaces {
    use wayland_client::protocol::__interfaces::*;
    wayland_scanner::generate_interfaces!("protocols/surface-extension.xml");
}
use self::__interfaces::*;
wayland_scanner::generate_client_code!("protocols/surface-extension.xml");
