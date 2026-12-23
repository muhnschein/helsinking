use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use crate::Track;
use crate::dsp::{BLOCK, Block, Limiter, OnePole, Spring, Tables, smooth};
use crate::engine::{Outboard, Rival, RivalControl, Throttle, Water, Weather};
use crate::handle::{Controls, FAR, RIVALS};
use crate::music::{Music, MusicControl};
use crate::sfx::Effects;

const MOTOR: f32 = 0.36;
const RIVAL: f32 = 0.24;
const WATER: f32 = 1.0;
const EFFECTS: f32 = 0.85;
const MUSIC: f32 = 0.9;

pub struct Synth {
    controls: Arc<Controls>,
    rate: f32,
    tables: Tables,
    music: Music,
    motor: Outboard,
    motor_level: f32,
    rivals: [Rival; RIVALS],
    water: Water,
    effects: Effects,
    spring: Spring,
    floor: [OnePole; 2],
    limiter: Limiter,
    muffle: [[OnePole; 2]; 2],
    muffle_now: f32,
    duck: f32,
    race: f32,
    block: [Block; 2],
    used: usize,
}

impl Synth {
    pub(crate) fn new(rate: f32, controls: Arc<Controls>) -> Self {
        Self {
            controls,
            rate,
            tables: Tables::new(),
            music: Music::new(rate),
            motor: Outboard::new(rate, 1.0, 0x0B0A_7001),
            motor_level: 0.0,
            rivals: std::array::from_fn(|i| Rival::new(rate, i)),
            water: Water::new(rate),
            effects: Effects::new(rate),
            spring: Spring::new(rate),
            floor: [OnePole::new(16.0, rate); 2],
            limiter: Limiter::new(rate),
            muffle: [[OnePole::new(20_000.0, rate); 2]; 2],
            muffle_now: 0.0,
            duck: 1.0,
            race: 1.0,
            block: [[0.0; BLOCK]; 2],
            used: BLOCK,
        }
    }

    pub fn render(&mut self, out: &mut [f32]) {
        for frame in out.chunks_mut(2) {
            if self.used == BLOCK {
                self.render_block();
                self.used = 0;
            }
            for (sample, channel) in frame.iter_mut().zip(&self.block) {
                *sample = channel[self.used];
            }
            self.used += 1;
        }
    }

    #[must_use]
    pub fn music_loops(&self) -> u32 {
        self.music.loops()
    }

    fn render_block(&mut self) {
        let c = &*self.controls;
        let blocks = self.rate / BLOCK as f32;
        let paused = c.paused.load(Relaxed) != 0;
        let sfx_volume = c.sfx_volume.get();

        let key = self.music.key();
        while let Some((sfx, strength, pan)) = c.next_sfx() {
            self.effects.play(sfx, strength, pan, key);
        }

        let mut send = [0.0; BLOCK];
        let mut world = [[0.0; BLOCK]; 2];
        let mut menus = [[0.0; BLOCK]; 2];
        self.effects.render(&self.tables, &mut world, &mut menus, &mut send, paused);
        for x in &mut send {
            *x *= EFFECTS * sfx_volume;
        }

        self.race += smooth(0.06, blocks) * (f32::from(u8::from(!paused)) - self.race);
        let mut beds = [[0.0; BLOCK]; 2];
        if self.race > 1e-3 {
            self.render_beds(&mut beds);
        }

        let mut left = [0.0; BLOCK];
        let mut right = [0.0; BLOCK];
        let duck = if self.effects.lick_active() {
            0.35
        } else if paused {
            0.45
        } else {
            1.0
        };
        self.duck += smooth(if duck < self.duck { 0.04 } else { 0.5 }, blocks) * (duck - self.duck);
        let c = &*self.controls;
        let music = c.music.load(Relaxed);
        let control = MusicControl {
            track: (music & 0xFF).checked_sub(1).and_then(|i| Track::ALL.get(i as usize).copied()),
            generation: music >> 8,
            intensity: c.intensity.get(),
            final_lap: c.final_lap.load(Relaxed) != 0,
        };
        self.music.render(
            &self.tables,
            &control,
            [&mut left, &mut right],
            &mut send,
            MUSIC * self.duck * c.music_volume.get(),
        );
        self.spring.process(&send, &mut left, &mut right);

        for i in 0..BLOCK {
            let race = self.race;
            left[i] += sfx_volume * (EFFECTS * world[0][i] + race * beds[0][i]);
            right[i] += sfx_volume * (EFFECTS * world[1][i] + race * beds[1][i]);
        }
        self.sink(&mut left, &mut right);
        for i in 0..BLOCK {
            left[i] += sfx_volume * EFFECTS * menus[0][i];
            right[i] += sfx_volume * EFFECTS * menus[1][i];
            left[i] = self.floor[0].high(left[i]);
            right[i] = self.floor[1].high(right[i]);
        }
        self.limiter.process(&mut left, &mut right);
        self.block = [left, right];
    }

    fn render_beds(&mut self, beds: &mut [Block; 2]) {
        let c = &*self.controls;
        let on = c.engine_on.load(Relaxed) != 0;
        let throttle = Throttle {
            speed: c.speed.get(),
            throttle: c.throttle.get(),
            airborne: c.airborne.get(),
            boost: c.boost.get(),
        };
        let blocks = self.rate / BLOCK as f32;
        let strain = (throttle.throttle - throttle.speed).clamp(0.0, 1.0);
        let level =
            if on { 0.72 + 0.35 * strain + 0.18 * throttle.airborne + 0.25 * throttle.boost } else { 0.0 };
        let [left, right] = beds;
        self.motor_level += smooth(0.12, blocks) * (level - self.motor_level);
        if self.motor_level > 1e-3 {
            let mut motor = [0.0; BLOCK];
            self.motor.render(&self.tables, &throttle, 1.0, &mut motor);
            for i in 0..BLOCK {
                let x = motor[i] * self.motor_level * MOTOR;
                left[i] += x;
                right[i] += x;
            }
        }
        let mut near = [[0.0; BLOCK]; 2];
        for (rival, [speed, distance, pan]) in self.rivals.iter_mut().zip(&c.rivals) {
            let distance = distance.get();
            let control = RivalControl {
                speed: speed.get(),
                distance: (distance < FAR).then_some(distance),
                pan: pan.get(),
            };
            let [l, r] = &mut near;
            rival.render(&self.tables, &control, [l, r]);
        }
        let mut wet = [[0.0; BLOCK]; 2];
        let weather = Weather {
            speed: if on { throttle.speed.min(1.2) } else { 0.0 },
            airborne: throttle.airborne,
            drift: c.drift.get(),
            charge: c.charge.get(),
            surf: c.surf.get(),
            wind: c.wind.get(),
        };
        let [l, r] = &mut wet;
        self.water.render(&self.tables, &weather, [l, r]);
        self.water.render_charge(&self.tables, [l, r]);
        for i in 0..BLOCK {
            left[i] += near[0][i] * RIVAL + wet[0][i] * WATER;
            right[i] += near[1][i] * RIVAL + wet[1][i] * WATER;
        }
    }

    fn sink(&mut self, left: &mut Block, right: &mut Block) {
        let target = self.controls.underwater.get();
        let ease = smooth(0.05, self.rate / BLOCK as f32);
        self.muffle_now += ease * (target - self.muffle_now);
        if self.muffle_now < 1e-3 {
            return;
        }
        let cutoff = 20_000.0 * (0.02_f32).powf(self.muffle_now);
        for (channel, stages) in [left, right].into_iter().zip(&mut self.muffle) {
            for stage in stages {
                stage.set(cutoff, self.rate);
                for x in channel.iter_mut() {
                    *x = stage.low(*x);
                }
            }
        }
    }
}
