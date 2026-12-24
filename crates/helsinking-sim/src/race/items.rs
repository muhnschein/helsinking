use std::f32::consts::TAU;

use glam::Vec2;

use super::{Event, Hazard, Race, STEP, WAKE_PACKETS};
use crate::item::{Held, Item, Projectile, ProjectileKind, Slick};
use crate::sea::{PACKETS, Packet};
use crate::track::right_of;

const CRATE_REACH: f32 = 2.4;
const CRATE_RESPAWN: f32 = 4.0;
const ROULETTE_SECONDS: f32 = 1.1;
const COFFEE_BOOST: f32 = 1.3;
const ICEBREAKER_SECONDS: f32 = 6.0;
const GRACE_SECONDS: f32 = 2.5;
const SPIN_SECONDS: f32 = 1.1;
const PECK_SECONDS: f32 = 0.55;
const HERRING_LEAD: f32 = 17.0;
const HERRING_BOUNCES: u8 = 4;
const GULL_SPEED: f32 = 38.0;
const STRIKE_REACH: f32 = 2.1;
const SLICK_REACH: f32 = 2.0;
const MAX_SLICKS: usize = 12;
const WAVE_LEAD: f32 = 1.0;
const WAVE_GAIN: f32 = 1.8;
const WAVE_HEIGHT: f32 = 1.5;
const WAVE_LENGTH: f32 = 22.0;
const WAVE_SECONDS: f32 = 8.0;
const SLIPSTREAM_SECONDS: f32 = 1.5;
const SLIPSTREAM_REACH: std::ops::Range<f32> = 3.0..14.0;

#[derive(Clone, Copy, Debug)]
pub struct RollingWave {
    pub owner: usize,
    slot: usize,
    distance: f32,
    lateral: f32,
    speed: f32,
    half_width: f32,
    age: f32,
}

impl Race {
    pub fn rolling_waves(&self) -> &[RollingWave] {
        &self.rolling_waves
    }

    pub(super) fn run_items(&mut self) {
        self.take_crates();
        for i in 0..self.boats.len() {
            self.finish_roulette(i);
            let wants = self.wanted_item[i];
            let pressed = wants && !self.standings[i].item_held;
            self.standings[i].item_held = wants;
            if pressed && self.boats[i].spin == 0.0 && self.standings[i].finish_time.is_none() {
                self.use_item(i);
            }
        }
        self.fly_projectiles();
        self.run_slicks();
        self.roll_waves();
    }

    fn take_crates(&mut self) {
        for index in 0..self.crates.len() {
            let crate_ = &mut self.crates[index];
            crate_.respawn = (crate_.respawn - STEP).max(0.0);
            if crate_.respawn > 0.0 {
                continue;
            }
            let taker = self
                .boats
                .iter()
                .position(|boat| boat.at().distance_squared(crate_.position) < CRATE_REACH * CRATE_REACH);
            let Some(boat) = taker else { continue };
            crate_.respawn = CRATE_RESPAWN;
            self.events.push(Event::CrateTaken { boat, index });
            let state = &mut self.boats[boat];
            if state.item.is_none() && state.roulette == 0.0 {
                state.roulette = ROULETTE_SECONDS;
            }
        }
    }

    fn finish_roulette(&mut self, i: usize) {
        if self.boats[i].roulette == 0.0 {
            return;
        }
        self.boats[i].roulette = (self.boats[i].roulette - STEP).max(0.0);
        if self.boats[i].roulette == 0.0 {
            let item = Item::draw(self.standings[i].position, self.boats.len(), &mut self.rng);
            self.boats[i].item = Some(Held::from(item));
            self.events.push(Event::ItemReady { boat: i, item });
        }
    }

    pub fn give_item(&mut self, boat: usize, item: Item) {
        self.boats[boat].item = Some(Held::from(item));
    }

    fn use_item(&mut self, i: usize) {
        let Some(held) = self.boats[i].item else { return };
        self.boats[i].item = (held.uses > 1).then(|| Held { uses: held.uses - 1, ..held });
        self.events.push(Event::ItemUsed { boat: i, item: held.item });
        let boat = &mut self.boats[i];
        let (at, forward, speed) = (boat.at(), boat.forward(), boat.speed());
        match held.item {
            Item::Coffee | Item::CoffeePot => {
                let mut boosts = Vec::new();
                boat.give_boost(COFFEE_BOOST, &mut boosts);
                self.report(i, boosts);
            }
            Item::Salmiakki => {
                if self.slicks.len() == MAX_SLICKS {
                    self.slicks.remove(0);
                }
                let id = self.new_id();
                self.slicks.push(Slick {
                    id,
                    owner: i,
                    position: at - forward * 3.2,
                    life: 45.0,
                    harmless_to_owner: 1.0,
                });
            }
            Item::Herring => {
                let velocity = forward * (speed.max(12.0) + HERRING_LEAD);
                self.launch(i, ProjectileKind::Herring, velocity, 5.0);
            }
            Item::Gull => {
                let position = self.standings[i].position;
                let target = self.standings.iter().position(|s| s.position + 1 == position);
                let kind = target.map_or(ProjectileKind::Herring, |target| ProjectileKind::Gull { target });
                self.launch(i, kind, forward * GULL_SPEED, 14.0);
            }
            Item::LifeRing => boat.shield = true,
            Item::BigWave => self.raise_wave(i),
            Item::Icebreaker => {
                boat.icebreaker = ICEBREAKER_SECONDS;
                boat.spin = 0.0;
                boat.swamped = 0.0;
            }
        }
    }

    fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    fn launch(&mut self, owner: usize, kind: ProjectileKind, velocity: Vec2, life: f32) {
        let boat = &self.boats[owner];
        let position = boat.at() + boat.forward() * 2.6;
        let height = self.sea.height(position);
        let near = self.standings[owner].place.index;
        let id = self.new_id();
        self.projectiles.push(Projectile {
            id,
            kind,
            owner,
            position,
            height,
            velocity,
            near,
            life,
            bounces: 0,
            harmless_to_owner: 0.5,
        });
    }

    fn raise_wave(&mut self, owner: usize) {
        let slot = (WAKE_PACKETS..PACKETS)
            .find(|slot| self.rolling_waves.iter().all(|w| w.slot != *slot))
            .unwrap_or_else(|| self.rolling_waves.remove(0).slot);
        let place = &self.standings[owner].place;
        self.rolling_waves.push(RollingWave {
            owner,
            slot,
            distance: place.distance + 1.0,
            lateral: 0.0,
            speed: self.boats[owner].cruising_speed() + WAVE_LEAD,
            half_width: place.half_width + 4.0,
            age: 0.0,
        });
    }

    fn roll_waves(&mut self) {
        let mut caught = Vec::new();
        let mut waves = std::mem::take(&mut self.rolling_waves);
        waves.retain_mut(|wave| {
            let before = self.sea.packets[wave.slot];
            wave.age += STEP;
            wave.speed += WAVE_GAIN * STEP;
            wave.distance += wave.speed * STEP;
            let (centre, dir) = self.track.point(wave.distance);
            let fade = (wave.age / 0.5).min((WAVE_SECONDS - wave.age) / 1.5).clamp(0.0, 1.0);
            if wave.age >= WAVE_SECONDS {
                self.sea.packets[wave.slot] = Packet::default();
                return false;
            }
            let packet = Packet {
                origin: centre + right_of(dir) * wave.lateral,
                dir,
                amplitude: WAVE_HEIGHT * fade,
                wavenumber: TAU / WAVE_LENGTH,
                half_length: WAVE_LENGTH * 0.75,
                half_width: wave.half_width,
                velocity: dir * wave.speed,
            };
            self.sea.packets[wave.slot] = packet;
            if fade < 0.6 || before.amplitude == 0.0 {
                return true;
            }
            for (i, boat) in self.boats.iter().enumerate() {
                let was_ahead = (Vec2::new(boat.previous_position.x, boat.previous_position.z)
                    - (before.origin - before.velocity * STEP))
                    .dot(before.dir)
                    > 0.0;
                let offset = boat.at() - packet.origin;
                let passed = was_ahead && offset.dot(dir) <= 0.0;
                let within = offset.length() < wave.half_width;
                if i != wave.owner && passed && within && !boat.airborne {
                    caught.push((i, wave.owner));
                }
            }
            true
        });
        self.rolling_waves = waves;
        for (boat, by) in caught {
            self.strike(boat, by, Hazard::BigWave);
        }
    }

    pub(super) fn strike(&mut self, victim: usize, by: usize, hazard: Hazard) -> bool {
        let standing = &mut self.standings[victim];
        let boat = &mut self.boats[victim];
        if standing.grace > 0.0 || boat.icebreaker > 0.0 {
            return false;
        }
        standing.grace = GRACE_SECONDS;
        if boat.shield {
            boat.shield = false;
            self.events.push(Event::Blocked { boat: victim });
            return false;
        }
        match hazard {
            Hazard::Slick | Hazard::Herring | Hazard::Icebreaker => boat.spin_out(SPIN_SECONDS),
            Hazard::Gull => boat.spin_out(PECK_SECONDS),
            Hazard::BigWave => boat.swamp(),
        }
        self.events.push(Event::Hit { boat: victim, by, hazard });
        true
    }

    fn fly_projectiles(&mut self) {
        let mut flying = std::mem::take(&mut self.projectiles);
        flying.retain_mut(|shot| {
            shot.life -= STEP;
            shot.harmless_to_owner -= STEP;
            shot.position += shot.velocity * STEP;
            let place = self.track.project(shot.position, shot.near);
            shot.near = place.index;
            match shot.kind {
                ProjectileKind::Herring => {
                    shot.height = self.sea.height(shot.position);
                    let outward = place.right * place.lateral.signum();
                    let into_wall = shot.velocity.dot(outward);
                    if place.lateral.abs() > place.half_width - 0.5 && into_wall > 0.0 {
                        shot.velocity -= outward * (2.0 * into_wall);
                        shot.bounces += 1;
                    }
                    let grounded =
                        self.track.islands.iter().any(|i| i.push_out(shot.position, 0.3).is_some());
                    if shot.bounces > HERRING_BOUNCES || grounded {
                        return false;
                    }
                }
                ProjectileKind::Gull { target } => {
                    let boat = &self.boats[target];
                    let gap = self.track.gap(place.distance, self.standings[target].place.distance);
                    let aim =
                        if gap.abs() < 16.0 { boat.at() } else { self.track.point(place.distance + 12.0).0 };
                    let wanted = (aim - shot.position).normalize_or(place.tangent) * GULL_SPEED;
                    shot.velocity = shot.velocity.lerp(wanted, 1.0 - (-7.0 * STEP).exp());
                    let cruising = if gap.abs() < 25.0 { 1.2 } else { 4.5 };
                    let goal = self.sea.height(shot.position).max(boat.position.y - 1.0) + cruising;
                    shot.height += (goal - shot.height) * (1.0 - (-3.0 * STEP).exp());
                }
            }
            let struck = self.boats.iter().enumerate().position(|(i, boat)| {
                let safe = i == shot.owner && shot.harmless_to_owner > 0.0;
                let aimed_elsewhere = matches!(shot.kind, ProjectileKind::Gull { target } if target != i);
                let jumped_over = shot.kind == ProjectileKind::Herring && boat.position.y > shot.height + 1.6;
                !safe
                    && !aimed_elsewhere
                    && !jumped_over
                    && boat.at().distance_squared(shot.position) < STRIKE_REACH * STRIKE_REACH
            });
            if let Some(victim) = struck {
                self.shot_lands(shot, victim);
                return false;
            }
            shot.life > 0.0
        });
        self.projectiles = flying;
    }

    fn shot_lands(&mut self, shot: &Projectile, victim: usize) {
        let ProjectileKind::Gull { .. } = shot.kind else {
            self.strike(victim, shot.owner, Hazard::Herring);
            return;
        };
        if !self.strike(victim, shot.owner, Hazard::Gull) {
            return;
        }
        if self.boats[shot.owner].item.is_none()
            && let Some(loot) = self.boats[victim].item.take()
        {
            self.boats[shot.owner].item = Some(loot);
            self.events.push(Event::ItemStolen { from: victim, by: shot.owner });
        }
    }

    fn run_slicks(&mut self) {
        let mut slicks = std::mem::take(&mut self.slicks);
        slicks.retain_mut(|slick| {
            slick.life -= STEP;
            slick.harmless_to_owner -= STEP;
            let stepped_in = self.boats.iter().enumerate().position(|(i, boat)| {
                let safe = i == slick.owner && slick.harmless_to_owner > 0.0;
                !safe
                    && !boat.airborne
                    && boat.at().distance_squared(slick.position) < SLICK_REACH * SLICK_REACH
            });
            if let Some(victim) = stepped_in {
                self.strike(victim, slick.owner, Hazard::Slick);
                return false;
            }
            slick.life > 0.0
        });
        self.slicks = slicks;
    }

    pub(super) fn run_slipstream(&mut self) {
        for i in 0..self.boats.len() {
            let boat = &self.boats[i];
            let forward = boat.forward();
            let tucked_in = self.boats.iter().enumerate().any(|(j, other)| {
                let offset = other.at() - boat.at();
                j != i
                    && SLIPSTREAM_REACH.contains(&offset.dot(forward))
                    && offset.dot(right_of(forward)).abs() < 1.3
                    && other.forward().dot(forward) > 0.85
            });
            let working = boat.speed_share() > 0.7 && boat.boost == 0.0;
            let draft = &mut self.standings[i].draft;
            *draft = if tucked_in && working { *draft + STEP } else { (*draft - 2.0 * STEP).max(0.0) };
            if *draft >= SLIPSTREAM_SECONDS {
                *draft = 0.0;
                let mut boosts = Vec::new();
                self.boats[i].give_boost(0.6, &mut boosts);
                self.report(i, boosts);
                self.events.push(Event::Slipstream { boat: i });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::race::{Phase, RaceConfig};
    use crate::racer::Racer;
    use crate::track::TrackId;

    fn wave_passes(prepare: impl Fn(&mut Race)) -> Vec<Event> {
        let grid = vec![Racer::Norppa, Racer::Kettu];
        let mut race = Race::new(&RaceConfig { grid, ..RaceConfig::demo(TrackId::Kauppatori, 1) });
        race.phase = Phase::Racing;
        prepare(&mut race);
        race.raise_wave(1);
        for _ in 0..180 {
            race.sea.advance(STEP);
            race.roll_waves();
        }
        race.events
    }

    #[test]
    fn the_big_wave_swamps_whoever_it_catches_but_not_its_owner() {
        let swamped = Event::Hit { boat: 0, by: 1, hazard: Hazard::BigWave };
        assert_eq!(wave_passes(|race| place_ahead(race, 20.0)), [swamped]);
    }

    #[test]
    fn jumping_clears_the_big_wave() {
        let events = wave_passes(|race| {
            place_ahead(race, 20.0);
            race.boats[0].airborne = true;
        });
        assert_eq!(events, []);
    }

    fn place_ahead(race: &mut Race, metres: f32) {
        let (at, _) = race.track.point(race.standings[1].place.distance + metres);
        let boat = &mut race.boats[0];
        boat.position = Vec3::new(at.x, 0.0, at.y);
        boat.previous_position = boat.position;
    }

    #[test]
    fn a_gull_brings_back_what_the_victim_was_holding() {
        let mut race = Race::new(&RaceConfig::demo(TrackId::Kauppatori, 1));
        race.give_item(2, Item::Coffee);
        let gull = ProjectileKind::Gull { target: 2 };
        race.launch(5, gull, Vec2::ZERO, 1.0);
        let shot = race.projectiles[0].clone();
        race.shot_lands(&shot, 2);
        assert_eq!(race.boats[2].item, None);
        assert_eq!(race.boats[5].item, Some(Held::from(Item::Coffee)));
    }
}
