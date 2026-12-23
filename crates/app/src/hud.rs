// SPDX-License-Identifier: GPL-3.0-or-later
use bevy::prelude::*;
use helsinking_sim::{Item, Phase, Race};

use crate::play::{Choice, Helm, Run, Stage};

const BAR: f32 = 260.0;
const GO_SHOWN: f32 = 1.0;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Line {
    Standing,
    Menu,
    Big,
    Track,
    Start,
    Engine,
    Item,
    Speed,
    Results,
    Help,
}

#[derive(Component)]
struct SteerBar;

#[derive(Component)]
struct SteerKnob;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, lay_out).add_systems(Update, (write, turn_knob));
}

fn lay_out(mut commands: Commands) {
    let fixed = Node { position_type: PositionType::Absolute, ..default() };
    let corner = |left: bool, top: bool| {
        let edge = |here: bool, inset: f32| if here { percent(inset) } else { auto() };
        Node {
            left: edge(left, 6.0),
            right: edge(!left, 6.0),
            top: edge(top, 5.0),
            bottom: edge(!top, 6.0),
            ..fixed.clone()
        }
    };
    let column = |left: f32, width: f32, top: f32| Node {
        left: percent(left),
        width: percent(width),
        top: percent(top),
        ..fixed.clone()
    };
    let third = 100.0 / 3.0;
    for (line, size, node, justify) in [
        (Line::Standing, 6.0, corner(true, true), Justify::Left),
        (Line::Menu, 5.0, corner(false, true), Justify::Right),
        (Line::Item, 6.0, corner(true, false), Justify::Left),
        (Line::Speed, 6.0, corner(false, false), Justify::Right),
        (Line::Big, 9.0, column(0.0, 100.0, 14.0), Justify::Center),
        (Line::Track, 5.5, column(0.0, third, 42.0), Justify::Center),
        (Line::Start, 8.0, column(third, third, 42.0), Justify::Center),
        (Line::Engine, 5.5, column(third * 2.0, third, 42.0), Justify::Center),
        (Line::Results, 6.0, column(0.0, 100.0, 12.0), Justify::Center),
        (Line::Help, 4.2, column(0.0, 100.0, 76.0), Justify::Center),
    ] {
        let font = TextFont { font_size: FontSize::Vh(size), ..default() };
        commands.spawn((
            line,
            Text::default(),
            font,
            TextLayout::justify(justify),
            node,
            TextShadow::default(),
        ));
    }
    commands.spawn((
        SteerBar,
        Node {
            left: percent(50),
            bottom: percent(5),
            width: px(BAR),
            height: px(10),
            margin: UiRect::left(px(-BAR / 2.0)),
            border_radius: BorderRadius::all(px(5)),
            ..fixed.clone()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.35)),
        children![(
            SteerKnob,
            Node {
                width: px(16),
                height: px(16),
                top: px(-3),
                border_radius: BorderRadius::all(px(8)),
                ..fixed.clone()
            },
            BackgroundColor(Color::WHITE),
        )],
    ));
}

fn turn_knob(
    helm: Res<Helm>,
    stage: Res<Stage>,
    mut knob: Single<&mut Node, With<SteerKnob>>,
    mut bar: Single<&mut Visibility, With<SteerBar>>,
) {
    knob.left = px((helm.steer + 1.0) * BAR / 2.0 - 8.0);
    let shown = if *stage == Stage::Racing { Visibility::Inherited } else { Visibility::Hidden };
    bar.set_if_neq(shown);
}

fn write(run: Res<Run>, stage: Res<Stage>, choice: Res<Choice>, mut lines: Query<(&Line, &mut Text)>) {
    for (line, mut text) in &mut lines {
        let words = match *stage {
            Stage::Choosing => choosing(*line, *choice),
            Stage::Racing => racing(*line, &run.race, run.player()),
        };
        if text.0 != words {
            text.0 = words;
        }
    }
}

fn choosing(line: Line, choice: Choice) -> String {
    match line {
        Line::Big => "helsinking".into(),
        Line::Track => format!("{}\n(tap for next track)", choice.track().name()),
        Line::Start => "START".into(),
        Line::Engine => format!("{} hp\n(tap for next engine)", choice.class().horsepower()),
        Line::Help => "Tilt to steer.  Right thumb: drift.\nLeft thumb: use item.  Both held: brake.".into(),
        Line::Standing | Line::Menu | Line::Item | Line::Speed | Line::Results => String::new(),
    }
}

fn racing(line: Line, race: &Race, player: usize) -> String {
    let hud = race.hud(player);
    match line {
        Line::Standing => format!(
            "{}/{}\nlap {}/{}\n{}",
            hud.position,
            hud.field,
            hud.lap,
            hud.laps,
            clock(hud.race_seconds)
        ),
        Line::Menu => "MENU".into(),
        Line::Big => match race.phase {
            Phase::Countdown { left } => format!("{}", left.ceil().max(1.0) as u32),
            Phase::Racing if race.clock < GO_SHOWN => "GO!".into(),
            Phase::Racing if race.standings()[player].finish_time.is_some() => {
                format!("Finished: {}", hud.position)
            }
            Phase::Racing if hud.wrong_way => "WRONG WAY".into(),
            Phase::Racing | Phase::Finished => String::new(),
        },
        Line::Help if race.phase == Phase::Finished => "Tap for menu".into(),
        Line::Results if race.phase == Phase::Finished => results(race, player),
        Line::Item => match hud.item {
            Some(held) if held.uses > 1 => format!("{} x{}", item_name(held.item), held.uses),
            Some(held) => item_name(held.item).into(),
            None if hud.item_rolling => "...".into(),
            None => String::new(),
        },
        Line::Speed => {
            let drift = "*".repeat(hud.drift_tier.into());
            format!("{drift} {:.0} kn\nflow {}", hud.knots, hud.flow)
        }
        Line::Help | Line::Track | Line::Start | Line::Engine | Line::Results => String::new(),
    }
}

fn results(race: &Race, player: usize) -> String {
    let rows = race.results().into_iter().map(|row| {
        let you = if row.boat == player { ">" } else { " " };
        format!("{you}{} {:<7} {}", row.position, row.racer.name(), clock(row.seconds))
    });
    rows.collect::<Vec<_>>().join("\n")
}

fn clock(seconds: f32) -> String {
    let hundredths = (seconds.max(0.0) * 100.0) as u32;
    format!("{}:{:02}.{:02}", hundredths / 6000, hundredths / 100 % 60, hundredths % 100)
}

fn item_name(item: Item) -> &'static str {
    match item {
        Item::Coffee => "Coffee",
        Item::CoffeePot => "Coffee pot",
        Item::Salmiakki => "Salmiakki",
        Item::Herring => "Herring",
        Item::Gull => "Gull",
        Item::LifeRing => "Life ring",
        Item::BigWave => "Big wave",
        Item::Icebreaker => "Icebreaker",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_carries_minutes() {
        assert_eq!(clock(0.0), "0:00.00");
        assert_eq!(clock(83.456), "1:23.45");
    }
}
