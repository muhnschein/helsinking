use glam::{Mat3, Quat, Vec2, Vec3};

use crate::item::Held;
use crate::racer::Racer;
use crate::sea::Surface;
use crate::track::right_of;

pub const RADIUS: f32 = 1.3;
pub const GRAVITY: f32 = 15.0;
pub const BASE_TOP_SPEED: f32 = 22.0;
pub const FULL_FLOW: u8 = 5;

const DRAFT: f32 = 0.16;
const BUOYANCY: f32 = GRAVITY / DRAFT;
const BUOYANCY_DAMPING: f32 = 9.5;
const PICK_UP: f32 = 0.72;
const WAVE_PULL: f32 = 11.0;
const WAVE_YAW: f32 = 0.55;
const TURN_RATE: f32 = 1.12;
const LOW_SPEED_TURN_BONUS: f32 = 0.45;
const GRIP: f32 = 5.0;
const DRIFT_GRIP: f32 = 2.1;
const HOP_SPEED: f32 = 2.2;
const TRICK_WINDOW: f32 = 0.28;
const TRICK_LIFT: f32 = 2.4;
const DRIFT_MIN_SPEED: f32 = 9.0;
const DRIFT_MIN_STEER: f32 = 0.18;
const TIERS: [(f32, f32); 3] = [(0.85, 0.65), (1.75, 1.15), (2.9, 1.8)];
const BOOST_GAIN: f32 = 0.34;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub steer: f32,
    pub throttle: f32,
    pub brake: bool,
    pub drift: bool,
    pub item: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BoatEvent {
    Hop,
    DriftStart,
    DriftTier(u8),
    Boost { seconds: f32 },
    Launch,
    Trick,
    Landing { impact: f32, clean: bool },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drift {
    pub side: f32,
    pub charge: f32,
    pub tier: u8,
}

#[derive(Clone, Debug)]
pub struct Boat {
    pub racer: Racer,
    pub position: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    pub yaw_rate: f32,
    pub rotation: Quat,
    pub previous_position: Vec3,
    pub previous_rotation: Quat,
    pub steer: f32,
    pub throttle: f32,
    pub airborne: bool,
    pub air_time: f32,
    pub trick: bool,
    pub drift: Option<Drift>,
    pub boost: f32,
    pub flow: u8,
    pub spin: f32,
    pub swamped: f32,
    pub shield: bool,
    pub icebreaker: f32,
    pub item: Option<Held>,
    pub roulette: f32,
    pub(crate) class_speed: f32,
    pub(crate) pace: f32,
    up: Vec3,
    lean: f32,
    was_drift_held: bool,
    since_launch: f32,
}

impl Boat {
    pub fn new(racer: Racer, at: Vec2, forward: Vec2, height: f32, class_speed: f32) -> Self {
        let yaw = yaw_of(forward);
        let position = Vec3::new(at.x, height, at.y);
        let rotation = Quat::from_rotation_y(yaw);
        Self {
            racer,
            position,
            velocity: Vec3::ZERO,
            yaw,
            yaw_rate: 0.0,
            rotation,
            previous_position: position,
            previous_rotation: rotation,
            steer: 0.0,
            throttle: 0.0,
            airborne: false,
            air_time: 0.0,
            trick: false,
            drift: None,
            boost: 0.0,
            flow: 0,
            spin: 0.0,
            swamped: 0.0,
            shield: false,
            icebreaker: 0.0,
            item: None,
            roulette: 0.0,
            class_speed,
            pace: 1.0,
            up: Vec3::Y,
            lean: 0.0,
            was_drift_held: false,
            since_launch: f32::MAX,
        }
    }

    pub fn at(&self) -> Vec2 {
        Vec2::new(self.position.x, self.position.z)
    }

    pub fn forward(&self) -> Vec2 {
        forward_of(self.yaw)
    }

    pub fn ground_velocity(&self) -> Vec2 {
        Vec2::new(self.velocity.x, self.velocity.z)
    }

    pub fn speed(&self) -> f32 {
        self.ground_velocity().length()
    }

    pub fn cruising_speed(&self) -> f32 {
        BASE_TOP_SPEED * self.class_speed * self.racer.handling().top_speed
    }

    pub fn speed_share(&self) -> f32 {
        self.speed() / self.cruising_speed()
    }

    pub fn interpolated(&self, alpha: f32) -> (Vec3, Quat) {
        (
            self.previous_position.lerp(self.position, alpha),
            self.previous_rotation.slerp(self.rotation, alpha),
        )
    }

    pub fn give_boost(&mut self, seconds: f32, events: &mut Vec<BoatEvent>) {
        self.boost = self.boost.max(seconds);
        events.push(BoatEvent::Boost { seconds });
    }

    pub fn spin_out(&mut self, seconds: f32) {
        self.spin = seconds;
        self.drift = None;
        self.boost = 0.0;
        self.flow = 0;
        self.velocity.x *= 0.45;
        self.velocity.z *= 0.45;
        self.velocity.y += 2.5;
    }

    pub fn swamp(&mut self) {
        self.swamped = 1.3;
        self.drift = None;
        self.boost = 0.0;
        self.flow = 0;
        self.velocity.x *= 0.6;
        self.velocity.z *= 0.6;
    }

    pub(crate) fn step(&mut self, input: Input, water: Surface, dt: f32, events: &mut Vec<BoatEvent>) {
        self.previous_position = self.position;
        self.previous_rotation = self.rotation;
        self.count_down(dt);

        let helpless = self.spin > 0.0;
        let wanted_steer = if helpless { 0.0 } else { input.steer.clamp(-1.0, 1.0) };
        self.steer += (wanted_steer - self.steer) * (1.0 - (-14.0 * dt).exp());
        self.throttle = if helpless { 0.0 } else { input.throttle.clamp(0.0, 1.0) };

        let pressed = input.drift && !self.was_drift_held && !helpless;
        self.was_drift_held = input.drift;
        self.hop_or_trick(pressed, events);
        self.run_drift(input.drift && !helpless, water, dt, events);
        self.turn(water, dt);
        self.drive(input.brake, water, dt);
        self.heave(water, dt, events);
        self.pose(water, dt);
    }

    fn count_down(&mut self, dt: f32) {
        for timer in [&mut self.boost, &mut self.spin, &mut self.swamped, &mut self.icebreaker] {
            *timer = (*timer - dt).max(0.0);
        }
        self.since_launch += dt;
    }

    fn hop_or_trick(&mut self, pressed: bool, events: &mut Vec<BoatEvent>) {
        if !pressed {
            return;
        }
        if !self.airborne {
            self.velocity.y += HOP_SPEED;
            events.push(BoatEvent::Hop);
        } else if self.since_launch < TRICK_WINDOW && !self.trick {
            self.trick = true;
            self.velocity.y += TRICK_LIFT;
            events.push(BoatEvent::Trick);
        }
    }

    fn run_drift(&mut self, held: bool, water: Surface, dt: f32, events: &mut Vec<BoatEvent>) {
        let fast_enough = self.speed() > DRIFT_MIN_SPEED * self.class_speed;
        let Some(mut drift) = self.drift else {
            if held && fast_enough && self.steer.abs() > DRIFT_MIN_STEER {
                self.drift = Some(Drift { side: self.steer.signum(), charge: 0.0, tier: 0 });
                events.push(BoatEvent::DriftStart);
            }
            return;
        };
        if !fast_enough {
            self.drift = None;
            return;
        }
        if !held {
            self.drift = None;
            if drift.tier > 0 {
                self.give_boost(TIERS[usize::from(drift.tier) - 1].1, events);
            }
            return;
        }
        let tightness = 0.5 + 0.5 * self.steer * drift.side;
        let surfing = (-water.slope.dot(self.forward()) * 3.0).clamp(0.0, 0.8);
        let contact = if self.airborne { 0.35 } else { 1.0 };
        drift.charge += dt * (0.55 + 0.6 * tightness) * (1.0 + surfing) * contact;
        if usize::from(drift.tier) < TIERS.len() && drift.charge >= TIERS[usize::from(drift.tier)].0 {
            drift.tier += 1;
            events.push(BoatEvent::DriftTier(drift.tier));
        }
        self.drift = Some(drift);
    }

    fn turn(&mut self, water: Surface, dt: f32) {
        let handling = self.racer.handling();
        let share = self.speed_share().min(1.3);
        let bite = (self.speed() / 5.0).min(1.0);
        let rate =
            TURN_RATE * handling.turning * bite * (1.0 + LOW_SPEED_TURN_BONUS * (1.0 - share).max(0.0));
        let wanted = match self.drift {
            Some(drift) => -rate * drift.side * (0.98 + 0.62 * self.steer * drift.side),
            None => -rate * self.steer,
        };
        if self.airborne {
            self.yaw_rate += (wanted * 0.55 - self.yaw_rate) * (1.0 - (-2.5 * dt).exp());
        } else {
            let sideways_slope = water.slope.dot(right_of(self.forward())).clamp(-0.6, 0.6);
            let shoved = wanted + WAVE_YAW * sideways_slope * bite;
            self.yaw_rate += (shoved - self.yaw_rate) * (1.0 - (-9.0 * dt).exp());
        }
        self.yaw = wrap_angle(self.yaw + self.yaw_rate * dt);
    }

    fn drive(&mut self, brake: bool, water: Surface, dt: f32) {
        let forward = self.forward();
        let right = right_of(forward);
        let velocity = self.ground_velocity();
        let mut ahead = velocity.dot(forward);
        let mut aside = velocity.dot(right);
        if self.airborne {
            return;
        }

        let handling = self.racer.handling();
        let steering_cost = if self.drift.is_some() { 0.03 } else { 0.07 * self.steer * self.steer };
        let mut target = self.cruising_speed()
            * self.pace
            * (1.0 + 0.016 * f32::from(self.flow))
            * (1.0 - steering_cost)
            * self.throttle;
        let mut rate = PICK_UP * handling.acceleration;
        if self.icebreaker > 0.0 {
            target *= 1.0 + BOOST_GAIN;
            rate = 3.0;
        } else if self.boost > 0.0 {
            target = target.max(self.cruising_speed()) * (1.0 + BOOST_GAIN);
            rate = 4.0;
        }
        if self.swamped > 0.0 && self.icebreaker == 0.0 {
            target *= 0.6;
        }
        if self.spin > 0.0 {
            target = 0.0;
            rate = 1.1;
        } else if brake {
            target = -4.0;
            rate = 1.6;
        }
        ahead += (target - ahead) * (1.0 - (-rate * dt).exp());

        let grip = if self.drift.is_some() { DRIFT_GRIP } else { GRIP };
        let kept = aside * (-grip * dt).exp();
        let slide_speed = (ahead * ahead + aside * aside).sqrt();
        let straightened = (slide_speed * slide_speed - kept * kept).max(0.0).sqrt();
        if ahead > 1.0 {
            ahead += 0.85 * (straightened - ahead);
        }
        aside = kept;

        let slope = water.slope.clamp_length_max(0.7);
        let moved = forward * ahead + right * aside - slope * (WAVE_PULL * dt);
        self.velocity.x = moved.x;
        self.velocity.z = moved.y;
    }

    fn heave(&mut self, water: Surface, dt: f32, events: &mut Vec<BoatEvent>) {
        let water_speed = water.rate + water.slope.dot(self.ground_velocity());
        let depth = water.height + DRAFT - self.position.y;
        let mut lift = 0.0;
        if depth > 0.0 {
            if self.airborne {
                self.land(water_speed - self.velocity.y, events);
            }
            lift = (BUOYANCY * depth + BUOYANCY_DAMPING * (water_speed - self.velocity.y)).max(0.0);
        } else if !self.airborne {
            self.airborne = true;
            self.air_time = 0.0;
            self.since_launch = 0.0;
            events.push(BoatEvent::Launch);
        }
        if self.airborne {
            self.air_time += dt;
        }
        self.velocity.y += (lift - GRAVITY) * dt;
        self.position += self.velocity * dt;
        let deepest = water.height - 0.9;
        if self.position.y < deepest {
            self.position.y = deepest;
            self.velocity.y = self.velocity.y.max(water_speed);
        }
    }

    fn land(&mut self, impact: f32, events: &mut Vec<BoatEvent>) {
        const REAL_JUMP: f32 = 0.35;
        const HEAVY_IMPACT: f32 = 9.5;
        const CLEAN_IMPACT: f32 = 5.0;
        self.airborne = false;
        let clean = impact < CLEAN_IMPACT;
        if self.air_time > REAL_JUMP {
            events.push(BoatEvent::Landing { impact, clean });
        }
        if self.trick {
            self.give_boost((0.45 + 0.7 * self.air_time).min(1.4), events);
        } else if self.air_time > REAL_JUMP && clean {
            self.give_boost(0.4, events);
        } else if impact > HEAVY_IMPACT && self.icebreaker == 0.0 {
            let kept = 1.0 - ((impact - HEAVY_IMPACT) * 0.035).min(0.25);
            self.velocity.x *= kept;
            self.velocity.z *= kept;
        }
        self.trick = false;
    }

    fn pose(&mut self, water: Surface, dt: f32) {
        let (wanted_up, rate) = if self.airborne {
            let nose = (self.velocity.y * 0.035).clamp(-0.3, 0.3);
            let forward = self.forward();
            (Vec3::new(-forward.x * nose, 1.0, -forward.y * nose), 2.0)
        } else {
            (Vec3::new(-water.slope.x, 1.0, -water.slope.y), 9.0)
        };
        self.up = self.up.lerp(wanted_up.normalize(), 1.0 - (-rate * dt).exp()).normalize();
        let wanted_lean = match self.drift {
            Some(drift) => -0.3 * drift.side - 0.12 * self.steer,
            None => -0.26 * self.steer * self.speed_share().min(1.0),
        };
        self.lean += (wanted_lean - self.lean) * (1.0 - (-8.0 * dt).exp());

        let flat_back = -Vec3::new(self.forward().x, 0.0, self.forward().y);
        let right = self.up.cross(flat_back).normalize();
        let upright = Quat::from_mat3(&Mat3::from_cols(right, self.up, right.cross(self.up)));
        self.rotation = (upright * Quat::from_rotation_z(self.lean)).normalize();
    }
}

pub fn forward_of(yaw: f32) -> Vec2 {
    Vec2::new(-yaw.sin(), -yaw.cos())
}

pub fn yaw_of(forward: Vec2) -> f32 {
    (-forward.x).atan2(-forward.y)
}

pub fn wrap_angle(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const AHEAD: Input = Input { steer: 0.0, throttle: 1.0, brake: false, drift: false, item: false };

    fn boat() -> Boat {
        Boat::new(Racer::Norppa, Vec2::ZERO, Vec2::NEG_Y, 0.0, 1.0)
    }

    fn sail(boat: &mut Boat, input: Input, seconds: f32) -> Vec<BoatEvent> {
        let mut events = Vec::new();
        for _ in 0..(seconds / DT) as usize {
            boat.step(input, Surface::default(), DT, &mut events);
        }
        events
    }

    #[test]
    fn floats_level_on_flat_water() {
        let mut boat = boat();
        sail(&mut boat, Input::default(), 3.0);
        assert!(boat.position.length() < 0.01, "{}", boat.position);
        assert!(!boat.airborne);
        assert!((boat.rotation * Vec3::Y).y > 0.999);
    }

    #[test]
    fn full_throttle_reaches_cruising_speed_straight_ahead() {
        let mut boat = boat();
        sail(&mut boat, AHEAD, 8.0);
        assert!((boat.speed_share() - 1.0).abs() < 0.02, "{}", boat.speed_share());
        assert!(boat.position.z < -100.0 && boat.position.x.abs() < 0.01);
    }

    #[test]
    fn steering_right_goes_right_and_banks_right() {
        let mut boat = boat();
        sail(&mut boat, AHEAD, 3.0);
        sail(&mut boat, Input { steer: 1.0, ..AHEAD }, 1.0);
        assert!(boat.position.x > 1.0, "{}", boat.position);
        assert!((boat.rotation * Vec3::X).y < -0.1);
        assert!((boat.rotation * Vec3::NEG_Z).x > 0.5);
    }

    #[test]
    fn drifting_turns_tighter_than_steering_and_ends_in_a_boost() {
        let cornering = Input { steer: 1.0, ..AHEAD };
        let mut gripping = boat();
        sail(&mut gripping, AHEAD, 6.0);
        let mut sliding = gripping.clone();
        sail(&mut gripping, cornering, 1.5);
        let events = sail(&mut sliding, Input { drift: true, ..cornering }, 1.5);
        assert!(sliding.yaw.abs() > gripping.yaw.abs() * 1.2, "{} {}", sliding.yaw, gripping.yaw);
        assert!(events.contains(&BoatEvent::DriftTier(1)));

        let released = sail(&mut sliding, AHEAD, 0.4);
        assert!(released.iter().any(|e| matches!(e, BoatEvent::Boost { .. })));
        assert!(sliding.speed_share() > 1.15, "{}", sliding.speed_share());
    }

    #[test]
    fn a_short_drift_earns_nothing() {
        let mut boat = boat();
        sail(&mut boat, AHEAD, 6.0);
        sail(&mut boat, Input { steer: 1.0, drift: true, ..AHEAD }, 0.4);
        let released = sail(&mut boat, AHEAD, 0.4);
        assert!(!released.iter().any(|e| matches!(e, BoatEvent::Boost { .. })));
    }

    #[test]
    fn surfing_down_a_wave_is_faster_than_climbing_it() {
        let run = |slope: f32| {
            let mut boat = boat();
            let water = Surface { slope: Vec2::new(0.0, slope), ..Default::default() };
            for _ in 0..180 {
                let height = boat.position.z * slope;
                boat.step(AHEAD, Surface { height, ..water }, DT, &mut Vec::new());
            }
            boat.speed()
        };
        let (down, up) = (run(0.2), run(-0.2));
        assert!(down > up + 4.0, "down {down}, up {up}");
    }

    #[test]
    fn falling_away_water_launches_the_boat_and_a_trick_pays() {
        let mut boat = boat();
        sail(&mut boat, AHEAD, 6.0);
        boat.velocity.y = 5.0;
        let mut events = sail(&mut boat, AHEAD, 0.1);
        assert!(boat.airborne);
        events.extend(sail(&mut boat, Input { drift: true, ..AHEAD }, 0.1));
        events.extend(sail(&mut boat, AHEAD, 1.5));
        assert!(events.contains(&BoatEvent::Trick));
        assert!(events.iter().any(|e| matches!(e, BoatEvent::Landing { .. })));
        assert!(events.iter().any(|e| matches!(e, BoatEvent::Boost { .. })));
        assert!(!boat.airborne);
    }

    #[test]
    fn yaw_and_forward_agree() {
        for degrees in (-170..180).step_by(10) {
            let yaw = (degrees as f32).to_radians();
            assert!(wrap_angle(yaw_of(forward_of(yaw)) - yaw).abs() < 1e-4);
        }
    }
}
