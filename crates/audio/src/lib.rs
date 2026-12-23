#![forbid(unsafe_code)]

mod drums;
mod dsp;
mod engine;
mod handle;
mod music;
mod reeds;
mod score;
mod sfx;
mod songs;
mod string;
mod synth;

pub use handle::{Engine, Handle, RIVALS, RivalEngine};
pub use synth::Synth;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Track {
    Title,
    Kauppatori,
    Seurasaari,
    Suomenlinna,
    Harmaja,
    Results,
}

impl Track {
    pub const ALL: [Self; 6] =
        [Self::Title, Self::Kauppatori, Self::Seurasaari, Self::Suomenlinna, Self::Harmaja, Self::Results];

    #[must_use]
    pub fn lengths(self) -> (f32, f32) {
        music::lengths(self)
    }
}

macro_rules! effects {
    ($($(#[$doc:meta])* $name:ident,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Sfx { $($(#[$doc])* $name,)* }

        impl Sfx {
            pub const ALL: [Self; [$(Self::$name),*].len()] = [$(Self::$name),*];
        }
    };
}

effects! {
    Splash,
    Landing,
    Launch,
    Hit,
    Boost,
    Pickup,
    RouletteTick,
    ItemUse,
    Shield,
    Freeze,
    Countdown,
    Go,
    Lap,
    FinalLap,
    FinishWin,
    FinishOther,
    MenuMove,
    MenuSelect,
    MenuBack,
    Horn,
    FerryHorn,
    Gull,
    BuoyBell,
}

#[must_use]
pub fn new(sample_rate: u32) -> (Handle, Synth) {
    let handle = Handle::new();
    let synth = Synth::new(sample_rate.clamp(8_000, 192_000) as f32, handle.0.clone());
    (handle, synth)
}
