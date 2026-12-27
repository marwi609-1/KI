//! Sichtbarer Teil des Bikes in der Ego-Sicht: Lenker mit Händen, Rahmen, Gabel, Vorderrad, Arme.
//!
//! Die Netze und Texturen baut `tools/cockpit/bake_cockpit.py`. Alle teilen sich ein Material.
//! Der Lenker dreht mit der Lenkung, Tauchrohre und Rad federn, das Rad rollt, und die Unterarme
//! zeigen vom Handgelenk zum Ellbogen, der am Körper bleibt.

use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::image::{ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;

use crate::look::{TrailMaterial, trail_material};
use crate::mips;
use crate::rider::{self, Posture, RiderModel};
use crate::sim_bridge::{self, BikeView, SimState};

pub struct CockpitPlugin;

impl Plugin for CockpitPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load)
            .add_systems(Update, spawn_cockpit.run_if(resource_added::<CockpitModel>))
            .add_systems(
                RunFixedMainLoop,
                update_cockpit
                    .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop)
                    .after(sim_bridge::interpolate)
                    .after(rider::sit),
            );
    }
}

/// Neigung der Lenkachse gegenüber der Senkrechten, wie im Modell.
const HEAD_ANGLE_DEG: f32 = 25.0;
/// Lenkerkopf über dem Boden und vor der Bikemitte, in Metern.
const HEAD: Vec3 = Vec3::new(0.0, 0.95, -0.42);
/// Radius des Vorderrads in Metern.
pub const WHEEL_RADIUS: f32 = 0.37;
/// Rechter Ellbogen im Stand, in Metern. Beim Tiefgehen wandert er nach unten und außen.
const ELBOW: Vec3 = Vec3::new(0.47, 1.16, -0.12);
const ELBOW_DROP: f32 = 0.5;
const ELBOW_SPREAD: f32 = 0.35;

/// Streckt die Ärmel, sonst sieht man bei harten Landungen ihr offenes Ende.
const SLEEVE: f32 = 1.4;

/// Dateien, auf die der Ladebildschirm wartet.
#[derive(Resource)]
pub struct CockpitFiles {
    model: Handle<Gltf>,
    /// Farbe, Normalen, dazu Abschattung mit Rauheit und Metall.
    textures: [Handle<Image>; 3],
}

impl CockpitFiles {
    pub fn handles(&self) -> impl Iterator<Item = UntypedHandle> {
        self.textures
            .iter()
            .map(|h| h.clone().untyped())
            .chain([self.model.clone().untyped()])
    }
}

/// Ein Netz mit seiner Lage im Lenkerkopf.
type Part = (Handle<Mesh>, Vec3);

#[derive(Resource)]
pub struct CockpitModel {
    front: Part,
    frame: Part,
    lowers: Part,
    wheel: Part,
    /// Links, rechts.
    arms: [Part; 2],
    material: Handle<TrailMaterial>,
}

#[derive(Component)]
pub struct Cockpit;

/// Alles, was sich mit dem Lenker dreht.
#[derive(Component)]
struct FrontAssembly;

/// Tauchrohre und Vorderrad, wandern mit der Federung.
#[derive(Component)]
struct Sprung;

#[derive(Component)]
struct FrontWheel;

/// Länge des Ärmels im Modell in Metern.
const SLEEVE_LENGTH: f32 = 0.33;

/// Unterarm, Ursprung im Handgelenk. Der Wert ist −1 für links und 1 für rechts.
#[derive(Component)]
pub struct Forearm(f32);

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(CockpitFiles {
        model: assets.load("models/cockpit.glb"),
        textures: load_textures(&assets, "cockpit"),
    });
}

/// Farbe, Normalen und `arm` (Abschattung, Rauheit, Metall) aus `textures/<name>_*.jpg`.
pub fn load_textures(assets: &AssetServer, name: &str) -> [Handle<Image>; 3] {
    [("color", true), ("normal", false), ("arm", false)].map(|(kind, srgb)| {
        assets
            .load_builder()
            .with_settings(move |s: &mut ImageLoaderSettings| {
                s.is_srgb = srgb;
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    anisotropy_clamp: 4,
                    ..ImageSamplerDescriptor::linear()
                });
            })
            .load(format!("textures/{name}_{kind}.jpg"))
    })
}

pub fn textured(
    color: Handle<Image>,
    normal: Handle<Image>,
    arm: Handle<Image>,
) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(color),
        normal_map_texture: Some(normal),
        metallic_roughness_texture: Some(arm),
        perceptual_roughness: 1.0,
        metallic: 1.0,
        ..default()
    }
}

/// Bereitet Texturen und Netze vor. Erst aufrufen, wenn alle Dateien da sind.
pub fn prepare(
    files: &CockpitFiles,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    gltfs: &Assets<Gltf>,
    gltf_nodes: &Assets<GltfNode>,
    gltf_meshes: &Assets<GltfMesh>,
    materials: &mut Assets<TrailMaterial>,
) -> Option<CockpitModel> {
    for texture in &files.textures {
        if !mips::generate(&mut *images.get_mut(texture)?) {
            return None;
        }
    }
    let gltf = gltfs.get(&files.model)?;
    let mut part = |name: &str| -> Option<Part> {
        let node = gltf_nodes.get(gltf.named_nodes.get(name)?)?;
        let mesh = gltf_meshes.get(node.mesh.as_ref()?)?.primitives.first()?;
        meshes.get_mut(&mesh.mesh)?.generate_tangents().ok()?;
        Some((mesh.mesh.clone(), node.transform.translation))
    };
    let [color, normal, arm] = files.textures.clone();
    Some(CockpitModel {
        front: part("front")?,
        frame: part("frame")?,
        lowers: part("lowers")?,
        wheel: part("wheel")?,
        arms: [part("arm_l")?, part("arm_r")?],
        material: materials.add(trail_material(textured(color, normal, arm))),
    })
}

fn spawn_cockpit(mut commands: Commands, model: Res<CockpitModel>, rider_model: Res<RiderModel>) {
    let visible = |part: &Part| {
        (
            Mesh3d(part.0.clone()),
            MeshMaterial3d(model.material.clone()),
            Transform::from_translation(part.1),
        )
    };
    let group = || (Transform::default(), Visibility::default());
    commands.spawn((Cockpit, group())).with_children(|bike| {
        rider::spawn(bike, &rider_model, &model.wheel.0, &model.material);
        bike.spawn(visible(&model.frame))
            .insert(front_transform(0.0));
        bike.spawn((FrontAssembly, group())).with_children(|front| {
            front.spawn(visible(&model.front));
            for (part, side) in model.arms.iter().zip([-1.0, 1.0]) {
                front.spawn((Forearm(side), visible(part)));
            }
            front.spawn((Sprung, group())).with_children(|sprung| {
                sprung.spawn(visible(&model.lowers));
                sprung.spawn((FrontWheel, visible(&model.wheel)));
            });
        });
    });
}

pub fn front_transform(steer_angle: f32) -> Transform {
    Transform::from_translation(HEAD).with_rotation(
        Quat::from_rotation_x(HEAD_ANGLE_DEG.to_radians()) * Quat::from_rotation_y(-steer_angle),
    )
}

type Moving<T> = (With<T>, Without<Camera3d>);

#[allow(clippy::type_complexity)]
fn update_cockpit(
    posture: Res<Posture>,
    time: Res<Time>,
    view: Res<BikeView>,
    sim: Res<SimState>,
    mut parts: ParamSet<(
        Query<&mut Transform, Moving<Cockpit>>,
        Query<&mut Transform, Moving<FrontAssembly>>,
        Query<&mut Transform, Moving<Sprung>>,
        Query<&mut Transform, Moving<FrontWheel>>,
        Query<(&mut Transform, &Forearm), Without<Camera3d>>,
    )>,
) {
    let spec = sim.0.spec();
    let crouch = view.state.crouch;
    // Ursprung des Modells: Boden im Stand. Beim Tiefgehen sinkt nur der Fahrer.
    let below = spec.body.com_height - crouch;
    for mut t in &mut parts.p0() {
        t.rotation = view.body.rotation;
        t.translation = view.body.translation - view.body.rotation * Vec3::Y * below;
    }
    let front = front_transform(view.state.steer_angle);
    for mut t in &mut parts.p1() {
        *t = front;
    }
    for mut t in &mut parts.p2() {
        t.translation.y = view.state.compression[0] - spec.suspension.sag;
    }
    for mut t in &mut parts.p3() {
        t.rotate_x(-view.state.speed * time.delta_secs() / WHEEL_RADIUS);
    }
    let to_front = front.compute_affine().inverse();
    for (mut t, Forearm(side)) in &mut parts.p4() {
        if posture.shown {
            let wrist = front.transform_point(t.translation);
            let aim = to_front.transform_point3(posture.elbow(*side, wrist)) - t.translation;
            t.rotation = Quat::from_rotation_arc(Vec3::Z, aim.normalize_or(Vec3::Z));
            t.scale.z = rider::FOREARM / SLEEVE_LENGTH;
            continue;
        }
        let elbow = Vec3::new(
            side * (ELBOW.x + ELBOW_SPREAD * crouch),
            ELBOW.y - ELBOW_DROP * crouch,
            ELBOW.z,
        );
        let aim = to_front.transform_point3(elbow) - t.translation;
        t.rotation = Quat::from_rotation_arc(Vec3::Z, aim.normalize_or(Vec3::Z));
        t.scale.z = SLEEVE;
    }
}
