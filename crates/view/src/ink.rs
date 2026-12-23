use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::palette::Palette;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct InkUniform {
    sun: Vec4,
    light: Vec4,
    shade: Vec4,
    fog: Vec4,
    rim: Vec4,
}

#[derive(Asset, AsBindGroup, Clone, Debug, TypePath)]
pub struct InkMaterial {
    #[uniform(0)]
    uniform: InkUniform,
}

impl InkMaterial {
    pub fn new(palette: &Palette) -> Self {
        Self {
            uniform: InkUniform {
                sun: palette.sun.normalize().extend(1.0),
                light: palette.light.vec4() * 1.04,
                shade: palette.shade.vec4(),
                fog: palette.fog.vec4().truncate().extend(1.0 / palette.fog_reach),
                rim: palette.light.vec4().truncate().extend(0.10),
            },
        }
    }
}

impl Material for InkMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://helsinking_view/shaders/ink.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://helsinking_view/shaders/ink.wesl".into()
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}
