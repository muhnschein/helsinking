use crate::drums::Drum;
use crate::dsp::Rng;

pub(crate) const PPQ: u32 = 48;
pub(crate) const EIGHTH: u32 = PPQ / 2;
const SIXTEENTH: u32 = PPQ / 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lead {
    Guitar,
    Accordion,
    Kantele,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Comp {
    None,
    Hold,
    Offbeat,
    Pad,
}

pub(crate) struct Groove {
    pub(crate) kick: &'static str,
    pub(crate) snare: &'static str,
    pub(crate) hat: &'static str,
    pub(crate) ride: &'static str,
    pub(crate) tom: &'static str,
    pub(crate) tamb: &'static str,
    pub(crate) strum: &'static str,
    pub(crate) bass: &'static str,
    pub(crate) arp: &'static str,
    pub(crate) comp: Comp,
}

pub(crate) struct Section {
    pub(crate) chords: &'static str,
    pub(crate) lead: &'static str,
    pub(crate) voice: Lead,
    pub(crate) shift: i32,
    pub(crate) counter: &'static str,
    pub(crate) groove: &'static Groove,
    pub(crate) tremolo: bool,
    pub(crate) fill: bool,
    pub(crate) crash: bool,
}

pub(crate) struct Song {
    pub(crate) bpm: f32,
    pub(crate) bar: u32,
    pub(crate) swing: f32,
    pub(crate) key: (i32, bool),
    pub(crate) tremolo: (f32, f32),
    pub(crate) echo: (f32, f32),
    pub(crate) sections: &'static [Section],
    pub(crate) loop_section: usize,
    pub(crate) trim: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Play {
    Lead { voice: Lead, scoop: bool },
    Harmony,
    Counter,
    Strum { string: u8, muted: bool },
    Bass,
    Organ,
    Pad,
    Arp { string: u8 },
    Drum(Drum),
    Bar,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Event {
    pub(crate) tick: u32,
    pub(crate) play: Play,
    pub(crate) note: i32,
    pub(crate) velocity: f32,
    pub(crate) length: u32,
}

pub(crate) struct Score {
    pub(crate) events: Vec<Event>,
    pub(crate) loop_start: u32,
    pub(crate) end: u32,
    pub(crate) loop_event: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Note {
    pub(crate) start: u32,
    pub(crate) length: u32,
    pub(crate) pitch: i32,
    pub(crate) scoop: bool,
    pub(crate) accent: bool,
}

fn pitch_class(name: &str) -> Option<(i32, &str)> {
    let mut chars = name.chars();
    let base = match chars.next()?.to_ascii_lowercase() {
        'c' => 0,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    if let Some(r) = rest.strip_prefix('#') {
        Some((base + 1, r))
    } else if let Some(r) = rest.strip_prefix('b') {
        Some((base - 1, r))
    } else {
        Some((base, rest))
    }
}

pub(crate) fn melody(text: &str) -> (Vec<Note>, u32) {
    let mut notes = Vec::new();
    let mut at = 0;
    for word in text.split_whitespace().filter(|w| *w != "|") {
        let scoop = word.contains('~');
        let accent = word.contains('^');
        let word = word.trim_start_matches(['~', '^']);
        let Some((name, length)) = word.split_once(':') else {
            continue;
        };
        let length = (length.parse::<f32>().unwrap_or(0.0) * EIGHTH as f32) as u32;
        if let Some((class, octave)) = pitch_class(name)
            && let Ok(octave) = octave.parse::<i32>()
        {
            notes.push(Note { start: at, length, pitch: 12 * (octave + 1) + class, scoop, accent });
        }
        at += length;
    }
    (notes, at)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Chord {
    pub(crate) root: i32,
    pub(crate) third: i32,
    pub(crate) tones: Vec<i32>,
}

pub(crate) fn chord(name: &str) -> Option<Chord> {
    let (root, quality) = pitch_class(name)?;
    let steps: &[i32] = match quality {
        "" => &[0, 4, 7],
        "m" => &[0, 3, 7],
        "7" => &[0, 4, 7, 10],
        "m7" => &[0, 3, 7, 10],
        "maj7" => &[0, 4, 7, 11],
        "6" => &[0, 4, 7, 9],
        "m6" => &[0, 3, 7, 9],
        "sus4" => &[0, 5, 7],
        _ => return None,
    };
    Some(Chord {
        root: root.rem_euclid(12),
        third: steps[1],
        tones: steps.iter().map(|s| (root + s).rem_euclid(12)).collect(),
    })
}

fn progression(text: &str, bar: u32) -> Vec<(u32, u32, Chord)> {
    let mut out = Vec::new();
    for (i, cell) in text.split('|').enumerate() {
        let names: Vec<&str> = cell.split_whitespace().collect();
        let len = bar / names.len().max(1) as u32;
        for (j, name) in names.iter().enumerate() {
            if let Some(c) = chord(name) {
                out.push((i as u32 * bar + j as u32 * len, len, c));
            }
        }
    }
    out
}

fn voice_chord(chord: &Chord, previous: &[i32; 4]) -> [i32; 4] {
    let mut best = *previous;
    let mut best_cost = i32::MAX;
    for low in 53..=62 {
        if !chord.tones.contains(&(low % 12)) {
            continue;
        }
        let mut notes = [low; 4];
        let mut n = low;
        for slot in notes.iter_mut().skip(1) {
            n += 1;
            while !chord.tones.contains(&(n % 12)) {
                n += 1;
            }
            *slot = n;
        }
        let cost: i32 =
            notes.iter().zip(previous).map(|(a, b)| (a - b).abs()).sum::<i32>() + (notes[3] - 69).max(0) * 3;
        if cost < best_cost {
            best_cost = cost;
            best = notes;
        }
    }
    best
}

fn kantele_strings(chord: &Chord) -> [i32; 8] {
    let mut out = [0; 8];
    let mut n = 57;
    for slot in &mut out {
        while !chord.tones.contains(&(n % 12)) {
            n += 1;
        }
        *slot = n;
        n += 1;
    }
    out
}

fn cell(pattern: &str, index: usize) -> u8 {
    let bytes = pattern.as_bytes();
    if bytes.is_empty() { b'.' } else { bytes[index % bytes.len()] }
}

fn bass_note(class: i32) -> i32 {
    let n = 36 + class.rem_euclid(12);
    if n < 40 { n + 12 } else { n }
}

struct Writer {
    events: Vec<Event>,
    rng: Rng,
    swing: u32,
}

impl Writer {
    fn add(&mut self, tick: u32, play: Play, note: i32, velocity: f32, length: u32) {
        let in_beat = tick % PPQ;
        let late = if self.swing == 0 || in_beat == 0 {
            0
        } else if in_beat >= EIGHTH {
            self.swing * (PPQ - in_beat) / EIGHTH
        } else {
            self.swing * in_beat / EIGHTH
        };
        let velocity = (velocity * (1.0 + 0.07 * self.rng.bipolar())).clamp(0.05, 1.0);
        self.events.push(Event { tick: tick + late, play, note, velocity, length });
    }
}

pub(crate) fn compile(song: &Song) -> Score {
    let mut w =
        Writer { events: Vec::new(), rng: Rng::new(0xB0A7), swing: (song.swing * EIGHTH as f32) as u32 };
    let bar = song.bar * EIGHTH;
    let mut base = 0;
    let mut loop_start = 0;
    let mut voicing = [57, 60, 64, 69];
    for (index, section) in song.sections.iter().enumerate() {
        if index == song.loop_section {
            loop_start = base;
        }
        let chords = progression(section.chords, bar);
        let bars = section.chords.split('|').count() as u32;
        write_melody(&mut w, section, &chords, base);
        write_chords(&mut w, section, &chords, base, song.bar, &mut voicing);
        write_drums(&mut w, section, base, bars, song.bar);
        for b in 0..bars {
            w.events.push(Event {
                tick: base + b * bar,
                play: Play::Bar,
                note: 0,
                velocity: 0.0,
                length: bar,
            });
        }
        base += bars * bar;
    }
    w.events.sort_by_key(|e| (e.tick, u8::from(e.play != Play::Bar)));
    let loop_event = w.events.iter().position(|e| e.tick >= loop_start).unwrap_or(0);
    Score { events: w.events, loop_start, end: base, loop_event }
}

fn write_melody(w: &mut Writer, section: &Section, chords: &[(u32, u32, Chord)], base: u32) {
    let chord_at = |tick: u32| {
        chords.iter().find(|(start, len, _)| tick >= *start && tick < start + len).map(|(_, _, c)| c)
    };
    let (notes, _) = melody(section.lead);
    for n in &notes {
        let on_beat = n.start.is_multiple_of(PPQ);
        let velocity = if n.accent {
            1.0
        } else if on_beat {
            0.86
        } else {
            0.74
        };
        let pitch = n.pitch + section.shift;
        let play = Play::Lead { voice: section.voice, scoop: n.scoop };
        if section.tremolo && n.length > SIXTEENTH {
            let count = n.length / SIXTEENTH;
            for i in 0..count {
                let swell = 0.62 + 0.3 * i as f32 / count as f32;
                let v = if i == 0 {
                    velocity
                } else if i % 2 == 0 {
                    swell
                } else {
                    swell * 0.82
                };
                let len = if i + 1 == count { SIXTEENTH * 2 } else { SIXTEENTH };
                w.add(base + n.start + i * SIXTEENTH, play, pitch, v, len);
            }
        } else {
            w.add(base + n.start, play, pitch, velocity, n.length);
        }
        if section.counter.is_empty()
            && let Some(c) = chord_at(n.start)
        {
            let below = (3..=9).map(|d| pitch - d);
            if let Some(h) = below.into_iter().find(|p| c.tones.contains(&(p % 12))) {
                w.add(base + n.start, Play::Harmony, h, velocity * 0.9, n.length);
            }
        }
    }
    let (notes, _) = melody(section.counter);
    for n in &notes {
        w.add(base + n.start, Play::Counter, n.pitch, 0.8, n.length);
    }
}

fn write_chords(
    w: &mut Writer,
    section: &Section,
    chords: &[(u32, u32, Chord)],
    base: u32,
    bar: u32,
    voicing: &mut [i32; 4],
) {
    let groove = section.groove;
    for (i, (start, len, chord)) in chords.iter().enumerate() {
        *voicing = voice_chord(chord, voicing);
        let next_root = chords.get(i + 1).map_or(chord.root, |c| c.2.root);
        match groove.comp {
            Comp::None => {}
            Comp::Hold | Comp::Pad => {
                let play = if groove.comp == Comp::Pad { Play::Pad } else { Play::Organ };
                for n in *voicing {
                    w.add(base + start, play, n, 0.8, *len);
                }
            }
            Comp::Offbeat => {
                for e in (0..len / EIGHTH).filter(|e| e % 2 == 1) {
                    for n in *voicing {
                        w.add(base + start + e * EIGHTH, Play::Organ, n, 0.9, EIGHTH / 2);
                    }
                }
            }
        }
        let first = start / EIGHTH;
        let root = bass_note(chord.root);
        for e in 0..len / EIGHTH {
            let tick = base + start + e * EIGHTH;
            let at = (first + e) as usize;
            let note = match cell(groove.bass, at) {
                b'R' => Some(root),
                _ if e == 0 && cell(groove.bass, at) != b'.' && !first.is_multiple_of(bar) => Some(root),
                b'5' => Some(if root >= 45 { root - 5 } else { root + 7 }),
                b'8' => Some(root + 12),
                b'3' => Some(root + chord.third),
                b'a' => {
                    let to = bass_note(next_root);
                    Some(if next_root == chord.root {
                        root + 7
                    } else if to > root {
                        to - 1
                    } else {
                        to + 1
                    })
                }
                _ => None,
            };
            if let Some(note) = note {
                let mut hold = 1;
                while hold < len / EIGHTH - e && cell(groove.bass, at + hold as usize) == b'-' {
                    hold += 1;
                }
                let v = if e % 2 == 0 { 0.92 } else { 0.78 };
                w.add(tick, Play::Bass, note, v, hold * EIGHTH - 3);
            }
            let digit = cell(groove.arp, at);
            if digit.is_ascii_digit() {
                let string = usize::from(digit - b'0').min(7);
                let note = kantele_strings(chord)[string];
                let v = if e == 0 { 0.8 } else { 0.62 };
                let play = Play::Arp { string: string as u8 };
                w.add(tick, play, note, v, EIGHTH * 6);
            }
        }
        for s in 0..len / SIXTEENTH {
            let at = (start / SIXTEENTH + s) as usize;
            let (muted, down, v) = match cell(groove.strum, at) {
                b'D' => (false, true, 0.85),
                b'u' => (false, false, 0.55),
                b'x' => (true, true, 0.6),
                _ => continue,
            };
            let gap = (1..16).find(|g| cell(groove.strum, at + g) != b'.').unwrap_or(16) as u32;
            for (string, n) in voicing.iter().enumerate() {
                let order = if down { string } else { 3 - string } as u32;
                let play = Play::Strum { string: string as u8, muted };
                let v = v * (1.0 - 0.06 * order as f32);
                let tick = base + start + s * SIXTEENTH + order;
                w.add(tick, play, *n, v, gap * SIXTEENTH);
            }
        }
    }
}

fn write_drums(w: &mut Writer, section: &Section, base: u32, bars: u32, bar: u32) {
    let groove = section.groove;
    let steps = bar * 2;
    if section.crash {
        w.add(base, Play::Drum(Drum::Crash), 0, 0.8, 0);
    }
    for b in 0..bars {
        let filling = section.fill && b + 1 == bars;
        for s in 0..steps {
            let at = (b * steps + s) as usize;
            let tick = base + (b * steps + s) * SIXTEENTH;
            let mut put = |drum, v| w.add(tick, Play::Drum(drum), 0, v, 0);
            let level = |c: u8| match c {
                b'X' => Some(1.0),
                b'x' => Some(0.72),
                b'g' => Some(0.3),
                _ => None,
            };
            if let Some(v) = level(cell(groove.kick, at)) {
                put(Drum::Kick, v);
            }
            if filling && s >= steps / 2 {
                let part = (s - steps / 2) * 4 / (steps - steps / 2);
                let drum = match part {
                    0 | 1 => Drum::Snare,
                    2 => Drum::HighTom,
                    _ => Drum::LowTom,
                };
                put(drum, if s.is_multiple_of(2) { 0.8 } else { 0.55 });
                continue;
            }
            if let Some(v) = level(cell(groove.snare, at)) {
                put(Drum::Snare, v);
            }
            match cell(groove.hat, at) {
                b'x' => put(Drum::Hat, 0.6),
                b'X' => put(Drum::Hat, 0.9),
                b'o' => put(Drum::OpenHat, 0.75),
                _ => {}
            }
            if let Some(v) = level(cell(groove.ride, at)) {
                put(Drum::Ride, v);
            }
            match cell(groove.tom, at) {
                b'h' => put(Drum::HighTom, 0.7),
                b'l' => put(Drum::LowTom, 0.75),
                b'L' => put(Drum::LowTom, 1.0),
                _ => {}
            }
            if let Some(v) = level(cell(groove.tamb, at)) {
                put(Drum::Tambourine, v);
            }
        }
    }
}
