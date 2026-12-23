use glam::Vec2;

use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    Coffee,
    CoffeePot,
    Salmiakki,
    Herring,
    Gull,
    LifeRing,
    BigWave,
    Icebreaker,
}

impl Item {
    pub const ALL: [Self; 8] = [
        Self::Coffee,
        Self::CoffeePot,
        Self::Salmiakki,
        Self::Herring,
        Self::Gull,
        Self::LifeRing,
        Self::BigWave,
        Self::Icebreaker,
    ];

    fn odds(self) -> (f32, f32) {
        match self {
            Self::Coffee => (18.0, 14.0),
            Self::CoffeePot => (0.0, 24.0),
            Self::Salmiakki => (38.0, 0.0),
            Self::Herring => (22.0, 14.0),
            Self::Gull => (0.0, 16.0),
            Self::LifeRing => (22.0, 4.0),
            Self::BigWave => (0.0, 16.0),
            Self::Icebreaker => (0.0, 12.0),
        }
    }

    fn uses(self) -> u8 {
        if self == Self::CoffeePot { 3 } else { 1 }
    }

    pub(crate) fn draw(position: usize, field: usize, rng: &mut Rng) -> Self {
        let behind = (position - 1) as f32 / (field.max(2) - 1) as f32;
        let weight = |item: Self| {
            let (first, last) = item.odds();
            let late_only = first == 0.0;
            let share = if late_only { (behind - 0.25).max(0.0) / 0.75 } else { behind };
            first + (last - first) * share
        };
        let total: f32 = Self::ALL.into_iter().map(weight).sum();
        let mut left = rng.range(0.0, total);
        for item in Self::ALL {
            left -= weight(item);
            if left < 0.0 {
                return item;
            }
        }
        Self::Coffee
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    pub item: Item,
    pub uses: u8,
}

impl From<Item> for Held {
    fn from(item: Item) -> Self {
        Self { item, uses: item.uses() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectileKind {
    Herring,
    Gull { target: usize },
}

#[derive(Clone, Debug)]
pub struct Projectile {
    pub id: u32,
    pub kind: ProjectileKind,
    pub owner: usize,
    pub position: Vec2,
    pub height: f32,
    pub velocity: Vec2,
    pub(crate) near: usize,
    pub(crate) life: f32,
    pub(crate) bounces: u8,
    pub(crate) harmless_to_owner: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Slick {
    pub id: u32,
    pub owner: usize,
    pub position: Vec2,
    pub(crate) life: f32,
    pub(crate) harmless_to_owner: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Crate {
    pub position: Vec2,
    pub respawn: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draws(position: usize) -> Vec<Item> {
        let mut rng = Rng::new(3);
        (0..2000).map(|_| Item::draw(position, 8, &mut rng)).collect()
    }

    fn share(items: &[Item], wanted: Item) -> f32 {
        items.iter().filter(|&&i| i == wanted).count() as f32 / items.len() as f32
    }

    #[test]
    fn the_leader_defends_and_the_last_catches_up() {
        let (first, last) = (draws(1), draws(8));
        for strong in [Item::Icebreaker, Item::BigWave, Item::CoffeePot, Item::Gull] {
            assert_eq!(share(&first, strong), 0.0, "{strong:?}");
            assert!(share(&last, strong) > 0.08, "{strong:?}");
        }
        assert!(share(&first, Item::Salmiakki) > 0.3);
        assert_eq!(share(&last, Item::Salmiakki), 0.0);
    }

    #[test]
    fn a_race_against_nobody_still_draws() {
        Item::draw(1, 1, &mut Rng::new(1));
    }
}
