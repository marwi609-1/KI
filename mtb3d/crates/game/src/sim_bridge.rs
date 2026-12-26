//! Verbindung zwischen Bevy und der Simulation.
//!
//! `FixedUpdate` (60 Hz) ruft `Sim::step` auf. Danach wird die Lage des Bikes zwischen dem
//! vorletzten und dem letzten Zustand interpoliert, damit das Bild unabhängig von der
//! Bildrate flüssig bleibt.

use bevy::prelude::*;
use sim::{BikeState, ControlInput, Pose, Sim};

pub struct SimBridgePlugin;

impl Plugin for SimBridgePlugin {
    fn build(&self, app: &mut App) {
        let sim = Sim::new();
        let snapshot = Snapshot {
            pose: sim.bike_pose(),
            state: *sim.state(),
        };
        app.insert_resource(SimState(sim))
            .insert_resource(PlayerInput::default())
            .insert_resource(BikeView::default())
            .insert_resource(Snapshots {
                previous: snapshot,
                current: snapshot,
            })
            .add_systems(FixedUpdate, step_sim)
            .add_systems(
                RunFixedMainLoop,
                interpolate.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
            );
    }
}

/// Die laufende Simulation.
#[derive(Resource)]
pub struct SimState(pub Sim);

/// Eingabe des Spielers für den nächsten Simulationsschritt.
#[derive(Resource, Default)]
pub struct PlayerInput(pub ControlInput);

/// Interpolierter Zustand des Bikes für Kamera, Cockpit und HUD.
#[derive(Resource, Default)]
pub struct BikeView {
    /// Bodenpunkt zwischen den Rädern mit Kurs, ohne Schräglage.
    pub ground: Transform,
    pub speed: f32,
    /// Schräglage in Radiant, positiv = nach rechts.
    pub lean: f32,
    /// Lenkeinschlag in Radiant, positiv = nach rechts.
    pub steer_angle: f32,
}

#[derive(Clone, Copy)]
pub struct Snapshot {
    pose: Pose,
    state: BikeState,
}

#[derive(Resource)]
pub struct Snapshots {
    previous: Snapshot,
    current: Snapshot,
}

fn step_sim(
    mut sim: ResMut<SimState>,
    mut input: ResMut<PlayerInput>,
    mut snaps: ResMut<Snapshots>,
) {
    let was_reset = input.0.reset;
    sim.0.step(&input.0);
    // Einmalige Befehle gelten nur für einen Schritt.
    input.0.reset = false;
    snaps.previous = snaps.current;
    snaps.current = Snapshot {
        pose: sim.0.bike_pose(),
        state: *sim.0.state(),
    };
    if was_reset {
        // Nach einem Reset nicht zwischen alter und neuer Position interpolieren.
        snaps.previous = snaps.current;
    }
}

pub fn interpolate(time: Res<Time<Fixed>>, snaps: Res<Snapshots>, mut view: ResMut<BikeView>) {
    let t = time.overstep_fraction();
    let (a, b) = (&snaps.previous, &snaps.current);
    view.ground = Transform {
        translation: Vec3::from_array(a.pose.translation)
            .lerp(Vec3::from_array(b.pose.translation), t),
        rotation: Quat::from_array(a.pose.rotation).slerp(Quat::from_array(b.pose.rotation), t),
        ..default()
    };
    view.speed = a.state.speed.lerp(b.state.speed, t);
    view.lean = a.state.lean.lerp(b.state.lean, t);
    view.steer_angle = a.state.steer_angle.lerp(b.state.steer_angle, t);
}
