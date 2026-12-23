mod contacts;
mod items;

use std::sync::Arc;

use glam::Vec2;

use crate::boat::{Boat, BoatEvent, Input};
use crate::driver::{Driver, View};
use crate::item::{Crate, Held, Item, Projectile, Slick};
use crate::racer::Racer;
use crate::rng::Rng;
use crate::sea::{Packet, Sea, Surface};
use crate::track::{FerryPose, Projection, Track, TrackId, right_of};
use crate::tracks;
use items::RollingWave;

pub const STEP: f32 = 1.0 / 60.0;
pub const FIELD: usize = 8;

const COUNTDOWN_SECONDS: f32 = 3.0;
const ROCKET_WINDOW: f32 = 0.4;
const ROCKET_BOOST: f32 = 1.2;
const GRID_GAP: f32 = 4.5;
const WAIT_FOR_STRAGGLERS: f32 = 15.0;
const RUBBER_BAND: f32 = 0.06;
const RUBBER_BAND_REACH: f32 = 160.0;
const WAKE_PACKETS: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Class {
    Hp2,
    Hp6,
    Hp15,
}

impl Class {
    pub const ALL: [Self; 3] = [Self::Hp2, Self::Hp6, Self::Hp15];

    pub fn horsepower(self) -> u8 {
        match self {
            Self::Hp2 => 2,
            Self::Hp6 => 6,
            Self::Hp15 => 15,
        }
    }

    fn speed(self) -> f32 {
        match self {
            Self::Hp2 => 0.8,
            Self::Hp6 => 0.9,
            Self::Hp15 => 1.0,
        }
    }

    fn sea(self) -> f32 {
        match self {
            Self::Hp2 => 0.75,
            Self::Hp6 => 0.9,
            Self::Hp15 => 1.0,
        }
    }

    fn rival_skill(self) -> (f32, f32) {
        match self {
            Self::Hp2 => (0.2, 0.6),
            Self::Hp6 => (0.45, 0.85),
            Self::Hp15 => (0.7, 1.0),
        }
    }

    fn rival_pace(self) -> (f32, f32) {
        match self {
            Self::Hp2 => (0.78, 0.89),
            Self::Hp6 => (0.84, 0.935),
            Self::Hp15 => (0.88, 0.97),
        }
    }
}

#[derive(Clone, Debug)]
pub struct RaceConfig {
    pub track: TrackId,
    pub mirrored: bool,
    pub class: Class,
    pub grid: Vec<Racer>,
    pub player: Option<usize>,
    pub items: bool,
    pub seed: u64,
}

impl RaceConfig {
    pub fn against_rivals(track: TrackId, class: Class, player: Racer, seed: u64) -> Self {
        let mut grid: Vec<Racer> = Racer::ALL.into_iter().filter(|&r| r != player).collect();
        let mut rng = Rng::new(seed);
        for i in (1..grid.len()).rev() {
            grid.swap(i, rng.next_u32() as usize % (i + 1));
        }
        grid.push(player);
        let player = Some(grid.len() - 1);
        Self { track, mirrored: false, class, grid, player, items: true, seed }
    }

    pub fn time_trial(track: TrackId, class: Class, player: Racer) -> Self {
        Self { track, mirrored: false, class, grid: vec![player], player: Some(0), items: false, seed: 1 }
    }

    pub fn demo(track: TrackId, seed: u64) -> Self {
        let grid = Racer::ALL.to_vec();
        Self { track, mirrored: false, class: Class::Hp15, grid, player: None, items: true, seed }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Countdown { left: f32 },
    Racing,
    Finished,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hazard {
    Slick,
    Herring,
    Gull,
    BigWave,
    Icebreaker,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Countdown(u8),
    Go,
    Boat { boat: usize, event: BoatEvent },
    WallHit { boat: usize, strength: f32 },
    Bump { boats: [usize; 2], strength: f32 },
    MarkPassed { boat: usize, flow: u8 },
    MarkMissed { boat: usize },
    CrateTaken { boat: usize, index: usize },
    ItemReady { boat: usize, item: Item },
    ItemUsed { boat: usize, item: Item },
    Hit { boat: usize, by: usize, hazard: Hazard },
    Blocked { boat: usize },
    ItemStolen { from: usize, by: usize },
    Slipstream { boat: usize },
    LapDone { boat: usize, lap: u8, seconds: f32 },
    FinalLap { boat: usize },
    Finished { boat: usize, position: usize, seconds: f32 },
    Rescued { boat: usize },
}

impl Event {
    pub fn rumble(&self, player: usize) -> Option<f32> {
        match *self {
            Self::Countdown(_) => Some(0.2),
            Self::Go => Some(0.6),
            Self::Boat { boat, event } if boat == player => match event {
                BoatEvent::DriftTier(tier) => Some(0.15 + 0.1 * f32::from(tier)),
                BoatEvent::Boost { .. } => Some(0.5),
                BoatEvent::Trick => Some(0.25),
                BoatEvent::Landing { impact, .. } => Some((impact / 14.0).clamp(0.1, 1.0)),
                BoatEvent::Hop | BoatEvent::DriftStart | BoatEvent::Launch => None,
            },
            Self::WallHit { boat, strength } if boat == player => Some(strength.clamp(0.2, 1.0)),
            Self::Bump { boats, strength } if boats.contains(&player) => Some(strength.clamp(0.15, 0.8)),
            Self::Hit { boat, .. } if boat == player => Some(1.0),
            Self::Blocked { boat } if boat == player => Some(0.6),
            Self::MarkPassed { boat, .. } if boat == player => Some(0.12),
            Self::Finished { boat, .. } if boat == player => Some(0.8),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Standing {
    pub total: f32,
    pub place: Projection,
    pub position: usize,
    pub lap_started: f32,
    pub best_lap: Option<f32>,
    pub finish_time: Option<f32>,
    pub draft: f32,
    pub wrong_way: f32,
    laps_done: u8,
    marks_done: usize,
    stuck: f32,
    grace: f32,
    rocket: Option<f32>,
    item_held: bool,
    drift_held: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hud {
    pub position: usize,
    pub field: usize,
    pub lap: u8,
    pub laps: u8,
    pub race_seconds: f32,
    pub lap_seconds: f32,
    pub best_lap: Option<f32>,
    pub item: Option<Held>,
    pub item_rolling: bool,
    pub flow: u8,
    pub drift_tier: u8,
    pub knots: f32,
    pub wrong_way: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Result {
    pub boat: usize,
    pub racer: Racer,
    pub position: usize,
    pub seconds: f32,
    pub estimated: bool,
}

#[derive(Clone, Debug)]
pub struct Race {
    pub track: Arc<Track>,
    pub class: Class,
    pub sea: Sea,
    pub player: Option<usize>,
    pub phase: Phase,
    pub clock: f32,
    boats: Vec<Boat>,
    standings: Vec<Standing>,
    drivers: Vec<Driver>,
    paces: Vec<f32>,
    projectiles: Vec<Projectile>,
    slicks: Vec<Slick>,
    crates: Vec<Crate>,
    rolling_waves: Vec<RollingWave>,
    ramp_heights: Vec<f32>,
    ferry_poses: Vec<FerryPose>,
    wanted_item: Vec<bool>,
    events: Vec<Event>,
    next_id: u32,
    rng: Rng,
}

impl Race {
    pub fn new(config: &RaceConfig) -> Self {
        let track = Arc::new(Track::build(tracks::plan(config.track), config.mirrored));
        Self::on_track(track, config)
    }

    pub fn on_track(track: Arc<Track>, config: &RaceConfig) -> Self {
        let mut rng = Rng::new(config.seed);
        let mut waves = track.waves.clone();
        waves.iter_mut().for_each(|w| w.amplitude *= config.class.sea());
        let sea = Sea::new(&waves, track.calm.clone());
        let field = config.grid.len();
        let mut boats = Vec::with_capacity(field);
        let mut standings = Vec::with_capacity(field);
        for (i, &racer) in config.grid.iter().enumerate() {
            let total = -6.0 - GRID_GAP * i as f32;
            let (centre, forward) = track.point(total);
            let side = if i % 2 == 0 { -2.6 } else { 2.6 };
            let at = centre + right_of(forward) * side;
            boats.push(Boat::new(racer, at, forward, sea.height(at), config.class.speed()));
            standings.push(Standing {
                total,
                place: track.project_anywhere(at),
                position: i + 1,
                lap_started: 0.0,
                best_lap: None,
                finish_time: None,
                draft: 0.0,
                wrong_way: 0.0,
                laps_done: 0,
                marks_done: 0,
                stuck: 0.0,
                grace: 0.0,
                rocket: None,
                item_held: false,
                drift_held: false,
            });
        }
        let (low_skill, high_skill) = config.class.rival_skill();
        let (low_pace, high_pace) = config.class.rival_pace();
        let mut order: Vec<usize> = (0..field).collect();
        for i in (1..field).rev() {
            order.swap(i, rng.next_u32() as usize % (i + 1));
        }
        let strength = |rank: usize| rank as f32 / (field.max(2) - 1) as f32;
        let drivers = order
            .iter()
            .map(|&rank| Driver::new(low_skill + (high_skill - low_skill) * strength(rank)))
            .collect();
        let paces = order.iter().map(|&rank| low_pace + (high_pace - low_pace) * strength(rank)).collect();
        let crates = if config.items {
            track.crates.iter().map(|&position| Crate { position, respawn: 0.0 }).collect()
        } else {
            Vec::new()
        };
        let mut race = Self {
            class: config.class,
            sea,
            player: config.player,
            phase: Phase::Countdown { left: COUNTDOWN_SECONDS },
            clock: 0.0,
            boats,
            standings,
            drivers,
            paces,
            projectiles: Vec::new(),
            slicks: Vec::new(),
            crates,
            rolling_waves: Vec::new(),
            ramp_heights: vec![0.0; track.ramps.len()],
            ferry_poses: Vec::new(),
            wanted_item: vec![false; field],
            events: Vec::new(),
            next_id: 0,
            rng,
            track,
        };
        race.move_scenery();
        race
    }

    pub fn boats(&self) -> &[Boat] {
        &self.boats
    }

    pub fn standings(&self) -> &[Standing] {
        &self.standings
    }

    pub fn projectiles(&self) -> &[Projectile] {
        &self.projectiles
    }

    pub fn slicks(&self) -> &[Slick] {
        &self.slicks
    }

    pub fn crates(&self) -> &[Crate] {
        &self.crates
    }

    pub fn ramp_heights(&self) -> &[f32] {
        &self.ramp_heights
    }

    pub fn ferries(&self) -> &[FerryPose] {
        &self.ferry_poses
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn step(&mut self, player_input: Input) {
        self.events.clear();
        self.sea.advance(STEP);
        self.move_scenery();
        let go = self.run_clock();
        self.set_rival_pace();

        for i in 0..self.boats.len() {
            let mut input = self.input_for(i, player_input);
            self.wanted_item[i] = input.item;
            if let Phase::Countdown { left } = self.phase {
                let pressed = input.drift && !self.standings[i].drift_held;
                if pressed {
                    self.standings[i].rocket = Some(left);
                }
                self.standings[i].drift_held = input.drift;
                input = Input::default();
            } else if go && self.standings[i].rocket.is_some_and(|left| left < ROCKET_WINDOW) {
                let mut boosts = Vec::new();
                self.boats[i].give_boost(ROCKET_BOOST, &mut boosts);
                self.report(i, boosts);
            }
            self.move_boat(i, input);
        }
        self.collide();
        for i in 0..self.boats.len() {
            self.track_progress(i);
        }
        if self.phase == Phase::Racing {
            self.run_items();
            self.run_slipstream();
        }
        self.rank();
        self.maybe_end();
    }

    pub fn hud(&self, boat: usize) -> Hud {
        const KNOTS_PER_METRE_PER_SECOND: f32 = 1.944;
        let (standing, state) = (&self.standings[boat], &self.boats[boat]);
        let race_seconds = standing.finish_time.unwrap_or(self.clock);
        Hud {
            position: standing.position,
            field: self.boats.len(),
            lap: (standing.laps_done + 1).min(self.track.laps),
            laps: self.track.laps,
            race_seconds,
            lap_seconds: race_seconds - standing.lap_started,
            best_lap: standing.best_lap,
            item: state.item,
            item_rolling: state.roulette > 0.0,
            flow: state.flow,
            drift_tier: state.drift.map_or(0, |d| d.tier),
            knots: state.speed() * KNOTS_PER_METRE_PER_SECOND,
            wrong_way: standing.wrong_way > 1.0,
        }
    }

    pub fn results(&self) -> Vec<Result> {
        let full = self.race_length();
        let mut results: Vec<Result> = self
            .standings
            .iter()
            .enumerate()
            .map(|(boat, standing)| {
                let racer = self.boats[boat].racer;
                let missing = (full - standing.total).max(0.0) / self.boats[boat].cruising_speed();
                Result {
                    boat,
                    racer,
                    position: standing.position,
                    seconds: standing.finish_time.unwrap_or(self.clock + missing),
                    estimated: standing.finish_time.is_none(),
                }
            })
            .collect();
        results.sort_by_key(|r| r.position);
        results
    }

    fn race_length(&self) -> f32 {
        f32::from(self.track.laps) * self.track.length
    }

    fn report(&mut self, boat: usize, events: Vec<BoatEvent>) {
        self.events.extend(events.into_iter().map(|event| Event::Boat { boat, event }));
    }

    fn run_clock(&mut self) -> bool {
        match self.phase {
            Phase::Countdown { left } => {
                let next = left - STEP;
                if next <= 0.0 {
                    self.phase = Phase::Racing;
                    self.events.push(Event::Go);
                    return true;
                }
                if left == COUNTDOWN_SECONDS || next.ceil() < left.ceil() {
                    self.events.push(Event::Countdown(next.ceil() as u8));
                }
                self.phase = Phase::Countdown { left: next };
            }
            Phase::Racing | Phase::Finished => self.clock += STEP,
        }
        false
    }

    fn move_scenery(&mut self) {
        let time = self.sea.time() as f32;
        self.ferry_poses = self.track.ferries.iter().map(|f| f.pose(time)).collect();
        for (i, (ferry, pose)) in self.track.ferries.iter().zip(&self.ferry_poses).enumerate() {
            for (j, side) in [-1.0, 1.0].into_iter().enumerate() {
                let slot = i * 2 + j;
                if slot >= WAKE_PACKETS {
                    break;
                }
                let outward = right_of(pose.heading) * side;
                let dir = (outward + pose.heading * 0.6).normalize();
                self.sea.packets[slot] = Packet {
                    origin: pose.position - pose.heading * (ferry.half_length * 1.4) + outward * 17.0,
                    dir,
                    amplitude: ferry.wake * pose.under_way,
                    wavenumber: std::f32::consts::TAU / 13.0,
                    half_length: 19.0,
                    half_width: 24.0,
                    velocity: pose.heading * ferry.speed,
                };
            }
        }
        for (height, ramp) in self.ramp_heights.iter_mut().zip(&self.track.ramps) {
            let middle = ramp.position + ramp.forward * (ramp.length / 2.0);
            let floating = self.sea.height(middle) - 0.25;
            *height += (floating - *height) * (1.0 - (-5.0 * STEP).exp());
        }
    }

    fn set_rival_pace(&mut self) {
        let reference = match self.player {
            Some(player) => self.standings[player].total,
            None => self.standings.iter().map(|s| s.total).sum::<f32>() / self.standings.len() as f32,
        };
        for i in 0..self.boats.len() {
            if Some(i) == self.player {
                continue;
            }
            let behind = ((reference - self.standings[i].total) / RUBBER_BAND_REACH).clamp(-1.0, 1.0);
            self.boats[i].pace = self.paces[i] * (1.0 + RUBBER_BAND * behind);
        }
    }

    fn input_for(&mut self, i: usize, player_input: Input) -> Input {
        if Some(i) == self.player && self.standings[i].finish_time.is_none() {
            return player_input;
        }
        self.autopilot(i)
    }

    pub fn autopilot(&mut self, i: usize) -> Input {
        if let Phase::Countdown { left } = self.phase {
            let drift = left < 0.25 && self.drivers[i].skill > 0.75;
            return Input { drift, ..Default::default() };
        }
        let total = self.standings[i].total;
        let gap = |ahead: f32| {
            self.standings
                .iter()
                .map(|s| (s.total - total) * ahead)
                .filter(|&gap| gap > 0.0)
                .fold(f32::MAX, f32::min)
        };
        let view = View {
            track: &self.track,
            boat: &self.boats[i],
            place: &self.standings[i].place,
            slicks: &self.slicks,
            position: self.standings[i].position,
            gap_ahead: gap(1.0),
            gap_behind: gap(-1.0),
        };
        self.drivers[i].drive(&view, &mut self.rng, STEP)
    }

    fn move_boat(&mut self, i: usize, input: Input) {
        let water = self.footing(self.boats[i].at(), self.boats[i].position.y);
        let mut events = Vec::new();
        self.boats[i].step(input, water, STEP, &mut events);
        self.report(i, events);
    }

    fn footing(&self, at: Vec2, height: f32) -> Surface {
        let mut water = self.sea.surface(at);
        for (ramp, &base) in self.track.ramps.iter().zip(&self.ramp_heights) {
            let Some(share) = ramp.climb(at) else { continue };
            let deck = base + share * ramp.height;
            if deck > water.height && height > deck - contacts::STEP_UP {
                water =
                    Surface { height: deck, slope: ramp.forward * (ramp.height / ramp.length), rate: 0.0 };
            }
        }
        water
    }

    fn track_progress(&mut self, i: usize) {
        let boat = &self.boats[i];
        let standing = &mut self.standings[i];
        let place = self.track.project(boat.at(), standing.place.index);
        let moved = self.track.gap(standing.place.distance, place.distance);
        standing.total += moved;
        standing.place = place;
        standing.grace = (standing.grace - STEP).max(0.0);
        if standing.finish_time.is_some() || self.phase != Phase::Racing {
            return;
        }
        let backwards = boat.ground_velocity().dot(place.tangent) < -1.0;
        standing.wrong_way = if backwards { standing.wrong_way + STEP } else { 0.0 };

        while standing.marks_done < self.track.marks.len() * usize::from(self.track.laps) {
            let count = self.track.marks.len();
            let mark = &self.track.marks[standing.marks_done % count];
            let mark_total = (standing.marks_done / count) as f32 * self.track.length + mark.distance;
            if standing.total < mark_total {
                break;
            }
            standing.marks_done += 1;
            let boat = &mut self.boats[i];
            if mark.colour.passed_well(place.lateral, mark.lateral) {
                boat.flow = (boat.flow + 1).min(crate::boat::FULL_FLOW);
                self.events.push(Event::MarkPassed { boat: i, flow: boat.flow });
            } else {
                boat.flow = 0;
                self.events.push(Event::MarkMissed { boat: i });
            }
        }

        let lap_end = f32::from(standing.laps_done + 1) * self.track.length;
        if standing.total < lap_end {
            return;
        }
        let overshoot = (standing.total - lap_end) / moved.max(1e-3) * STEP;
        let now = self.clock - overshoot.min(STEP);
        let seconds = now - standing.lap_started;
        standing.lap_started = now;
        standing.laps_done += 1;
        standing.best_lap = Some(standing.best_lap.map_or(seconds, |best| best.min(seconds)));
        self.events.push(Event::LapDone { boat: i, lap: standing.laps_done, seconds });
        if standing.laps_done + 1 == self.track.laps {
            self.events.push(Event::FinalLap { boat: i });
        }
        if standing.laps_done == self.track.laps {
            standing.finish_time = Some(now);
        }
    }

    fn rank(&mut self) {
        let mut order: Vec<usize> = (0..self.boats.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&self.standings[a], &self.standings[b]);
            match (a.finish_time, b.finish_time) {
                (Some(a), Some(b)) => a.total_cmp(&b),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => b.total.total_cmp(&a.total),
            }
        });
        for (rank, boat) in order.into_iter().enumerate() {
            self.standings[boat].position = rank + 1;
        }
        let finishers: Vec<usize> = self
            .events
            .iter()
            .filter_map(|event| match *event {
                Event::LapDone { boat, lap, .. } if lap == self.track.laps => Some(boat),
                _ => None,
            })
            .collect();
        for boat in finishers {
            let standing = &self.standings[boat];
            self.events.push(Event::Finished {
                boat,
                position: standing.position,
                seconds: standing.finish_time.unwrap_or(self.clock),
            });
        }
    }

    fn maybe_end(&mut self) {
        if self.phase != Phase::Racing {
            return;
        }
        let everyone = self.standings.iter().all(|s| s.finish_time.is_some());
        let first_home = match self.player {
            Some(player) => self.standings[player].finish_time,
            None => self.standings.iter().filter_map(|s| s.finish_time).reduce(f32::min),
        };
        let waited = first_home.is_some_and(|time| self.clock - time > WAIT_FOR_STRAGGLERS);
        if everyone || waited {
            self.phase = Phase::Finished;
        }
    }
}
