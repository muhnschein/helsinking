use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct TiltSettings {
    pub full_lock_degrees: f32,
    pub dead_zone_degrees: f32,
    pub curve: f32,
}

impl Default for TiltSettings {
    fn default() -> Self {
        Self { full_lock_degrees: 26.0, dead_zone_degrees: 1.2, curve: 1.35 }
    }
}

#[derive(Clone, Debug)]
pub struct TiltSteering {
    pub settings: TiltSettings,
    neutral: f32,
    angle: Option<f32>,
    speed: f32,
    last_time: f64,
}

impl TiltSteering {
    pub fn new(settings: TiltSettings) -> Self {
        Self { settings, neutral: 0.0, angle: None, speed: 0.0, last_time: 0.0 }
    }

    pub fn calibrate(&mut self) {
        let limit = 15f32.to_radians();
        self.neutral = self.angle.unwrap_or(0.0).clamp(-limit, limit);
    }

    pub fn update(&mut self, reading: Vec3, time: f64) -> f32 {
        let magnitude = reading.length();
        if magnitude > 1e-3 && reading.is_finite() {
            let measured = (-reading.x / magnitude).clamp(-1.0, 1.0).asin();
            self.filter(measured, time);
        }
        self.steer()
    }

    pub fn steer(&self) -> f32 {
        let settings = &self.settings;
        let turned = (self.angle.unwrap_or(0.0) - self.neutral).to_degrees();
        let travel = (settings.full_lock_degrees - settings.dead_zone_degrees).max(1.0);
        let amount = ((turned.abs() - settings.dead_zone_degrees) / travel).clamp(0.0, 1.0);
        amount.powf(settings.curve.max(0.1)).copysign(turned)
    }

    fn filter(&mut self, measured: f32, time: f64) {
        const STILL_HZ: f32 = 2.0;
        const HZ_PER_SPEED: f32 = 5.0;
        const SPEED_HZ: f32 = 3.0;
        let Some(previous) = self.angle else {
            self.angle = Some(measured);
            self.last_time = time;
            return;
        };
        let dt = (time - self.last_time) as f32;
        if dt <= 0.0 {
            return;
        }
        self.last_time = time;
        let blend = |hz: f32| 1.0 - (-std::f32::consts::TAU * hz * dt).exp();
        self.speed += ((measured - previous) / dt - self.speed) * blend(SPEED_HZ);
        self.angle =
            Some(previous + (measured - previous) * blend(STILL_HZ + HZ_PER_SPEED * self.speed.abs()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(turn: f32, lean: f32) -> Vec3 {
        let (turn, lean) = (turn.to_radians(), lean.to_radians());
        9.81 * Vec3::new(-turn.sin(), turn.cos() * lean.cos(), turn.cos() * lean.sin())
    }

    fn settle(tilt: &mut TiltSteering, reading: Vec3, from: f64) -> f32 {
        (0..100).map(|i| tilt.update(reading, from + f64::from(i) * 0.02)).last().unwrap()
    }

    #[test]
    fn turning_clockwise_steers_right_however_the_phone_leans() {
        for lean in [0.0, 45.0, 80.0] {
            let mut tilt = TiltSteering::new(TiltSettings::default());
            let right = settle(&mut tilt, held(15.0, lean), 0.0);
            let left = settle(&mut tilt, held(-15.0, lean), 10.0);
            assert!(right > 0.3 && right < 0.7, "{right}");
            assert!((right + left).abs() < 0.01);
            assert_eq!(settle(&mut tilt, held(40.0, lean), 20.0), 1.0);
        }
    }

    #[test]
    fn crooked_grip_can_be_calibrated_away() {
        let mut tilt = TiltSteering::new(TiltSettings::default());
        settle(&mut tilt, held(8.0, 40.0), 0.0);
        tilt.calibrate();
        assert_eq!(settle(&mut tilt, held(8.0, 40.0), 10.0), 0.0);
    }

    #[test]
    fn jitter_is_smoothed_but_a_flick_gets_through() {
        let mut tilt = TiltSteering::new(TiltSettings { dead_zone_degrees: 0.0, ..Default::default() });
        settle(&mut tilt, held(10.0, 40.0), 0.0);
        let shaky: Vec<f32> = (0..50)
            .map(|i| {
                let wobble = if i % 2 == 0 { 0.5 } else { -0.5 };
                tilt.update(held(10.0 + wobble, 40.0), 10.0 + f64::from(i) * 0.02)
            })
            .collect();
        let spread =
            shaky.iter().copied().fold(f32::MIN, f32::max) - shaky.iter().copied().fold(f32::MAX, f32::min);
        assert!(spread < 0.03, "jitter {spread}");

        let mut now = 20.0;
        let mut steer = 0.0;
        for i in 1..=8 {
            now += 0.02;
            steer = tilt.update(held(10.0 + 2.5 * i as f32, 40.0), now);
        }
        assert!(steer > 0.85, "after a 0.16 s flick to full lock: {steer}");
    }

    #[test]
    fn broken_readings_are_ignored() {
        let mut tilt = TiltSteering::new(TiltSettings::default());
        let before = settle(&mut tilt, held(12.0, 40.0), 0.0);
        assert_eq!(tilt.update(Vec3::ZERO, 10.0), before);
        assert_eq!(tilt.update(Vec3::splat(f32::NAN), 10.1), before);
    }
}
