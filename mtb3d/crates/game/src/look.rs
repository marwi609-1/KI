//! Materialien für Landschaft und Bike: Bevys `StandardMaterial` als Datensatz, gezeichnet mit
//! dem schlanken Shader `trail.wesl`.
//!
//! Der Boden nimmt [`GroundMaterial`], alles andere [`TrailMaterial`], nie `StandardMaterial`
//! allein. Jede weitere Materialart ist unter Windows eine eigene, langsame Shader-Übersetzung.

use bevy::asset::embedded_asset;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

pub type TrailMaterial = ExtendedMaterial<StandardMaterial, TrailShader>;
pub type GroundMaterial = ExtendedMaterial<StandardMaterial, GroundShader>;

const SHADER: &str = "embedded://game/trail.wesl";

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct TrailShader {}

impl MaterialExtension for TrailShader {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
}

/// Bodentexturen als Stapel mit vier Schichten: Erde, Steine, Laub, Moos.
///
/// Eigene Materialart, weil ein leerer Stapel unter WebGL2 nicht erlaubt ist: Bäume und Bike
/// könnten diese Felder nicht einfach offen lassen.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct GroundShader {
    #[texture(100, dimension = "2d_array")]
    #[sampler(101)]
    pub color: Handle<Image>,
    /// Normale in Rot und Grün, Höhe in Blau.
    #[texture(102, dimension = "2d_array")]
    pub shape: Handle<Image>,
}

impl MaterialExtension for GroundShader {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push("GROUND".into());
        }
        Ok(())
    }
}

pub fn trail_material(base: StandardMaterial) -> TrailMaterial {
    TrailMaterial {
        base,
        extension: TrailShader {},
    }
}

pub struct LookPlugin;

impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "trail.wesl");
        app.add_plugins((
            MaterialPlugin::<TrailMaterial>::default(),
            MaterialPlugin::<GroundMaterial>::default(),
        ));
    }
}
