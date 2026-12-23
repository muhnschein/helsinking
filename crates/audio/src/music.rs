use crate::Track;
use crate::drums::Kit;
use crate::dsp::{
    BLOCK, Block, Delay, OnePole, Rng, Svf, Tables, Wave, pan_gains, saturate, smooth, smoothstep,
};
use crate::reeds::Keyboard;
use crate::score::{Lead, PPQ, Play, Score, Song, compile};
use crate::songs::song;
use crate::string::{BASS, Bend, KANTELE, MUTED, STRUM, StringVoice, TWANG};

const FINAL_LIFT: i32 = 2;
const FINAL_TEMPO: f64 = 1.1;

#[derive(Clone, Copy)]
enum Bus {
    Lead,
    Rhythm,
    Bass,
    Skins,
    Metal,
    Tamb,
    Organ,
}
const BUSES: usize = 10;

const MIX: [(f32, f32, f32); BUSES] = [
    (1.0, 0.0, 0.34),
    (0.92, 0.38, 0.16),
    (1.05, 0.0, 0.0),
    (0.40, -0.06, 0.06),
    (0.52, 0.18, 0.02),
    (0.40, -0.42, 0.05),
    (0.034, -0.36, 0.10),
    (0.085, -0.22, 0.16),
    (0.027, 0.0, 0.35),
    (0.60, 0.46, 0.40),
];

#[derive(Clone, Copy)]
pub(crate) struct MusicControl {
    pub(crate) track: Option<Track>,
    pub(crate) generation: u32,
    pub(crate) intensity: f32,
    pub(crate) final_lap: bool,
}

pub(crate) struct Music {
    rate: f32,
    scores: Vec<Score>,
    current: Option<Track>,
    generation: u32,
    fade: f32,
    position: f64,
    next: usize,
    loops: u32,
    lifted: bool,
    layers: [f32; BUSES],
    lead: [StringVoice; 2],
    lead_turn: usize,
    lead_boost: f32,
    rhythm: [StringVoice; 4],
    bass: StringVoice,
    kantele: Vec<StringVoice>,
    kantele_turn: usize,
    organ: Keyboard,
    accordion: Keyboard,
    pad: Keyboard,
    kit: Kit,
    rng: Rng,
    lfo: f32,
    tremolo: f32,
    pre: OnePole,
    presence: Svf,
    cabinet: [OnePole; 2],
    rhythm_low: OnePole,
    rhythm_high: OnePole,
    bass_low: OnePole,
    bass_edge: OnePole,
    pad_low: OnePole,
    echo: Delay,
    echo_damp: OnePole,
}

impl Music {
    pub(crate) fn new(rate: f32) -> Self {
        let string = || StringVoice::new(rate);
        Self {
            rate,
            scores: Track::ALL.iter().map(|t| compile(song(*t))).collect(),
            current: None,
            generation: 0,
            fade: 1.0,
            position: 0.0,
            next: 0,
            loops: 0,
            lifted: false,
            layers: [0.0; BUSES],
            lead: [string(), string()],
            lead_turn: 0,
            lead_boost: 1.0,
            rhythm: [string(), string(), string(), string()],
            bass: string(),
            kantele: (0..12).map(|_| string()).collect(),
            kantele_turn: 0,
            organ: Keyboard::new(rate, Wave::Organ, 3.0, 0.004, 0.02),
            accordion: Keyboard::new(rate, Wave::Reed, 13.0, 0.022, 0.045),
            pad: Keyboard::new(rate, Wave::Pad, 9.0, 0.45, 0.5),
            kit: Kit::new(rate),
            rng: Rng::new(0x71E5),
            lfo: 0.0,
            tremolo: 0.0,
            pre: OnePole::new(95.0, rate),
            presence: Svf::new(2_700.0, 0.9, rate),
            cabinet: [OnePole::new(6_500.0, rate), OnePole::new(7_500.0, rate)],
            rhythm_low: OnePole::new(5_000.0, rate),
            rhythm_high: OnePole::new(180.0, rate),
            bass_low: OnePole::new(2_600.0, rate),
            bass_edge: OnePole::new(260.0, rate),
            pad_low: OnePole::new(1_900.0, rate),
            echo: Delay::new((rate * 0.9) as usize),
            echo_damp: OnePole::new(2_800.0, rate),
        }
    }

    pub(crate) fn key(&self) -> (i32, bool) {
        self.current.map_or((9, true), |t| {
            let (class, minor) = song(t).key;
            let lift = if self.lifted { FINAL_LIFT } else { 0 };
            ((class + lift) % 12, minor)
        })
    }

    fn start(&mut self, control: &MusicControl) {
        self.current = control.track;
        self.generation = control.generation;
        self.fade = 1.0;
        self.position = 0.0;
        self.next = 0;
        self.loops = 0;
        self.lifted = control.final_lap;
        self.layers = layer_targets(control.intensity);
        let strings = self.lead.iter_mut().chain(&mut self.rhythm);
        for s in strings.chain(&mut self.kantele) {
            s.silence();
        }
        self.bass.silence();
        self.organ.silence();
        self.accordion.silence();
        self.pad.silence();
        self.kit.silence();
    }

    fn play_due(&mut self, control: &MusicControl, ticks_per_second: f64) {
        let Some(track) = self.current else { return };
        loop {
            let Some(event) = self.scores[track as usize].events.get(self.next).copied() else {
                return;
            };
            if f64::from(event.tick) > self.position {
                return;
            }
            self.next += 1;
            let lift = if self.lifted { FINAL_LIFT } else { 0 };
            let note = event.note + lift;
            let pitch = note as f32;
            let seconds = (f64::from(event.length) / ticks_per_second) as f32;
            let v = event.velocity;
            let rng = &mut self.rng;
            match event.play {
                Play::Bar => {
                    if self.lifted != control.final_lap {
                        self.lifted = control.final_lap;
                        self.kit.hit(crate::drums::Drum::Crash, 0.9);
                        self.pad.release_all();
                    }
                }
                Play::Lead { voice, scoop } => {
                    let bend =
                        Bend { scoop: if scoop { -1.0 } else { 0.0 }, vibrato: event.length >= PPQ * 3 / 2 };
                    match voice {
                        Lead::Guitar => {
                            self.lead[self.lead_turn].damp(0.05);
                            self.lead_turn ^= 1;
                            self.lead_boost = 1.0 + ((pitch - 60.0) * 0.012).clamp(-0.1, 0.25);
                            let slot = &mut self.lead[self.lead_turn];
                            slot.pluck(pitch, v, seconds * 0.97, &TWANG, bend, rng);
                        }
                        Lead::Kantele => {
                            self.kantele_turn = (self.kantele_turn + 1) % 4;
                            let slot = &mut self.kantele[8 + self.kantele_turn];
                            slot.pluck(pitch, 1.0, seconds + 0.5, &KANTELE, bend, rng);
                        }
                        Lead::Accordion => self.accordion.press(note, v * 1.5, seconds * 0.94),
                    }
                }
                Play::Harmony => {
                    let level = smoothstep(0.55, 0.85, control.intensity);
                    if level > 0.05 {
                        self.accordion.press(note, v * 0.62 * level, seconds * 0.92);
                    }
                }
                Play::Counter => {
                    let level = smoothstep(0.3, 0.65, control.intensity);
                    if level > 0.05 {
                        self.accordion.press(note, v * 0.72 * level, seconds * 0.95);
                    }
                }
                Play::Strum { string, muted } => {
                    let how = if muted { &MUTED } else { &STRUM };
                    let slot = &mut self.rhythm[usize::from(string) & 3];
                    slot.pluck(pitch, v, seconds, how, Bend::default(), rng);
                }
                Play::Bass => self.bass.pluck(pitch, v, seconds, &BASS, Bend::default(), rng),
                Play::Organ => self.organ.press(note, v, seconds * 0.98),
                Play::Pad => self.pad.press(note, v, seconds),
                Play::Arp { string } => self.kantele[usize::from(string) & 7].pluck(
                    pitch,
                    v,
                    seconds,
                    &KANTELE,
                    Bend::default(),
                    rng,
                ),
                Play::Drum(drum) => self.kit.hit(drum, v),
            }
        }
    }

    pub(crate) fn render(
        &mut self,
        tables: &Tables,
        control: &MusicControl,
        out: [&mut Block; 2],
        send: &mut Block,
        volume: f32,
    ) {
        if self.current != control.track || self.generation != control.generation {
            self.fade -= BLOCK as f32 / (self.rate * 0.22);
            if self.current.is_none() || self.fade <= 0.0 {
                self.start(control);
            }
        }
        let Some(track) = self.current else { return };
        let song = song(track);
        let tempo = if self.lifted { FINAL_TEMPO } else { 1.0 };
        let ticks_per_second = f64::from(song.bpm) * f64::from(PPQ) / 60.0 * tempo;
        self.play_due(control, ticks_per_second);
        self.position += ticks_per_second * BLOCK as f64 / f64::from(self.rate);
        let score = &self.scores[track as usize];
        if self.position >= f64::from(score.end) && self.next >= score.events.len() {
            self.position -= f64::from(score.end - score.loop_start);
            self.next = score.loop_event;
            self.loops += 1;
        }

        let mut bus = [[0.0; BLOCK]; BUSES];
        self.render_band(tables, song, &mut bus);

        let targets = layer_targets(control.intensity);
        let glide = smooth(0.6, self.rate / BLOCK as f32);
        let level = volume * self.fade.clamp(0.0, 1.0) * song.trim;
        let [left, right] = out;
        for (i, block) in bus.iter().enumerate() {
            self.layers[i] += glide * (targets[i] - self.layers[i]);
            let (gain, pan, wet) = MIX[i];
            let gain = gain * level * self.layers[i];
            if gain < 1e-5 {
                continue;
            }
            let (l, r) = pan_gains(pan);
            for (n, x) in block.iter().enumerate() {
                let x = x * gain;
                left[n] += x * l;
                right[n] += x * r;
                send[n] += x * wet;
            }
        }
    }

    fn render_band(&mut self, tables: &Tables, song: &Song, bus: &mut [Block; BUSES]) {
        let sine = tables.wave(Wave::Sine);
        let dt = BLOCK as f32 / self.rate;
        self.lfo = (self.lfo + 5.2 * dt).fract();
        let lfo = sine.at(self.lfo);

        let mut dry = [0.0; BLOCK];
        for s in &mut self.lead {
            s.render(&mut dry, self.lead_boost, lfo);
        }
        let (depth, speed) = song.tremolo;
        let echo_len =
            ((song.echo.0 * 60.0 / song.bpm * self.rate) as usize).clamp(BLOCK, (self.rate * 0.88) as usize);
        let lead = &mut bus[Bus::Lead as usize];
        for (o, x) in lead.iter_mut().zip(dry) {
            self.tremolo += speed / self.rate;
            let x = self.pre.high(x);
            let x = saturate(x * 2.4) * 0.5;
            let (_, band, _) = self.presence.tick(x);
            let x = self.cabinet[0].low(x + 0.7 * band);
            let x = self.cabinet[1].low(x);
            let x = x * (1.0 - depth * (0.5 + 0.5 * sine.at(self.tremolo)));
            let tail = self.echo_damp.low(self.echo.read(echo_len));
            self.echo.push(x + 0.33 * tail);
            *o = x + song.echo.1 * tail;
        }
        self.tremolo = self.tremolo.fract();

        let rhythm = &mut bus[Bus::Rhythm as usize];
        for s in &mut self.rhythm {
            s.render(rhythm, 0.42, 0.0);
        }
        for x in rhythm.iter_mut() {
            *x = self.rhythm_low.low(self.rhythm_high.high(*x));
        }

        let bass = &mut bus[Bus::Bass as usize];
        self.bass.render(bass, 1.0, 0.0);
        for x in bass.iter_mut() {
            let low = self.bass_edge.low(*x);
            *x = low * 0.9 + saturate((*x - low + low * 0.8) * 3.0) * 0.22;
            *x = self.bass_low.low(*x);
        }

        let [.., skins, metal, tamb, organ, accordion, pad, kantele] = bus;
        self.kit.render(tables, skins, metal, tamb);
        let sway = (lfo * 5.0 / 1200.0).exp2();
        self.organ.render(tables, organ, 1.0, sway);
        self.accordion.render(tables, accordion, 1.0, 1.0);
        self.pad.render(tables, pad, 1.0, 2.0 - sway);
        for x in pad.iter_mut() {
            *x = self.pad_low.low(*x);
        }
        for (i, s) in self.kantele.iter_mut().enumerate() {
            s.render(kantele, if i < 8 { 0.32 } else { 1.0 }, 0.0);
        }
    }

    pub(crate) fn loops(&self) -> u32 {
        self.loops
    }
}

fn layer_targets(intensity: f32) -> [f32; BUSES] {
    let i = intensity.clamp(0.0, 1.0);
    let mut out = [1.0; BUSES];
    out[Bus::Rhythm as usize] = 0.35 + 0.65 * smoothstep(0.0, 0.35, i);
    out[Bus::Bass as usize] = 0.8 + 0.2 * i;
    out[Bus::Skins as usize] = 0.35 + 0.65 * smoothstep(0.05, 0.5, i);
    out[Bus::Metal as usize] = 0.5 + 0.5 * smoothstep(0.1, 0.6, i);
    out[Bus::Tamb as usize] = smoothstep(0.55, 0.8, i);
    out[Bus::Organ as usize] = smoothstep(0.15, 0.5, i);
    out
}

pub(crate) fn lengths(track: Track) -> (f32, f32) {
    let song = song(track);
    let score = compile(song);
    let seconds = |ticks: u32| ticks as f32 / PPQ as f32 * 60.0 / song.bpm;
    (seconds(score.loop_start), seconds(score.end - score.loop_start))
}
