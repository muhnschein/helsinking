use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use helsinking_audio::Sfx;
use helsinking_sim::progress::{Cup, Ghost, GhostRecorder};
use helsinking_sim::{Class, Event, Phase, RaceConfig, Racer, TrackId};

use crate::Saved;
use crate::helm::Pilot;
use crate::sound::Cue;
use crate::stage::{Raise, Stage, StageSystems, View};

const START: &str = "HELSINKING_START";
const FINISH_PAUSE: f32 = 3.2;
pub const GENTLE: f32 = 36.0;
pub const LIVELY: f32 = 18.0;

#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Screen {
    #[default]
    Harbour,
    Title,
    Garage,
    Chart,
    Race,
    Results,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Cup,
    Single,
    Trial,
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pause(pub bool);

#[derive(Resource, Debug)]
pub struct Session {
    pub mode: Mode,
    pub racer: Racer,
    pub track: TrackId,
    pub class: Class,
    pub mirrored: bool,
    pub cup: Option<Cup>,
    pub new_record: bool,
    pub ghosts: HashMap<(TrackId, Class, bool), Ghost>,
    recorder: GhostRecorder,
    seed: u64,
    since_finish: f32,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            mode: Mode::Cup,
            racer: Racer::Norppa,
            track: TrackId::Kauppatori,
            class: Class::Hp2,
            mirrored: false,
            cup: None,
            new_record: false,
            ghosts: HashMap::default(),
            recorder: GhostRecorder::default(),
            seed: 1,
            since_finish: 0.0,
        }
    }
}

impl Session {
    fn next_seed(&mut self) -> u64 {
        self.seed = self.seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.seed >> 16
    }

    fn race(&mut self) -> RaceConfig {
        let seed = self.next_seed();
        let mut config = match self.mode {
            Mode::Cup => {
                let (class, mirrored, racer) = (self.class, self.mirrored, self.racer);
                let cup = self.cup.get_or_insert_with(|| Cup::new(class, mirrored, racer, seed));
                match cup.next_race() {
                    Some(config) => config,
                    None => RaceConfig::against_rivals(self.track, class, racer, seed),
                }
            }
            Mode::Single => RaceConfig::against_rivals(self.track, self.class, self.racer, seed),
            Mode::Trial => RaceConfig::time_trial(self.track, self.class, self.racer),
        };
        config.mirrored = self.mirrored;
        self.track = config.track;
        config
    }

    pub fn ghost(&self) -> Option<&Ghost> {
        self.ghosts.get(&(self.track, self.class, self.mirrored)).filter(|_| self.mode == Mode::Trial)
    }
}

#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Play(Mode),
    Choose(Racer),
    Engine(Class),
    Sail(TrackId),
    Mirror,
    Onward,
    Back,
    Pause,
    Resume,
    Restart,
    Leave,
    Sensitivity(f32),
}

#[derive(Clone, Debug)]
pub struct Change {
    screen: Screen,
    raise: Option<Raise>,
}

#[derive(Resource, Debug, Default)]
pub struct Curtain {
    pub cover: f32,
    waiting: Option<Change>,
    held: u8,
}

impl Curtain {
    fn call(&mut self, screen: Screen, raise: Option<Raise>) {
        if self.waiting.is_none() {
            self.waiting = Some(Change { screen, raise });
        }
    }

    pub fn is_closing(&self) -> bool {
        self.waiting.is_some()
    }
}

pub struct FlowPlugin;

impl Plugin for FlowPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<Screen>()
            .init_resource::<Pause>()
            .init_resource::<Session>()
            .init_resource::<Curtain>()
            .add_message::<Action>()
            .add_systems(Startup, launch)
            .add_systems(
                Update,
                (act, draw_curtain, rest, (record, finish).run_if(in_state(Screen::Race)))
                    .chain()
                    .before(StageSystems),
            )
            .add_systems(OnEnter(Screen::Results), settle);
    }
}

pub fn wanted_start(wish: &str) -> Option<(TrackId, Class)> {
    let (track, class) = wish.split_once(',')?;
    let track = TrackId::ALL.get(track.trim().parse::<usize>().ok()?)?;
    let class = Class::ALL.get(class.trim().parse::<usize>().ok()?)?;
    Some((*track, *class))
}

fn launch(
    saved: Res<Saved>,
    mut session: ResMut<Session>,
    mut raises: MessageWriter<Raise>,
    mut screen: ResMut<NextState<Screen>>,
    mut curtain: ResMut<Curtain>,
) {
    session.racer = saved.0.racer;
    let moment = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    session.seed = moment.map_or(1, |past| past.as_nanos() as u64 | 1);
    if let Some((track, class)) = std::env::var(START).ok().and_then(|wish| wanted_start(&wish)) {
        (session.mode, session.track, session.class) = (Mode::Single, track, class);
        let config = session.race();
        raises.write(Raise { config, view: View::Chase, running: true });
        screen.set(Screen::Race);
        return;
    }
    raises.write(demo(&mut session));
    screen.set(Screen::Title);
    curtain.cover = 1.0;
}

fn demo(session: &mut Session) -> Raise {
    let seed = session.next_seed();
    let track = TrackId::ALL[seed as usize % TrackId::ALL.len()];
    Raise { config: RaceConfig::demo(track, seed), view: View::Tour, running: true }
}

fn berth(session: &Session) -> Raise {
    let config = RaceConfig::time_trial(session.track, session.class, session.racer);
    Raise { config, view: View::Garage, running: true }
}

#[expect(clippy::too_many_arguments, reason = "Bevy systems take what they touch as arguments")]
fn act(
    mut actions: MessageReader<Action>,
    screen: Res<State<Screen>>,
    mut session: ResMut<Session>,
    mut saved: ResMut<Saved>,
    mut curtain: ResMut<Curtain>,
    mut pause: ResMut<Pause>,
    mut stage: Option<ResMut<Stage>>,
    mut cues: MessageWriter<Cue>,
) {
    for &action in actions.read() {
        if curtain.is_closing() {
            continue;
        }
        cues.write(Cue(match action {
            Action::Back | Action::Leave | Action::Pause => Sfx::MenuBack,
            Action::Choose(_)
            | Action::Engine(_)
            | Action::Sail(_)
            | Action::Mirror
            | Action::Sensitivity(_) => Sfx::MenuMove,
            _ => Sfx::MenuSelect,
        }));
        let session = &mut *session;
        let start = |session: &mut Session, curtain: &mut Curtain| {
            let raise = Raise { config: session.race(), view: View::Chase, running: true };
            curtain.call(Screen::Race, Some(raise));
        };
        match (action, screen.get()) {
            (Action::Play(mode), _) => {
                session.mode = mode;
                session.cup = None;
                curtain.call(Screen::Garage, Some(berth(session)));
            }
            (Action::Choose(racer), _) => {
                session.racer = racer;
                saved.0.racer = racer;
                if let Some(stage) = stage.as_mut() {
                    stage.costume = Some(racer);
                }
            }
            (Action::Engine(class), _) => session.class = class,
            (Action::Sail(track), _) => session.track = track,
            (Action::Mirror, _) => session.mirrored = !session.mirrored && saved.0.mirror_unlocked(),
            (Action::Onward, Screen::Garage) if session.mode != Mode::Cup => {
                curtain.call(Screen::Chart, None)
            }
            (Action::Onward, Screen::Garage | Screen::Chart) => start(session, &mut curtain),
            (Action::Onward, _) => {
                if session.mode == Mode::Cup && session.cup.as_ref().is_none_or(Cup::is_over) {
                    curtain.call(Screen::Title, Some(demo(session)));
                } else {
                    start(session, &mut curtain);
                }
            }
            (Action::Restart, _) => {
                if let Some(stage) = &stage {
                    let raise = Raise { config: stage.config.clone(), view: View::Chase, running: true };
                    curtain.call(Screen::Race, Some(raise));
                }
            }
            (Action::Back, Screen::Chart) => curtain.call(Screen::Garage, None),
            (Action::Back | Action::Leave, _) => curtain.call(Screen::Title, Some(demo(session))),
            (Action::Pause, _) => pause.0 = true,
            (Action::Resume, _) => pause.0 = false,
            (Action::Sensitivity(step), _) => {
                let lock = &mut saved.0.tilt.full_lock_degrees;
                *lock = (*lock + step).clamp(LIVELY, GENTLE);
            }
        }
    }
}

fn draw_curtain(
    time: Res<Time>,
    mut curtain: ResMut<Curtain>,
    mut session: ResMut<Session>,
    mut pause: ResMut<Pause>,
    mut raises: MessageWriter<Raise>,
    mut screen: ResMut<NextState<Screen>>,
) {
    let dt = time.delta_secs().min(0.05);
    if curtain.waiting.is_none() {
        curtain.held = curtain.held.saturating_sub(1);
        if curtain.held == 0 && curtain.cover > 0.0 {
            curtain.cover = (curtain.cover - dt * 2.4).max(0.0);
        }
        return;
    }
    curtain.cover = (curtain.cover + dt * 3.0).min(1.0);
    if curtain.cover < 1.0 {
        return;
    }
    if let Some(change) = curtain.waiting.take() {
        if let Some(raise) = change.raise {
            raises.write(raise);
        }
        pause.0 = false;
        session.since_finish = 0.0;
        session.recorder = GhostRecorder::default();
        screen.set(change.screen);
        curtain.held = 4;
    }
}

fn rest(
    pilot: Res<Pilot>,
    screen: Res<State<Screen>>,
    mut pause: ResMut<Pause>,
    stage: Option<ResMut<Stage>>,
) {
    if !pilot.foreground && *screen.get() == Screen::Race && !pause.0 {
        pause.0 = true;
    }
    if let Some(mut stage) = stage {
        stage.running = pilot.foreground && !pause.0;
    }
}

fn record(stage: Option<ResMut<Stage>>, mut session: ResMut<Session>) {
    let Some(mut stage) = stage else { return };
    if session.mode == Mode::Trial && stage.running {
        session.recorder.watch(&stage.race);
        stage.ghost = session.ghost().and_then(|ghost| ghost.pose(stage.race.clock));
    }
}

fn finish(
    time: Res<Time>,
    stage: Option<ResMut<Stage>>,
    mut session: ResMut<Session>,
    mut curtain: ResMut<Curtain>,
) {
    let Some(mut stage) = stage else { return };
    let Some(player) = stage.race.player else { return };
    if stage.news.iter().any(|event| matches!(event, Event::Finished { boat, .. } if *boat == player)) {
        stage.view = View::Tour;
    }
    if stage.race.standings()[player].finish_time.is_some()
        && stage.race.phase != (Phase::Countdown { left: 0.0 })
    {
        session.since_finish += time.delta_secs();
        if session.since_finish > FINISH_PAUSE {
            curtain.call(Screen::Results, None);
        }
    }
}

pub fn settle(stage: Option<Res<Stage>>, mut session: ResMut<Session>, mut saved: ResMut<Saved>) {
    let Some(stage) = stage else { return };
    let race = &stage.race;
    session.new_record = saved.0.finish_race(race);
    if session.mode == Mode::Trial {
        let key = (session.track, session.class, session.mirrored);
        let recorder = std::mem::take(&mut session.recorder);
        if let Some(ghost) = recorder.finish(race) {
            let best = session.ghosts.get(&key).is_none_or(|old| ghost.seconds < old.seconds);
            if best {
                session.ghosts.insert(key, ghost);
            }
        }
    }
    if let Some(cup) = session.cup.as_mut() {
        cup.record(&race.results());
        if cup.is_over() {
            saved.0.finish_cup(cup);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harness_can_pick_a_race() {
        assert_eq!(wanted_start("3,2"), Some((TrackId::Harmaja, Class::Hp15)));
        assert_eq!(wanted_start("9,0"), None);
        assert_eq!(wanted_start("yes"), None);
    }

    #[test]
    fn a_cup_sails_every_track_once() {
        let mut session = Session::default();
        for track in TrackId::ALL {
            let config = session.race();
            assert_eq!(config.track, track);
            if let Some(cup) = session.cup.as_mut() {
                cup.record(&[]);
            }
        }
        assert!(session.cup.is_some_and(|cup| cup.is_over()));
    }
}
