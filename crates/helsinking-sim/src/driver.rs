use crate::boat::{Boat, Input, wrap_angle, yaw_of};
use crate::item::{Item, Slick};
use crate::rng::Rng;
use crate::track::{Projection, Track};

const DRIFT_BASE: f32 = 0.98;
const DRIFT_RANGE: f32 = 0.62;
const LINE_CLEARANCE: f32 = 2.2;

#[derive(Clone, Debug)]
pub struct Driver {
    pub skill: f32,
    lane: f32,
    lane_left: f32,
    item_wait: f32,
    drifting: bool,
    trick_wait: Option<f32>,
}

pub(crate) struct View<'a> {
    pub track: &'a Track,
    pub boat: &'a Boat,
    pub place: &'a Projection,
    pub slicks: &'a [Slick],
    pub position: usize,
    pub gap_ahead: f32,
    pub gap_behind: f32,
}

impl Driver {
    pub fn new(skill: f32) -> Self {
        Self { skill, lane: 0.0, lane_left: 0.0, item_wait: 2.0, drifting: false, trick_wait: None }
    }

    pub(crate) fn drive(&mut self, view: &View, rng: &mut Rng, dt: f32) -> Input {
        let boat = view.boat;
        self.pick_lane(rng, dt);
        let turn = self.wanted_turn(view);
        let trick = self.wants_trick(boat, rng, dt);
        let steer = self.steer(view, turn);
        Input {
            steer: steer.clamp(-1.0, 1.0),
            throttle: self.throttle(view),
            brake: false,
            drift: self.drifting || trick,
            item: self.wants_item(view, rng, dt),
        }
    }

    fn pick_lane(&mut self, rng: &mut Rng, dt: f32) {
        self.lane_left -= dt;
        if self.lane_left < 0.0 {
            let sloppiness = 1.2 + 3.4 * (1.0 - self.skill);
            self.lane = rng.range(-sloppiness, sloppiness);
            self.lane_left = rng.range(2.0, 5.0);
        }
    }

    fn wanted_turn(&self, view: &View) -> f32 {
        let boat = view.boat;
        let track = view.track;
        let ahead = view.place.distance + 6.0 + 0.5 * boat.speed();
        let sample = track.sample(ahead);
        let near =
            |distance: f32, reach: f32| (-6.0..reach).contains(&track.gap(view.place.distance, distance));
        let tight = track.islands.iter().any(|i| near(i.distance, 30.0))
            || track.marks.iter().any(|m| near(m.distance, 18.0));
        let mut lateral = sample.racing_line + if tight { 0.0 } else { self.lane };
        for slick in view.slicks {
            let place = track.project_anywhere(slick.position);
            let gap = track.gap(view.place.distance, place.distance);
            if (0.0..26.0).contains(&gap) && (place.lateral - lateral).abs() < 3.0 && self.skill > 0.35 {
                lateral = place.lateral + if place.lateral > 0.0 { -3.4 } else { 3.4 };
            }
        }
        let room = sample.half_width - LINE_CLEARANCE;
        let aim = sample.position + sample.right() * lateral.clamp(-room, room);
        let error = wrap_angle(yaw_of(aim - boat.at()) - boat.yaw);
        (-error * 2.6).clamp(-1.6, 1.6)
    }

    fn steer(&mut self, view: &View, turn: f32) -> f32 {
        let boat = view.boat;
        if let Some(drift) = boat.drift {
            let inward = turn * drift.side;
            self.drifting = inward > 0.3;
            return drift.side * (inward - DRIFT_BASE) / DRIFT_RANGE;
        }
        let from = view.place.distance;
        let bend = (1..=6).map(|i| view.track.sample(from + 6.0 * i as f32).curvature).sum::<f32>() / 6.0;
        let needed = (bend * boat.speed()).abs();
        let worth_it = needed > 0.75 - 0.25 * self.skill && turn.abs() > 0.45 && turn * bend > 0.0;
        self.drifting = worth_it && self.skill > 0.25 && boat.speed_share() > 0.6;
        turn
    }

    fn throttle(&self, view: &View) -> f32 {
        const CORNERING_LIMIT: f32 = 1.25;
        let speed = view.boat.speed();
        let sharpest = (1..=5)
            .map(|i| view.track.sample(view.place.distance + 5.0 * i as f32).curvature.abs())
            .fold(0.0, f32::max);
        if sharpest * speed > CORNERING_LIMIT + 0.3 * (1.0 - self.skill) { 0.45 } else { 1.0 }
    }

    fn wants_trick(&mut self, boat: &Boat, rng: &mut Rng, dt: f32) -> bool {
        if !boat.airborne || boat.drift.is_some() {
            self.trick_wait = None;
            return false;
        }
        if boat.air_time < 1.5 * dt && boat.velocity.y > 2.0 && rng.chance(self.skill * 0.7) {
            self.trick_wait = Some(rng.range(0.05, 0.2));
        }
        match &mut self.trick_wait {
            Some(left) => {
                *left -= dt;
                (-0.05..0.0).contains(left)
            }
            None => false,
        }
    }

    fn wants_item(&mut self, view: &View, rng: &mut Rng, dt: f32) -> bool {
        let Some(held) = view.boat.item else {
            self.item_wait = rng.range(0.6, 3.5 - 2.0 * self.skill);
            return false;
        };
        self.item_wait -= dt;
        if self.item_wait > 0.0 {
            return false;
        }
        let straight = view.track.sample(view.place.distance + 15.0).curvature.abs() < 0.02;
        let good_moment = match held.item {
            Item::Coffee | Item::CoffeePot => view.boat.boost == 0.0 && straight,
            Item::Icebreaker | Item::LifeRing => true,
            Item::Salmiakki => view.gap_behind < 25.0,
            Item::Herring => straight && view.gap_ahead < 35.0,
            Item::Gull | Item::BigWave => view.position > 1,
        };
        let patience_over = self.item_wait < -8.0;
        if good_moment || patience_over {
            self.item_wait = rng.range(0.8, 2.5);
            return true;
        }
        false
    }
}
