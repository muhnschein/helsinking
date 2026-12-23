use glam::{Vec2, Vec3};

use super::{Event, Hazard, Race, STEP};
use crate::boat::{RADIUS, wrap_angle, yaw_of};
use crate::track::{Contact, right_of};

pub(super) const STEP_UP: f32 = 0.6;

const BOUNCE: f32 = 0.3;
const SCRAPE: f32 = 0.35;
const FULL_STRENGTH_SPEED: f32 = 18.0;
const STUCK_SPEED: f32 = 1.2;
const STUCK_SECONDS: f32 = 3.0;

impl Race {
    pub(super) fn collide(&mut self) {
        for i in 0..self.boats.len() {
            self.stay_in_channel(i);
            self.avoid_islands(i);
            self.avoid_ramp_sides(i);
            self.avoid_ferries(i);
            self.rescue_if_stuck(i);
        }
        for a in 0..self.boats.len() {
            for b in a + 1..self.boats.len() {
                self.bump(a, b);
            }
        }
    }

    fn stay_in_channel(&mut self, i: usize) {
        let place = self.track.project(self.boats[i].at(), self.standings[i].place.index);
        let over = place.lateral.abs() + RADIUS - place.half_width;
        if over > 0.0 {
            let normal = -place.right * place.lateral.signum();
            self.rebound(i, Contact { depth: over, normal }, Vec2::ZERO);
        }
    }

    fn avoid_islands(&mut self, i: usize) {
        let at = self.boats[i].at();
        let contact = self.track.islands.iter().find_map(|island| {
            let above = self.boats[i].position.y > island.height;
            if above { None } else { island.push_out(at, RADIUS) }
        });
        if let Some(contact) = contact {
            self.rebound(i, contact, Vec2::ZERO);
        }
    }

    fn avoid_ramp_sides(&mut self, i: usize) {
        let boat = &self.boats[i];
        let at = boat.at();
        let contact = self.track.ramps.iter().zip(&self.ramp_heights).find_map(|(ramp, &base)| {
            let share = ramp.climb(at)?;
            if boat.position.y > base + share * ramp.height - STEP_UP {
                return None;
            }
            let across = (at - ramp.position).dot(right_of(ramp.forward));
            let to_side = ramp.half_width - across.abs();
            let to_back = (1.0 - share) * ramp.length;
            Some(if to_back < to_side {
                Contact { depth: to_back, normal: ramp.forward }
            } else {
                Contact { depth: to_side, normal: right_of(ramp.forward) * across.signum() }
            })
        });
        if let Some(contact) = contact {
            self.rebound(i, contact, Vec2::ZERO);
        }
    }

    fn avoid_ferries(&mut self, i: usize) {
        let at = self.boats[i].at();
        let contact = self.track.ferries.iter().zip(&self.ferry_poses).find_map(|(ferry, pose)| {
            let side = right_of(pose.heading);
            let offset = at - pose.position;
            let spine = ferry.half_length - ferry.half_beam;
            let along = offset.dot(pose.heading).clamp(-spine, spine);
            let away = offset - pose.heading * along;
            let depth = ferry.half_beam + RADIUS - away.length();
            (depth > 0.0).then(|| {
                let normal = away.try_normalize().unwrap_or(side);
                (Contact { depth, normal }, pose.heading * ferry.speed * pose.under_way)
            })
        });
        if let Some((contact, velocity)) = contact {
            self.rebound(i, contact, velocity);
        }
    }

    fn rebound(&mut self, i: usize, contact: Contact, surface_velocity: Vec2) {
        let boat = &mut self.boats[i];
        boat.position += flat(contact.normal * contact.depth);
        let relative = boat.ground_velocity() - surface_velocity;
        let closing = -relative.dot(contact.normal);
        if closing <= 0.0 {
            return;
        }
        let strength = (closing / FULL_STRENGTH_SPEED).min(1.0);
        let slide = relative + contact.normal * closing;
        let kept = slide * (1.0 - SCRAPE * strength) + contact.normal * (closing * BOUNCE);
        let velocity = kept + surface_velocity;
        boat.velocity.x = velocity.x;
        boat.velocity.z = velocity.y;
        if velocity.length() > 2.0 {
            boat.yaw = wrap_angle(boat.yaw + 0.12 * wrap_angle(yaw_of(velocity) - boat.yaw));
        }
        if strength > 0.35 {
            boat.drift = None;
        }
        if strength > 0.12 {
            self.events.push(Event::WallHit { boat: i, strength });
        }
    }

    fn rescue_if_stuck(&mut self, i: usize) {
        let boat = &self.boats[i];
        let pushing = boat.throttle > 0.5 && boat.spin == 0.0;
        let standing = &mut self.standings[i];
        standing.stuck = if pushing && boat.speed() < STUCK_SPEED { standing.stuck + STEP } else { 0.0 };
        if standing.stuck < STUCK_SECONDS {
            return;
        }
        standing.stuck = 0.0;
        let sample = self.track.sample(standing.place.distance + 6.0);
        let at = sample.position + sample.right() * sample.racing_line;
        let height = self.sea.height(at) + 0.5;
        let boat = &mut self.boats[i];
        boat.position = Vec3::new(at.x, height, at.y);
        boat.previous_position = boat.position;
        boat.velocity = flat(sample.tangent * 5.0);
        boat.yaw = yaw_of(sample.tangent);
        self.events.push(Event::Rescued { boat: i });
    }

    fn bump(&mut self, a: usize, b: usize) {
        let offset = self.boats[b].position - self.boats[a].position;
        let apart = Vec2::new(offset.x, offset.z);
        let overlap = 2.0 * RADIUS - apart.length();
        if overlap <= 0.0 || offset.y.abs() > 1.6 {
            return;
        }
        let normal = apart.try_normalize().unwrap_or(right_of(self.boats[a].forward()));
        let mass = |i: usize| {
            let armoured = if self.boats[i].icebreaker > 0.0 { 6.0 } else { 1.0 };
            self.boats[i].racer.handling().mass * armoured
        };
        let (mass_a, mass_b) = (mass(a), mass(b));
        let share_a = mass_b / (mass_a + mass_b);
        let closing = (self.boats[a].ground_velocity() - self.boats[b].ground_velocity()).dot(normal);
        self.boats[a].position -= flat(normal * overlap * share_a);
        self.boats[b].position += flat(normal * overlap * (1.0 - share_a));
        if closing > 0.0 {
            let push = (closing * 1.4).max(1.5);
            self.boats[a].velocity -= flat(normal * push * share_a);
            self.boats[b].velocity += flat(normal * push * (1.0 - share_a));
            if closing > 1.0 {
                self.events
                    .push(Event::Bump { boats: [a, b], strength: (closing / FULL_STRENGTH_SPEED).min(1.0) });
            }
        }
        for (rammer, victim) in [(a, b), (b, a)] {
            if self.boats[rammer].icebreaker > 0.0 {
                self.strike(victim, rammer, Hazard::Icebreaker);
            }
        }
    }
}

pub(super) fn flat(v: Vec2) -> Vec3 {
    Vec3::new(v.x, 0.0, v.y)
}
