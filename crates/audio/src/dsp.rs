pub(crate) const BLOCK: usize = 32;

pub(crate) type Block = [f32; BLOCK];

const TABLE: usize = 2048;

pub(crate) struct Table(Box<[f32]>);

impl Table {
    fn from_harmonics(partials: &[(f32, f32)]) -> Self {
        let mut data: Vec<f32> = (0..=TABLE)
            .map(|i| {
                let t = i as f32 / TABLE as f32;
                partials.iter().map(|&(n, a)| a * (std::f32::consts::TAU * (t * n).fract()).sin()).sum()
            })
            .collect();
        let peak = data.iter().fold(1e-9_f32, |m, x| m.max(x.abs()));
        for x in &mut data {
            *x /= peak;
        }
        Self(data.into_boxed_slice())
    }

    #[inline]
    pub(crate) fn at(&self, phase: f32) -> f32 {
        let x = phase * TABLE as f32;
        let i = x as usize;
        let frac = x - i as f32;
        let i = i & (TABLE - 1);
        let (a, b) = (self.0[i], self.0[i + 1]);
        a + (b - a) * frac
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wave {
    Sine,
    Organ,
    Reed,
    Horn,
    Pad,
}

pub(crate) struct Tables {
    waves: [Table; 5],
}

impl Tables {
    pub(crate) fn new() -> Self {
        let reed: Vec<(f32, f32)> = (1..=14)
            .map(|n| {
                let n = n as f32;
                let bump = 1.0 + 1.2 * (-(n - 3.5) * (n - 3.5) / 6.0).exp();
                (n, bump / n.powf(1.15))
            })
            .collect();
        let horn: Vec<(f32, f32)> = (1..=12).map(|n| (n as f32, 1.0 / (n as f32).powf(0.85))).collect();
        let pad: Vec<(f32, f32)> = (1..=8).map(|n| (n as f32, 1.0 / (n as f32).powf(1.7))).collect();
        Self {
            waves: [
                Table::from_harmonics(&[(1.0, 1.0)]),
                Table::from_harmonics(&[
                    (1.0, 1.0),
                    (2.0, 0.7),
                    (3.0, 0.45),
                    (4.0, 0.35),
                    (6.0, 0.2),
                    (8.0, 0.22),
                ]),
                Table::from_harmonics(&reed),
                Table::from_harmonics(&horn),
                Table::from_harmonics(&pad),
            ],
        }
    }

    #[inline]
    pub(crate) fn wave(&self, wave: Wave) -> &Table {
        &self.waves[wave as usize]
    }
}

#[derive(Clone)]
pub(crate) struct Rng(u32);

impl Rng {
    pub(crate) fn new(seed: u32) -> Self {
        Self(seed | 1)
    }

    #[inline]
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    #[inline]
    pub(crate) fn bipolar(&mut self) -> f32 {
        self.next().cast_signed() as f32 * (1.0 / 2_147_483_648.0)
    }

    #[inline]
    pub(crate) fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
}

pub(crate) fn decay60(seconds: f32, rate: f32) -> f32 {
    (-6.907_755 / (seconds.max(1e-4) * rate)).exp()
}

pub(crate) fn smooth(seconds: f32, rate: f32) -> f32 {
    1.0 - (-1.0 / (seconds.max(1e-4) * rate)).exp()
}

#[derive(Clone, Copy, Default)]
pub(crate) struct OnePole {
    z: f32,
    a: f32,
}

impl OnePole {
    pub(crate) fn new(cutoff: f32, rate: f32) -> Self {
        let mut f = Self::default();
        f.set(cutoff, rate);
        f
    }

    pub(crate) fn set(&mut self, cutoff: f32, rate: f32) {
        self.a = 1.0 - (-std::f32::consts::TAU * cutoff / rate).exp();
    }

    #[inline]
    pub(crate) fn low(&mut self, x: f32) -> f32 {
        self.z += self.a * (x - self.z);
        self.z
    }

    #[inline]
    pub(crate) fn high(&mut self, x: f32) -> f32 {
        x - self.low(x)
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Svf {
    ic1: f32,
    ic2: f32,
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
}

impl Svf {
    pub(crate) fn new(cutoff: f32, q: f32, rate: f32) -> Self {
        let mut f = Self::default();
        f.set(cutoff, q, rate);
        f
    }

    pub(crate) fn set(&mut self, cutoff: f32, q: f32, rate: f32) {
        let g = (std::f32::consts::PI * (cutoff / rate).clamp(0.0002, 0.45)).tan();
        self.k = 1.0 / q;
        self.a1 = 1.0 / (1.0 + g * (g + self.k));
        self.a2 = g * self.a1;
        self.a3 = g * self.a2;
    }

    #[inline]
    pub(crate) fn tick(&mut self, x: f32) -> (f32, f32, f32) {
        let v3 = x - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        let band = self.k * v1;
        (v2, band, x - band - v2)
    }

    pub(crate) fn clear(&mut self) {
        self.ic1 = 0.0;
        self.ic2 = 0.0;
    }
}

#[inline]
pub(crate) fn saturate(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

pub(crate) fn pan_gains(pan: f32) -> (f32, f32) {
    let angle = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (angle.cos() * std::f32::consts::SQRT_2, angle.sin() * std::f32::consts::SQRT_2)
}

pub(crate) fn smoothstep(lo: f32, hi: f32, x: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn midi_hz(note: f32) -> f32 {
    440.0 * ((note - 69.0) / 12.0).exp2()
}

pub(crate) struct Delay {
    buf: Box<[f32]>,
    pos: usize,
}

impl Delay {
    pub(crate) fn new(min_len: usize) -> Self {
        Self { buf: vec![0.0; min_len.max(4).next_power_of_two()].into_boxed_slice(), pos: 0 }
    }

    #[inline]
    pub(crate) fn push(&mut self, x: f32) {
        self.buf[self.pos] = x;
        self.pos = (self.pos + 1) & (self.buf.len() - 1);
    }

    #[inline]
    pub(crate) fn read(&self, delay: usize) -> f32 {
        let mask = self.buf.len() - 1;
        self.buf[self.pos.wrapping_sub(delay) & mask]
    }
}

pub(crate) struct Spring {
    input_low: OnePole,
    input_high: OnePole,
    tanks: [Tank; 2],
    tick: f32,
}

struct Tank {
    chain: Vec<AllPass>,
    delay: Delay,
    len: usize,
    damp: OnePole,
    feedback: f32,
}

struct AllPass {
    delay: Delay,
    len: usize,
    a: f32,
}

impl AllPass {
    #[inline]
    fn tick(&mut self, x: f32) -> f32 {
        let d = self.delay.read(self.len);
        let v = x - self.a * d;
        self.delay.push(v);
        d + self.a * v
    }
}

impl Spring {
    pub(crate) fn new(rate: f32) -> Self {
        let tank = |ms: f32, stretch: &[f32]| {
            let len = (ms * 0.001 * rate) as usize;
            Tank {
                chain: stretch
                    .iter()
                    .map(|&s| {
                        let len = ((s * rate / 48_000.0) as usize).max(1);
                        AllPass { delay: Delay::new(len + 1), len, a: 0.62 }
                    })
                    .collect(),
                delay: Delay::new(len + 1),
                len,
                damp: OnePole::new(3_800.0, rate),
                feedback: 0.66,
            }
        };
        Self {
            input_low: OnePole::new(4_800.0, rate),
            input_high: OnePole::new(170.0, rate),
            tanks: [
                tank(33.1, &[5.0, 5.0, 7.0, 7.0, 9.0, 11.0, 143.0, 379.0]),
                tank(41.7, &[5.0, 6.0, 7.0, 8.0, 9.0, 12.0, 167.0, 431.0]),
            ],
            tick: 1e-15,
        }
    }

    pub(crate) fn process(&mut self, send: &Block, left: &mut Block, right: &mut Block) {
        for i in 0..BLOCK {
            self.tick = -self.tick;
            let x = self.input_low.low(self.input_high.high(send[i])) + self.tick;
            let mut wet = [0.0; 2];
            for (tank, out) in self.tanks.iter_mut().zip(&mut wet) {
                let back = tank.damp.low(tank.delay.read(tank.len));
                let mut v = x + back * tank.feedback;
                for stage in &mut tank.chain {
                    v = stage.tick(v);
                }
                tank.delay.push(v);
                *out = v;
            }
            left[i] += wet[0] * 0.8 + wet[1] * 0.2;
            right[i] += wet[1] * 0.8 + wet[0] * 0.2;
        }
    }
}

pub(crate) struct Limiter {
    held: [Block; 2],
    held_need: f32,
    gain: f32,
    release: f32,
}

const CEILING: f32 = 0.95;

impl Limiter {
    pub(crate) fn new(rate: f32) -> Self {
        Self {
            held: [[0.0; BLOCK]; 2],
            held_need: 1.0,
            gain: 1.0,
            release: smooth(0.12, rate / BLOCK as f32),
        }
    }

    pub(crate) fn process(&mut self, left: &mut Block, right: &mut Block) {
        let peak = left.iter().chain(right.iter()).fold(0.0_f32, |m, x| m.max(x.abs()));
        let need = if peak > CEILING { CEILING / peak } else { 1.0 };
        let relaxed = self.gain + (1.0 - self.gain) * self.release;
        let target = relaxed.min(self.held_need).min(need);
        let step = (target - self.gain) / BLOCK as f32;
        for i in 0..BLOCK {
            self.gain += step;
            for (channel, held) in [&mut *left, &mut *right].into_iter().zip(&mut self.held) {
                let out = held[i] * self.gain;
                held[i] = channel[i];
                channel[i] = if out.is_finite() { out.clamp(-1.0, 1.0) } else { 0.0 };
            }
        }
        self.gain = target;
        self.held_need = need;
    }
}
