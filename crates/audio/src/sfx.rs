use crate::Sfx;
use crate::dsp::{BLOCK, Block, Rng, Svf, Tables, Wave, decay60, pan_gains};
use crate::string::{Bend, StringVoice, TWANG};

#[derive(Clone, Copy)]
enum Pass {
    Low,
    Band,
    High,
}

#[derive(Clone, Copy)]
enum Source {
    Tone(Wave),
    Noise(Pass, f32),
}

#[derive(Clone, Copy)]
struct Layer {
    source: Source,
    hz: [f32; 3],
    delay: f32,
    attack: f32,
    hold: f32,
    decay: f32,
    gain: f32,
    vibrato: (f32, f32),
}

const NOTHING: Layer = Layer {
    source: Source::Tone(Wave::Sine),
    hz: [440.0; 3],
    delay: 0.0,
    attack: 0.002,
    hold: 0.0,
    decay: 0.2,
    gain: 0.0,
    vibrato: (0.0, 0.0),
};

const fn tone(wave: Wave, hz: [f32; 3], gain: f32, hold: f32, decay: f32) -> Layer {
    Layer { source: Source::Tone(wave), hz, gain, hold, decay, ..NOTHING }
}

const fn flat(wave: Wave, hz: f32, gain: f32, hold: f32, decay: f32) -> Layer {
    tone(wave, [hz; 3], gain, hold, decay)
}

const fn noise(pass: Pass, q: f32, hz: [f32; 3], gain: f32, hold: f32, decay: f32) -> Layer {
    Layer { source: Source::Noise(pass, q), hz, gain, hold, decay, ..NOTHING }
}

impl Layer {
    const fn after(mut self, delay: f32) -> Self {
        self.delay = delay;
        self
    }

    const fn swell(mut self, attack: f32) -> Self {
        self.attack = attack;
        self
    }

    const fn shaken(mut self, rate: f32, depth: f32) -> Self {
        self.vibrato = (rate, depth);
        self
    }
}

use Pass::{Band, High, Low};
use Wave::{Horn, Organ, Reed, Sine};

struct Patch {
    layers: &'static [Layer],
    wet: f32,
    drops: f32,
    menu: bool,
}

const fn patch(layers: &'static [Layer], wet: f32) -> Patch {
    Patch { layers, wet, drops: 0.0, menu: false }
}

const fn menu(layers: &'static [Layer]) -> Patch {
    Patch { layers, wet: 0.12, drops: 0.0, menu: true }
}

const fn wet_patch(layers: &'static [Layer], drops: f32) -> Patch {
    Patch { layers, wet: 0.04, drops, menu: false }
}

static SPLASH: Patch = wet_patch(
    &[
        noise(Low, 0.7, [1_900.0, 900.0, 350.0], 0.75, 0.03, 0.45).swell(0.006),
        noise(High, 0.7, [3_000.0, 4_200.0, 5_200.0], 0.16, 0.05, 0.75).swell(0.03),
        tone(Sine, [150.0, 85.0, 52.0], 0.45, 0.0, 0.22),
    ],
    9.0,
);
static LANDING: Patch = wet_patch(
    &[
        tone(Sine, [190.0, 95.0, 48.0], 0.75, 0.01, 0.28),
        noise(Low, 0.8, [1_300.0, 600.0, 240.0], 0.95, 0.02, 0.34).swell(0.003),
        noise(High, 0.7, [2_600.0, 3_800.0, 5_000.0], 0.15, 0.08, 0.65).swell(0.05),
        flat(Sine, 286.0, 0.20, 0.0, 0.10),
        flat(Sine, 433.0, 0.10, 0.0, 0.07),
    ],
    6.0,
);
static LAUNCH: Patch = wet_patch(
    &[
        noise(Band, 0.9, [600.0, 1_600.0, 3_000.0], 0.65, 0.04, 0.35).swell(0.05),
        tone(Sine, [170.0, 260.0, 400.0], 0.16, 0.05, 0.20).swell(0.02),
    ],
    4.0,
);
static HIT: Patch = patch(
    &[
        tone(Sine, [230.0, 130.0, 80.0], 0.7, 0.0, 0.18),
        flat(Sine, 412.0, 0.34, 0.0, 0.11),
        flat(Sine, 688.0, 0.20, 0.0, 0.07),
        noise(Band, 0.8, [1_800.0, 1_200.0, 800.0], 0.55, 0.0, 0.07),
        noise(Low, 0.7, [900.0, 500.0, 300.0], 0.35, 0.02, 0.3).after(0.03),
    ],
    0.12,
);
static BOOST: Patch = patch(
    &[
        noise(Band, 1.2, [500.0, 2_400.0, 1_100.0], 0.75, 0.14, 0.7).swell(0.05),
        tone(Reed, [98.0, 196.0, 165.0], 0.20, 0.18, 0.4).swell(0.03),
        tone(Sine, [330.0, 990.0, 1_320.0], 0.13, 0.12, 0.3).swell(0.04),
        tone(Sine, [90.0, 60.0, 45.0], 0.5, 0.02, 0.25),
    ],
    0.10,
);
static PICKUP: Patch = patch(
    &[
        flat(Organ, 659.26, 0.20, 0.03, 0.10),
        flat(Organ, 987.77, 0.22, 0.05, 0.26).after(0.07),
        flat(Sine, 2_637.0, 0.07, 0.0, 0.30).after(0.07),
    ],
    0.18,
);
static ROULETTE: Patch = patch(
    &[
        flat(Sine, 1_250.0, 0.300, 0.0, 0.035),
        flat(Sine, 1_985.0, 0.150, 0.0, 0.025),
        noise(Band, 1.5, [3_000.0; 3], 0.210, 0.0, 0.012),
    ],
    0.03,
);
static ITEM_USE: Patch = patch(
    &[
        noise(Band, 1.6, [900.0, 2_200.0, 700.0], 0.42, 0.03, 0.22).swell(0.02),
        tone(Sine, [420.0, 880.0, 620.0], 0.26, 0.03, 0.14).swell(0.006),
        tone(Horn, [210.0, 440.0, 310.0], 0.06, 0.02, 0.12).swell(0.006),
    ],
    0.10,
);
static SHIELD: Patch = patch(
    &[
        tone(Sine, [440.0, 445.0, 440.0], 0.16, 0.25, 0.8).swell(0.05),
        tone(Sine, [659.3, 662.0, 659.3], 0.14, 0.22, 0.8).swell(0.05).after(0.06),
        tone(Sine, [880.0, 884.0, 880.0], 0.12, 0.20, 0.9).swell(0.05).after(0.12),
        flat(Sine, 1_318.5, 0.08, 0.15, 1.0).swell(0.05).after(0.18).shaken(6.0, 0.006),
        noise(Band, 4.0, [1_200.0, 3_600.0, 5_200.0], 0.16, 0.1, 0.5).swell(0.12),
    ],
    0.30,
);
static FREEZE: Patch = patch(
    &[
        tone(Sine, [3_520.0, 2_960.0, 2_637.0], 0.11, 0.02, 0.6),
        tone(Sine, [2_793.0, 2_489.0, 2_217.0], 0.11, 0.02, 0.7).after(0.05),
        tone(Sine, [4_699.0, 4_186.0, 3_951.0], 0.06, 0.0, 0.5).after(0.09),
        noise(High, 0.9, [5_500.0, 4_000.0, 6_500.0], 0.26, 0.05, 0.45).swell(0.01),
        noise(Band, 5.0, [2_400.0; 3], 0.5, 0.0, 0.02).after(0.11),
        noise(Band, 5.0, [3_300.0; 3], 0.5, 0.0, 0.02).after(0.17),
        noise(Band, 5.0, [1_900.0; 3], 0.6, 0.0, 0.03).after(0.26),
        tone(Sine, [160.0, 110.0, 70.0], 0.3, 0.0, 0.25),
    ],
    0.35,
);
static COUNTDOWN: Patch = patch(
    &[flat(Horn, 440.0, 0.238, 0.13, 0.10).swell(0.008), flat(Reed, 442.5, 0.182, 0.13, 0.10).swell(0.008)],
    0.16,
);
static GO: Patch = patch(
    &[
        tone(Horn, [830.0, 880.0, 880.0], 0.17, 0.42, 0.25).swell(0.008),
        flat(Reed, 659.26, 0.13, 0.42, 0.25).swell(0.008),
        flat(Reed, 442.5, 0.13, 0.42, 0.25).swell(0.008),
        noise(High, 0.7, [5_000.0; 3], 0.14, 0.02, 0.5),
    ],
    0.22,
);
static MENU_MOVE: Patch =
    menu(&[flat(Sine, 587.33, 0.272, 0.0, 0.06), flat(Sine, 1_760.0, 0.080, 0.0, 0.03)]);
static MENU_SELECT: Patch =
    menu(&[flat(Organ, 587.33, 0.224, 0.02, 0.08), flat(Organ, 880.0, 0.256, 0.03, 0.18).after(0.06)]);
static MENU_BACK: Patch =
    menu(&[flat(Organ, 587.33, 0.208, 0.02, 0.07), flat(Organ, 440.0, 0.224, 0.02, 0.13).after(0.06)]);
static HORN: Patch = patch(
    &[
        tone(Horn, [500.0, 523.3, 515.0], 0.19, 0.16, 0.07).swell(0.012),
        tone(Horn, [630.0, 659.3, 650.0], 0.16, 0.16, 0.07).swell(0.012),
        tone(Horn, [500.0, 523.3, 505.0], 0.19, 0.24, 0.09).swell(0.012).after(0.25),
        tone(Horn, [630.0, 659.3, 640.0], 0.16, 0.24, 0.09).swell(0.012).after(0.25),
    ],
    0.16,
);
static FERRY_HORN: Patch = patch(
    &[
        tone(Horn, [106.0, 110.0, 108.0], 0.30, 1.35, 0.7).swell(0.09),
        tone(Horn, [133.0, 138.6, 136.0], 0.24, 1.35, 0.7).swell(0.12),
        tone(Horn, [159.0, 164.8, 162.0], 0.16, 1.30, 0.7).swell(0.15),
        noise(Low, 0.7, [500.0; 3], 0.10, 1.3, 0.4).swell(0.1),
    ],
    0.40,
);
static GULL: Patch = patch(
    &[
        tone(Horn, [1_050.0, 1_560.0, 1_120.0], 0.220, 0.17, 0.12).swell(0.03).shaken(31.0, 0.03),
        tone(Horn, [1_150.0, 1_660.0, 1_050.0], 0.240, 0.20, 0.14).swell(0.03).shaken(29.0, 0.03).after(0.42),
        tone(Horn, [1_080.0, 1_500.0, 940.0], 0.180, 0.24, 0.18).swell(0.04).shaken(27.0, 0.035).after(0.88),
    ],
    0.25,
);
static BUOY: Patch = patch(
    &[
        flat(Sine, 392.0, 0.132, 0.0, 2.6),
        flat(Sine, 394.1, 0.072, 0.0, 2.4),
        flat(Sine, 787.0, 0.096, 0.0, 1.7),
        flat(Sine, 936.0, 0.084, 0.0, 1.2),
        flat(Sine, 1_178.0, 0.060, 0.0, 0.8),
        flat(Sine, 1_880.0, 0.042, 0.0, 0.4),
        noise(Band, 1.5, [2_600.0; 3], 0.150, 0.0, 0.02),
    ],
    0.25,
);
static JINGLE_ONLY: Patch = patch(&[noise(High, 0.7, [5_200.0; 3], 0.16, 0.02, 0.9)], 0.10);

fn patch_for(sfx: Sfx) -> &'static Patch {
    match sfx {
        Sfx::Splash => &SPLASH,
        Sfx::Landing => &LANDING,
        Sfx::Launch => &LAUNCH,
        Sfx::Hit => &HIT,
        Sfx::Boost => &BOOST,
        Sfx::Pickup => &PICKUP,
        Sfx::RouletteTick => &ROULETTE,
        Sfx::ItemUse => &ITEM_USE,
        Sfx::Shield => &SHIELD,
        Sfx::Freeze => &FREEZE,
        Sfx::Countdown => &COUNTDOWN,
        Sfx::Go => &GO,
        Sfx::Lap | Sfx::FinalLap | Sfx::FinishWin | Sfx::FinishOther => &JINGLE_ONLY,
        Sfx::MenuMove => &MENU_MOVE,
        Sfx::MenuSelect => &MENU_SELECT,
        Sfx::MenuBack => &MENU_BACK,
        Sfx::Horn => &HORN,
        Sfx::FerryHorn => &FERRY_HORN,
        Sfx::Gull => &GULL,
        Sfx::BuoyBell => &BUOY,
    }
}

type Lick = &'static [(f32, i32, f32, f32)];

static LAP_LICK: Lick =
    &[(0.0, 4, 0.8, 0.10), (0.10, 7, 0.9, 0.10), (0.20, 8, 0.8, 0.10), (0.30, 11, 1.0, 0.55)];
static FINAL_LICK: Lick = &[
    (0.00, 0, 0.8, 0.09),
    (0.08, 0, 0.7, 0.09),
    (0.16, 2, 0.8, 0.09),
    (0.24, 2, 0.7, 0.09),
    (0.32, 4, 0.85, 0.09),
    (0.40, 4, 0.7, 0.09),
    (0.48, 7, 0.9, 0.09),
    (0.56, 7, 0.7, 0.09),
    (0.64, 9, 0.9, 0.09),
    (0.72, 9, 0.7, 0.09),
    (0.80, 11, 1.0, 0.9),
    (0.80, 7, 0.8, 0.9),
];
static WIN_LICK: Lick = &[
    (0.00, 0, 0.9, 0.34),
    (0.36, 4, 0.9, 0.34),
    (0.72, 3, 0.8, 0.10),
    (0.84, 4, 0.8, 0.10),
    (0.96, 7, 1.0, 0.22),
    (1.20, 9, 0.9, 0.22),
    (1.44, 11, 1.0, 1.6),
    (1.47, 9, 0.8, 1.6),
    (1.50, 7, 0.8, 1.6),
];
static DONE_LICK: Lick = &[
    (0.00, 0, 0.85, 0.34),
    (0.36, 4, 0.85, 0.34),
    (0.72, 3, 0.75, 0.22),
    (0.96, 2, 0.8, 0.22),
    (1.20, 0, 0.9, 1.3),
    (1.23, 4, 0.6, 1.3),
];

const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];

fn scale_note(key: (i32, bool), step: i32) -> i32 {
    let scale = if key.1 { MINOR } else { MAJOR };
    let root = 55 + (key.0 - 7).rem_euclid(12);
    root + 12 * step.div_euclid(7) + scale[step.rem_euclid(7) as usize]
}

struct Voice {
    layer: Layer,
    time: f32,
    phase: f32,
    vibrato: f32,
    env: f32,
    decay: f32,
    attack: f32,
    filter: Svf,
    gains: (f32, f32),
    wet: f32,
    menu: bool,
    live: bool,
}

pub(crate) struct Effects {
    rate: f32,
    voices: Vec<Voice>,
    rng: Rng,
    lick: Lick,
    lick_time: f32,
    lick_next: usize,
    lick_gain: f32,
    lick_key: (i32, bool),
    strings: [StringVoice; 4],
    string_turn: usize,
    cabinet: Svf,
}

const VOICES: usize = 48;

impl Effects {
    pub(crate) fn new(rate: f32) -> Self {
        Self {
            rate,
            voices: (0..VOICES)
                .map(|_| Voice {
                    layer: NOTHING,
                    time: 0.0,
                    phase: 0.0,
                    vibrato: 0.0,
                    env: 0.0,
                    decay: 0.0,
                    attack: 0.0,
                    filter: Svf::default(),
                    gains: (0.0, 0.0),
                    wet: 0.0,
                    menu: false,
                    live: false,
                })
                .collect(),
            rng: Rng::new(0x5F15_0001),
            lick: &[],
            lick_time: 0.0,
            lick_next: 0,
            lick_gain: 0.0,
            lick_key: (9, true),
            strings: std::array::from_fn(|_| StringVoice::new(rate)),
            string_turn: 0,
            cabinet: Svf::new(5_200.0, 0.75, rate),
        }
    }

    fn spawn(&mut self, layer: Layer, strength: f32, pan: f32, patch: &Patch) {
        let mut slot = 0;
        let mut best = f32::MAX;
        for (i, v) in self.voices.iter().enumerate() {
            let score = if v.live { (v.env + 0.05) * v.layer.gain } else { -1.0 };
            if score < best {
                best = score;
                slot = i;
            }
        }
        let (l, r) = pan_gains(pan);
        let gain = 0.25 + 0.75 * strength;
        let v = &mut self.voices[slot];
        v.time = -layer.delay;
        v.phase = 0.0;
        v.vibrato = 0.0;
        v.env = 0.0;
        v.decay = decay60(layer.decay, self.rate);
        v.attack = 1.0 / (layer.attack * self.rate).max(1.0);
        v.filter.clear();
        v.gains = (gain * l, gain * r);
        v.wet = patch.wet;
        v.menu = patch.menu;
        v.live = true;
        v.layer = layer;
    }

    pub(crate) fn play(&mut self, sfx: Sfx, strength: f32, pan: f32, key: (i32, bool)) {
        let patch = patch_for(sfx);
        let vary = match sfx {
            Sfx::Splash | Sfx::Landing | Sfx::Launch | Sfx::Hit | Sfx::Gull => 0.12,
            Sfx::ItemUse | Sfx::Boost => 0.04,
            _ => 0.0,
        };
        let shift = (vary * self.rng.bipolar()).exp2();
        for layer in patch.layers {
            let mut layer = *layer;
            for hz in &mut layer.hz {
                *hz *= shift;
                if matches!(layer.source, Source::Noise(..)) {
                    *hz *= 0.75 + 0.35 * strength;
                }
            }
            self.spawn(layer, strength, pan, patch);
        }
        for _ in 0..(patch.drops * (0.3 + 0.7 * strength)) as usize {
            let hz = 520.0 + 1_500.0 * self.rng.unit() * self.rng.unit() + 300.0 * self.rng.unit();
            let drop = tone(
                Sine,
                [hz, hz * 1.25, hz * 1.7],
                0.10 * (0.4 + 0.6 * self.rng.unit()),
                0.0,
                0.05 + 0.05 * self.rng.unit(),
            )
            .after(0.05 + 0.5 * self.rng.unit());
            let at = (pan + 0.5 * self.rng.bipolar()).clamp(-1.0, 1.0);
            self.spawn(drop, strength, at, patch);
        }
        let lick = match sfx {
            Sfx::Lap => LAP_LICK,
            Sfx::FinalLap => FINAL_LICK,
            Sfx::FinishWin => WIN_LICK,
            Sfx::FinishOther => DONE_LICK,
            _ => return,
        };
        self.lick = lick;
        self.lick_time = 0.0;
        self.lick_next = 0;
        self.lick_gain = 0.4 + 0.6 * strength;
        self.lick_key = key;
    }

    pub(crate) fn lick_active(&self) -> bool {
        self.lick_next < self.lick.len()
    }

    pub(crate) fn render(
        &mut self,
        tables: &Tables,
        world: &mut [Block; 2],
        menus: &mut [Block; 2],
        send: &mut Block,
        paused: bool,
    ) {
        let dt = 1.0 / self.rate;
        let block_time = BLOCK as f32 * dt;
        for v in &mut self.voices {
            if !v.live || (paused && !v.menu) {
                continue;
            }
            if v.time < -block_time {
                v.time += block_time;
                continue;
            }
            let layer = &v.layer;
            let span = layer.attack + layer.hold + layer.decay * 0.6;
            let at = (v.time.max(0.0) / span).min(1.0) * 2.0;
            let leg = at as usize;
            let (a, b) = (layer.hz[leg.min(1)], layer.hz[(leg + 1).min(2)]);
            let hz = a * (b / a).powf(if leg >= 2 { 1.0 } else { at - leg as f32 });
            v.vibrato = (v.vibrato + layer.vibrato.0 * block_time).fract();
            let sine = tables.wave(Wave::Sine);
            let hz = hz * (1.0 + layer.vibrato.1 * sine.at(v.vibrato));
            let held = layer.attack + layer.hold;
            let mut mono = [0.0; BLOCK];
            for x in &mut mono {
                v.time += dt;
                if v.time < 0.0 {
                    continue;
                }
                if v.time < held {
                    v.env = (v.env + v.attack).min(1.0);
                } else {
                    v.env *= v.decay;
                }
                *x = v.env * layer.gain;
            }
            match layer.source {
                Source::Tone(wave) => {
                    let table = tables.wave(wave);
                    let step = hz * dt;
                    for x in &mut mono {
                        v.phase += step;
                        *x *= table.at(v.phase);
                    }
                    v.phase = v.phase.fract();
                }
                Source::Noise(pass, q) => {
                    v.filter.set(hz, q, self.rate);
                    for x in &mut mono {
                        let (low, band, high) = v.filter.tick(self.rng.bipolar());
                        *x *= match pass {
                            Low => low,
                            Band => band,
                            High => high,
                        };
                    }
                }
            }
            if v.time > held && v.env < 3e-4 {
                v.live = false;
            }
            let bus = if v.menu { &mut *menus } else { &mut *world };
            for (i, x) in mono.iter().enumerate() {
                bus[0][i] += x * v.gains.0;
                bus[1][i] += x * v.gains.1;
                send[i] += x * v.wet * v.gains.0.max(v.gains.1);
            }
        }
        self.render_lick(world, send, block_time, paused);
    }

    fn render_lick(&mut self, world: &mut [Block; 2], send: &mut Block, dt: f32, paused: bool) {
        if paused {
            return;
        }
        while let Some(&(at, step, velocity, length)) = self.lick.get(self.lick_next) {
            if at > self.lick_time {
                break;
            }
            self.lick_next += 1;
            self.string_turn = (self.string_turn + 1) % self.strings.len();
            let note = scale_note(self.lick_key, step) as f32;
            let bend = Bend { scoop: 0.0, vibrato: length > 0.5 };
            let string = &mut self.strings[self.string_turn];
            string.pluck(note, velocity, length, &TWANG, bend, &mut self.rng);
        }
        self.lick_time += dt;
        let mut mono = [0.0; BLOCK];
        for s in &mut self.strings {
            s.render(&mut mono, self.lick_gain, 0.0);
        }
        for (i, x) in mono.iter().enumerate() {
            let (low, _, _) = self.cabinet.tick(crate::dsp::saturate(x * 2.6) * 0.75);
            world[0][i] += low;
            world[1][i] += low;
            send[i] += low * 0.35;
        }
    }
}
