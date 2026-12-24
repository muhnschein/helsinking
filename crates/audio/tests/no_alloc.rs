use std::alloc::System;
use std::cell::Cell;

use helsinking_audio::{Engine, RivalEngine, Sfx, Track};

std::thread_local! {
    static ALLOCATIONS: Cell<u32> = const { Cell::new(0) };
}

struct Counting;

#[expect(unsafe_code, reason = "a counting allocator needs it")]
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        ALLOCATIONS.with(|n| n.set(n.get() + 1));
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

#[test]
fn rendering_never_allocates() {
    let (handle, mut synth) = helsinking_audio::new(16_000);
    let mut buffer = vec![0.0_f32; 2 * 256];
    let before = ALLOCATIONS.with(Cell::get);
    for (i, track) in Track::ALL.into_iter().cycle().take(12).enumerate() {
        handle.set_music(Some(track));
        handle.set_intensity(i as f32 / 11.0);
        handle.set_final_lap(i % 2 == 0);
        handle.set_underwater(i as f32 / 11.0);
        handle.set_weather(0.5, 0.5);
        handle.set_drift(1.0, 0.5);
        handle.set_engine(Some(Engine { speed: 0.8, throttle: 1.0, airborne: 0.0, boost: 1.0 }));
        let rival = RivalEngine { speed: 0.7, distance: 6.0, pan: -0.5 };
        handle.set_rival(i % 3, Some(rival));
        for sfx in Sfx::ALL {
            handle.play(sfx, 1.0, 0.0);
            for _ in 0..4 {
                synth.render(&mut buffer);
            }
        }
    }
    assert_eq!(ALLOCATIONS.with(Cell::get), before);
}
