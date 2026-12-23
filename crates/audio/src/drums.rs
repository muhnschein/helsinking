use crate::dsp::{Block, Rng, Svf, Tables, Wave, decay60};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Drum {
    Kick,
    Snare,
    Hat,
    OpenHat,
    Ride,
    Crash,
    HighTom,
    LowTom,
    Tambourine,
}

const COUNT: usize = 9;

#[derive(Clone, Copy, Default)]
struct Hit {
    level: f32,
    noise: f32,
    phase: f32,
    phase2: f32,
    sweep: f32,
}

pub(crate) struct Kit {
    rate: f32,
    hits: [Hit; COUNT],
    snare_filter: Svf,
    hat_filter: Svf,
    metal_filter: Svf,
    tamb_filter: Svf,
    rng: Rng,
    decays: [(f32, f32); COUNT],
    sweep_decay: f32,
}

impl Kit {
    pub(crate) fn new(rate: f32) -> Self {
        let d = |tone: f32, noise: f32| (decay60(tone, rate), decay60(noise, rate));
        Self {
            rate,
            hits: [Hit::default(); COUNT],
            snare_filter: Svf::new(2_400.0, 0.6, rate),
            hat_filter: Svf::new(8_200.0, 0.8, rate),
            metal_filter: Svf::new(5_600.0, 0.7, rate),
            tamb_filter: Svf::new(9_000.0, 2.2, rate),
            rng: Rng::new(0x5EA5_1DE5),
            decays: [
                d(0.34, 0.02),
                d(0.16, 0.24),
                d(0.05, 0.06),
                d(0.2, 0.42),
                d(1.1, 0.5),
                d(1.6, 1.9),
                d(0.42, 0.05),
                d(0.55, 0.06),
                d(0.05, 0.13),
            ],
            sweep_decay: decay60(0.09, rate),
        }
    }

    pub(crate) fn hit(&mut self, drum: Drum, velocity: f32) {
        let hit = &mut self.hits[drum as usize];
        hit.level = velocity;
        hit.noise = velocity;
        hit.sweep = 1.0;
        if !matches!(drum, Drum::Ride | Drum::Crash) {
            hit.phase = 0.0;
            hit.phase2 = 0.0;
        }
        if drum == Drum::Hat {
            self.hits[Drum::OpenHat as usize].noise *= 0.2;
        }
    }

    pub(crate) fn silence(&mut self) {
        self.hits = [Hit::default(); COUNT];
        self.snare_filter.clear();
        self.hat_filter.clear();
        self.metal_filter.clear();
        self.tamb_filter.clear();
    }

    pub(crate) fn render(&mut self, tables: &Tables, skins: &mut Block, metal: &mut Block, tamb: &mut Block) {
        let sine = tables.wave(Wave::Sine);
        let step = 1.0 / self.rate;
        for (drum, base, drop, gain) in [
            (Drum::Kick, 54.0, 150.0, 1.05),
            (Drum::HighTom, 168.0, 70.0, 0.6),
            (Drum::LowTom, 108.0, 60.0, 0.75),
        ] {
            let (tone, noise) = self.decays[drum as usize];
            let hit = &mut self.hits[drum as usize];
            if hit.level < 1e-4 {
                continue;
            }
            for o in skins.iter_mut() {
                hit.phase += (base + drop * hit.sweep * hit.sweep) * step;
                hit.sweep *= self.sweep_decay;
                let body = sine.at(hit.phase) + 0.25 * sine.at(hit.phase * 2.0);
                *o += (body * hit.level + 0.5 * self.rng.bipolar() * hit.noise) * gain;
                hit.level *= tone;
                hit.noise *= noise;
            }
            hit.phase = hit.phase.fract();
        }

        let (tone, noise) = self.decays[Drum::Snare as usize];
        let hit = &mut self.hits[Drum::Snare as usize];
        if hit.level + hit.noise > 1e-4 {
            for o in skins.iter_mut() {
                hit.phase += (186.0 + 50.0 * hit.sweep) * step;
                hit.phase2 += 331.0 * step;
                hit.sweep *= self.sweep_decay;
                let (_, band, high) = self.snare_filter.tick(self.rng.bipolar() * hit.noise);
                let shell = sine.at(hit.phase) + 0.6 * sine.at(hit.phase2);
                *o += 0.34 * shell * hit.level + 0.62 * band + 0.2 * high;
                hit.level *= tone;
                hit.noise *= noise;
            }
            hit.phase = hit.phase.fract();
            hit.phase2 = hit.phase2.fract();
        }

        let closed = self.decays[Drum::Hat as usize].1;
        let open = self.decays[Drum::OpenHat as usize].1;
        let (mut c, mut p) = (self.hits[Drum::Hat as usize].noise, self.hits[Drum::OpenHat as usize].noise);
        if c + p > 1e-4 {
            for o in metal.iter_mut() {
                let (_, _, high) = self.hat_filter.tick(self.rng.bipolar() * (c + 0.7 * p));
                *o += 0.42 * high;
                c *= closed;
                p *= open;
            }
            self.hits[Drum::Hat as usize].noise = c;
            self.hits[Drum::OpenHat as usize].noise = p;
        }

        for (drum, ping, wash) in [(Drum::Ride, 0.10, 0.10), (Drum::Crash, 0.03, 0.34)] {
            let (tone, noise) = self.decays[drum as usize];
            let hit = &mut self.hits[drum as usize];
            if hit.level + hit.noise < 1e-4 {
                continue;
            }
            for o in metal.iter_mut() {
                hit.phase += 3_170.0 * step;
                hit.phase2 += 4_483.0 * step;
                let bell = sine.at(1.0 + hit.phase + 0.35 * sine.at(hit.phase2));
                let (_, band, high) = self.metal_filter.tick(self.rng.bipolar() * hit.noise);
                *o += ping * bell * hit.level + wash * (band + 0.6 * high);
                hit.level *= tone;
                hit.noise *= noise;
            }
            hit.phase = hit.phase.fract();
            hit.phase2 = hit.phase2.fract();
        }

        let decay = self.decays[Drum::Tambourine as usize].1;
        let hit = &mut self.hits[Drum::Tambourine as usize];
        if hit.noise > 1e-4 {
            for o in tamb.iter_mut() {
                let (_, band, _) = self.tamb_filter.tick(self.rng.bipolar() * hit.noise);
                *o += 0.8 * band;
                hit.noise *= decay;
            }
        }
    }
}
