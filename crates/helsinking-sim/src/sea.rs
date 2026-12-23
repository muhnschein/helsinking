use std::f64::consts::TAU;
use std::sync::Arc;

use glam::{Vec2, Vec4};

pub const WAVES: usize = 6;
pub const PACKETS: usize = 6;

const WAVE_GRAVITY: f32 = 9.81;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wave {
    pub dir: Vec2,
    pub amplitude: f32,
    pub wavenumber: f32,
    pub sharpness: f32,
    pub phase: f32,
    phase_offset: f32,
}

impl Wave {
    pub fn new(heading: f32, amplitude: f32, wavelength: f32, sharpness: f32, offset: f32) -> Self {
        let (sin, cos) = heading.to_radians().sin_cos();
        Self {
            dir: Vec2::new(sin, -cos),
            amplitude,
            wavenumber: std::f32::consts::TAU / wavelength,
            sharpness,
            phase: offset,
            phase_offset: offset,
        }
    }

    pub fn angular_speed(&self) -> f32 {
        (WAVE_GRAVITY * self.wavenumber).sqrt()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Packet {
    pub origin: Vec2,
    pub dir: Vec2,
    pub amplitude: f32,
    pub wavenumber: f32,
    pub half_length: f32,
    pub half_width: f32,
    pub velocity: Vec2,
}

fn bump(t: f32) -> (f32, f32) {
    let inside = 1.0 - t * t;
    if inside <= 0.0 { (0.0, 0.0) } else { (inside * inside, -4.0 * t * inside) }
}

impl Packet {
    fn surface(&self, at: Vec2) -> Surface {
        if self.amplitude == 0.0 {
            return Surface::default();
        }
        let q = at - self.origin;
        let across = Vec2::new(self.dir.y, -self.dir.x);
        let (u, v) = (q.dot(self.dir), q.dot(across));
        let (along_bump, along_slope) = bump(u / self.half_length);
        let (across_bump, across_slope) = bump(v / self.half_width);
        if along_bump == 0.0 || across_bump == 0.0 {
            return Surface::default();
        }
        let (sin, cos) = (self.wavenumber * u).sin_cos();
        let du = across_bump * (cos * along_slope / self.half_length - self.wavenumber * sin * along_bump);
        let dv = cos * along_bump * across_slope / self.half_width;
        let slope = self.amplitude * (self.dir * du + across * dv);
        Surface {
            height: self.amplitude * cos * along_bump * across_bump,
            slope,
            rate: -slope.dot(self.velocity),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CalmGrid {
    pub origin: Vec2,
    pub cell: f32,
    pub width: usize,
    pub depth: usize,
    pub values: Vec<f32>,
}

impl CalmGrid {
    pub fn uniform(value: f32) -> Self {
        Self { origin: Vec2::ZERO, cell: 1.0, width: 1, depth: 1, values: vec![value] }
    }

    pub fn sample(&self, at: Vec2) -> (f32, Vec2) {
        let q = (at - self.origin) / self.cell;
        let axis = |x: f32, count: usize| {
            let last = (count - 1) as f32;
            let clamped = x.clamp(0.0, last);
            let low = (clamped as usize).min(count.saturating_sub(2));
            let inside = x > 0.0 && x < last;
            (low, (low + 1).min(count - 1), clamped - low as f32, inside)
        };
        let (x0, x1, fx, in_x) = axis(q.x, self.width);
        let (z0, z1, fz, in_z) = axis(q.y, self.depth);
        let value = |x: usize, z: usize| self.values[z * self.width + x];
        let (a, b, c, d) = (value(x0, z0), value(x1, z0), value(x0, z1), value(x1, z1));
        let (north, south) = (a + (b - a) * fx, c + (d - c) * fx);
        let dx = if in_x { (b - a) + ((d - c) - (b - a)) * fz } else { 0.0 };
        let dz = if in_z { south - north } else { 0.0 };
        (north + (south - north) * fz, Vec2::new(dx, dz) / self.cell)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surface {
    pub height: f32,
    pub slope: Vec2,
    pub rate: f32,
}

#[derive(Clone, Debug)]
pub struct Sea {
    pub waves: [Wave; WAVES],
    pub packets: [Packet; PACKETS],
    pub calm: Arc<CalmGrid>,
    time: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaUniforms {
    pub waves: [Vec4; WAVES],
    pub sharpness: [Vec4; 2],
    pub packet_frames: [Vec4; PACKETS],
    pub packet_shapes: [Vec4; PACKETS],
}

impl Sea {
    pub fn new(waves: &[Wave], calm: Arc<CalmGrid>) -> Self {
        assert!(waves.len() <= WAVES, "the shader has room for {WAVES} waves");
        let mut all = [Wave { sharpness: 1.0, ..Default::default() }; WAVES];
        all[..waves.len()].copy_from_slice(waves);
        Self { waves: all, packets: Default::default(), calm, time: 0.0 }
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    pub fn advance(&mut self, dt: f32) {
        self.time += f64::from(dt);
        for wave in &mut self.waves {
            let turned = f64::from(wave.angular_speed()) * self.time + f64::from(wave.phase_offset);
            wave.phase = (turned % TAU) as f32;
        }
        for packet in &mut self.packets {
            packet.origin += packet.velocity * dt;
        }
    }

    pub fn surface(&self, at: Vec2) -> Surface {
        let mut open = Surface::default();
        for wave in &self.waves {
            if wave.amplitude == 0.0 {
                continue;
            }
            let (sin, cos) = (wave.wavenumber * wave.dir.dot(at) - wave.phase).sin_cos();
            let lifted = 0.5 * (sin + 1.0);
            let steep = lifted.powf(wave.sharpness - 1.0);
            open.height += wave.amplitude * (2.0 * steep * lifted - 1.0);
            let per_radian = wave.amplitude * wave.sharpness * steep * cos;
            open.slope += wave.dir * (per_radian * wave.wavenumber);
            open.rate -= per_radian * wave.angular_speed();
        }
        let (calm, calm_slope) = self.calm.sample(at);
        let mut total = Surface {
            height: open.height * calm,
            slope: open.slope * calm + calm_slope * open.height,
            rate: open.rate * calm,
        };
        for packet in &self.packets {
            let part = packet.surface(at);
            total.height += part.height;
            total.slope += part.slope;
            total.rate += part.rate;
        }
        total
    }

    pub fn height(&self, at: Vec2) -> f32 {
        self.surface(at).height
    }

    pub fn uniforms(&self) -> SeaUniforms {
        let s = |i: usize| self.waves[i].sharpness;
        SeaUniforms {
            waves: self
                .waves
                .map(|w| Vec4::new(w.dir.x * w.wavenumber, w.dir.y * w.wavenumber, w.phase, w.amplitude)),
            sharpness: [Vec4::new(s(0), s(1), s(2), s(3)), Vec4::new(s(4), s(5), 1.0, 1.0)],
            packet_frames: self.packets.map(|p| Vec4::new(p.origin.x, p.origin.y, p.dir.x, p.dir.y)),
            packet_shapes: self.packets.map(|p| {
                if p.amplitude == 0.0 {
                    return Vec4::ZERO;
                }
                Vec4::new(p.amplitude, p.wavenumber, 1.0 / p.half_length, 1.0 / p.half_width)
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rough_sea() -> Sea {
        let grid = CalmGrid {
            origin: Vec2::splat(-40.0),
            cell: 20.0,
            width: 5,
            depth: 5,
            values: (0..25).map(|i| i as f32 / 24.0).collect(),
        };
        let mut sea = Sea::new(
            &[Wave::new(20.0, 0.8, 30.0, 2.0, 1.0), Wave::new(75.0, 0.4, 17.0, 1.0, 2.0)],
            Arc::new(grid),
        );
        sea.packets[2] = Packet {
            origin: Vec2::new(5.0, 3.0),
            dir: Vec2::new(0.6, 0.8),
            amplitude: 1.5,
            wavenumber: 0.3,
            half_length: 15.0,
            half_width: 12.0,
            velocity: Vec2::new(9.0, -4.0),
        };
        sea.advance(12.3);
        sea.packets[2].origin = Vec2::new(5.0, 3.0);
        sea
    }

    #[test]
    fn slope_and_rate_match_the_height() {
        let sea = rough_sea();
        let step = 0.01;
        let mut later = sea.clone();
        later.advance(step);
        for i in 0..200 {
            let at = Vec2::new((i % 17) as f32 * 3.1 - 25.3, (i % 13) as f32 * 3.7 - 21.9);
            let surface = sea.surface(at);
            let dx = (sea.height(at + Vec2::X * step) - sea.height(at - Vec2::X * step)) / (2.0 * step);
            let dz = (sea.height(at + Vec2::Y * step) - sea.height(at - Vec2::Y * step)) / (2.0 * step);
            let dt = (later.height(at) - surface.height) / step;
            assert!((surface.slope - Vec2::new(dx, dz)).length() < 0.02, "slope at {at}");
            assert!((surface.rate - dt).abs() < 0.1, "rate at {at}: {} vs {dt}", surface.rate);
        }
    }

    #[test]
    fn uniforms_give_the_same_height() {
        let sea = rough_sea();
        let u = sea.uniforms();
        let bump = |t: f32| (1.0 - t * t).max(0.0).powi(2);
        for i in 0..100 {
            let at = Vec2::new(i as f32 * 0.9 - 45.0, i as f32 * -0.7 + 30.0);
            let mut open = 0.0;
            for (i, w) in u.waves.iter().enumerate() {
                let p = w.x * at.x + w.y * at.y - w.z;
                open += w.w * (2.0 * ((p.sin() + 1.0) * 0.5).powf(u.sharpness[i / 4][i % 4]) - 1.0);
            }
            let mut height = open * sea.calm.sample(at).0;
            for (frame, shape) in u.packet_frames.iter().zip(&u.packet_shapes) {
                let q = at - Vec2::new(frame.x, frame.y);
                let along = q.x * frame.z + q.y * frame.w;
                let across = q.x * frame.w - q.y * frame.z;
                height += shape.x * (shape.y * along).cos() * bump(along * shape.z) * bump(across * shape.w);
            }
            assert!((height - sea.height(at)).abs() < 1e-3);
        }
    }

    #[test]
    fn phases_stay_small_after_hours() {
        let mut sea = rough_sea();
        for _ in 0..100 {
            sea.advance(3600.0);
        }
        assert!(sea.waves.iter().all(|w| (0.0..=std::f32::consts::TAU).contains(&w.phase)));
    }
}
