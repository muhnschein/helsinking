use std::io::Write;
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::time::TimeUpdateStrategy;
use helsinking_sim::{Item, RaceConfig, Racer, TrackId};
use helsinking_view::flow::{Action, Mode, Screen, Session};
use helsinking_view::stage::{MainCamera, Raise, Stage, View};
use helsinking_view::{Canvas, HelsinkingPlugin};

const WARM_UP: f32 = 8.0;

fn act(app: &mut App, words: &[&str], canvas: &Handle<Image>, folder: &str) {
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok()).unwrap_or(0.0);
    let pick = number(1) as usize;
    let action = match words[0] {
        "shot" => {
            let path = format!("{folder}/{}.ppm", words[1]);
            app.world_mut().spawn(Screenshot::image(canvas.clone())).observe(
                move |captured: On<ScreenshotCaptured>| {
                    let Ok(picture) = captured.image.clone().try_into_dynamic() else { return };
                    let picture = picture.to_rgb8();
                    let head = format!("P6 {} {} 255\n", picture.width(), picture.height());
                    let saved = std::fs::File::create(&path)
                        .and_then(|mut f| f.write_all(head.as_bytes()).and_then(|()| f.write_all(&picture)));
                    println!("{path}: {saved:?}");
                },
            );
            None
        }
        "demo" => {
            let config = RaceConfig::demo(TrackId::ALL[pick % 4], 7);
            app.world_mut().write_message(Raise { config, view: View::Chase, running: true });
            app.world_mut().resource_mut::<Session>().track = TrackId::ALL[pick % 4];
            app.world_mut().resource_mut::<NextState<Screen>>().set(Screen::Race);
            None
        }
        "watch" | "tilt" | "orbit" | "item" | "skip" => {
            if let Some(mut stage) = app.world_mut().get_resource_mut::<Stage>() {
                match words[0] {
                    "watch" => {
                        stage.watched = pick;
                        stage.cut();
                    }
                    "tilt" => stage.tilt = number(1),
                    "item" => {
                        let own = stage.watched;
                        stage.race.give_item(own, Item::ALL[pick % Item::ALL.len()]);
                    }
                    "skip" => {
                        let own = stage.watched;
                        for _ in 0..(number(1) * 60.0) as usize {
                            let input = stage.race.autopilot(own);
                            stage.race.step(input);
                        }
                        stage.cut();
                    }
                    _ => stage.view = View::Orbit { turn: number(1), reach: number(2), lift: number(3) },
                }
            }
            None
        }
        "cup" => Some(Action::Play(Mode::Cup)),
        "single" => Some(Action::Play(Mode::Single)),
        "trial" => Some(Action::Play(Mode::Trial)),
        "racer" => Some(Action::Choose(Racer::ALL[pick % 8])),
        "sail" => Some(Action::Sail(TrackId::ALL[pick % 4])),
        "onward" => Some(Action::Onward),
        "pause" => Some(Action::Pause),
        "resume" => Some(Action::Resume),
        other => {
            eprintln!("unknown step {other}");
            None
        }
    };
    if let Some(action) = action {
        app.world_mut().write_message(action);
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some((folder, script)) = arguments.split_first() else {
        eprintln!("usage: shots FOLDER WIDTHxHEIGHT SECONDS:STEP[:ARGUMENT...] ...");
        return;
    };
    let (width, height) = script
        .first()
        .and_then(|size| size.split_once('x'))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or((1200, 540));

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: None,
        exit_condition: bevy::window::ExitCondition::DontExit,
        ..default()
    }));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1.0 / 60.0)));
    let size = Extent3d { width, height, depth_or_array_layers: 1 };
    let mut canvas = Image::new_fill(
        size,
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::all(),
    );
    canvas.texture_descriptor.usage |= TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC;
    let canvas = app.world_mut().resource_mut::<Assets<Image>>().add(canvas);
    app.insert_resource(Canvas(Some(RenderTarget::Image(canvas.clone().into()))));
    app.add_plugins(HelsinkingPlugin);
    app.finish();
    app.cleanup();
    let mut frame = 0;
    for step in script.iter().skip(1) {
        let words: Vec<&str> = step.split(':').collect();
        let due = words[0].parse::<f32>().unwrap_or(0.0) * 60.0;
        while (frame as f32) < due {
            let drawn = words[1] == "shot" && due - (frame as f32) < WARM_UP;
            let mut cameras = app.world_mut().query_filtered::<&mut Camera, With<MainCamera>>();
            for mut camera in cameras.iter_mut(app.world_mut()) {
                if camera.is_active != drawn {
                    camera.is_active = drawn;
                }
            }
            app.update();
            frame += 1;
        }
        act(&mut app, &words[1..], &canvas, folder);
        if words[1] == "shot" {
            app.update();
            app.update();
            frame += 2;
        }
    }
    for _ in 0..4 {
        app.update();
    }
}
