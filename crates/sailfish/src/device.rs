// SPDX-License-Identifier: GPL-3.0-or-later
use std::ffi::{CString, c_char, c_float, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;

use bevy::math::Vec3;

const WAITING_SAMPLES: usize = 64;

unsafe extern "C" {
    fn helsinking_device_run(
        qml: *const c_char,
        callback: extern "C" fn(*mut c_void, c_float, c_float, c_float, u64),
        context: *mut c_void,
    );
    fn helsinking_device_active(active: bool) -> bool;
    fn helsinking_device_buzz(strength: c_float, millis: c_int);
}

extern "C" fn sample(context: *mut c_void, x: c_float, y: c_float, z: c_float, micros: u64) {
    let sender = unsafe { &*context.cast::<SyncSender<(Vec3, u64)>>() };
    let _ = sender.try_send((Vec3::new(x, y, z), micros));
}

pub fn start(qml: &Path) -> Result<Receiver<(Vec3, u64)>, String> {
    let (sender, receiver) = sync_channel(WAITING_SAMPLES);
    let qml = CString::new(qml.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    thread::Builder::new()
        .name("device".into())
        .spawn(move || unsafe {
            helsinking_device_run(qml.as_ptr(), sample, (&raw const sender).cast_mut().cast());
        })
        .map_err(|e| format!("device thread: {e}"))?;
    Ok(receiver)
}

pub fn set_active(active: bool) -> bool {
    unsafe { helsinking_device_active(active) }
}

pub fn buzz(strength: f32, millis: u16) {
    unsafe { helsinking_device_buzz(strength.clamp(0.0, 1.0), c_int::from(millis)) }
}
