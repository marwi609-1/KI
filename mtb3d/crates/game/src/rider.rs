//! Fahrer und Heck des Bikes. Beides sieht man nur von außen, in der Seitenansicht am Ziel.
//!
//! Die Netze baut `tools/rider/bake_rider.py`. Vorderteil, Hände und Unterarme gehören zu
//! `cockpit.rs`. Hier entsteht die Haltung: Arme und Beine beugen sich zwischen festen Punkten,
//! der innere Fuß löst sich im Drift vom Pedal und setzt am Ende auf.

use bevy::gltf::{Gltf, GltfMesh, GltfNode};
use bevy::prelude::*;

use crate::camera::{self, SideView};
use crate::cockpit::{self, Cockpit, WHEEL_RADIUS};
use crate::look::{TrailMaterial, trail_material};
use crate::mips;
use crate::sim_bridge::BikeView;

pub struct RiderPlugin;

impl Plugin for RiderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Posture>()
            .add_systems(Startup, load)
            .add_systems(
                RunFixedMainLoop,
                (sit, place)
                    .chain()
                    .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop)
                    .after(camera::follow),
            );
    }
}

// Maße wie in `bake_rider.py`, in Metern. Ursprung ist der Boden unter der Bikemitte.
const HIP: Vec3 = Vec3::new(0.0, 1.06, 0.44);
/// Vom Becken aus, rechte Seite.
const SHOULDER: Vec3 = Vec3::new(0.19, 0.335, -0.405);
const LEG: Vec3 = Vec3::new(0.085, -0.02, -0.01);
const NECK: Vec3 = Vec3::new(0.0, 0.43, -0.45);
const UPPER_ARM: f32 = 0.31;
pub const FOREARM: f32 = 0.30;
const THIGH: f32 = 0.43;
const SHIN: f32 = 0.42;
/// Knöchel über der Sohle.
const ANKLE: f32 = 0.096;
const REAR_AXLE: Vec3 = Vec3::new(0.0, 0.37, 0.55);

/// Dateien, auf die der Ladebildschirm wartet.
#[derive(Resource)]
pub struct RiderFiles {
    model: Handle<Gltf>,
    textures: [Handle<Image>; 3],
}

impl RiderFiles {
    pub fn handles(&self) -> impl Iterator<Item = UntypedHandle> {
        self.textures
            .iter()
            .map(|h| h.clone().untyped())
            .chain([self.model.clone().untyped()])
    }
}

/// Netze in der Reihenfolge von [`PARTS`] und das Material der Kleidung.
#[derive(Resource)]
pub struct RiderModel {
    parts: [Handle<Mesh>; PARTS.len()],
    material: Handle<TrailMaterial>,
}

const PARTS: [&str; 7] = [
    "rear",
    "torso",
    "head",
    "upper_arm",
    "thigh",
    "shin",
    "shoe",
];

/// Alles, was nur von außen zu sehen ist.
#[derive(Component)]
struct Outside;

/// Ein Teil, das der Haltung folgt. Der Wert ist −1 für links und 1 für rechts.
#[derive(Component, Clone, Copy)]
enum Part {
    RearWheel,
    Torso,
    Head,
    UpperArm(f32),
    Thigh(f32),
    Shin(f32),
    Shoe(f32),
}

/// Haltung des Fahrers, relativ zum Bike.
#[derive(Resource, Default)]
pub struct Posture {
    pub shown: bool,
    torso: Transform,
    head: Quat,
    /// Seite des Fußes, der sich löst, und wie weit er schon draußen ist (0..1).
    side: f32,
    out: f32,
    ankles: [Transform; 2],
    roll: f32,
}

impl Posture {
    fn shoulder(&self, side: f32) -> Vec3 {
        self.torso
            .transform_point(SHOULDER * Vec3::new(side, 1.0, 1.0))
    }

    /// Ellbogen zwischen Schulter und Handgelenk.
    pub fn elbow(&self, side: f32, wrist: Vec3) -> Vec3 {
        let out = Vec3::new(side, 0.25, 0.3);
        bend(self.shoulder(side), wrist, UPPER_ARM, FOREARM, out)
    }

    fn leg(&self, side: f32) -> [Vec3; 3] {
        let hip = self.torso.transform_point(LEG * Vec3::new(side, 1.0, 1.0));
        let ankle = self.ankles[usize::from(side > 0.0)].translation;
        // Das freie Bein ist fast gestreckt, sein Knie zeigt nach außen.
        let free = if side == self.side { self.out } else { 0.0 };
        let hint = Vec3::new(side * (0.35 + 0.5 * free), 0.2, -1.0);
        [hip, bend(hip, ankle, THIGH, SHIN, hint), ankle]
    }
}

/// Mittleres Gelenk zwischen zwei Punkten, gebeugt zur Seite `hint`.
fn bend(a: Vec3, b: Vec3, first: f32, second: f32, hint: Vec3) -> Vec3 {
    let along = (b - a).normalize_or(Vec3::NEG_Y);
    let d = a.distance(b).clamp(0.05, (first + second) * 0.999);
    let x = (first * first - second * second + d * d) / (2.0 * d);
    let side = (hint - along * hint.dot(along)).normalize_or(Vec3::Y);
    a + along * x + side * (first * first - x * x).max(0.0).sqrt()
}

/// Lage eines Glieds: +Z zeigt von `from` nach `to`, +Y möglichst nach `front`.
fn limb(from: Vec3, to: Vec3, front: Vec3) -> Transform {
    let z = (to - from).normalize_or(Vec3::Z);
    let y = (front - z * front.dot(z)).normalize_or(z.any_orthonormal_vector());
    Transform::from_translation(from).with_rotation(Quat::from_mat3(&Mat3::from_cols(
        y.cross(z),
        y,
        z,
    )))
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    commands.insert_resource(RiderFiles {
        model: assets.load("models/rider.glb"),
        textures: cockpit::load_textures(&assets, "rider"),
    });
}

/// Bereitet Texturen und Netze vor. Erst aufrufen, wenn alle Dateien da sind.
pub fn prepare(
    files: &RiderFiles,
    images: &mut Assets<Image>,
    meshes: &mut Assets<Mesh>,
    gltfs: &Assets<Gltf>,
    gltf_nodes: &Assets<GltfNode>,
    gltf_meshes: &Assets<GltfMesh>,
    materials: &mut Assets<TrailMaterial>,
) -> Option<RiderModel> {
    for texture in &files.textures {
        if !mips::generate(&mut *images.get_mut(texture)?) {
            return None;
        }
    }
    let gltf = gltfs.get(&files.model)?;
    let mut part = |name: &str| -> Option<Handle<Mesh>> {
        let node = gltf_nodes.get(gltf.named_nodes.get(name)?)?;
        let mesh = gltf_meshes.get(node.mesh.as_ref()?)?.primitives.first()?;
        meshes.get_mut(&mesh.mesh)?.generate_tangents().ok()?;
        Some(mesh.mesh.clone())
    };
    let mut parts = Vec::new();
    for name in PARTS {
        parts.push(part(name)?);
    }
    let [color, normal, arm] = files.textures.clone();
    Some(RiderModel {
        parts: parts.try_into().ok()?,
        material: materials.add(trail_material(cockpit::textured(color, normal, arm))),
    })
}

/// Hängt Heck und Fahrer an das Bike. `wheel` und `metal` sind Rad und Material des Vorderteils.
pub fn spawn(
    bike: &mut ChildSpawnerCommands,
    model: &RiderModel,
    wheel: &Handle<Mesh>,
    metal: &Handle<TrailMaterial>,
) {
    let [rear, torso, head, upper_arm, thigh, shin, shoe] = &model.parts;
    bike.spawn((Outside, Transform::default(), Visibility::Hidden))
        .with_children(|all| {
            let metal = MeshMaterial3d(metal.clone());
            let cloth = MeshMaterial3d(model.material.clone());
            all.spawn((Mesh3d(rear.clone()), metal.clone()));
            all.spawn((Part::RearWheel, Mesh3d(wheel.clone()), metal));
            all.spawn((Part::Torso, Mesh3d(torso.clone()), cloth.clone()));
            all.spawn((Part::Head, Mesh3d(head.clone()), cloth.clone()));
            for side in [-1.0, 1.0] {
                for (part, mesh) in [
                    (Part::UpperArm(side), upper_arm),
                    (Part::Thigh(side), thigh),
                    (Part::Shin(side), shin),
                    (Part::Shoe(side), shoe),
                ] {
                    all.spawn((part, Mesh3d(mesh.clone()), cloth.clone()));
                }
            }
        });
}

/// Berechnet die Haltung aus dem Verlauf des Drifts.
pub fn sit(
    time: Res<Time>,
    view: Res<BikeView>,
    side_view: Res<SideView>,
    cameras: Query<&Transform, With<Camera3d>>,
    mut posture: ResMut<Posture>,
) {
    let p = &mut *posture;
    let was_shown = std::mem::replace(&mut p.shown, side_view.shows_rider);
    let Some(drift) = view.state.drift.filter(|_| p.shown) else {
        return;
    };
    let dt = time.delta_secs();
    if !was_shown {
        *p = Posture {
            shown: true,
            ..default()
        };
    }
    let into_bike = view.body.rotation.inverse();
    let ease = |from: f32, to: f32, x: f32| {
        let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let stopped = drift.stopped.map_or(0.0, |t| ease(0.0, 0.7, t));
    p.side = drift.side;
    p.out = ease(0.1, 0.6, drift.time);

    // Der Körper bleibt aufrechter als das Bike und dreht sich zur Fahrt. Im Stand rutscht er vor
    // den Sattel und richtet sich auf, sonst reicht das Bein nicht bis zum Boden.
    let up = into_bike * Vec3::Y;
    let lean = up.x.atan2(up.y);
    let sliding = Vec3::new(0.05 * p.side, -0.03, 0.0);
    let standing = Vec3::new(0.05 * p.side, -0.155, -0.29);
    let shift = sliding.lerp(standing, stopped) * p.out;
    p.torso = Transform::from_translation(HIP + shift).with_rotation(
        Quat::from_rotation_z(-lean * (0.35 + 0.35 * stopped))
            * Quat::from_rotation_y(p.side * 0.16 * p.out * (1.0 - stopped))
            * Quat::from_rotation_x(0.10 * p.out + 0.42 * stopped),
    );

    // Blick in die Fahrt, am Ende zur Kamera. Weiter als bis zur Schulter dreht sich kein Kopf.
    let neck = view.body.translation;
    let camera = cameras.iter().next().map_or(neck, |c| c.translation);
    let target = Vec3::from_array(drift.travel).lerp((camera - neck).normalize_or_zero(), stopped);
    let local = into_bike * target;
    let yaw = (-local.x).atan2(-local.z).clamp(-1.15, 1.15) * p.out;
    let level = Quat::from_rotation_z(-lean * 0.9);
    let head = level * Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-0.06);
    p.head = if was_shown {
        p.head.slerp(head, 1.0 - (-7.0 * dt).exp())
    } else {
        level
    };

    // Füße: außen auf dem Pedal, innen knapp über dem Boden, im Stand darauf.
    for (ankle, side) in p.ankles.iter_mut().zip([-1.0f32, 1.0]) {
        let pedal = Transform::from_xyz(side * 0.14, 0.455, 0.07 - side * 0.165);
        *ankle = pedal;
        if side == drift.side {
            let lift = ANKLE + 0.10 * (1.0 - stopped);
            let (x, z) = (
                side * (0.40 - 0.12 * stopped),
                0.12 - 0.26 * (1.0 - stopped),
            );
            // Der Boden steht schief, vom geneigten Bike aus gesehen.
            let y = (lift - x * up.x - z * up.z) / up.y.max(0.3);
            let sole = Quat::from_rotation_arc(Vec3::Y, up)
                * Quat::from_rotation_y(-side * 0.3)
                * Quat::from_rotation_x(0.2 * (1.0 - stopped));
            let ground = Transform::from_xyz(x, y, z).with_rotation(sole);
            ankle.translation = pedal.translation.lerp(ground.translation, p.out)
                + Vec3::Y * 0.12 * (p.out * (1.0 - p.out) * 4.0);
            ankle.rotation = Quat::IDENTITY.slerp(ground.rotation, p.out);
        }
    }
    p.roll -= view.state.speed * dt / WHEEL_RADIUS;
}

fn place(
    posture: Res<Posture>,
    fronts: Query<&Transform, (With<cockpit::Forearm>, Without<Part>)>,
    mut outside: Query<&mut Visibility, With<Outside>>,
    mut parts: Query<(&Part, &mut Transform)>,
    view: Res<BikeView>,
    bike: Query<(), With<Cockpit>>,
) {
    for mut visibility in &mut outside {
        visibility.set_if_neq(if posture.shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    if !posture.shown || bike.is_empty() {
        return;
    }
    let front = cockpit::front_transform(view.state.steer_angle);
    // Handgelenke im Vorderteil, links und rechts.
    let mut wrists = [Vec3::ZERO; 2];
    for arm in &fronts {
        wrists[usize::from(arm.translation.x > 0.0)] = front.transform_point(arm.translation);
    }
    for (part, mut t) in &mut parts {
        *t = match *part {
            Part::RearWheel => Transform::from_translation(REAR_AXLE)
                .with_rotation(Quat::from_rotation_x(posture.roll)),
            Part::Torso => posture.torso,
            Part::Head => Transform::from_translation(posture.torso.transform_point(NECK))
                .with_rotation(posture.head),
            Part::UpperArm(side) => {
                let wrist = wrists[usize::from(side > 0.0)];
                limb(posture.shoulder(side), posture.elbow(side, wrist), Vec3::Y)
            }
            Part::Thigh(side) => {
                let [hip, knee, ankle] = posture.leg(side);
                limb(hip, knee, knee * 2.0 - hip - ankle)
            }
            Part::Shin(side) => {
                let [hip, knee, ankle] = posture.leg(side);
                limb(knee, ankle, knee * 2.0 - hip - ankle)
            }
            Part::Shoe(side) => posture.ankles[usize::from(side > 0.0)],
        };
    }
}
