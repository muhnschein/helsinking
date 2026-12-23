use std::io::Write;
use std::time::Duration;

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::time::TimeUpdateStrategy;
use helsinking_sim::{RaceConfig, TrackId};
use helsinking_view::stage::{Raise, Stage, View};
use helsinking_view::{Canvas, HelsinkingPlugin};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: f32| arguments.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let track = TrackId::ALL[number(0, 0.0) as usize % 4];
    let folder = arguments.get(1).cloned().unwrap_or_else(|| "/tmp/shots".into());
    let times: Vec<f32> = arguments
        .get(2)
        .map_or_else(|| vec![6.0], |list| list.split(',').filter_map(|t| t.parse().ok()).collect());
    let watched = number(3, 3.0) as usize;
    let (width, height) = (number(4, 1200.0) as u32, number(5, 540.0) as u32);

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
    for _ in 0..3 {
        app.update();
    }
    app.world_mut().write_message(Raise {
        config: RaceConfig::demo(track, 7),
        view: View::Chase,
        running: true,
    });
    app.update();
    let mut frame = 0;
    for (shot, time) in times.iter().enumerate() {
        while frame < (time * 60.0) as i32 {
            if frame == 1
                && let Some(mut stage) = app.world_mut().get_resource_mut::<Stage>()
            {
                stage.watched = watched;
                stage.cut();
            }
            app.update();
            frame += 1;
        }
        let path = format!("{folder}/{track:?}-{shot}.ppm");
        app.world_mut().spawn(Screenshot::image(canvas.clone())).observe(
            move |captured: On<ScreenshotCaptured>| {
                let Ok(picture) = captured.image.clone().try_into_dynamic() else { return };
                let picture = picture.to_rgb8();
                let head = format!("P6 {} {} 255\n", picture.width(), picture.height());
                let saved = std::fs::File::create(&path).and_then(|mut file| {
                    file.write_all(head.as_bytes()).and_then(|()| file.write_all(&picture))
                });
                println!("{path}: {saved:?}");
            },
        );
        for _ in 0..4 {
            app.update();
            frame += 1;
        }
    }
}
