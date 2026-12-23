#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Racer {
    Norppa,
    Hanhi,
    Orava,
    Kettu,
    Karhu,
    Siili,
    Hirvi,
    Kani,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Handling {
    pub top_speed: f32,
    pub acceleration: f32,
    pub turning: f32,
    pub mass: f32,
}

impl Racer {
    pub const ALL: [Self; 8] = [
        Self::Norppa,
        Self::Hanhi,
        Self::Orava,
        Self::Kettu,
        Self::Karhu,
        Self::Siili,
        Self::Hirvi,
        Self::Kani,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Norppa => "Norppa",
            Self::Hanhi => "Hanhi",
            Self::Orava => "Orava",
            Self::Kettu => "Kettu",
            Self::Karhu => "Karhu",
            Self::Siili => "Siili",
            Self::Hirvi => "Hirvi",
            Self::Kani => "Kani",
        }
    }

    pub fn handling(self) -> Handling {
        let (top_speed, acceleration, turning, mass) = match self {
            Self::Norppa => (1.0, 1.0, 1.0, 1.0),
            Self::Kettu => (1.005, 0.97, 1.02, 0.95),
            Self::Hanhi => (0.995, 1.05, 1.03, 0.85),
            Self::Siili => (0.99, 1.12, 1.03, 0.75),
            Self::Orava => (0.982, 1.22, 1.07, 0.62),
            Self::Kani => (0.985, 1.18, 1.06, 0.68),
            Self::Karhu => (1.02, 0.86, 0.95, 1.45),
            Self::Hirvi => (1.015, 0.89, 0.96, 1.35),
        };
        Handling { top_speed, acceleration, turning, mass }
    }
}
