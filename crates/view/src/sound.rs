use bevy::prelude::*;
use helsinking_audio::{Engine, Handle as Mixer, RIVALS, RivalEngine, Sfx, Track};
use helsinking_sim::{Boat, BoatEvent, Event, Item, Phase, TrackId};

use crate::flow::{Pause, Screen};
use crate::helm::Pilot;
use crate::stage::{Stage, StageSystems};

const HEARING: f32 = 70.0;

#[derive(Resource, Clone)]
pub struct Sound(pub Mixer);

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Cue(pub Sfx);

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Cue>().add_systems(
            Update,
            (choose_music, play_cues, motors, race_sounds.run_if(in_state(Screen::Race)))
                .after(StageSystems)
                .run_if(resource_exists::<Sound>),
        );
    }
}

fn tune(track: TrackId) -> Track {
    match track {
        TrackId::Kauppatori => Track::Kauppatori,
        TrackId::Seurasaari => Track::Seurasaari,
        TrackId::Suomenlinna => Track::Suomenlinna,
        TrackId::Harmaja => Track::Harmaja,
    }
}

fn choose_music(
    sound: Res<Sound>,
    screen: Res<State<Screen>>,
    stage: Option<Res<Stage>>,
    pilot: Res<Pilot>,
    pause: Res<Pause>,
) {
    let mixer = &sound.0;
    mixer.set_paused(!pilot.foreground || pause.0);
    let race = stage.as_ref().map(|stage| &stage.race);
    match (screen.get(), race) {
        (Screen::Race, Some(race)) => {
            let player = race.player.unwrap_or(0);
            let hud = race.hud(player);
            if let Phase::Countdown { .. } = race.phase {
                mixer.set_music(None);
            } else {
                mixer.set_music(Some(tune(race.track.id)));
            }
            let ahead = 1.0 - (hud.position - 1) as f32 / hud.field.max(2) as f32;
            let push = if race.boats()[player].boost > 0.0 { 0.15 } else { 0.0 };
            mixer.set_intensity(0.45 + ahead * 0.4 + push);
            mixer.set_final_lap(hud.lap == hud.laps && race.phase == Phase::Racing);
        }
        (Screen::Results, _) => {
            mixer.set_music(Some(Track::Results));
            mixer.set_final_lap(false);
        }
        _ => {
            mixer.set_music(Some(Track::Title));
            mixer.set_intensity(0.75);
            mixer.set_final_lap(false);
        }
    }
}

fn play_cues(sound: Res<Sound>, mut cues: MessageReader<Cue>) {
    for cue in cues.read() {
        sound.0.play(cue.0, 0.8, 0.0);
    }
}

const RIVAL_SHARE: f32 = 0.4;

fn heard(stage: &Stage, at: Vec3) -> (f32, f32) {
    let ear = stage.eye();
    let away = at - ear.translation;
    let distance = away.length();
    let loud = (1.0 - distance / HEARING).max(0.0);
    (loud * loud, (away.dot(*ear.right()) / distance.max(4.0)).clamp(-1.0, 1.0))
}

fn motors(sound: Res<Sound>, screen: Res<State<Screen>>, stage: Option<Res<Stage>>) {
    let mixer = &sound.0;
    let racing = *screen.get() == Screen::Race;
    let Some(stage) = stage.filter(|_| racing) else {
        mixer.set_engine(None);
        mixer.set_drift(0.0, 0.0);
        mixer.set_weather(0.25, 0.1);
        mixer.set_underwater(0.0);
        for slot in 0..RIVALS {
            mixer.set_rival(slot, None);
        }
        return;
    };
    let watched = stage.watched;
    let boat = &stage.race.boats()[watched];
    let share = boat.speed_share();
    mixer.set_engine(Some(Engine {
        speed: share,
        throttle: boat.throttle,
        airborne: if boat.airborne { 1.0 } else { 0.0 },
        boost: if boat.boost > 0.0 { 1.0 } else { 0.0 },
    }));
    let (slide, charge) = boat.drift.map_or((0.0, 0.0), |d| (1.0, f32::from(d.tier) / 3.0));
    mixer.set_drift(slide, charge);
    let rough = stage.race.track.calm.sample(boat.at()).0;
    mixer.set_weather(share * if boat.airborne { 0.2 } else { 0.8 }, rough * 0.5 + share * 0.3);
    mixer.set_underwater(if boat.swamped > 0.0 { 0.8 } else { 0.0 });

    let mut others: Vec<(f32, &Boat)> = stage
        .race
        .boats()
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != watched)
        .map(|(_, other)| (other.position.distance(boat.position), other))
        .collect();
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    for slot in 0..RIVALS {
        let rival = others.get(slot).map(|&(distance, other)| {
            let (_, pan) = heard(&stage, other.position);
            RivalEngine { speed: other.speed_share(), distance, pan }
        });
        mixer.set_rival(slot, rival);
    }
}

fn race_sounds(
    sound: Res<Sound>,
    stage: Res<Stage>,
    time: Res<Time>,
    mut tick: Local<f32>,
    mut call: Local<f32>,
) {
    let mixer = &sound.0;
    let watched = stage.watched;
    let at = |boat: usize| stage.race.boats()[boat].position;
    let from = |boat: usize, sfx: Sfx, strength: f32| {
        let (loud, pan) = if boat == watched {
            (1.0, 0.0)
        } else {
            let (loud, pan) = heard(&stage, at(boat));
            (loud * RIVAL_SHARE, pan)
        };
        if loud * strength > 0.02 {
            mixer.play(sfx, (loud * strength).min(1.0), pan);
        }
    };
    let own = |boat: usize, sfx: Sfx, strength: f32| {
        if boat == watched {
            mixer.play(sfx, strength, 0.0);
        }
    };
    for event in &stage.news {
        match *event {
            Event::Countdown(_) => {
                mixer.play(Sfx::Countdown, 0.9, 0.0);
            }
            Event::Go => {
                mixer.play(Sfx::Go, 1.0, 0.0);
                mixer.play(Sfx::Horn, 0.6, -0.4);
            }
            Event::Boat { boat, event } => match event {
                BoatEvent::Landing { impact, .. } => {
                    from(boat, Sfx::Landing, (impact / 16.0).clamp(0.0, 0.8));
                    from(boat, Sfx::Splash, (impact / 18.0).clamp(0.0, 0.8));
                }
                BoatEvent::Boost { .. } => from(boat, Sfx::Boost, 0.75),
                BoatEvent::Launch => own(boat, Sfx::Launch, 0.35),
                BoatEvent::Trick => own(boat, Sfx::Launch, 0.8),
                BoatEvent::Hop | BoatEvent::DriftStart | BoatEvent::DriftTier(_) => {}
            },
            Event::WallHit { boat, strength } => from(boat, Sfx::Hit, 0.15 + strength * 0.6),
            Event::Bump { boats, strength } => {
                from(if boats[1] == watched { watched } else { boats[0] }, Sfx::Hit, strength * 0.7)
            }
            Event::MarkPassed { boat, .. } => own(boat, Sfx::BuoyBell, 0.8),
            Event::CrateTaken { boat, .. } => from(boat, Sfx::Pickup, 0.8),
            Event::ItemUsed { boat, item } => match item {
                Item::LifeRing => from(boat, Sfx::Shield, 0.9),
                Item::Icebreaker => {
                    from(boat, Sfx::FerryHorn, 0.9);
                    from(boat, Sfx::Freeze, 0.5);
                }
                Item::Gull => from(boat, Sfx::Gull, 1.0),
                Item::Coffee | Item::CoffeePot | Item::Salmiakki | Item::Herring | Item::BigWave => {
                    from(boat, Sfx::ItemUse, 0.8);
                }
            },
            Event::Hit { boat, .. } => from(boat, Sfx::Hit, 1.0),
            Event::Blocked { boat } => from(boat, Sfx::Shield, 0.8),
            Event::ItemStolen { from: victim, .. } => from(victim, Sfx::Gull, 1.0),
            Event::LapDone { boat, .. } => own(boat, Sfx::Lap, 0.8),
            Event::FinalLap { boat } => own(boat, Sfx::FinalLap, 0.8),
            Event::Finished { boat, position, .. } => {
                own(boat, if position == 1 { Sfx::FinishWin } else { Sfx::FinishOther }, 0.9);
            }
            Event::Rescued { boat } => own(boat, Sfx::Splash, 0.8),
            Event::MarkMissed { .. } | Event::ItemReady { .. } | Event::Slipstream { .. } => {}
        }
    }
    *tick -= time.delta_secs();
    if stage.race.boats()[watched].roulette > 0.0 && *tick <= 0.0 {
        *tick = 0.09;
        mixer.play(Sfx::RouletteTick, 0.6, 0.0);
    }
    *call -= time.delta_secs();
    if *call <= 0.0 {
        *call = 7.0 + (time.elapsed_secs() * 13.7).fract() * 9.0;
        if stage.race.track.id != TrackId::Harmaja {
            mixer.play(Sfx::Gull, 0.22, (time.elapsed_secs() * 3.1).sin() * 0.8);
        }
    }
}
