// SPDX-License-Identifier: GPL-3.0-or-later
use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr;

use crate::sound::{CHANNELS, RATE};

const PLAYBACK: c_int = 1;
const FLOAT32_LITTLE_ENDIAN: c_int = 5;
const SERVER_DEFAULT: u32 = u32::MAX;
const FRAME_BYTES: u32 = CHANNELS as u32 * 4;
const QUEUED_MILLIS: u32 = 40;

#[repr(C)]
struct SampleSpec {
    format: c_int,
    rate: u32,
    channels: u8,
}

#[repr(C)]
struct BufferAttr {
    maxlength: u32,
    tlength: u32,
    prebuf: u32,
    minreq: u32,
    fragsize: u32,
}

unsafe extern "C" {
    fn pa_simple_new(
        server: *const c_char,
        name: *const c_char,
        direction: c_int,
        device: *const c_char,
        stream: *const c_char,
        spec: *const SampleSpec,
        map: *const c_void,
        attr: *const BufferAttr,
        error: *mut c_int,
    ) -> *mut c_void;
    fn pa_simple_write(stream: *mut c_void, data: *const c_void, bytes: usize, error: *mut c_int) -> c_int;
    fn pa_simple_free(stream: *mut c_void);
}

pub struct Output(*mut c_void);

unsafe impl Send for Output {}

impl Output {
    pub fn open(name: &CStr) -> Result<Self, String> {
        let spec = SampleSpec { format: FLOAT32_LITTLE_ENDIAN, rate: RATE, channels: CHANNELS as u8 };
        let attr = BufferAttr {
            maxlength: SERVER_DEFAULT,
            tlength: RATE / 1000 * QUEUED_MILLIS * FRAME_BYTES,
            prebuf: SERVER_DEFAULT,
            minreq: SERVER_DEFAULT,
            fragsize: SERVER_DEFAULT,
        };
        let mut error = 0;
        let stream = unsafe {
            pa_simple_new(
                ptr::null(),
                name.as_ptr(),
                PLAYBACK,
                ptr::null(),
                name.as_ptr(),
                &spec,
                ptr::null(),
                &attr,
                &mut error,
            )
        };
        if stream.is_null() { Err(format!("PulseAudio error {error}")) } else { Ok(Self(stream)) }
    }

    pub fn write(&mut self, samples: &[f32]) -> Result<(), String> {
        let mut error = 0;
        let bytes = size_of_val(samples);
        if unsafe { pa_simple_write(self.0, samples.as_ptr().cast(), bytes, &mut error) } < 0 {
            Err(format!("PulseAudio error {error}"))
        } else {
            Ok(())
        }
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        unsafe { pa_simple_free(self.0) }
    }
}
