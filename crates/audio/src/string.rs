use crate::dsp::{BLOCK, Block, Rng, decay60, midi_hz};

#[derive(Clone, Copy)]
pub(crate) struct Pluck {
    pub(crate) sustain: f32,
    pub(crate) sparkle: f32,
    pub(crate) pulse_ms: f32,
    pub(crate) pick: f32,
    pub(crate) pickup: f32,
    pub(crate) scratch: f32,
}

pub(crate) const TWANG: Pluck =
    Pluck { sustain: 4.5, sparkle: 1.0, pulse_ms: 0.22, pick: 0.14, pickup: 0.09, scratch: 0.10 };
pub(crate) const STRUM: Pluck =
    Pluck { sustain: 1.6, sparkle: 0.45, pulse_ms: 0.26, pick: 0.11, pickup: 0.17, scratch: 0.14 };
pub(crate) const MUTED: Pluck =
    Pluck { sustain: 0.16, sparkle: 0.05, pulse_ms: 0.30, pick: 0.10, pickup: 0.12, scratch: 0.35 };
pub(crate) const BASS: Pluck =
    Pluck { sustain: 2.4, sparkle: 0.22, pulse_ms: 0.55, pick: 0.18, pickup: 0.23, scratch: 0.05 };
pub(crate) const KANTELE: Pluck =
    Pluck { sustain: 5.0, sparkle: 1.9, pulse_ms: 0.16, pick: 0.21, pickup: 0.5, scratch: 0.05 };

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Bend {
    pub(crate) scoop: f32,
    pub(crate) vibrato: bool,
}

pub(crate) struct StringVoice {
    rate: f32,
    buf: Box<[f32]>,
    pos: usize,
    period: f32,
    length: f32,
    filter_delay: f32,
    b: f32,
    g: f32,
    z: f32,
    env: f32,
    release: f32,
    remaining: i32,
    active: bool,
    scoop: f32,
    vibrato: bool,
    age: f32,
}

impl StringVoice {
    pub(crate) fn new(rate: f32) -> Self {
        let len = ((rate / 26.0) as usize + 8).next_power_of_two();
        Self {
            rate,
            buf: vec![0.0; len].into_boxed_slice(),
            pos: 0,
            period: 100.0,
            length: 0.0,
            filter_delay: 0.0,
            b: 0.0,
            g: 0.0,
            z: 0.0,
            env: 0.0,
            release: 1.0,
            remaining: 0,
            active: false,
            scoop: 0.0,
            vibrato: false,
            age: 0.0,
        }
    }

    pub(crate) fn pluck(
        &mut self,
        note: f32,
        velocity: f32,
        seconds: f32,
        how: &Pluck,
        bend: Bend,
        rng: &mut Rng,
    ) {
        let hz = midi_hz(note).clamp(self.rate / (self.buf.len() as f32 * 0.85), self.rate * 0.1);
        let period = self.rate / hz;
        let per_loop = |t60: f32| (-6.907_755 * period / (self.rate * t60)).exp();
        self.g = per_loop(how.sustain);
        let w_high = std::f32::consts::TAU * (3_000.0_f32.max(hz * 2.0) / self.rate).min(0.45);
        let m = (per_loop(how.sparkle) / self.g).min(1.0);
        let q = ((1.0 - m * m) / (1.0 - w_high.cos())).min(0.5);
        self.b = 0.5 * (1.0 - (1.0 - 2.0 * q).max(0.0).sqrt());
        let w = std::f32::consts::TAU / period;
        self.filter_delay = (self.b * w.sin()).atan2(1.0 - self.b + self.b * w.cos()) / w;
        self.period = period;
        self.length = 0.0;

        self.excite(velocity, how, rng);
        self.z = 0.0;
        self.env = 1.0;
        self.release = 1.0;
        self.remaining = (seconds * self.rate) as i32;
        self.scoop = bend.scoop;
        self.vibrato = bend.vibrato;
        self.age = 0.0;
        self.active = true;
    }

    fn excite(&mut self, velocity: f32, how: &Pluck, rng: &mut Rng) {
        let mask = self.buf.len() - 1;
        let n = (self.period.round() as usize).clamp(4, mask - 4);
        let start = self.pos.wrapping_sub(n);
        for i in 0..self.buf.len() {
            self.buf[i] = 0.0;
        }
        let width = (how.pulse_ms * 0.001 * self.rate * (1.6 - 0.6 * velocity)).max(2.0);
        let half = width.ceil() as i32;
        let nf = n as f32;
        let taps = [(0.0, 1.0), (how.pick, -1.0), (how.pickup, -0.8), (how.pick + how.pickup, 0.8)];
        for (at, amp) in taps {
            let centre = at * nf;
            let base = centre.floor();
            for k in -half..=half {
                let d = (base + k as f32 - centre) / width;
                if d.abs() < 1.0 {
                    let idx = (base as i32 + k).rem_euclid(n as i32) as usize;
                    let shape = 0.5 + 0.5 * (std::f32::consts::PI * d).cos();
                    self.buf[start.wrapping_add(idx) & mask] += amp * shape;
                }
            }
        }
        let mut hiss = 0.0;
        for i in 0..n {
            hiss += 0.5 * (rng.bipolar() - hiss);
            self.buf[start.wrapping_add(i) & mask] += hiss * how.scratch;
        }
        let (mut sum, mut square) = (0.0, 0.0);
        for i in 0..n {
            sum += self.buf[start.wrapping_add(i) & mask];
        }
        let mean = sum / nf;
        for i in 0..n {
            let x = &mut self.buf[start.wrapping_add(i) & mask];
            *x -= mean;
            square += *x * *x;
        }
        let scale = 0.16 * velocity / (square / nf).sqrt().max(1e-6);
        for i in 0..n {
            self.buf[start.wrapping_add(i) & mask] *= scale;
        }
    }

    pub(crate) fn damp(&mut self, seconds: f32) {
        self.release = decay60(seconds, self.rate);
        self.remaining = i32::MAX;
    }

    pub(crate) fn silence(&mut self) {
        self.active = false;
    }

    pub(crate) fn render(&mut self, out: &mut Block, gain: f32, lfo: f32) {
        if !self.active {
            return;
        }
        let dt = BLOCK as f32 / self.rate;
        self.age += dt;
        self.scoop *= (-dt / 0.028).exp();
        let mut cents = self.scoop * 100.0;
        if self.vibrato {
            cents += 9.0 * lfo * ((self.age - 0.28) * 3.0).clamp(0.0, 1.0);
        }
        let mask = self.buf.len() - 1;
        let period = self.period * (-cents / 1200.0).exp2();
        let total = (period - self.filter_delay).clamp(3.0, (mask - 3) as f32);
        let glide = (total - self.length) / BLOCK as f32;
        let moving = glide.abs() > 1e-5 && self.length > 0.0;
        if !moving {
            self.length = total;
        }
        let (mut whole, mut taps) = lagrange(self.length);
        let (ga, gb) = (self.g * (1.0 - self.b), self.g * self.b);
        let mut peak = 0.0_f32;
        for o in out.iter_mut() {
            if moving {
                self.length += glide;
                (whole, taps) = lagrange(self.length);
            }
            let r = self.pos.wrapping_sub(whole);
            let x = taps[0] * self.buf[r.wrapping_add(1) & mask]
                + taps[1] * self.buf[r & mask]
                + taps[2] * self.buf[r.wrapping_sub(1) & mask]
                + taps[3] * self.buf[r.wrapping_sub(2) & mask];
            let y = ga * x + gb * self.z;
            self.z = x;
            self.buf[self.pos] = y;
            self.pos = (self.pos + 1) & mask;
            self.env *= self.release;
            let s = y * self.env;
            peak = peak.max(s.abs());
            *o += s * gain;
        }
        self.remaining = self.remaining.saturating_sub(BLOCK as i32);
        if self.remaining <= 0 {
            self.damp(0.09);
        }
        if peak < 2e-5 && self.age > 0.1 {
            self.active = false;
        }
    }
}

#[inline]
fn lagrange(length: f32) -> (usize, [f32; 4]) {
    let whole = length as usize;
    let d = 1.0 + (length - whole as f32);
    let (d1, d2, d3) = (d - 1.0, d - 2.0, d - 3.0);
    let taps = [-d1 * d2 * d3 / 6.0, d * d2 * d3 / 2.0, -d * d1 * d3 / 2.0, d * d1 * d2 / 6.0];
    (whole, taps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measure(note: f32, how: &Pluck, rate: f32) -> f32 {
        let mut voice = StringVoice::new(rate);
        voice.pluck(note, 0.8, 9.0, how, Bend::default(), &mut Rng::new(7));
        let mut wave = Vec::new();
        for _ in 0..(rate as usize / 2 / BLOCK) {
            let mut block = [0.0; BLOCK];
            voice.render(&mut block, 1.0, 0.0);
            wave.extend(block);
        }
        let hz = f64::from(midi_hz(note));
        let n = (rate * 0.2) as usize;
        let hop = (rate * 0.02) as usize;
        let phase = |start: usize| {
            let (mut re, mut im) = (0.0_f64, 0.0_f64);
            for i in 0..n {
                let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
                let p = std::f64::consts::TAU * hz * (start + i) as f64 / f64::from(rate);
                re += w * f64::from(wave[start + i]) * p.cos();
                im -= w * f64::from(wave[start + i]) * p.sin();
            }
            im.atan2(re)
        };
        let mut d = phase(4_000 + hop) - phase(4_000);
        d -= std::f64::consts::TAU * (d / std::f64::consts::TAU).round();
        let found = hz + d / std::f64::consts::TAU * f64::from(rate) / hop as f64;
        (1200.0 * (found / hz).log2()) as f32
    }

    #[test]
    fn strings_are_in_tune() {
        for rate in [44_100.0, 48_000.0] {
            for how in [&TWANG, &STRUM, &BASS, &KANTELE] {
                for note in [36, 40, 47, 52, 57, 62, 67, 72, 77, 81, 86] {
                    let cents = measure(note as f32, how, rate);
                    assert!(cents.abs() < 2.5, "note {note} is {cents} cents off at {rate}");
                }
            }
        }
    }
}
