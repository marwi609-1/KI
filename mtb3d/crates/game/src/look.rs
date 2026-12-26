//! Gemeinsames Material für Landschaft und Bike: Bevys `StandardMaterial` als Datensatz,
//! gezeichnet mit dem schlanken Shader `trail.wesl`.
//!
//! Neue Flächen nehmen immer [`TrailMaterial`], nie `StandardMaterial` allein. Jede weitere
//! Materialart ist unter Windows eine eigene, langsame Shader-Übersetzung.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;

pub type TrailMaterial = ExtendedMaterial<StandardMaterial, TrailShader>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
pub struct TrailShader {}

impl MaterialExtension for TrailShader {
    fn fragment_shader() -> ShaderRef {
        "embedded://game/trail.wesl".into()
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
        app.add_plugins(MaterialPlugin::<TrailMaterial>::default());
    }
}
