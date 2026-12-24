use crate::dsp::{BLOCK, Block, OnePole, Rng, Svf, Tables, Wave, decay60, pan_gains, smooth};

#[derive(Clone, Copy, Default)]
pub(crate) struct Throttle {
    pub(crate) speed: f32,
    pub(crate) throttle: f32,
    pub(crate) airborne: f32,
    pub(crate) boost: f32,
}

pub(crate) struct Outboard {
    rate: f32,
    tune: f32,
    revs: f32,
    load: f32,
    air: f32,
    phase: f32,
    stretch: f32,
    pulse: f32,
    pulse_level: f32,
    puff: f32,
    puff_decay: f32,
    body: [Svf; 3],
    gurgle: Svf,
    muffler: OnePole,
    floor: OnePole,
    hum: f32,
    wander: f32,
    rng: Rng,
}

impl Outboard {
    pub(crate) fn new(rate: f32, tune: f32, seed: u32) -> Self {
        Self {
            rate,
            tune,
            revs: 0.0,
            load: 0.0,
            air: 0.0,
            phase: 0.0,
            stretch: 1.0,
            pulse: 0.0,
            pulse_level: 0.0,
            puff: 0.0,
            puff_decay: decay60(0.07, rate),
            body: [
                Svf::new(210.0 * tune, 2.2, rate),
                Svf::new(520.0 * tune, 2.8, rate),
                Svf::new(1_280.0 * tune, 2.0, rate),
            ],
            gurgle: Svf::new(420.0, 1.1, rate),
            muffler: OnePole::new(2_000.0, rate),
            floor: OnePole::new(70.0, rate),
            hum: 0.0,
            wander: 0.0,
            rng: Rng::new(seed),
        }
    }

    pub(crate) fn render(&mut self, tables: &Tables, c: &Throttle, doppler: f32, out: &mut Block) {
        let blocks = self.rate / BLOCK as f32;
        let ease = smooth(0.09, blocks);
        let want = 0.62 * c.speed
            + 0.38 * c.throttle * (0.45 + 0.55 * c.speed)
            + 0.20 * c.airborne * c.throttle
            + 0.16 * c.boost;
        self.revs += ease * (want - self.revs);
        self.load += ease * (c.throttle * (1.0 - 0.45 * c.airborne) - self.load);
        self.air += ease * (c.airborne - self.air);
        self.wander += smooth(0.5, blocks) * (self.rng.bipolar() * 60.0 - self.wander);
        let revs = self.revs.clamp(0.0, 1.35);
        let hz = (15.0 + 34.0 * revs + 76.0 * revs * revs)
            * self.tune
            * doppler
            * (1.0 + 0.016 * self.wander.clamp(-2.5, 2.5));
        let step = hz / self.rate;
        let idle = (1.0 - revs * 2.5).clamp(0.0, 1.0);
        let pulse_decay = decay60(0.030 - 0.018 * revs.min(1.0), self.rate);
        let bright = 1_100.0 + 1_500.0 * self.load + 1_300.0 * self.air + 500.0 * c.boost;
        self.muffler.set(bright, self.rate);
        let water = 1.0 - 0.85 * self.air;
        let buzz = 0.10 * revs.min(1.0);
        let reed = tables.wave(Wave::Reed);
        for o in out.iter_mut() {
            self.phase += step * self.stretch;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
                let r = self.rng.bipolar();
                self.pulse_level = 1.0 + r * (0.12 + 0.35 * idle);
                self.pulse = self.pulse_level;
                self.puff = 1.0;
                self.stretch = 1.0 + self.rng.bipolar() * (0.015 + 0.10 * idle);
            }
            self.hum += step;
            let noise = self.rng.bipolar();
            let kick = self.pulse * (1.0 + 0.35 * noise);
            self.pulse *= pulse_decay;
            let (_, a, _) = self.body[0].tick(kick);
            let (_, b, _) = self.body[1].tick(kick);
            let (_, d, _) = self.body[2].tick(kick);
            let (_, wet, _) = self.gurgle.tick(noise * self.puff * water);
            self.puff *= self.puff_decay;
            let x = 0.62 * a + 1.05 * b + (0.45 + 0.65 * self.load) * d + 0.35 * wet;
            let x = x + buzz * reed.at(self.hum * 2.0);
            let x = self.muffler.low(x);
            *o += x - self.floor.low(x);
        }
        self.hum = self.hum.fract();
    }
}

pub(crate) struct Rival {
    motor: Outboard,
    gain: f32,
    pan: f32,
    distance: f32,
    doppler: f32,
    air: OnePole,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct RivalControl {
    pub(crate) speed: f32,
    pub(crate) distance: Option<f32>,
    pub(crate) pan: f32,
}

impl Rival {
    pub(crate) fn new(rate: f32, index: usize) -> Self {
        let tune = [0.86, 1.13, 1.31][index % 3];
        Self {
            motor: Outboard::new(rate, tune, 0xF00D + index as u32 * 77),
            gain: 0.0,
            pan: 0.0,
            distance: 60.0,
            doppler: 1.0,
            air: OnePole::new(3_000.0, rate),
        }
    }

    pub(crate) fn render(&mut self, tables: &Tables, c: &RivalControl, out: [&mut Block; 2]) {
        let blocks = self.motor.rate / BLOCK as f32;
        let target = c.distance.map_or(0.0, |d| 1.0 / (1.0 + d * d / 90.0));
        if target < 1e-3 && self.gain < 1e-3 {
            self.gain = 0.0;
            self.distance = c.distance.unwrap_or(60.0);
            return;
        }
        let ease = smooth(0.08, blocks);
        let old_distance = self.distance;
        self.distance += ease * (c.distance.unwrap_or(self.distance) - self.distance);
        let approach = (old_distance - self.distance) * blocks;
        let bend = (1.0 + approach / 160.0).clamp(0.88, 1.14);
        self.doppler += ease * (bend - self.doppler);
        self.pan += ease * (c.pan - self.pan);
        let old_gain = self.gain;
        self.gain += ease * (target - self.gain);
        self.air.set(900.0 + 4_000.0 / (1.0 + self.distance * 0.12), self.motor.rate);
        let mut block = [0.0; BLOCK];
        let throttle = Throttle { speed: c.speed, throttle: c.speed, ..Throttle::default() };
        self.motor.render(tables, &throttle, self.doppler, &mut block);
        let (l, r) = pan_gains(self.pan * 0.8);
        let [left, right] = out;
        let step = (self.gain - old_gain) / BLOCK as f32;
        let mut gain = old_gain;
        for (i, x) in block.iter().enumerate() {
            gain += step;
            let x = self.air.low(*x) * gain;
            left[i] += x * l;
            right[i] += x * r;
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Weather {
    pub(crate) speed: f32,
    pub(crate) airborne: f32,
    pub(crate) drift: f32,
    pub(crate) charge: f32,
    pub(crate) surf: f32,
    pub(crate) wind: f32,
}

pub(crate) struct Water {
    rate: f32,
    now: Weather,
    hull: [Svf; 2],
    spray: [Svf; 2],
    surf: [OnePole; 2],
    wind: [Svf; 2],
    swell: f32,
    gust: f32,
    whine: f32,
    whine_level: f32,
    rng: Rng,
}

impl Water {
    pub(crate) fn new(rate: f32) -> Self {
        Self {
            rate,
            now: Weather::default(),
            hull: [Svf::new(700.0, 0.6, rate), Svf::new(760.0, 0.6, rate)],
            spray: [Svf::new(2_000.0, 1.0, rate), Svf::new(2_000.0, 1.0, rate)],
            surf: [OnePole::new(420.0, rate), OnePole::new(460.0, rate)],
            wind: [Svf::new(500.0, 3.0, rate), Svf::new(500.0, 3.0, rate)],
            swell: 0.0,
            gust: 0.3,
            whine: 0.0,
            whine_level: 0.0,
            rng: Rng::new(0x0CEA_0001),
        }
    }

    pub(crate) fn render(&mut self, tables: &Tables, c: &Weather, out: [&mut Block; 2]) {
        let blocks = self.rate / BLOCK as f32;
        let ease = smooth(0.07, blocks);
        let glide = |now: &mut f32, to: f32| *now += ease * (to - *now);
        glide(&mut self.now.speed, c.speed);
        glide(&mut self.now.airborne, c.airborne);
        glide(&mut self.now.drift, c.drift);
        glide(&mut self.now.charge, c.charge);
        glide(&mut self.now.surf, c.surf);
        glide(&mut self.now.wind, c.wind);
        let now = self.now;
        let dt = 1.0 / blocks;
        self.swell = (self.swell + 0.13 * dt).fract();
        self.gust += smooth(1.7, blocks) * (0.5 + 40.0 * self.rng.bipolar() - self.gust);
        let sine = tables.wave(Wave::Sine);
        let gust = self.gust.clamp(0.0, 1.0);
        let rush = now.speed * now.speed * (1.0 - 0.8 * now.airborne);
        for (side, out) in out.into_iter().enumerate() {
            let shift = side as f32 * 0.07;
            let wave = 0.55 + 0.45 * sine.at(self.swell + shift);
            let hull = 0.17 * rush;
            let spray = 0.13 * now.drift;
            let surf = 0.75 * now.surf * wave * wave;
            let wind = 0.20 * (now.wind * (0.35 + 0.65 * gust) + 0.5 * now.airborne * now.speed);
            if hull + spray + surf + wind < 1e-5 {
                continue;
            }
            self.hull[side].set(420.0 + 900.0 * now.speed, 0.6, self.rate);
            self.spray[side].set(1_300.0 + 2_600.0 * now.charge, 1.1, self.rate);
            self.wind[side].set(300.0 + 520.0 * gust + 160.0 * shift, 3.2, self.rate);
            for o in out.iter_mut() {
                let n = self.rng.bipolar();
                let (_, h, _) = self.hull[side].tick(n);
                let (_, s, hiss) = self.spray[side].tick(n);
                let (_, w, _) = self.wind[side].tick(n);
                *o += hull * h + spray * (s + 0.25 * hiss) + surf * self.surf[side].low(n);
                *o += wind * w;
            }
        }
        let level = 0.035 * now.drift * now.charge;
        self.whine_level += ease * (level - self.whine_level);
        self.whine_level = self.whine_level.max(0.0);
    }

    pub(crate) fn render_charge(&mut self, tables: &Tables, out: [&mut Block; 2]) {
        if self.whine_level < 1e-5 {
            return;
        }
        let sine = tables.wave(Wave::Sine);
        let step = 440.0 * (self.now.charge * 1.0).exp2() / self.rate;
        let [left, right] = out;
        for (l, r) in left.iter_mut().zip(right) {
            self.whine += step;
            let x = sine.at(self.whine) + 0.4 * sine.at(self.whine * 3.0);
            let x = x * self.whine_level;
            *l += x;
            *r += x;
        }
        self.whine = self.whine.fract();
    }
}
