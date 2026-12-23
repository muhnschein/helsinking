pub mod camera;
pub mod flow;
pub mod foam;
pub mod helm;
pub mod hud;
pub mod ink;
pub mod look;
pub mod menu;
pub mod models;
pub mod noise;
pub mod palette;
pub mod portrait;
pub mod scenery;
pub mod shape;
pub mod shore;
pub mod sky;
pub mod sound;
pub mod spray;
pub mod stage;
pub mod textures;
pub mod water;

use bevy::asset::embedded_asset;
use bevy::camera::RenderTarget;
use bevy::prelude::*;
use helsinking_sim::progress::Progress;

#[derive(Resource, Clone, Debug, Default)]
pub struct Canvas(pub Option<RenderTarget>);

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    Low,
    #[default]
    High,
}

#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Saved(pub Progress);

pub struct HelsinkingPlugin;

impl Plugin for HelsinkingPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/ink.wesl");
        embedded_asset!(app, "shaders/water.wesl");
        embedded_asset!(app, "shaders/sky.wesl");
        app.init_resource::<Canvas>().init_resource::<Quality>().init_resource::<Saved>().add_plugins((
            MaterialPlugin::<ink::InkMaterial>::default(),
            MaterialPlugin::<water::WaterMaterial>::default(),
            MaterialPlugin::<sky::SkyMaterial>::default(),
            look::LookPlugin,
            stage::StagePlugin,
            flow::FlowPlugin,
            helm::HelmPlugin,
            menu::MenuPlugin,
            hud::HudPlugin,
            sound::SoundPlugin,
        ));
    }
}
