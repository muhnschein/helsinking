use bevy::math::{Vec2, Vec4};

pub const TEXELS: usize = 256;
const TEXEL: f32 = 0.5;
const SPAN: f32 = TEXELS as f32 * TEXEL;

#[derive(Clone, Debug)]
pub struct FoamMap {
    centre: Vec2,
    foam: Vec<f32>,
    glow: Vec<f32>,
    shade: Vec<f32>,
}

impl Default for FoamMap {
    fn default() -> Self {
        let blank = || vec![0.0; TEXELS * TEXELS];
        Self { centre: Vec2::ZERO, foam: blank(), glow: blank(), shade: blank() }
    }
}

impl FoamMap {
    pub fn frame(&self) -> Vec4 {
        Vec4::new(1.0 / SPAN, SPAN / 2.0, self.centre.x, self.centre.y)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn move_to(&mut self, centre: Vec2) {
        let from = (self.centre / TEXEL).floor().as_ivec2();
        let to = (centre / TEXEL).floor().as_ivec2();
        self.centre = centre;
        let half = TEXELS as i32 / 2;
        let size = TEXELS as i32;
        if (to - from).abs().max_element() >= size {
            self.foam.fill(0.0);
            self.glow.fill(0.0);
            return;
        }
        let fresh =
            |from: i32, to: i32| if to > from { from + half..to + half } else { to - half..from - half };
        for x in fresh(from.x, to.x) {
            let column = x.rem_euclid(size) as usize;
            for row in 0..TEXELS {
                self.foam[row * TEXELS + column] = 0.0;
                self.glow[row * TEXELS + column] = 0.0;
            }
        }
        for z in fresh(from.y, to.y) {
            let row = z.rem_euclid(size) as usize * TEXELS;
            self.foam[row..row + TEXELS].fill(0.0);
            self.glow[row..row + TEXELS].fill(0.0);
        }
    }

    pub fn fade(&mut self, dt: f32) {
        let (keep, drop) = ((-dt * 0.42).exp(), dt * 0.045);
        for foam in &mut self.foam {
            *foam = (*foam * keep - drop).max(0.0);
        }
        let keep = (-dt * 1.6).exp();
        for glow in &mut self.glow {
            *glow *= keep;
        }
        self.shade.fill(0.0);
    }

    fn each(&self, at: Vec2, radius: f32, mut visit: impl FnMut(usize, Vec2)) {
        if at.distance(self.centre) > SPAN / 2.0 - radius {
            return;
        }
        let low = ((at - radius) / TEXEL).floor().as_ivec2();
        let high = ((at + radius) / TEXEL).ceil().as_ivec2();
        for z in low.y..=high.y {
            for x in low.x..=high.x {
                let texel = Vec2::new(x as f32 + 0.5, z as f32 + 0.5) * TEXEL;
                let wrap = |v: i32| v.rem_euclid(TEXELS as i32) as usize;
                visit(wrap(z) * TEXELS + wrap(x), texel - at);
            }
        }
    }

    pub fn splash(&mut self, at: Vec2, radius: f32, strength: f32, glow: f32) {
        let mut hits = Vec::new();
        self.each(at, radius, |i, offset| hits.push((i, 1.0 - offset.length_squared() / (radius * radius))));
        for (i, share) in hits {
            if share > 0.0 {
                self.foam[i] = self.foam[i].max((strength * share.sqrt()).min(1.0));
                self.glow[i] = self.glow[i].max(glow * share);
            }
        }
    }

    pub fn shadow(&mut self, at: Vec2, forward: Vec2, half: Vec2, strength: f32) {
        let mut hits = Vec::new();
        self.each(at, half.max_element() + 1.0, |i, offset| {
            let local = Vec2::new(offset.dot(forward), offset.dot(forward.perp())) / half;
            hits.push((i, strength * (1.6 * (1.0 - local.length())).clamp(0.0, 1.0)));
        });
        for (i, share) in hits {
            self.shade[i] = self.shade[i].max(share);
        }
    }

    pub fn write(&self, out: &mut [u8]) {
        let byte = |v: f32| (v * 255.0) as u8;
        for (i, texel) in out.chunks_exact_mut(4).enumerate() {
            texel[0] = byte(self.foam[i]);
            texel[1] = byte(self.shade[i]);
            texel[2] = byte(self.glow[i].min(1.0));
            texel[3] = 255;
        }
    }

    pub fn foam_at(&self, at: Vec2) -> f32 {
        let cell = (at / TEXEL).floor().as_ivec2();
        let wrap = |v: i32| v.rem_euclid(TEXELS as i32) as usize;
        self.foam[wrap(cell.y) * TEXELS + wrap(cell.x)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foam_stays_where_it_was_made_while_the_map_moves() {
        let mut map = FoamMap::default();
        map.move_to(Vec2::new(100.0, -50.0));
        let spot = Vec2::new(110.0, -40.0);
        map.splash(spot, 2.0, 1.0, 0.0);
        map.move_to(Vec2::new(130.0, -20.0));
        assert!(map.foam_at(spot) > 0.9);
    }

    #[test]
    fn foam_left_behind_does_not_come_back_on_the_other_side() {
        let mut map = FoamMap::default();
        map.splash(Vec2::ZERO, 3.0, 1.0, 1.0);
        for step in 0..=20 {
            map.move_to(Vec2::new(step as f32 * SPAN / 20.0, 0.0));
        }
        assert_eq!(map.foam.iter().copied().fold(0.0, f32::max), 0.0);
    }
}
