//! Verbindung zwischen Bevy und der Simulation.
//!
//! `FixedUpdate` (60 Hz) ruft `Sim::step` auf. Danach wird die Lage des Bikes zwischen dem
//! vorletzten und dem letzten Zustand interpoliert, damit das Bild unabhängig von der
//! Bildrate flüssig bleibt.

use bevy::platform::time::Instant;
use bevy::prelude::*;
use sim::{BikeState, ControlInput, Pose, Sim};

use crate::title;

pub struct SimBridgePlugin;

impl Plugin for SimBridgePlugin {
    fn build(&self, app: &mut App) {
        let sim = Sim::default();
        let snapshot = Snapshot::of(&sim);
        app.insert_resource(SimState(sim))
            .insert_resource(PlayerInput::default())
            .insert_resource(JumpTo::default())
            .insert_resource(SimCost::default())
            .insert_resource(BikeView::default())
            .insert_resource(Snapshots {
                previous: snapshot,
                current: snapshot,
            })
            .add_systems(FixedUpdate, step_sim.run_if(not(title::is_open)))
            .add_systems(
                RunFixedMainLoop,
                interpolate.in_set(RunFixedMainLoopSystems::AfterFixedMainLoop),
            );
    }
}

/// Weiter bewegt sich das Bike in einem Takt nie. Darüber war es ein Neustart.
const TELEPORT: f32 = 2.0;
/// So viele Sekunden nach der Ziellinie geht es zurück an den Start.
const CELEBRATE: f32 = 12.0;
/// Strecken ohne Ziel (Testhang) springen so weit vor dem Ende zurück, in Metern.
const NO_FINISH: f32 = 14.0;

/// Die laufende Simulation.
#[derive(Resource)]
pub struct SimState(pub Sim);

/// Eingabe des Spielers für den nächsten Simulationsschritt.
#[derive(Resource, Default)]
pub struct PlayerInput(pub ControlInput);

/// Springt vor dem nächsten Schritt zu diesem Checkpoint, mit dem Tempo in m/s.
#[derive(Resource, Default)]
pub struct JumpTo(pub Option<(usize, f32)>);

/// Geglättete Rechenzeit eines Simulationsschritts in Millisekunden.
#[derive(Resource, Default)]
pub struct SimCost(pub f32);

/// Interpolierter Zustand des Bikes für Kamera, Cockpit und HUD.
#[derive(Resource, Default)]
pub struct BikeView {
    /// Schwerpunkt mit voller Drehung.
    pub body: Transform,
    /// Zustand des letzten Takts, `speed`, `lean`, `steer_angle`, `crouch` und `compression`
    /// sind interpoliert.
    pub state: BikeState,
    /// Das Bike wurde gerade versetzt. Kamera nicht dorthin gleiten lassen.
    pub teleported: bool,
}

#[derive(Clone, Copy)]
pub struct Snapshot {
    pose: Pose,
    state: BikeState,
}

impl Snapshot {
    fn of(sim: &Sim) -> Self {
        Self {
            pose: sim.bike_pose(),
            state: *sim.state(),
        }
    }

    fn position(&self) -> Vec3 {
        Vec3::from_array(self.pose.translation)
    }
}

#[derive(Resource)]
pub struct Snapshots {
    previous: Snapshot,
    current: Snapshot,
}

fn step_sim(
    mut sim: ResMut<SimState>,
    mut input: ResMut<PlayerInput>,
    mut jump: ResMut<JumpTo>,
    mut snaps: ResMut<Snapshots>,
    mut view: ResMut<BikeView>,
    mut cost: ResMut<SimCost>,
) {
    let start = Instant::now();
    let sim = &mut sim.0;
    if let Some((checkpoint, speed)) = jump.0.take() {
        sim.go_to_checkpoint(checkpoint, speed);
    }
    sim.step(&input.0);
    cost.0 += (start.elapsed().as_secs_f32() * 1000.0 - cost.0) * 0.02;
    let over = sim.course().finish.is_none() && sim.progress().0 > sim.course().length - NO_FINISH;
    if over || sim.finished().is_some_and(|time| time > CELEBRATE) {
        sim.go_to_checkpoint(0, 0.0);
    }
    // Einmalige Befehle gelten nur für einen Schritt.
    input.0.reset = false;
    snaps.previous = snaps.current;
    snaps.current = Snapshot::of(sim);
    if snaps.previous.position().distance(snaps.current.position()) > TELEPORT {
        // Nicht zwischen alter und neuer Stelle interpolieren.
        snaps.previous = snaps.current;
        view.teleported = true;
    }
}

pub fn interpolate(time: Res<Time<Fixed>>, snaps: Res<Snapshots>, mut view: ResMut<BikeView>) {
    let t = time.overstep_fraction();
    let (a, b) = (&snaps.previous, &snaps.current);
    view.body = Transform {
        translation: a.position().lerp(b.position(), t),
        rotation: Quat::from_array(a.pose.rotation).slerp(Quat::from_array(b.pose.rotation), t),
        ..default()
    };
    let (a, b) = (&a.state, &b.state);
    view.state = BikeState {
        speed: a.speed.lerp(b.speed, t),
        lean: a.lean.lerp(b.lean, t),
        steer_angle: a.steer_angle.lerp(b.steer_angle, t),
        crouch: a.crouch.lerp(b.crouch, t),
        compression: [0, 1].map(|i| a.compression[i].lerp(b.compression[i], t)),
        ..*b
    };
}
