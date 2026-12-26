//! Bäume und Felsen: Modelle laden und an die Stellen aus `track` setzen.
//!
//! Alle Modelle kommen aus einer Datei und teilen sich ein Material mit einer Textur
//! (`tools/nature/bake_nature.py`). Nahe Bäume haben einzelne Äste, ferne sind ein Bild auf drei
//! gekreuzten Flächen.

use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh};
use bevy::image::{ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;

use crate::look::{TrailMaterial, trail_material};
use crate::mips;
use crate::scene::{DRAW_DISTANCE, Variant};
use crate::sim_bridge::SimState;
use crate::tracks::CourseRevision;

pub struct NaturePlugin;

impl Plugin for NaturePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load)
            .add_systems(Update, plant.run_if(outdated));
    }
}

fn outdated(
    models: Option<Res<NatureModels>>,
    variant: Res<Variant>,
    revision: Res<CourseRevision>,
) -> bool {
    models.is_some_and(|m| m.is_added() || variant.is_changed() || revision.is_changed())
}

/// Höhe der Baummodelle in Metern, wird auf die Höhe aus den Traildaten skaliert.
const TREE_MODEL_HEIGHT: f32 = 9.5;
/// Ab hier genügt das einfache Baummodell, in Metern. Liegt hinter der Reichweite der Schatten.
const NEAR_TREES: f32 = 75.0;
/// Bis zu dieser Breite ist ein Fels nur auf die zugehörige Entfernung zu sehen, in Metern.
const ROCK_RANGES: [(f32, f32); 3] = [(0.45, 60.0), (1.0, 130.0), (f32::MAX, DRAW_DISTANCE)];
/// So tief steckt ein Fels im Boden, als Anteil seiner Breite.
const ROCK_SINK: f32 = 0.07;
/// Unter diesem Alphawert zeichnet das Material nichts.
const ALPHA_CUTOFF: f32 = 0.4;
/// Anteil des Sonnenlichts, der durch die Nadeln scheint.
const TRANSLUCENCY: f32 = 0.6;
/// Die Bilder der Äste enthalten schon Schatten, das gleicht der Faktor aus.
const BRIGHTNESS: f32 = 1.35;

/// Dateien, auf die der Ladebildschirm wartet.
#[derive(Resource)]
pub struct NatureFiles {
    color: Handle<Image>,
    alpha: Handle<Image>,
    models: Handle<Gltf>,
}

impl NatureFiles {
    pub fn handles(&self) -> [UntypedHandle; 3] {
        [
            self.color.clone().untyped(),
            self.alpha.clone().untyped(),
            self.models.clone().untyped(),
        ]
    }
}

/// Fertig vorbereitete Modelle.
#[derive(Resource)]
pub struct NatureModels {
    /// Je Baumart das Netz für die Nähe und das für die Ferne.
    trees: Vec<[Handle<Mesh>; 2]>,
    rocks: Vec<Handle<Mesh>>,
    material: Handle<TrailMaterial>,
}

#[derive(Component)]
struct NatureObject;

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(NatureFiles {
        color: assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| {
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    anisotropy_clamp: 4,
                    ..ImageSamplerDescriptor::linear()
                });
            })
            .load("textures/nature_color.jpg"),
        alpha: assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| s.is_srgb = false)
            .load("textures/nature_alpha.jpg"),
        models: assets.load("models/nature.glb"),
    });
}

/// Setzt Farbe und Alpha zusammen und sucht die Netze heraus. Erst aufrufen, wenn alle Dateien
/// da sind.
pub fn prepare(
    files: &NatureFiles,
    images: &mut Assets<Image>,
    gltfs: &Assets<Gltf>,
    gltf_meshes: &Assets<GltfMesh>,
    materials: &mut Assets<TrailMaterial>,
) -> Option<NatureModels> {
    let gltf = gltfs.get(&files.models)?;
    let mesh = |name: String| {
        let mesh = gltf_meshes.get(gltf.named_meshes.get(name.as_str())?)?;
        Some(mesh.primitives.first()?.mesh.clone())
    };
    let trees: Vec<_> = (0..)
        .map_while(|i| Some([mesh(format!("tree_{i}"))?, mesh(format!("far_{i}"))?]))
        .collect();
    let rocks: Vec<_> = (0..).map_while(|i| mesh(format!("rock_{i}"))).collect();
    if trees.is_empty() || rocks.is_empty() {
        return None;
    }

    let alpha = images.remove(&files.alpha)?;
    let mut color = images.get_mut(&files.color)?;
    if !add_alpha(&mut color, &alpha) || !mips::generate_masked(&mut color, ALPHA_CUTOFF) {
        return None;
    }
    let material = materials.add(trail_material(StandardMaterial {
        base_color: Color::linear_rgb(BRIGHTNESS, BRIGHTNESS, BRIGHTNESS),
        base_color_texture: Some(files.color.clone()),
        alpha_mode: AlphaMode::Mask(ALPHA_CUTOFF),
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 0.9,
        // Nadeln glänzen kaum, sonst werden sie im Gegenlicht weiß.
        reflectance: 0.05,
        // Der Shader liest hier das Durchscheinen, siehe `trail.wesl`.
        thickness: TRANSLUCENCY,
        ..default()
    }));
    Some(NatureModels {
        trees,
        rocks,
        material,
    })
}

/// Schreibt die Helligkeit von `alpha` in den Alphakanal. Das Bild deckt nur den linken Teil ab.
fn add_alpha(color: &mut Image, alpha: &Image) -> bool {
    let (width, alpha_width) = (color.width() as usize, alpha.width() as usize);
    let texels = alpha_width * alpha.height() as usize;
    let (Some(color), Some(alpha)) = (color.data.as_mut(), alpha.data.as_ref()) else {
        return false;
    };
    if texels == 0 || alpha.len() % texels != 0 || alpha_width > width {
        return false;
    }
    let step = alpha.len() / texels;
    for (to, from) in color
        .chunks_exact_mut(width * 4)
        .zip(alpha.chunks_exact(alpha_width * step))
    {
        for (to, from) in to.chunks_exact_mut(4).zip(from.chunks_exact(step)) {
            to[3] = from[0];
        }
    }
    true
}

impl NatureModels {
    /// Naher und ferner Baum für das Vorbereiten der Shader.
    pub fn sample(&self) -> ([Handle<Mesh>; 2], Handle<TrailMaterial>) {
        (self.trees[0].clone(), self.material.clone())
    }
}

fn plant(
    mut commands: Commands,
    models: Res<NatureModels>,
    variant: Res<Variant>,
    sim: Res<SimState>,
    old: Query<Entity, With<NatureObject>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let mut spawn = |mesh: &Handle<Mesh>, place: Transform, from: f32, to: f32| {
        commands.spawn((
            NatureObject,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(models.material.clone()),
            place,
            VisibilityRange::abrupt(from, to),
        ));
    };
    let course = sim.0.course();
    for tree in &course.trees {
        // Die Drehung ist zufällig verteilt und bestimmt hier auch die Baumart.
        let kind = (tree.yaw * 100.0).abs() as usize % models.trees.len();
        let [near, far] = &models.trees[kind];
        let place = Transform::from_translation(Vec3::from_array(tree.pos))
            .with_rotation(Quat::from_rotation_y(tree.yaw))
            .with_scale(Vec3::splat(tree.height / TREE_MODEL_HEIGHT));
        let change = if variant.detailed_trees {
            spawn(near, place, 0.0, NEAR_TREES);
            NEAR_TREES
        } else {
            0.0
        };
        spawn(far, place, change, DRAW_DISTANCE);
    }
    for rock in &course.rocks {
        let kind = (rock.look * models.rocks.len() as f32) as usize % models.rocks.len();
        let (_, range) = ROCK_RANGES
            .into_iter()
            .find(|(size, _)| rock.size <= *size)
            .unwrap_or(ROCK_RANGES[2]);
        let place = Transform::from_translation(
            Vec3::from_array(rock.pos) - Vec3::Y * rock.size * ROCK_SINK,
        )
        .with_rotation(Quat::from_rotation_y(rock.yaw))
        .with_scale(Vec3::splat(rock.size));
        spawn(&models.rocks[kind], place, 0.0, range);
    }
}
