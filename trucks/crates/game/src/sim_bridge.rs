//! Verbindung zwischen Bevy und der Simulation.
//!
//! - `FixedUpdate` (60 Hz) ruft `Sim::step` mit der aktuellen Spielereingabe auf.
//! - Danach werden die Transformationen dynamischer Körper zwischen dem vorletzten
//!   und dem letzten Simulationszustand interpoliert, damit die Darstellung
//!   unabhängig von der Bildrate flüssig bleibt.

use bevy::prelude::*;
use sim::{BodyId, ControlInput, Pose, Sim};

pub struct SimBridgePlugin;

impl Plugin for SimBridgePlugin {
    fn build(&self, app: &mut App) {
        let sim = Sim::test_scene();
        let player = sim.player();
        let pose = sim.pose(player);
        app.insert_resource(SimState(sim))
            .insert_resource(PlayerInput::default())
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

/// Eingabe des Spielers für den nächsten Simulationsschritt.
#[derive(Resource, Default)]
pub struct PlayerInput(pub ControlInput);

/// Lage des Spielerkörpers im vorletzten und letzten Simulationsschritt.
#[derive(Resource)]
pub struct PlayerPoses {
    pub previous: Pose,
    pub current: Pose,
}

/// Verknüpft eine Entität mit einem Körper der Simulation.
#[derive(Component, Clone, Copy)]
pub struct SimBody(pub BodyId);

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
    poses.current = sim.0.pose(sim.0.player());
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
