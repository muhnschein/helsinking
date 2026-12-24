use bevy::math::{Quat, Vec2, Vec3};
use bevy::prelude::Transform;
use helsinking_sim::boat::wrap_angle;

const BACK: f32 = 7.4;
const UP: f32 = 3.25;
const LOOK_AHEAD: f32 = 7.5;
const LONGEST_DROP: f32 = 0.9;

#[derive(Clone, Copy, Debug)]
pub struct Subject {
    pub position: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    pub cruising: f32,
    pub boost: f32,
    pub steer: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Chase {
    yaw: f32,
    height: f32,
    push: f32,
    lean: f32,
    shake: f32,
    clock: f32,
    pub place: Transform,
    pub fov: f32,
}

impl Chase {
    pub fn behind(subject: &Subject) -> Self {
        let mut chase = Self {
            yaw: subject.yaw,
            height: subject.position.y,
            push: 0.0,
            lean: 0.0,
            shake: 0.0,
            clock: 0.0,
            place: Transform::IDENTITY,
            fov: 1.1,
        };
        chase.settle(subject, 0.0, -10.0);
        chase
    }

    pub fn jolt(&mut self, strength: f32) {
        self.shake = self.shake.max(strength.clamp(0.0, 1.0));
    }

    pub fn follow(&mut self, subject: &Subject, tilt: f32, floor: f32, dt: f32) {
        let ease = |rate: f32| 1.0 - (-rate * dt).exp();
        let course = Vec2::new(subject.velocity.x, subject.velocity.z);
        let heading = if course.length() > 5.0 { (-course.x).atan2(-course.y) } else { subject.yaw };
        let wanted = subject.yaw + wrap_angle(heading - subject.yaw) * 0.45;
        self.yaw += wrap_angle(wanted - self.yaw) * ease(5.2);
        self.height += (subject.position.y - self.height) * ease(3.2);
        self.height = self.height.min(subject.position.y + LONGEST_DROP);
        let speed = subject.velocity.length() / subject.cruising.max(1.0);
        let wanted = speed.min(1.0) * 0.55 + if subject.boost > 0.0 { 0.75 } else { 0.0 };
        self.push += (wanted - self.push) * ease(if wanted > self.push { 6.0 } else { 2.2 });
        self.lean += (subject.steer * 0.05 - self.lean) * ease(4.0);
        self.shake *= (-5.5 * dt).exp();
        self.clock += dt;
        self.settle(subject, tilt, floor);
    }

    fn settle(&mut self, subject: &Subject, tilt: f32, floor: f32) {
        let turn = Quat::from_rotation_y(self.yaw);
        let forward = turn * Vec3::NEG_Z;
        let anchor = subject.position.with_y(self.height);
        let back = BACK - self.push * 0.5;
        let mut eye = anchor - forward * back + Vec3::Y * (UP - self.push * 0.35);
        eye.y = eye.y.max(floor + 1.1);
        let target = anchor + forward * LOOK_AHEAD + Vec3::Y * 0.75;
        let rattle = Vec2::new((self.clock * 71.0).sin(), (self.clock * 57.0).cos()) * self.shake * 0.022;
        self.fov = 0.84 + self.push * 0.26;
        self.place = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        self.place.rotate_local(Quat::from_rotation_z(-self.lean + tilt));
        self.place.rotate_local(Quat::from_rotation_x(rattle.x) * Quat::from_rotation_y(rattle.y));
    }

    pub fn show(&mut self, from: Transform, share: f32) {
        self.place = Transform {
            translation: from.translation.lerp(self.place.translation, share),
            rotation: from.rotation.slerp(self.place.rotation, share),
            scale: Vec3::ONE,
        };
    }

    pub fn orbit(at: Vec3, turn: f32, reach: f32, lift: f32) -> Transform {
        let around = Vec2::from_angle(turn) * reach;
        Transform::from_translation(at + Vec3::new(around.x, lift, around.y))
            .looking_at(at + Vec3::Y * 0.6, Vec3::Y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use helsinking_sim::{Race, RaceConfig, TrackId};

    #[test]
    fn the_own_boat_stays_on_screen_off_ramps_and_waves() {
        for id in TrackId::ALL {
            let mut race = Race::new(&RaceConfig::demo(id, 7));
            let subject = |race: &Race| {
                let boat = &race.boats()[0];
                Subject {
                    position: boat.position,
                    yaw: boat.yaw,
                    velocity: boat.velocity,
                    cruising: boat.cruising_speed(),
                    boost: boat.boost,
                    steer: boat.steer,
                }
            };
            let mut chase = Chase::behind(&subject(&race));
            for frame in 0..60 * 60 {
                let input = race.autopilot(0);
                race.step(input);
                chase.follow(&subject(&race), 0.0, -9.0, 1.0 / 60.0);
                let seen = chase.place.compute_affine().inverse().transform_point3(race.boats()[0].position);
                let height = seen.y / -seen.z / (chase.fov / 2.0).tan();
                assert!((-0.8..0.8).contains(&height), "{id:?} frame {frame}: {height}");
            }
        }
    }
}
