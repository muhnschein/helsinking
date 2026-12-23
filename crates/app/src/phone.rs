// SPDX-License-Identifier: GPL-3.0-or-later
use bevy::prelude::*;
use helsinking_sailfish::{Haptics, Racing, Tilt};

use crate::play::{Grip, Rumble, Stage};

const LOG_EVERY: u32 = 30;

pub fn plugin(app: &mut App) {
    app.add_systems(PreUpdate, feel_tilt.before(crate::play::choose))
        .add_systems(Update, (rumble, tell_stage));
}

fn feel_tilt(tilt: Res<Tilt>, mut grip: ResMut<Grip>, mut seen: Local<u32>) {
    for sample in &tilt.samples {
        let steer = grip.0.update(sample.screen, sample.at.as_secs_f64());
        *seen += 1;
        if seen.is_multiple_of(LOG_EVERY) {
            let [x, y, z] = sample.screen.to_array();
            debug!("tilt x {x:.3} y {y:.3} z {z:.3} at {:.3} steers {steer:.3}", sample.at.as_secs_f64());
        }
    }
}

fn rumble(mut wanted: MessageReader<Rumble>, haptics: Res<Haptics>) {
    if let Some(strongest) = wanted.read().max_by(|a, b| a.strength.total_cmp(&b.strength)) {
        haptics.buzz(strongest.strength, strongest.millis);
    }
}

fn tell_stage(stage: Res<Stage>, mut racing: ResMut<Racing>) {
    racing.set_if_neq(Racing(*stage == Stage::Racing));
}
