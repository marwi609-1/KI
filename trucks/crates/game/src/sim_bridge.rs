//! Verbindung zwischen Bevy und der Simulation.
//!
//! - `FixedUpdate` (60 Hz) ruft `Sim::step` mit der aktuellen Spielereingabe auf.
//! - Danach werden die Transformationen dynamischer Körper zwischen dem vorletzten
//!   und dem letzten Simulationszustand interpoliert, damit die Darstellung
//!   unabhängig von der Bildrate flüssig bleibt.

use bevy::prelude::*;
use sim::track::TrackDesc;
use sim::{ControlInput, Pose, SceneDesc, Sim, VehicleParams, scenes};

/// Strecke, mit der das Spiel startet.
pub const START_TRACK: &str = "steinbruch";

pub struct SimBridgePlugin;

impl Plugin for SimBridgePlugin {
    fn build(&self, app: &mut App) {
        let source = sim::track::builtin(START_TRACK)
            .map(SceneSource::Track)
            .unwrap_or(SceneSource::TestCourse);
        let scene = source.build();
        let sim = Sim::new(&scene, VehicleParams::pickup());
        let pose = sim.vehicle_pose();
        app.insert_resource(SimState(sim))
            .insert_resource(ActiveScene {
                name: scene.name,
                source,
            })
            .insert_resource(PlayerInput::default())
            .insert_resource(EditorActive(false))
            .insert_resource(PlayerPoses {
                previous: pose,
                current: pose,
            })
            .add_systems(FixedUpdate, step_sim)
            .add_systems(
                RunFixedMainLoop,
                interpolate_player.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
            );
    }
}

/// Die laufende Simulation.
#[derive(Resource)]
pub struct SimState(pub Sim);

/// Ist der Strecken-Editor offen? Dann ruhen Spielereingabe und Verfolgerkamera.
#[derive(Resource)]
pub struct EditorActive(pub bool);

/// Woraus die aktuelle Szene entstanden ist.
#[derive(Clone, Debug, PartialEq)]
pub enum SceneSource {
    /// Spielstrecke aus Streckendaten.
    Track(TrackDesc),
    /// Prüfstand aus Phase 2 (nur im Entwicklermodus erreichbar).
    TestCourse,
}

impl SceneSource {
    pub fn build(&self) -> SceneDesc {
        match self {
            Self::Track(desc) => scenes::from_track(desc),
            Self::TestCourse => scenes::test_course(),
        }
    }
}

/// Die aktuell geladene Szene. Wird nur beim Szenenwechsel verändert, damit die Darstellung
/// über die Änderungserkennung von Bevy neu aufbauen kann.
#[derive(Resource)]
pub struct ActiveScene {
    pub name: String,
    // Ohne Feature `dev` wechselt noch nichts die Szene (Menü folgt in Phase 9).
    #[cfg_attr(not(feature = "dev"), allow(dead_code))]
    pub source: SceneSource,
}

/// Lädt eine neue Szene. Die Fahrzeugparameter (z. B. aus dem Tuning-Panel) bleiben erhalten.
#[cfg_attr(not(feature = "dev"), allow(dead_code))]
pub fn load_scene(
    source: SceneSource,
    sim: &mut SimState,
    poses: &mut PlayerPoses,
    active: &mut ActiveScene,
) {
    let scene = source.build();
    let params = sim.0.vehicle_params().clone();
    sim.0 = Sim::new(&scene, params);
    let pose = sim.0.vehicle_pose();
    poses.previous = pose;
    poses.current = pose;
    active.name = scene.name;
    active.source = source;
}

/// Eingabe des Spielers für den nächsten Simulationsschritt.
#[derive(Resource, Default)]
pub struct PlayerInput(pub ControlInput);

/// Lage des Spielerfahrzeugs im vorletzten und letzten Simulationsschritt.
#[derive(Resource)]
pub struct PlayerPoses {
    pub previous: Pose,
    pub current: Pose,
}

/// Markiert die Entität, deren Transformation aus der Spieler-Lage interpoliert wird.
#[derive(Component)]
pub struct PlayerVisual;

fn step_sim(
    mut sim: ResMut<SimState>,
    mut input: ResMut<PlayerInput>,
    mut poses: ResMut<PlayerPoses>,
) {
    let was_reset = input.0.reset;
    sim.0.step(&input.0);
    // Einmalige Befehle gelten nur für einen Schritt.
    input.0.reset = false;
    poses.previous = poses.current;
    poses.current = sim.0.vehicle_pose();
    if was_reset {
        // Nach einem Reset nicht zwischen alter und neuer Position interpolieren.
        poses.previous = poses.current;
    }
}

pub fn interpolate_player(
    time: Res<Time<Fixed>>,
    poses: Res<PlayerPoses>,
    mut query: Query<&mut Transform, With<PlayerVisual>>,
) {
    let t = time.overstep_fraction();
    for mut transform in &mut query {
        *transform = lerp_pose(&poses.previous, &poses.current, t);
    }
}

/// Wandelt eine Simulations-Lage in eine Bevy-Transformation.
pub fn pose_to_transform(pose: &Pose) -> Transform {
    Transform {
        translation: Vec3::from_array(pose.translation),
        rotation: Quat::from_array(pose.rotation),
        ..default()
    }
}

fn lerp_pose(a: &Pose, b: &Pose, t: f32) -> Transform {
    let a = pose_to_transform(a);
    let b = pose_to_transform(b);
    Transform {
        translation: a.translation.lerp(b.translation, t),
        rotation: a.rotation.slerp(b.rotation, t),
        ..default()
    }
}
