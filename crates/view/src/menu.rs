use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::input::touch::Touches;
use bevy::prelude::*;
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;
use helsinking_sim::progress::{Cup, Medal};
use helsinking_sim::{Class, Racer, TrackId};

use crate::Saved;
use crate::flow::{Action, Curtain, GENTLE, LIVELY, Mode, Pause, Screen, Session};
use crate::look::{Look, drop_shadow, paddle, round};
use crate::palette::{BUOY, FAIRWAY, INK, Ink, PAPER, Palette, SEA, SUN};
use crate::stage::Stage;

const BARS: usize = 14;
const LOGO: &str = "HELSINKING";
const GOLD: Ink = Ink(0xFFC23A);
const SILVER: Ink = Ink(0xC9D6DE);
const BRONZE: Ink = Ink(0xD98A4E);

#[derive(Component, Clone, Copy, Debug)]
pub struct Tap(pub Action);

#[derive(Component)]
struct Pressed(f32);

#[derive(Component)]
struct LogoLetter(usize);

#[derive(Component)]
struct CurtainBar(usize, usize);

#[derive(Component)]
struct PausePanel;

#[derive(Component)]
struct SteerLabel;

#[derive(Component, Clone, Copy)]
enum Lit {
    Racer(Racer),
    Engine(Class),
    Track(TrackId),
    Mirror,
}

#[derive(Component)]
struct RacerCard;

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, hang_curtain)
            .add_systems(OnEnter(Screen::Title), title)
            .add_systems(OnEnter(Screen::Garage), garage)
            .add_systems(OnEnter(Screen::Chart), chart)
            .add_systems(OnEnter(Screen::Results), results.after(crate::flow::settle))
            .add_systems(PreUpdate, (tap, keys).after(bevy::input::InputSystems))
            .add_systems(
                Update,
                (bob_logo, sway_curtain, light_up, spring, pause_panel, steer_label, racer_card)
                    .after(crate::stage::StageSystems),
            );
    }
}

fn sheet(screen: Screen) -> impl Bundle {
    (
        DespawnOnExit(screen),
        Node {
            width: percent(100),
            height: percent(100),
            position_type: PositionType::Absolute,
            padding: UiRect::axes(percent(5), vh(5.0)),
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        },
    )
}

fn row(gap: f32) -> Node {
    Node { align_items: AlignItems::Center, column_gap: vh(gap), ..default() }
}

fn column(gap: f32) -> Node {
    Node { flex_direction: FlexDirection::Column, row_gap: vh(gap), ..default() }
}

fn button(spawner: &mut ChildSpawnerCommands, look: &Look, words: &str, size: f32, ink: Ink, action: Action) {
    let words_ink = if ink == SUN || ink == PAPER { INK } else { PAPER };
    spawner
        .spawn((
            Tap(action),
            Pressed(0.0),
            UiTransform::default(),
            Node {
                padding: UiRect::axes(vh(size * 0.62), vh(size * 0.42)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: round(size * 0.55),
                ..default()
            },
            BackgroundColor(ink.color()),
            drop_shadow(),
        ))
        .with_child(look.loud(words, size, words_ink));
}

fn title(mut commands: Commands, look: Res<Look>, saved: Res<Saved>) {
    commands.spawn(sheet(Screen::Title)).with_children(|sheet| {
        sheet.spawn(Node { margin: UiRect::top(vh(4.0)), ..column(1.0) }).with_children(|top| {
            top.spawn(Node { height: vh(30.0), align_items: AlignItems::FlexStart, ..row(0.35) })
                .with_children(|logo| {
                    for (i, letter) in LOGO.chars().enumerate() {
                        let stage = (i * 6 / LOGO.len()).min(5);
                        logo.spawn((
                            LogoLetter(i),
                            UiTransform::default(),
                            look.melting(letter, stage, 21.0, PAPER),
                            TextShadow { offset: Vec2::new(0.0, 5.0), color: INK.color() },
                        ));
                    }
                });
            top.spawn((
                look.plain("Tiny boats. Big water.", 6.2, PAPER),
                TextShadow { offset: Vec2::new(0.0, 2.5), color: INK.color() },
            ));
        });
        sheet
            .spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexEnd,
                ..default()
            })
            .with_children(|bottom| {
                bottom.spawn(row(3.0)).with_children(|modes| {
                    button(modes, &look, "CUP", 9.0, BUOY, Action::Play(Mode::Cup));
                    button(modes, &look, "RACE", 7.0, SEA, Action::Play(Mode::Single));
                    button(modes, &look, "TIME TRIAL", 7.0, SUN, Action::Play(Mode::Trial));
                });
                bottom.spawn(row(1.6)).with_children(|medals| {
                    for class in Class::ALL {
                        medal(medals, &look, saved.0.medal(class, false), &format!("{}", class.horsepower()));
                    }
                });
            });
    });
}

fn medal(spawner: &mut ChildSpawnerCommands, look: &Look, won: Option<Medal>, words: &str) {
    let ink = match won {
        Some(Medal::Gold) => GOLD,
        Some(Medal::Silver) => SILVER,
        Some(Medal::Bronze) => BRONZE,
        None => INK,
    };
    let alpha = if won.is_some() { 1.0 } else { 0.35 };
    spawner
        .spawn((
            Node {
                width: vh(10.0),
                height: vh(10.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(vh(0.9)),
                border_radius: round(5.0),
                ..default()
            },
            BackgroundColor(ink.color().with_alpha(alpha)),
            BorderColor::all(PAPER.color().with_alpha(0.4 + alpha * 0.6)),
        ))
        .with_child(look.plain(words, 5.0, if won.is_some() { INK } else { PAPER }));
}

fn garage(mut commands: Commands, look: Res<Look>, session: Res<Session>, saved: Res<Saved>) {
    commands.spawn(sheet(Screen::Garage)).with_children(|sheet| {
        sheet
            .spawn(Node { justify_content: JustifyContent::SpaceBetween, flex_grow: 1.0, ..default() })
            .with_children(|middle| {
                middle
                    .spawn((
                        RacerCard,
                        Node { width: vh(66.0), justify_content: JustifyContent::Center, ..column(1.2) },
                    ))
                    .with_children(|card| racer_facts(card, &look, session.racer));
                middle
                    .spawn(Node {
                        width: vh(78.0),
                        flex_wrap: FlexWrap::Wrap,
                        align_content: AlignContent::Center,
                        justify_content: JustifyContent::FlexEnd,
                        column_gap: vh(1.8),
                        row_gap: vh(1.8),
                        ..default()
                    })
                    .with_children(|grid| {
                        for racer in Racer::ALL {
                            face(grid, &look, racer);
                        }
                    });
            });
        sheet
            .spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|bottom| {
                button(bottom, &look, "BACK", 5.0, PAPER, Action::Back);
                bottom.spawn(row(1.6)).with_children(|engines| {
                    for class in Class::ALL {
                        chip(
                            engines,
                            &look,
                            &format!("{} hp", class.horsepower()),
                            Action::Engine(class),
                            Lit::Engine(class),
                        );
                    }
                    if saved.0.mirror_unlocked() {
                        chip(engines, &look, "Mirror", Action::Mirror, Lit::Mirror);
                    }
                });
                let words = if session.mode == Mode::Cup { "START CUP" } else { "CHOOSE WATER" };
                button(bottom, &look, words, 6.4, BUOY, Action::Onward);
            });
    });
}

fn face(spawner: &mut ChildSpawnerCommands, look: &Look, racer: Racer) {
    spawner
        .spawn((
            Tap(Action::Choose(racer)),
            Pressed(0.0),
            Lit::Racer(racer),
            UiTransform::default(),
            Node {
                width: vh(17.6),
                height: vh(17.6),
                border: UiRect::all(vh(1.0)),
                border_radius: round(4.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(paddle(racer).color()),
            BorderColor::all(PAPER.color()),
        ))
        .with_child((
            ImageNode::new(look.face(racer)),
            Node { width: vh(16.0), height: vh(16.0), ..default() },
        ));
}

fn chip(spawner: &mut ChildSpawnerCommands, look: &Look, words: &str, action: Action, lit: Lit) {
    spawner
        .spawn((
            Tap(action),
            Pressed(0.0),
            lit,
            UiTransform::default(),
            Node {
                padding: UiRect::axes(vh(3.0), vh(1.9)),
                border: UiRect::all(vh(0.8)),
                border_radius: round(4.0),
                ..default()
            },
            BackgroundColor(INK.color()),
            BorderColor::all(PAPER.color()),
        ))
        .with_child(look.plain(words, 5.4, PAPER));
}

fn racer_facts(card: &mut ChildSpawnerCommands, look: &Look, racer: Racer) {
    let shadow = |depth: f32| TextShadow { offset: Vec2::new(0.0, depth), color: INK.color() };
    card.spawn((look.loud(racer.name().to_uppercase(), 11.0, PAPER), shadow(3.5)));
    card.spawn((look.plain(creature(racer), 5.2, PAPER), shadow(2.0)));
    let skill = racer.handling();
    let rate = |value: f32, low: f32, high: f32| ((value - low) / (high - low)).clamp(0.08, 1.0);
    for (words, share, ink) in [
        ("Speed", rate(skill.top_speed, 0.972, 1.022), BUOY),
        ("Start", rate(skill.acceleration, 0.80, 1.24), SUN),
        ("Turn", rate(skill.turning, 0.93, 1.08), FAIRWAY),
        ("Weight", rate(skill.mass, 0.5, 1.5), Ink(0x2F9BF0)),
    ] {
        card.spawn(row(1.5)).with_children(|line| {
            line.spawn(Node { width: vh(15.0), ..default() })
                .with_child((look.plain(words, 5.0, PAPER), shadow(2.0)));
            line.spawn((
                Node {
                    width: vh(34.0),
                    height: vh(3.4),
                    padding: UiRect::all(vh(0.6)),
                    border_radius: round(1.7),
                    ..default()
                },
                BackgroundColor(INK.color()),
            ))
            .with_child((
                Node {
                    width: percent(share * 100.0),
                    height: percent(100),
                    border_radius: round(1.1),
                    ..default()
                },
                BackgroundColor(ink.color()),
            ));
        });
    }
}

fn creature(racer: Racer) -> &'static str {
    match racer {
        Racer::Norppa => "Ringed seal",
        Racer::Hanhi => "Barnacle goose",
        Racer::Orava => "Red squirrel",
        Racer::Kettu => "City fox",
        Racer::Karhu => "Brown bear",
        Racer::Siili => "Hedgehog",
        Racer::Hirvi => "Moose",
        Racer::Kani => "Park rabbit",
    }
}

fn season(track: TrackId) -> &'static str {
    match track {
        TrackId::Kauppatori => "Market square, summer",
        TrackId::Seurasaari => "Forest island, autumn",
        TrackId::Suomenlinna => "Sea fortress, midnight sun",
        TrackId::Harmaja => "Open sea, winter night",
    }
}

fn theme_palette(track: TrackId) -> Palette {
    use helsinking_sim::Theme;
    Palette::of(match track {
        TrackId::Kauppatori => Theme::SummerDay,
        TrackId::Seurasaari => Theme::AutumnMorning,
        TrackId::Suomenlinna => Theme::MidnightSun,
        TrackId::Harmaja => Theme::WinterNight,
    })
}

fn chart(mut commands: Commands, look: Res<Look>, session: Res<Session>, saved: Res<Saved>) {
    commands.spawn(sheet(Screen::Chart)).with_children(|sheet| {
        sheet.spawn((
            look.loud("CHOOSE YOUR WATER", 7.0, PAPER),
            TextShadow { offset: Vec2::new(0.0, 3.0), color: INK.color() },
        ));
        sheet.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(2.4) }).with_children(
            |cards| {
                for track in TrackId::ALL {
                    let palette = theme_palette(track);
                    let best = saved.0.record(track, session.class, session.mirrored).best_race;
                    cards
                        .spawn((
                            Tap(Action::Sail(track)),
                            Pressed(0.0),
                            Lit::Track(track),
                            UiTransform::default(),
                            Node {
                                flex_grow: 1.0,
                                flex_basis: px(0),
                                align_items: AlignItems::Center,
                                padding: UiRect::all(vh(2.0)),
                                border: UiRect::all(vh(1.1)),
                                border_radius: round(4.0),
                                ..column(0.8)
                            },
                            BackgroundColor(palette.water[0].mix(palette.water[1], 0.6).color()),
                            BorderColor::all(PAPER.color()),
                        ))
                        .with_children(|card| {
                            card.spawn((
                                ImageNode::new(look.map(track).image.clone()).with_flip(session.mirrored),
                                Node { width: vh(29.0), height: vh(29.0), ..default() },
                            ));
                            card.spawn(look.plain(track.name(), 6.6, PAPER));
                            card.spawn(look.plain(season(track), 3.4, palette.water[3]));
                            card.spawn(look.plain(best.map_or("No time yet".into(), clock), 4.4, SUN));
                        });
                }
            },
        );
        sheet.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(2.0) }).with_children(
            |bottom| {
                button(bottom, &look, "BACK", 5.0, PAPER, Action::Back);
                button(bottom, &look, "RACE", 7.0, BUOY, Action::Onward);
            },
        );
    });
}

trait Flip {
    fn with_flip(self, flip: bool) -> Self;
}

impl Flip for ImageNode {
    fn with_flip(mut self, flip: bool) -> Self {
        self.flip_x = flip;
        self
    }
}

fn results(mut commands: Commands, look: Res<Look>, session: Res<Session>, stage: Res<Stage>) {
    let race = &stage.race;
    let player = race.player.unwrap_or(0);
    let order = race.results();
    let place = order.iter().find(|r| r.boat == player).map_or(1, |r| r.position);
    let cup = session.cup.as_ref();
    let over = cup.is_some_and(Cup::is_over);
    let headline = match (session.mode, place) {
        (Mode::Trial, _) if session.new_record => "NEW RECORD".to_string(),
        (Mode::Trial, _) => "FINISHED".to_string(),
        _ => format!("{place}{}", ordinal(place).to_uppercase()),
    };
    commands.spawn(sheet(Screen::Results)).with_children(|sheet| {
        sheet
            .spawn(Node { justify_content: JustifyContent::SpaceBetween, flex_grow: 1.0, ..default() })
            .with_children(|middle| {
                middle.spawn(Node { justify_content: JustifyContent::Center, ..column(1.0) }).with_children(
                    |left| {
                        let shadow =
                            |depth: f32| TextShadow { offset: Vec2::new(0.0, depth), color: INK.color() };
                        let size = if session.mode == Mode::Trial { 12.0 } else { 26.0 };
                        left.spawn((
                            look.loud(headline, size, if place == 1 { SUN } else { PAPER }),
                            shadow(4.0),
                        ));
                        left.spawn((look.plain(race.track.id.name(), 7.0, PAPER), shadow(2.5)));
                        let standing = &race.standings()[player];
                        if let Some(best) = standing.best_lap {
                            left.spawn((
                                look.plain(format!("Best lap {}", clock(best)), 5.0, PAPER),
                                shadow(2.0),
                            ));
                        }
                        if session.new_record && session.mode != Mode::Trial {
                            left.spawn((look.plain("New record!", 6.0, SUN), shadow(2.0)));
                        }
                        if let Some(cup) = cup.filter(|cup| cup.is_over()) {
                            left.spawn(Node { margin: UiRect::top(vh(1.5)), ..row(1.5) }).with_children(
                                |line| {
                                    medal(line, &look, cup.medal(), &cup.class.horsepower().to_string());
                                    let words = match cup.medal() {
                                        Some(Medal::Gold) => "Cup gold!",
                                        Some(Medal::Silver) => "Cup silver",
                                        Some(Medal::Bronze) => "Cup bronze",
                                        None => "No medal this time",
                                    };
                                    line.spawn((look.plain(words, 6.4, PAPER), shadow(2.5)));
                                },
                            );
                        }
                    },
                );
                middle
                    .spawn((
                        Node {
                            align_self: AlignSelf::Center,
                            width: vh(88.0),
                            padding: UiRect::all(vh(1.8)),
                            border_radius: round(4.0),
                            ..column(0.7)
                        },
                        BackgroundColor(INK.color().with_alpha(0.82)),
                    ))
                    .with_children(|table| {
                        for result in &order {
                            let points = cup.and_then(|cup| {
                                cup.table()
                                    .iter()
                                    .find(|(racer, _)| *racer == result.racer)
                                    .map(|&(_, points)| points)
                            });
                            let mine = result.boat == player;
                            let ink = if mine { INK } else { PAPER };
                            table
                                .spawn((
                                    Node {
                                        padding: UiRect::axes(vh(1.6), vh(0.2)),
                                        border_radius: round(2.0),
                                        ..row(1.6)
                                    },
                                    BackgroundColor(if mine { SUN.color() } else { Color::NONE }),
                                ))
                                .with_children(|line| {
                                    let fixed = |wide: f32| Node { width: vh(wide), ..default() };
                                    line.spawn(fixed(4.5)).with_child(look.plain(
                                        result.position.to_string(),
                                        5.6,
                                        ink,
                                    ));
                                    line.spawn((
                                        ImageNode::new(look.face(result.racer)),
                                        Node { width: vh(7.4), height: vh(7.4), ..default() },
                                    ));
                                    line.spawn(Node { flex_grow: 1.0, ..default() }).with_child(look.plain(
                                        result.racer.name(),
                                        5.6,
                                        ink,
                                    ));
                                    line.spawn(fixed(19.0)).with_child(look.plain(
                                        clock(result.seconds),
                                        5.0,
                                        ink,
                                    ));
                                    if let Some(points) = points {
                                        line.spawn(Node {
                                            justify_content: JustifyContent::FlexEnd,
                                            ..fixed(14.0)
                                        })
                                        .with_child(look.plain(
                                            format!("{points} pts"),
                                            5.0,
                                            ink,
                                        ));
                                    }
                                });
                        }
                    });
            });
        sheet.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(2.0) }).with_children(
            |bottom| {
                button(bottom, &look, "MENU", 5.0, PAPER, Action::Leave);
                if session.mode == Mode::Cup {
                    button(
                        bottom,
                        &look,
                        if over { "FINISH" } else { "NEXT RACE" },
                        6.4,
                        BUOY,
                        Action::Onward,
                    );
                } else {
                    button(bottom, &look, "AGAIN", 6.4, BUOY, Action::Restart);
                }
            },
        );
    });
}

pub fn ordinal(place: usize) -> &'static str {
    match place {
        1 => "st",
        2 => "nd",
        3 => "rd",
        _ => "th",
    }
}

pub fn clock(seconds: f32) -> String {
    let hundredths = (seconds.max(0.0) * 100.0).round() as u32;
    format!("{}:{:02}.{:02}", hundredths / 6000, hundredths / 100 % 60, hundredths % 100)
}

fn pause_panel(
    mut commands: Commands,
    pause: Res<Pause>,
    look: Res<Look>,
    screen: Res<State<Screen>>,
    panels: Query<Entity, With<PausePanel>>,
) {
    let wanted = pause.0 && *screen.get() == Screen::Race;
    if wanted != panels.is_empty() {
        return;
    }
    for panel in &panels {
        commands.entity(panel).despawn();
    }
    if !wanted {
        return;
    }
    commands
        .spawn((
            PausePanel,
            DespawnOnExit(Screen::Race),
            GlobalZIndex(5),
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..column(4.0)
            },
            BackgroundColor(INK.color().with_alpha(0.62)),
        ))
        .with_children(|panel| {
            panel.spawn(look.loud("PAUSED", 14.0, PAPER));
            panel.spawn(row(3.0)).with_children(|line| {
                button(line, &look, "MENU", 5.6, PAPER, Action::Leave);
                button(line, &look, "RESTART", 5.6, SEA, Action::Restart);
                button(line, &look, "CONTINUE", 7.2, BUOY, Action::Resume);
            });
            panel.spawn(row(2.4)).with_children(|line| {
                button(line, &look, "-", 5.0, SUN, Action::Sensitivity(3.0));
                line.spawn(Node { width: vh(62.0), justify_content: JustifyContent::Center, ..default() })
                    .with_child((SteerLabel, look.plain("", 5.6, PAPER)));
                button(line, &look, "+", 5.0, SUN, Action::Sensitivity(-3.0));
            });
        });
}

fn steer_label(saved: Res<Saved>, mut labels: Query<&mut Text, With<SteerLabel>>) {
    let share = (GENTLE - saved.0.tilt.full_lock_degrees) / (GENTLE - LIVELY);
    let words = format!("Tilt sensitivity {} / 7", (share * 6.0).round() as i32 + 1);
    for mut label in &mut labels {
        if label.0 != words {
            label.0.clone_from(&words);
        }
    }
}

type Targets<'w, 's> = Query<
    'w,
    's,
    (&'static Tap, &'static ComputedNode, &'static UiGlobalTransform, Option<&'static mut Pressed>),
>;

fn tap(
    touches: Option<Res<Touches>>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Option<Single<&Window, With<PrimaryWindow>>>,
    mut targets: Targets,
    mut actions: MessageWriter<Action>,
) {
    let Some(window) = window else { return };
    let clicked = mouse.just_pressed(MouseButton::Left).then(|| window.cursor_position()).flatten();
    let touched =
        touches.as_ref().and_then(|touches| touches.iter_just_pressed().next().map(|touch| touch.position()));
    let Some(point) = touched.or(clicked) else { return };
    let point = point * window.scale_factor();
    let hit = targets.iter_mut().find(|(_, node, place, _)| {
        place.try_inverse().is_some_and(|back| {
            let local = back.transform_point2(point).abs();
            let reach = node.size() / 2.0 + 8.0;
            local.x <= reach.x && local.y <= reach.y
        })
    });
    if let Some((tap, _, _, pressed)) = hit {
        actions.write(tap.0);
        if let Some(mut pressed) = pressed {
            pressed.0 = 1.0;
        }
    }
}

fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    screen: Res<State<Screen>>,
    pause: Res<Pause>,
    session: Res<Session>,
    mut actions: MessageWriter<Action>,
) {
    let step =
        i32::from(keys.just_pressed(KeyCode::ArrowRight)) - i32::from(keys.just_pressed(KeyCode::ArrowLeft));
    let lift =
        i32::from(keys.just_pressed(KeyCode::ArrowUp)) - i32::from(keys.just_pressed(KeyCode::ArrowDown));
    let along =
        |index: usize, step: i32, count: usize| (index as i32 + step).rem_euclid(count as i32) as usize;
    let onward = keys.just_pressed(KeyCode::Enter);
    let back = keys.just_pressed(KeyCode::Escape);
    match screen.get() {
        Screen::Title if onward => {
            actions.write(Action::Play(Mode::Cup));
        }
        Screen::Garage => {
            if step != 0 {
                actions
                    .write(Action::Choose(Racer::ALL[along(session.racer as usize, step, Racer::ALL.len())]));
            }
            if lift != 0 {
                let class = Class::ALL.iter().position(|&class| class == session.class).unwrap_or(0);
                actions.write(Action::Engine(Class::ALL[along(class, lift, Class::ALL.len())]));
            }
        }
        Screen::Chart if step != 0 => {
            actions
                .write(Action::Sail(TrackId::ALL[along(session.track as usize, step, TrackId::ALL.len())]));
        }
        Screen::Race if back => {
            actions.write(if pause.0 { Action::Resume } else { Action::Pause });
        }
        _ => {}
    }
    if onward && matches!(screen.get(), Screen::Garage | Screen::Chart | Screen::Results) {
        actions.write(Action::Onward);
    }
    if back && matches!(screen.get(), Screen::Garage | Screen::Chart) {
        actions.write(Action::Back);
    }
}

fn light_up(session: Res<Session>, mut lights: Query<(&Lit, &mut BorderColor, &mut BackgroundColor)>) {
    if !session.is_changed() && lights.iter().all(|(_, border, _)| border.top != PAPER.color()) {
        return;
    }
    for (lit, mut border, mut fill) in &mut lights {
        let on = match *lit {
            Lit::Racer(racer) => racer == session.racer,
            Lit::Engine(class) => class == session.class,
            Lit::Track(track) => track == session.track,
            Lit::Mirror => session.mirrored,
        };
        border.set_if_neq(BorderColor::all(if on { SUN.color() } else { PAPER.color().with_alpha(0.55) }));
        if matches!(lit, Lit::Engine(_) | Lit::Mirror) {
            fill.set_if_neq(BackgroundColor(if on { BUOY.color() } else { INK.color().with_alpha(0.7) }));
        }
    }
}

fn spring(time: Res<Time>, mut pressed: Query<(&mut Pressed, &mut UiTransform)>) {
    for (mut press, mut place) in &mut pressed {
        if press.0 > 0.0 {
            press.0 = (press.0 - time.delta_secs() * 4.0).max(0.0);
            place.scale = Vec2::splat(1.0 - 0.10 * (press.0 * std::f32::consts::PI).sin());
        }
    }
}

fn racer_card(
    mut commands: Commands,
    session: Res<Session>,
    look: Res<Look>,
    card: Option<Single<Entity, With<RacerCard>>>,
    mut shown: Local<Option<Racer>>,
) {
    let Some(card) = card else {
        *shown = None;
        return;
    };
    if shown.is_some_and(|racer| racer != session.racer) {
        commands
            .entity(*card)
            .despawn_related::<Children>()
            .with_children(|card| racer_facts(card, &look, session.racer));
    }
    *shown = Some(session.racer);
}

fn bob_logo(time: Res<Time>, mut letters: Query<(&LogoLetter, &mut UiTransform)>) {
    let clock = time.elapsed_secs();
    for (&LogoLetter(i), mut place) in &mut letters {
        let deep = i as f32 / (LOGO.len() - 1) as f32;
        let swell = (clock * 1.7 - i as f32 * 0.55).sin();
        place.translation = Val2::new(px(0), vh(deep * deep * 7.5 + swell * (0.7 + deep * 0.9)));
        place.rotation = Rot2::radians((clock * 1.7 - i as f32 * 0.55).cos() * 0.035 + deep * deep * 0.10);
    }
}

fn hang_curtain(mut commands: Commands) {
    commands
        .spawn((
            GlobalZIndex(20),
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .with_children(|curtain| {
            for (layer, ink) in [Ink(0x9FE6D6), Ink(0x35B4C6), SEA].into_iter().enumerate() {
                for i in 0..BARS {
                    let wide = 100.0 / BARS as f32;
                    curtain.spawn((
                        CurtainBar(i, layer),
                        Node {
                            position_type: PositionType::Absolute,
                            left: percent(i as f32 * wide - 0.1),
                            width: percent(wide + 0.3),
                            height: vh(150.0),
                            top: vh(120.0),
                            border_radius: BorderRadius::top(vh(9.0)),
                            ..default()
                        },
                        BackgroundColor(ink.color()),
                    ));
                }
            }
        });
}

fn sway_curtain(
    time: Res<Time>,
    curtain: Res<Curtain>,
    mut bars: Query<(&CurtainBar, &mut Node, &mut Visibility)>,
) {
    let cover = curtain.cover * curtain.cover * (3.0 - 2.0 * curtain.cover);
    let clock = time.elapsed_secs();
    for (&CurtainBar(i, layer), mut node, mut visibility) in &mut bars {
        let open = curtain.cover <= 0.0;
        visibility.set_if_neq(if open { Visibility::Hidden } else { Visibility::Inherited });
        if !open {
            let swell = (i as f32 * 0.9 + clock * 7.0 + layer as f32).sin() * 4.5;
            node.top = vh(108.0 + layer as f32 * 9.0 + swell - cover * 140.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_carries_minutes() {
        assert_eq!(clock(0.0), "0:00.00");
        assert_eq!(clock(83.456), "1:23.46");
        assert_eq!(clock(59.999), "1:00.00");
    }
}
