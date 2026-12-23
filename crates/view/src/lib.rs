pub mod camera;
pub mod foam;
pub mod ink;
pub mod models;
pub mod noise;
pub mod palette;
pub mod scenery;
pub mod shape;
pub mod shore;
pub mod sky;
pub mod spray;
pub mod stage;
pub mod textures;
pub mod water;

use bevy::asset::embedded_asset;
use bevy::camera::RenderTarget;
use bevy::prelude::*;

#[derive(Resource, Clone, Debug, Default)]
pub struct Canvas(pub Option<RenderTarget>);

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Quality {
    Low,
    #[default]
    High,
}

pub struct HelsinkingPlugin;

impl Plugin for HelsinkingPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/ink.wesl");
        embedded_asset!(app, "shaders/water.wesl");
        embedded_asset!(app, "shaders/sky.wesl");
        app.init_resource::<Canvas>().init_resource::<Quality>().add_plugins((
            MaterialPlugin::<ink::InkMaterial>::default(),
            MaterialPlugin::<water::WaterMaterial>::default(),
            MaterialPlugin::<sky::SkyMaterial>::default(),
            stage::StagePlugin,
        ));
    }
}
