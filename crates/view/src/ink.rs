use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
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
#[bind_group_data(InkKey)]
pub struct InkMaterial {
    #[uniform(0)]
    uniform: InkUniform,
    fades: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct InkKey {
    fades: bool,
}

impl From<&InkMaterial> for InkKey {
    fn from(material: &InkMaterial) -> Self {
        Self { fades: material.fades }
    }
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
            fades: false,
        }
    }

    pub fn fading_near_the_eye(self) -> Self {
        Self { fades: true, ..self }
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

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if key.bind_group_data.fades
            && let Some(fragment) = &mut descriptor.fragment
        {
            fragment.shader_defs.push("FADES".into());
        }
        Ok(())
    }
}
