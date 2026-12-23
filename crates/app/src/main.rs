// SPDX-License-Identifier: GPL-3.0-or-later
mod facets;
#[cfg(any(feature = "window", test))]
mod folder;
mod hud;
#[cfg(feature = "window")]
mod phone;
mod play;
#[cfg(test)]
mod save;
mod scene;

use bevy::prelude::*;

const TITLE: &str = "helsinking";

fn game(app: &mut App) {
    app.add_plugins((play::plugin, scene::plugin, hud::plugin));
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
    HYBRIS_TLS_GAP.with(|gap| {
        std::hint::black_box(std::ptr::from_ref(gap));
    });
    if let Some(record) = folder::file("start.log") {
        helsinking_sailfish::keep_record(&record);
    }
    let share = std::path::Path::new("/usr/share/harbour-helsinking");
    match Phone::open(TITLE, "harbour-helsinking", share, Box::new(|block: &mut [f32]| block.fill(0.0))) {
        Ok(phone) => phone
            .build(TITLE, |app| {
                app.add_plugins((game, phone::plugin));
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
