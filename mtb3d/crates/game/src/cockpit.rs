//! Sichtbarer Teil des Bikes in der Ego-Sicht: Lenker mit Händen, Rahmen, Gabel, Vorderrad, Arme.
//!
//! Die Netze und Texturen baut `tools/cockpit/bake_cockpit.py`. Alle teilen sich ein Material.
//! Der Lenker dreht mit der Lenkung, Tauchrohre und Rad federn, das Rad rollt, und die Unterarme
//! zeigen vom Handgelenk zum Ellbogen, der am Körper bleibt. Im Backflip lassen die Hände auf
//! Wunsch los (No-Hander).

use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::image::{ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use std::f32::consts::PI;

use crate::camera::EgoCamera;
use crate::look::{TrailMaterial, trail_material};
use crate::mips;
use crate::rider::{self, Posture, RiderModel};
use crate::sim_bridge::{self, BikeView, SimState};

pub struct CockpitPlugin;

impl Plugin for CockpitPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NoHander>()
            .add_systems(Startup, load)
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

/// No-Hander: rechtes Handgelenk und rechter Ellbogen bei ausgestrecktem Arm, wie [`ELBOW`]. So
/// weit vorn, dass beide Hände im Bild bleiben.
const FREE_WRIST: Vec3 = Vec3::new(0.56, 1.38, -0.48);
const FREE_ELBOW: Vec3 = Vec3::new(0.40, 1.14, -0.06);
/// So hoch hebt die Hand zusätzlich ab, damit sie nicht durch Griff und Hebel streift.
const LIFT: f32 = 0.08;
/// So schnell lassen die Hände los und greifen wieder zu, in 1/s.
const LET_GO_RATE: f32 = 7.0;
/// Bisherige Drehung im Backflip, in Radiant: Ab hier greifen die Hände auf jeden Fall zu, und
/// dann sind sie wieder am Lenker. So landet niemand freihändig.
const GRAB: [f32; 2] = [4.6, 5.7];
/// Ab diesem Anteil ist die Hand offen.
const OPEN_FROM: f32 = 0.2;
/// Richtung des rechten Unterarms, für die die Hand am Griff modelliert ist (`bake_cockpit.py`).
const FOREARM_AT_GRIP: Vec3 = Vec3::new(0.38, 0.27, 0.88);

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
    /// Faust am Griff, links und rechts.
    hands: [Part; 2],
    open_hands: [Handle<Mesh>; 2],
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

/// Unterarm, Ursprung im Handgelenk.
#[derive(Component)]
pub struct Forearm {
    /// −1 für links und 1 für rechts.
    side: f32,
    /// Handgelenk am Griff, im Lenkerkopf.
    wrist: Vec3,
}

/// Hand, Ursprung im Handgelenk.
#[derive(Component)]
struct Hand {
    side: f32,
    wrist: Vec3,
    fist: Handle<Mesh>,
    open: Handle<Mesh>,
}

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
        hands: [part("hand_l")?, part("hand_r")?],
        open_hands: [part("open_l")?.0, part("open_r")?.0],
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
            for (i, side) in [-1.0, 1.0].into_iter().enumerate() {
                let (arm, hand) = (&model.arms[i], &model.hands[i]);
                front.spawn((Forearm { side, wrist: arm.1 }, visible(arm)));
                let grip = Hand {
                    side,
                    wrist: hand.1,
                    fist: hand.0.clone(),
                    open: model.open_hands[i].clone(),
                };
                front.spawn((grip, visible(hand)));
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

/// No-Hander im Backflip. Nur Darstellung, `sim` weiß davon nichts.
#[derive(Resource, Default)]
pub struct NoHander {
    /// Taste gehalten, siehe `input.rs`.
    pub wanted: bool,
    /// Im laufenden oder letzten Flug waren die Hände in einem Backflip ganz vom Lenker.
    pub done: bool,
    /// Seit der letzten Landung gab es noch keinen Backflip.
    fresh: bool,
    /// 0 = am Griff, 1 = Arm ausgestreckt.
    out: f32,
}

impl NoHander {
    /// Rückt die Hände weiter und liefert, wie weit sie weg sind (0 bis 1, weich).
    fn advance(&mut self, turned: Option<f32>, grounded: bool, dt: f32) -> f32 {
        if turned.is_some() && std::mem::take(&mut self.fresh) {
            self.done = false;
        }
        self.fresh |= grounded;
        let limit = turned.map_or(0.0, |t| {
            1.0 - ((t - GRAB[0]) / (GRAB[1] - GRAB[0])).clamp(0.0, 1.0)
        });
        let step = LET_GO_RATE * dt;
        self.out = if self.wanted && turned.is_some() {
            (self.out + step).min(limit)
        } else {
            (self.out - step).max(0.0)
        };
        self.done |= self.out > 0.9;
        self.out * self.out * (3.0 - 2.0 * self.out)
    }
}

/// Um so viel ist das Bike weiter nach vorn gekippt als der Fahrer, in Radiant.
fn nose_down(bike: Quat, camera: Quat, gaze_deg: f32) -> f32 {
    let body = camera * Quat::from_rotation_x(-gaze_deg.to_radians());
    let (pitch, _, _) = (bike.inverse() * body).to_euler(EulerRot::XYZ);
    pitch.clamp(0.0, 0.8)
}

/// Handgelenk und Ellbogen am Bike, wenn die Hand zum Anteil `free` vom Griff gelöst ist. Kippt
/// das Bike um `nose_down` nach vorn, bleiben die Ellbogen beim Fahrer. Sonst höben sie sich nach
/// großen Sprüngen mitsamt den Ärmelenden ins Bild.
fn reach(side: f32, wrist: Vec3, crouch: f32, free: f32, nose_down: f32) -> (Vec3, Vec3) {
    let mirror = Vec3::new(side, 1.0, 1.0);
    let sunk = Vec3::Y * crouch;
    let elbow = Vec3::new(
        ELBOW.x + ELBOW_SPREAD * crouch,
        ELBOW.y - ELBOW_DROP * crouch,
        ELBOW.z,
    ) * mirror;
    let elbow = wrist + Quat::from_rotation_x(nose_down) * (elbow - wrist);
    (
        wrist.lerp(FREE_WRIST * mirror - sunk, free) + Vec3::Y * LIFT * (PI * free).sin(),
        elbow.lerp((FREE_ELBOW - sunk) * mirror, free),
    )
}

type Moving<T> = (With<T>, Without<Camera3d>);

#[allow(clippy::type_complexity)]
fn update_cockpit(
    posture: Res<Posture>,
    time: Res<Time>,
    view: Res<BikeView>,
    sim: Res<SimState>,
    (settings, cameras): (Res<EgoCamera>, Query<&Transform, With<Camera3d>>),
    mut hands: ResMut<NoHander>,
    mut parts: ParamSet<(
        Query<&mut Transform, Moving<Cockpit>>,
        Query<&mut Transform, Moving<FrontAssembly>>,
        Query<&mut Transform, Moving<Sprung>>,
        Query<&mut Transform, Moving<FrontWheel>>,
        Query<(&mut Transform, &Forearm), Without<Camera3d>>,
        Query<(&mut Transform, &mut Mesh3d, &Hand), Without<Camera3d>>,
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
    let free = hands.advance(view.state.flip, view.state.grounded, time.delta_secs());
    let to_front = front.compute_affine().inverse();
    let nose = cameras.iter().next().map_or(0.0, |camera| {
        nose_down(view.body.rotation, camera.rotation, settings.pitch_deg)
    });
    for (mut t, mut mesh, hand) in &mut parts.p5() {
        let at_grip = front.transform_point(hand.wrist);
        let (wrist, elbow) = reach(hand.side, at_grip, crouch, free, nose);
        t.translation = to_front.transform_point3(wrist);
        // Die Hand folgt dem Unterarm, sobald sie den Griff loslässt.
        let grip_arm = FOREARM_AT_GRIP * Vec3::new(hand.side, 1.0, 1.0);
        let turn = Quat::from_rotation_arc(grip_arm.normalize(), (elbow - wrist).normalize());
        let turn = front.rotation.inverse() * turn * front.rotation;
        t.rotation = Quat::IDENTITY.slerp(turn, free);
        let shape = if free > OPEN_FROM {
            &hand.open
        } else {
            &hand.fist
        };
        if mesh.0 != *shape {
            mesh.0 = shape.clone();
        }
    }
    for (mut t, Forearm { side, wrist }) in &mut parts.p4() {
        let at_grip = front.transform_point(*wrist);
        if posture.shown {
            t.translation = *wrist;
            let aim = to_front.transform_point3(posture.elbow(*side, at_grip)) - t.translation;
            t.rotation = Quat::from_rotation_arc(Vec3::Z, aim.normalize_or(Vec3::Z));
            t.scale.z = rider::FOREARM / SLEEVE_LENGTH;
            continue;
        }
        let (wrist, elbow) = reach(*side, at_grip, crouch, free, nose);
        t.translation = to_front.transform_point3(wrist);
        let aim = to_front.transform_point3(elbow) - t.translation;
        t.rotation = Quat::from_rotation_arc(Vec3::Z, aim.normalize_or(Vec3::Z));
        t.scale.z = SLEEVE;
    }
}
