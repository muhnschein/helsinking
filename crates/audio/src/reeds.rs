use crate::dsp::{BLOCK, Block, Tables, Wave, midi_hz, smooth};

#[derive(Clone, Copy, Default)]
struct Voice {
    note: i32,
    phase: [f32; 2],
    inc: [f32; 2],
    env: f32,
    target: f32,
    attack: f32,
    release: f32,
    left: i32,
}

pub(crate) struct Keyboard {
    rate: f32,
    wave: Wave,
    spread: f32,
    attack: f32,
    release: f32,
    voices: [Voice; 9],
}

impl Keyboard {
    pub(crate) fn new(rate: f32, wave: Wave, spread: f32, attack: f32, release: f32) -> Self {
        Self {
            rate,
            wave,
            spread,
            attack: smooth(attack, rate),
            release: smooth(release, rate),
            voices: [Voice::default(); 9],
        }
    }

    pub(crate) fn press(&mut self, note: i32, velocity: f32, seconds: f32) {
        let mut slot = 0;
        let mut best = f32::MAX;
        for (i, v) in self.voices.iter().enumerate() {
            let score = if v.note == note && v.env > 1e-4 { -1.0 } else { v.env + v.target };
            if score < best {
                best = score;
                slot = i;
            }
        }
        let hz = midi_hz(note as f32);
        let bend = (self.spread / 2400.0).exp2();
        let v = &mut self.voices[slot];
        v.note = note;
        v.inc = [hz * bend / self.rate, hz / bend / self.rate];
        v.target = velocity;
        v.attack = self.attack;
        v.release = self.release;
        v.left = ((seconds * self.rate) as i32 / BLOCK as i32).max(1);
    }

    pub(crate) fn release_all(&mut self) {
        for v in &mut self.voices {
            v.left = 0;
            v.target = 0.0;
        }
    }

    pub(crate) fn silence(&mut self) {
        self.voices = [Voice::default(); 9];
    }

    pub(crate) fn render(&mut self, tables: &Tables, out: &mut Block, gain: f32, bend: f32) {
        let table = tables.wave(self.wave);
        for v in &mut self.voices {
            if v.target == 0.0 && v.env < 1e-4 {
                v.env = 0.0;
                continue;
            }
            let slope = if v.target > v.env { v.attack } else { v.release };
            let inc = [v.inc[0] * bend, v.inc[1] * bend];
            for o in out.iter_mut() {
                v.env += slope * (v.target - v.env);
                let s = table.at(v.phase[0]) + table.at(v.phase[1]);
                v.phase[0] += inc[0];
                v.phase[1] += inc[1];
                *o += s * v.env * gain;
            }
            v.phase[0] = v.phase[0].fract();
            v.phase[1] = v.phase[1].fract();
            v.left -= 1;
            if v.left <= 0 {
                v.target = 0.0;
            }
        }
    }
}
