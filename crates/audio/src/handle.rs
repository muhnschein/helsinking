use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering::Acquire, Ordering::Relaxed, Ordering::Release};

use crate::{Sfx, Track};

pub(crate) struct Shared(AtomicU32);

impl Shared {
    const fn new(x: f32) -> Self {
        Self(AtomicU32::new(x.to_bits()))
    }

    pub(crate) fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }

    fn set(&self, x: f32, lo: f32, hi: f32) {
        if x.is_finite() {
            self.0.store(x.clamp(lo, hi).to_bits(), Relaxed);
        }
    }
}

const SLOTS: u32 = 64;

struct Queue {
    turns: [AtomicU32; SLOTS as usize],
    data: [AtomicU32; SLOTS as usize],
    head: AtomicU32,
    tail: AtomicU32,
}

impl Queue {
    fn new() -> Self {
        Self {
            turns: std::array::from_fn(|i| AtomicU32::new(i as u32)),
            data: std::array::from_fn(|_| AtomicU32::new(0)),
            head: AtomicU32::new(0),
            tail: AtomicU32::new(0),
        }
    }

    fn push(&self, value: u32) -> bool {
        let mut tail = self.tail.load(Relaxed);
        loop {
            let slot = (tail % SLOTS) as usize;
            let ahead = self.turns[slot].load(Acquire).wrapping_sub(tail).cast_signed();
            if ahead < 0 {
                return false;
            }
            if ahead > 0 {
                tail = self.tail.load(Relaxed);
                continue;
            }
            match self.tail.compare_exchange_weak(tail, tail.wrapping_add(1), Relaxed, Relaxed) {
                Ok(_) => {
                    self.data[slot].store(value, Relaxed);
                    self.turns[slot].store(tail.wrapping_add(1), Release);
                    return true;
                }
                Err(now) => tail = now,
            }
        }
    }

    fn pop(&self) -> Option<u32> {
        let head = self.head.load(Relaxed);
        let slot = (head % SLOTS) as usize;
        if self.turns[slot].load(Acquire) != head.wrapping_add(1) {
            return None;
        }
        let value = self.data[slot].load(Relaxed);
        self.turns[slot].store(head.wrapping_add(SLOTS), Release);
        self.head.store(head.wrapping_add(1), Relaxed);
        Some(value)
    }
}

pub(crate) struct Controls {
    queue: Queue,
    pub(crate) engine_on: AtomicU32,
    pub(crate) speed: Shared,
    pub(crate) throttle: Shared,
    pub(crate) airborne: Shared,
    pub(crate) boost: Shared,
    pub(crate) drift: Shared,
    pub(crate) charge: Shared,
    pub(crate) surf: Shared,
    pub(crate) wind: Shared,
    pub(crate) rivals: [[Shared; 3]; RIVALS],
    pub(crate) music: AtomicU32,
    pub(crate) intensity: Shared,
    pub(crate) final_lap: AtomicU32,
    pub(crate) underwater: Shared,
    pub(crate) paused: AtomicU32,
    pub(crate) music_volume: Shared,
    pub(crate) sfx_volume: Shared,
}

pub const RIVALS: usize = 3;

pub(crate) const FAR: f32 = 1.0e6;

impl Controls {
    fn new() -> Self {
        Self {
            queue: Queue::new(),
            engine_on: AtomicU32::new(0),
            speed: Shared::new(0.0),
            throttle: Shared::new(0.0),
            airborne: Shared::new(0.0),
            boost: Shared::new(0.0),
            drift: Shared::new(0.0),
            charge: Shared::new(0.0),
            surf: Shared::new(0.0),
            wind: Shared::new(0.0),
            rivals: std::array::from_fn(|_| [Shared::new(0.0), Shared::new(FAR), Shared::new(0.0)]),
            music: AtomicU32::new(0),
            intensity: Shared::new(0.7),
            final_lap: AtomicU32::new(0),
            underwater: Shared::new(0.0),
            paused: AtomicU32::new(0),
            music_volume: Shared::new(1.0),
            sfx_volume: Shared::new(1.0),
        }
    }

    pub(crate) fn next_sfx(&self) -> Option<(Sfx, f32, f32)> {
        let packed = self.queue.pop()?;
        let sfx = *Sfx::ALL.get((packed & 0xFF) as usize)?;
        let strength = ((packed >> 8) & 0xFFF) as f32 / 4095.0;
        let pan = (packed >> 20) as f32 / 2047.5 - 1.0;
        Some((sfx, strength, pan))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Engine {
    pub speed: f32,
    pub throttle: f32,
    pub airborne: f32,
    pub boost: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RivalEngine {
    pub speed: f32,
    pub distance: f32,
    pub pan: f32,
}

#[derive(Clone)]
pub struct Handle(pub(crate) Arc<Controls>);

impl Handle {
    pub(crate) fn new() -> Self {
        Self(Arc::new(Controls::new()))
    }

    #[expect(clippy::must_use_candidate, reason = "a dropped sound is harmless")]
    pub fn play(&self, sfx: Sfx, strength: f32, pan: f32) -> bool {
        let strength = (strength.clamp(0.0, 1.0) * 4095.0) as u32;
        let pan = ((pan.clamp(-1.0, 1.0) + 1.0) * 2047.5) as u32;
        self.0.queue.push(sfx as u32 | strength << 8 | pan << 20)
    }

    pub fn set_engine(&self, engine: Option<Engine>) {
        self.0.engine_on.store(engine.is_some().into(), Relaxed);
        if let Some(e) = engine {
            self.0.speed.set(e.speed, 0.0, 1.5);
            self.0.throttle.set(e.throttle, 0.0, 1.0);
            self.0.airborne.set(e.airborne, 0.0, 1.0);
            self.0.boost.set(e.boost, 0.0, 1.0);
        }
    }

    pub fn set_rival(&self, slot: usize, rival: Option<RivalEngine>) {
        let Some([speed, distance, pan]) = self.0.rivals.get(slot) else {
            return;
        };
        if let Some(r) = rival {
            speed.set(r.speed, 0.0, 1.5);
            distance.set(r.distance, 0.0, FAR);
            pan.set(r.pan, -1.0, 1.0);
        } else {
            distance.set(FAR, 0.0, FAR);
        }
    }

    pub fn set_drift(&self, amount: f32, charge: f32) {
        self.0.drift.set(amount, 0.0, 1.0);
        self.0.charge.set(charge, 0.0, 1.0);
    }

    pub fn set_weather(&self, surf: f32, wind: f32) {
        self.0.surf.set(surf, 0.0, 1.0);
        self.0.wind.set(wind, 0.0, 1.0);
    }

    pub fn set_music(&self, track: Option<Track>) {
        let id = track.map_or(0, |t| t as u32 + 1);
        let _ = self.0.music.try_update(Relaxed, Relaxed, |old| {
            (old & 0xFF != id).then_some((old & !0xFF).wrapping_add(0x100) | id)
        });
    }

    pub fn restart_music(&self) {
        self.0.music.fetch_add(0x100, Relaxed);
    }

    pub fn set_intensity(&self, intensity: f32) {
        self.0.intensity.set(intensity, 0.0, 1.0);
    }

    pub fn set_final_lap(&self, on: bool) {
        self.0.final_lap.store(on.into(), Relaxed);
    }

    pub fn set_underwater(&self, amount: f32) {
        self.0.underwater.set(amount, 0.0, 1.0);
    }

    pub fn set_paused(&self, on: bool) {
        self.0.paused.store(on.into(), Relaxed);
    }

    pub fn set_music_volume(&self, volume: f32) {
        self.0.music_volume.set(volume, 0.0, 1.0);
    }

    pub fn set_sfx_volume(&self, volume: f32) {
        self.0.sfx_volume.set(volume, 0.0, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_shots_survive_the_trip() {
        let handle = Handle::new();
        for (i, sfx) in Sfx::ALL.into_iter().enumerate() {
            let pan = i as f32 / 12.0 - 1.0;
            assert!(handle.play(sfx, 0.5, pan));
            let (got, strength, got_pan) = handle.0.next_sfx().unwrap();
            assert_eq!(got, sfx);
            assert!((strength - 0.5).abs() < 1e-3 && (got_pan - pan).abs() < 1e-3);
        }
        assert!(handle.0.next_sfx().is_none());
    }

    #[test]
    fn full_queue_drops_and_recovers() {
        let handle = Handle::new();
        for _ in 0..3 {
            for _ in 0..SLOTS {
                assert!(handle.play(Sfx::Splash, 1.0, 0.0));
            }
            assert!(!handle.play(Sfx::Splash, 1.0, 0.0));
            for _ in 0..SLOTS {
                assert!(handle.0.next_sfx().is_some());
            }
        }
    }

    #[test]
    fn many_senders_lose_nothing() {
        let handle = Handle::new();
        let mut got = 0;
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..2_000 {
                        while !handle.play(Sfx::Gull, 0.3, 0.0) {
                            std::thread::yield_now();
                        }
                    }
                });
            }
            while got < 8_000 {
                if handle.0.next_sfx().is_some() {
                    got += 1;
                } else {
                    std::thread::yield_now();
                }
            }
        });
        assert!(handle.0.next_sfx().is_none());
    }
}
