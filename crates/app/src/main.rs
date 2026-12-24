// SPDX-License-Identifier: GPL-3.0-or-later
mod folder;
#[cfg(feature = "window")]
mod phone;
mod save;

use bevy::prelude::*;
use helsinking_view::HelsinkingPlugin;

const TITLE: &str = "helsinking";

fn game(app: &mut App) {
    app.add_plugins((save::plugin, HelsinkingPlugin));
}

#[cfg(feature = "window")]
#[repr(align(128))]
struct HybrisTlsGap(#[allow(dead_code)] u8);

#[cfg(feature = "window")]
thread_local! {
    static HYBRIS_TLS_GAP: HybrisTlsGap = const { HybrisTlsGap(0) };
}

#[cfg(feature = "window")]
fn main() -> AppExit {
    use helsinking_sailfish::Phone;
    use helsinking_view::sound::Sound;
    HYBRIS_TLS_GAP.with(|gap| {
        std::hint::black_box(std::ptr::from_ref(gap));
    });
    if let Some(record) = folder::file("start.log") {
        helsinking_sailfish::keep_record(&record);
    }
    let share = std::path::Path::new("/usr/share/harbour-helsinking");
    let (sound, mut synth) = helsinking_audio::new(helsinking_sailfish::RATE);
    let render = Box::new(move |block: &mut [f32]| synth.render(block));
    match Phone::open(TITLE, "harbour-helsinking", share, render) {
        Ok(phone) => phone
            .build(TITLE, |app| {
                app.insert_resource(Sound(sound)).add_plugins((game, phone::plugin));
            })
            .run(),
        Err(error) => {
            eprintln!("harbour-helsinking: {error}");
            AppExit::error()
        }
    }
}

#[cfg(not(feature = "window"))]
fn main() -> AppExit {
    use bevy::window::WindowResolution;
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: TITLE.into(),
                resolution: WindowResolution::new(1200, 540),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(game)
        .run()
}
