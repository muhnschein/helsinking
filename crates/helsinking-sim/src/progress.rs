use std::collections::BTreeMap;

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};

use crate::race::{Class, Race, RaceConfig, Result};
use crate::racer::Racer;
use crate::rng::Rng;
use crate::tilt::TiltSettings;
use crate::track::TrackId;

pub const SAVE_VERSION: u32 = 1;

const POINTS: [u16; 8] = [15, 12, 10, 8, 6, 4, 2, 1];
const GHOST_INTERVAL: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Medal {
    Bronze,
    Silver,
    Gold,
}

impl Medal {
    fn for_position(position: usize) -> Option<Self> {
        match position {
            1 => Some(Self::Gold),
            2 => Some(Self::Silver),
            3 => Some(Self::Bronze),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Cup {
    pub class: Class,
    pub mirrored: bool,
    pub player: Racer,
    points: Vec<(Racer, u16)>,
    finished: usize,
    seed: u64,
}

impl Cup {
    pub fn new(class: Class, mirrored: bool, player: Racer, seed: u64) -> Self {
        let points = RaceConfig::against_rivals(TrackId::ALL[0], class, player, seed)
            .grid
            .into_iter()
            .map(|racer| (racer, 0))
            .collect();
        Self { class, mirrored, player, points, finished: 0, seed }
    }

    pub fn next_race(&self) -> Option<RaceConfig> {
        let track = *TrackId::ALL.get(self.finished)?;
        let grid: Vec<Racer> = self.points.iter().map(|&(racer, _)| racer).collect();
        let player = grid.iter().position(|&racer| racer == self.player);
        let seed = Rng::new(self.seed + self.finished as u64).next_u32().into();
        Some(RaceConfig {
            track,
            mirrored: self.mirrored,
            class: self.class,
            grid,
            player,
            items: true,
            seed,
        })
    }

    pub fn record(&mut self, results: &[Result]) {
        for result in results {
            let earned = POINTS.get(result.position - 1).copied().unwrap_or(0);
            if let Some(entry) = self.points.iter_mut().find(|(racer, _)| *racer == result.racer) {
                entry.1 += earned;
            }
        }
        self.points.sort_by_key(|&(_, points)| std::cmp::Reverse(points));
        self.finished += 1;
    }

    pub fn table(&self) -> &[(Racer, u16)] {
        &self.points
    }

    pub fn is_over(&self) -> bool {
        self.finished == TrackId::ALL.len()
    }

    pub fn medal(&self) -> Option<Medal> {
        if !self.is_over() {
            return None;
        }
        let rank = self.points.iter().position(|&(racer, _)| racer == self.player)?;
        Medal::for_position(rank + 1)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub best_lap: Option<f32>,
    pub best_race: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    pub version: u32,
    pub tilt: TiltSettings,
    pub racer: Racer,
    pub medals: BTreeMap<String, Medal>,
    pub records: BTreeMap<String, Record>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            version: SAVE_VERSION,
            tilt: TiltSettings::default(),
            racer: Racer::Norppa,
            medals: BTreeMap::new(),
            records: BTreeMap::new(),
        }
    }
}

fn cup_key(class: Class, mirrored: bool) -> String {
    format!("{}hp{}", class.horsepower(), if mirrored { "-mirrored" } else { "" })
}

impl Progress {
    pub fn medal(&self, class: Class, mirrored: bool) -> Option<Medal> {
        self.medals.get(&cup_key(class, mirrored)).copied()
    }

    pub fn mirror_unlocked(&self) -> bool {
        self.medal(Class::Hp15, false) == Some(Medal::Gold)
    }

    pub fn finish_cup(&mut self, cup: &Cup) {
        if let Some(won) = cup.medal() {
            let best = self.medals.entry(cup_key(cup.class, cup.mirrored)).or_insert(won);
            *best = won.max(*best);
        }
    }

    pub fn record(&self, track: TrackId, class: Class, mirrored: bool) -> Record {
        self.records.get(&record_key(track, class, mirrored)).copied().unwrap_or_default()
    }

    pub fn finish_race(&mut self, race: &Race) -> bool {
        let Some(player) = race.player else { return false };
        let standing = &race.standings()[player];
        let key = record_key(race.track.id, race.class, race.track.mirrored);
        let record = self.records.entry(key).or_default();
        let before = *record;
        let faster = |old: Option<f32>, new: Option<f32>| match (old, new) {
            (Some(old), Some(new)) => Some(old.min(new)),
            (old, new) => old.or(new),
        };
        record.best_lap = faster(record.best_lap, standing.best_lap);
        record.best_race = faster(record.best_race, standing.finish_time);
        *record != before
    }
}

fn record_key(track: TrackId, class: Class, mirrored: bool) -> String {
    format!("{}-{}", track.name().to_lowercase(), cup_key(class, mirrored))
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ghost {
    pub version: u32,
    pub track: TrackId,
    pub class: Class,
    pub mirrored: bool,
    pub racer: Racer,
    pub seconds: f32,
    frames: Vec<[f32; 7]>,
}

impl Ghost {
    pub fn pose(&self, seconds: f32) -> Option<(Vec3, Quat)> {
        let place = seconds.max(0.0) / GHOST_INTERVAL;
        let index = place as usize;
        let read =
            |f: &[f32; 7]| (Vec3::new(f[0], f[1], f[2]), Quat::from_xyzw(f[3], f[4], f[5], f[6]).normalize());
        let from = read(self.frames.get(index)?);
        let to = self.frames.get(index + 1).map_or(from, read);
        Some((from.0.lerp(to.0, place.fract()), from.1.slerp(to.1, place.fract())))
    }
}

#[derive(Clone, Debug, Default)]
pub struct GhostRecorder {
    frames: Vec<[f32; 7]>,
}

impl GhostRecorder {
    pub fn watch(&mut self, race: &Race) {
        let Some(player) = race.player else { return };
        if race.clock >= self.frames.len() as f32 * GHOST_INTERVAL && race.clock > 0.0 {
            let boat = &race.boats()[player];
            let (p, q) = (boat.position, boat.rotation);
            self.frames.push([p.x, p.y, p.z, q.x, q.y, q.z, q.w]);
        }
    }

    pub fn finish(self, race: &Race) -> Option<Ghost> {
        let player = race.player?;
        Some(Ghost {
            version: SAVE_VERSION,
            track: race.track.id,
            class: race.class,
            mirrored: race.track.mirrored,
            racer: race.boats()[player].racer,
            seconds: race.standings()[player].finish_time?,
            frames: self.frames,
        })
    }
}
