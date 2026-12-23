// SPDX-License-Identifier: GPL-3.0-or-later
use bevy::prelude::*;
use bevy::window::WindowOccluded;
use helsinking_sailfish::{Haptics, Racing, Tilt};
use helsinking_view::flow::{Pause, Screen};
use helsinking_view::helm::{Pilot, Reading, Rumble};

pub fn plugin(app: &mut App) {
    app.add_systems(PreUpdate, (feel_tilt, notice_background)).add_systems(Update, (rumble, tell_racing));
}

fn feel_tilt(tilt: Res<Tilt>, mut pilot: ResMut<Pilot>) {
    pilot.readings.clear();
    pilot.readings.extend(tilt.samples.iter().map(|s| Reading { up: s.screen, seconds: s.at.as_secs_f64() }));
}

fn notice_background(mut seen: MessageReader<WindowOccluded>, mut pilot: ResMut<Pilot>) {
    if let Some(last) = seen.read().last() {
        pilot.foreground = !last.occluded;
    }
}

fn rumble(mut wanted: MessageReader<Rumble>, haptics: Res<Haptics>) {
    if let Some(strongest) = wanted.read().max_by(|a, b| a.strength.total_cmp(&b.strength)) {
        haptics.buzz(strongest.strength, strongest.millis);
    }
}

fn tell_racing(screen: Res<State<Screen>>, pause: Res<Pause>, mut racing: ResMut<Racing>) {
    racing.set_if_neq(Racing(*screen.get() == Screen::Race && !pause.0));
}
