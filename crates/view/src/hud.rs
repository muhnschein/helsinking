use bevy::prelude::*;
use helsinking_sim::{BoatEvent, Event, Phase};

use crate::flow::{Action, Mode, Screen, Session};
use crate::look::{Look, drop_shadow, paddle, round};
use crate::menu::{Tap, clock, ordinal};
use crate::palette::{BUOY, INK, Ink, PAPER, SUN};
use crate::stage::{Stage, StageSystems};

const MAP: f32 = 25.0;
const FLOW: usize = 5;
const LOUDEST: f32 = 26.0;
const SHOUT_WIDTH: f32 = 118.0;
const SHOUT_ROOM: f32 = 130.0;
const BOUNCE: f32 = 0.9;
const LETTER_WIDTH: f32 = 0.93;
const SHOUT_LEAN: f32 = 0.3;
const TIERS: [Ink; 4] = [PAPER, Ink(0x5CD0FF), Ink(0xFFB52E), Ink(0xFF4FA0)];

#[derive(Component)]
struct Level {
    reach: f32,
}

#[derive(Component)]
enum Line {
    Place,
    PlaceEnd,
    Lap,
    Time,
    Speed,
    Uses,
}

#[derive(Component)]
struct ItemPicture;

#[derive(Component)]
struct ItemDisc;

#[derive(Component)]
struct FlowPip(usize);

#[derive(Component)]
struct Charge;

#[derive(Component)]
struct MapDot(usize);

#[derive(Component)]
struct Shout {
    age: f32,
    life: f32,
    bounce: f32,
}

#[derive(Component)]
struct ShoutWords;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(Screen::Race), raise_hud).add_systems(
            Update,
            (count, level, item_disc, flow_pips, charge, map_dots, call_out, fade_shout)
                .after(StageSystems)
                .run_if(in_state(Screen::Race).and_then(resource_exists::<Stage>)),
        );
    }
}

fn corner(left: Val, right: Val) -> Node {
    Node { position_type: PositionType::Absolute, top: vh(4.0), left, right, ..default() }
}

fn shadow(depth: f32) -> TextShadow {
    TextShadow { offset: Vec2::new(0.0, depth), color: INK.color() }
}

fn raise_hud(mut commands: Commands, look: Res<Look>, session: Res<Session>) {
    let root = commands
        .spawn((
            DespawnOnExit(Screen::Race),
            Node {
                width: percent(100),
                height: percent(100),
                position_type: PositionType::Absolute,
                ..default()
            },
        ))
        .id();
    commands.entity(root).with_children(|hud| {
        hud.spawn((
            Level { reach: 0.0 },
            ItemDisc,
            UiTransform::default(),
            Node {
                width: vh(23.0),
                height: vh(23.0),
                border: UiRect::all(vh(1.3)),
                border_radius: round(11.5),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..corner(percent(5), auto())
            },
            BackgroundColor(INK.color().with_alpha(0.45)),
            BorderColor::all(PAPER.color()),
        ))
        .with_children(|disc| {
            disc.spawn((
                ItemPicture,
                ImageNode::new(look.items[0].clone()),
                Visibility::Hidden,
                Node { width: vh(18.0), height: vh(18.0), ..default() },
            ));
            disc.spawn(Node {
                position_type: PositionType::Absolute,
                right: vh(-1.5),
                bottom: vh(-2.0),
                ..default()
            })
            .with_child((Line::Uses, look.loud("", 6.0, SUN), shadow(2.5)));
        });

        hud.spawn(Node {
            position_type: PositionType::Absolute,
            top: vh(3.0),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|top| {
            top.spawn((
                Level { reach: 27.0 },
                UiTransform::default(),
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: vh(1.4),
                    ..default()
                },
            ))
            .with_children(|group| {
                group
                    .spawn((
                        Tap(Action::Pause),
                        Node {
                            padding: UiRect::axes(vh(3.4), vh(1.0)),
                            column_gap: vh(3.0),
                            align_items: AlignItems::Center,
                            border_radius: round(4.0),
                            ..default()
                        },
                        BackgroundColor(PAPER.color()),
                        drop_shadow(),
                    ))
                    .with_children(|pill| pause_pill(pill, &look));
                group.spawn(Node { column_gap: vh(1.2), ..default() }).with_children(|line| {
                    for i in 0..FLOW {
                        line.spawn((
                            FlowPip(i),
                            Node {
                                width: vh(3.0),
                                height: vh(3.0),
                                border: UiRect::all(vh(0.5)),
                                border_radius: round(1.5),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            BorderColor::all(PAPER.color()),
                        ));
                    }
                });
            });
        });

        let trial = session.mode == Mode::Trial;
        hud.spawn((
            Level { reach: 9.0 },
            UiTransform::default(),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                ..corner(auto(), percent(5))
            },
        ))
        .with_children(|right| {
            if !trial {
                right.spawn(Node { align_items: AlignItems::FlexStart, ..default() }).with_children(
                    |place| {
                        place.spawn((Line::Place, look.loud("", 21.0, PAPER), shadow(4.0)));
                        place.spawn((Line::PlaceEnd, look.loud("", 7.0, PAPER), shadow(2.5)));
                    },
                );
            }
            let map = look.map(session.track);
            right
                .spawn((
                    ImageNode { image: map.image.clone(), flip_x: session.mirrored, ..default() },
                    Node { width: vh(MAP), height: vh(MAP), margin: UiRect::top(vh(1.0)), ..default() },
                ))
                .with_children(|map| {
                    for i in (0..helsinking_sim::race::FIELD).rev() {
                        map.spawn((
                            MapDot(i),
                            Visibility::Hidden,
                            Node {
                                position_type: PositionType::Absolute,
                                border: UiRect::all(vh(0.4)),
                                border_radius: round(2.0),
                                ..default()
                            },
                            BackgroundColor(PAPER.color()),
                            BorderColor::all(INK.color()),
                        ));
                    }
                });
        });

        hud.spawn(Node {
            position_type: PositionType::Absolute,
            bottom: vh(3.0),
            width: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: vh(2.0),
            ..default()
        })
        .with_children(|bottom| {
            bottom
                .spawn((
                    Node {
                        padding: UiRect::axes(vh(2.2), vh(0.8)),
                        column_gap: vh(2.0),
                        align_items: AlignItems::Center,
                        border_radius: round(4.0),
                        ..default()
                    },
                    BackgroundColor(INK.color().with_alpha(0.55)),
                ))
                .with_children(|pill| {
                    pill.spawn((
                        Node {
                            width: vh(34.0),
                            height: vh(2.6),
                            padding: UiRect::all(vh(0.5)),
                            border_radius: round(1.3),
                            ..default()
                        },
                        BackgroundColor(INK.color().with_alpha(0.75)),
                    ))
                    .with_child((
                        Charge,
                        Node {
                            width: percent(0),
                            height: percent(100),
                            border_radius: round(0.8),
                            ..default()
                        },
                        BackgroundColor(PAPER.color()),
                    ));
                    pill.spawn(Node { width: vh(13.0), ..default() })
                        .with_child((Line::Speed, look.plain("", 5.4, PAPER)));
                });
        });

        hud.spawn((
            Shout { age: 9.0, life: 1.0, bounce: BOUNCE },
            UiTransform::default(),
            Visibility::Hidden,
            Node {
                position_type: PositionType::Absolute,
                top: vh(27.0),
                height: vh(30.0),
                width: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_child((ShoutWords, look.loud("", LOUDEST, PAPER), shadow(5.0)));
    });
}

fn pause_pill(pill: &mut ChildSpawnerCommands, look: &Look) {
    pill.spawn(Node { column_gap: vh(0.9), ..default() }).with_children(|bars| {
        for _ in 0..2 {
            bars.spawn((
                Node { width: vh(1.3), height: vh(4.4), border_radius: round(0.5), ..default() },
                BackgroundColor(BUOY.color()),
            ));
        }
    });
    pill.spawn((Line::Lap, look.plain("", 6.4, INK)));
    pill.spawn(Node { width: vh(20.0), ..default() }).with_child((Line::Time, look.plain("", 6.4, INK)));
}

fn count(stage: Res<Stage>, mut lines: Query<(&Line, &mut Text)>) {
    let hud = stage.race.hud(stage.watched);
    for (line, mut text) in &mut lines {
        let words = match line {
            Line::Place => hud.position.to_string(),
            Line::PlaceEnd => ordinal(hud.position).to_uppercase(),
            Line::Lap => format!("LAP {}/{}", hud.lap, hud.laps),
            Line::Time => clock(hud.race_seconds),
            Line::Speed => format!("{:.0} kn", hud.knots),
            Line::Uses => {
                hud.item.filter(|held| held.uses > 1).map_or(String::new(), |held| held.uses.to_string())
            }
        };
        if text.0 != words {
            text.0 = words;
        }
    }
}

fn level(stage: Res<Stage>, mut parts: Query<(&Level, &mut UiTransform)>) {
    let turn = Rot2::radians(stage.tilt * 0.8);
    for (part, mut place) in &mut parts {
        if place.rotation != turn {
            place.rotation = turn;
            place.translation = Val2::new(Val::ZERO, vh(part.reach * turn.sin.abs()));
        }
    }
}

fn item_disc(
    stage: Res<Stage>,
    look: Res<Look>,
    time: Res<Time>,
    mut disc: Single<(&mut BackgroundColor, &mut BorderColor), With<ItemDisc>>,
    mut picture: Single<(&mut ImageNode, &mut Visibility), With<ItemPicture>>,
) {
    let hud = stage.race.hud(stage.watched);
    let rolling = (time.elapsed_secs() * 13.0) as usize % look.items.len();
    let image = match hud.item {
        _ if hud.item_rolling => Some(look.items[rolling].clone()),
        Some(held) => Some(look.item(held.item)),
        None => None,
    };
    let full = hud.item.is_some() && !hud.item_rolling;
    let ink = if full { SUN } else { PAPER };
    disc.1.set_if_neq(BorderColor::all(ink.color()));
    let fill = if full { Ink(0x0E6F94).color() } else { INK.color().with_alpha(0.45) };
    disc.0.set_if_neq(BackgroundColor(fill));
    picture.1.set_if_neq(if image.is_some() { Visibility::Inherited } else { Visibility::Hidden });
    if let Some(image) = image
        && picture.0.image != image
    {
        picture.0.image = image;
    }
}

fn flow_pips(stage: Res<Stage>, mut pips: Query<(&FlowPip, &mut BackgroundColor)>) {
    let flow = usize::from(stage.race.hud(stage.watched).flow);
    for (&FlowPip(i), mut fill) in &mut pips {
        let ink = if i >= flow {
            Color::NONE
        } else if flow == FLOW {
            SUN.color()
        } else {
            BUOY.color()
        };
        fill.set_if_neq(BackgroundColor(ink));
    }
}

fn charge(stage: Res<Stage>, mut bar: Single<(&mut Node, &mut BackgroundColor), With<Charge>>) {
    let boat = &stage.race.boats()[stage.watched];
    let (share, ink) = match boat.drift {
        Some(drift) => ((drift.charge / 2.9).clamp(0.03, 1.0), TIERS[usize::from(drift.tier.min(3))]),
        None => ((boat.boost / 1.8).clamp(0.0, 1.0), SUN),
    };
    let width = percent((share * 100.0).round());
    if bar.0.width != width {
        bar.0.width = width;
    }
    bar.1.set_if_neq(BackgroundColor(ink.color()));
}

fn map_dots(
    stage: Res<Stage>,
    look: Res<Look>,
    mut dots: Query<(&MapDot, &mut Node, &mut Visibility, &mut BackgroundColor)>,
) {
    let track = &stage.race.track;
    let map = look.map(track.id);
    for (&MapDot(i), mut node, mut visibility, mut fill) in &mut dots {
        let slot = if i == 0 {
            stage.watched
        } else if i <= stage.watched {
            i - 1
        } else {
            i
        };
        let Some(boat) = stage.race.boats().get(slot) else { continue };
        let size = if i == 0 { 4.0 } else { 2.6 };
        let spot = map.share(boat.at(), track.mirrored) * MAP - size / 2.0;
        (node.left, node.top) = (vh(spot.x), vh(spot.y));
        (node.width, node.height) = (vh(size), vh(size));
        visibility.set_if_neq(Visibility::Inherited);
        fill.set_if_neq(BackgroundColor(paddle(boat.racer).color()));
    }
}

fn shout_size(words: &str) -> f32 {
    (SHOUT_WIDTH / (LETTER_WIDTH * words.chars().count().max(1) as f32)).min(LOUDEST)
}

fn shout_bounce(words: &str) -> f32 {
    let width = shout_size(words) * LETTER_WIDTH * words.chars().count().max(1) as f32;
    (SHOUT_ROOM / width - 1.0).clamp(0.0, BOUNCE)
}

fn call_out(
    stage: Res<Stage>,
    mut shout: Single<&mut Shout>,
    words: Single<(&mut Text, &mut TextColor, &mut TextFont), With<ShoutWords>>,
) {
    let own = stage.watched;
    let quiet = shout.age > shout.life;
    let (mut text, mut color, mut font) = words.into_inner();
    let mut call = |words: &str, ink: Ink, life: f32| {
        text.0 = words.into();
        color.0 = ink.color();
        font.font_size = FontSize::Vh(shout_size(words));
        **shout = Shout { age: 0.0, life, bounce: shout_bounce(words) };
    };
    for event in &stage.news {
        match *event {
            Event::Countdown(left) => call(&left.to_string(), PAPER, 0.95),
            Event::Go => call("GO!", SUN, 0.9),
            Event::FinalLap { boat } if boat == own => call("LAST LAP", SUN, 1.6),
            Event::Finished { boat, position, .. } if boat == own => {
                call(if position == 1 { "WINNER!" } else { "FINISH" }, SUN, 3.0);
            }
            Event::Boat { boat, event: BoatEvent::Trick } if boat == own => call("NICE!", SUN, 0.7),
            _ => {}
        }
    }
    if stage.race.phase == Phase::Racing && stage.race.hud(own).wrong_way && quiet {
        call("TURN BACK", BUOY, 0.8);
    }
}

fn fade_shout(
    time: Res<Time>,
    stage: Res<Stage>,
    shout: Single<(&mut Shout, &mut UiTransform, &mut Visibility)>,
) {
    let (mut shout, mut place, mut visibility) = shout.into_inner();
    if stage.running {
        shout.age += time.delta_secs();
    }
    let on = stage.running && shout.age < shout.life;
    visibility.set_if_neq(if on { Visibility::Inherited } else { Visibility::Hidden });
    if on {
        let arrive = (shout.age / 0.16).min(1.0);
        let leave = ((shout.life - shout.age) / 0.14).clamp(0.0, 1.0);
        let bounce = 1.0 + (1.0 - arrive) * shout.bounce;
        place.scale = Vec2::splat(bounce * (0.4 + 0.6 * leave));
        place.rotation =
            Rot2::radians(-0.04 + (1.0 - arrive) * 0.2 + (stage.tilt * 0.8).clamp(-SHOUT_LEAN, SHOUT_LEAN));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_shouts_are_as_wide_as_the_screen_allows() {
        for words in ["GO!", "WINNER!", "LAST LAP", "TURN BACK"] {
            let wide = shout_size(words) * LETTER_WIDTH * words.len() as f32;
            assert!(wide <= SHOUT_WIDTH + 0.01, "{words} is {wide} wide");
            let widest = wide * (1.0 + shout_bounce(words));
            assert!(widest <= SHOUT_ROOM + 0.01, "{words} grows to {widest}");
        }
        assert_eq!(shout_size("3"), LOUDEST);
    }
}
