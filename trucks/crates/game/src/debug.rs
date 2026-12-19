//! Entwicklerwerkzeuge (nur mit Feature `dev`): FPS-Anzeige, Collider-Gizmos mit Toren und
//! Mittellinie (F1), Wechsel durch alle Strecken und den Testkurs (F4).

use bevy::dev_tools::fps_overlay::FpsOverlayPlugin;
use bevy::prelude::*;
use sim::Shape;

use crate::sim_bridge::{ActiveScene, PlayerPoses, SceneSource, SimState, load_scene};

pub struct DebugPlugin;

impl Plugin for DebugPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FpsOverlayPlugin::default())
            .insert_resource(ShowColliders(false))
            .add_systems(Update, (toggle_colliders, draw_colliders, switch_scene));
    }
}

#[derive(Resource)]
struct ShowColliders(bool);

fn toggle_colliders(keys: Res<ButtonInput<KeyCode>>, mut show: ResMut<ShowColliders>) {
    if keys.just_pressed(KeyCode::F1) {
        show.0 = !show.0;
    }
}

/// F4: schaltet reihum durch alle mitgelieferten Strecken und den Testkurs aus Phase 2.
fn switch_scene(
    keys: Res<ButtonInput<KeyCode>>,
    mut sim: ResMut<SimState>,
    mut poses: ResMut<PlayerPoses>,
    mut active: ResMut<ActiveScene>,
) {
    if !keys.just_pressed(KeyCode::F4) {
        return;
    }
    let ids: Vec<&str> = sim::track::BUILTIN.iter().map(|(id, _)| *id).collect();
    let next = match &active.source {
        SceneSource::TestCourse => ids.first().copied(),
        SceneSource::Track(desc) => ids
            .iter()
            .position(|id| *id == desc.id)
            .and_then(|i| ids.get(i + 1).copied()),
    };
    let source = match next.and_then(sim::track::builtin) {
        Some(desc) => SceneSource::Track(desc),
        None => SceneSource::TestCourse,
    };
    load_scene(source, &mut sim, &mut poses, &mut active);
}

/// Zeichnet die Collider und Rad-Strahlen so, wie die Simulation sie sieht (ohne Interpolation).
fn draw_colliders(show: Res<ShowColliders>, sim: Res<SimState>, mut gizmos: Gizmos) {
    if !show.0 {
        return;
    }
    let cube = |pose: &sim::Pose, half: [f32; 3]| Transform {
        translation: Vec3::from_array(pose.translation),
        rotation: Quat::from_array(pose.rotation),
        scale: Vec3::from_array(half) * 2.0,
    };
    for body in sim.0.statics() {
        let Shape::Cuboid { half_extents } = body.shape else {
            continue;
        };
        gizmos.cube(cube(&body.pose, half_extents), Color::srgb(0.2, 0.8, 1.0));
    }

    if let Some(track) = sim.0.track() {
        // Mittellinie, Kontroll-Tore (Tor 0 = Start/Ziel) und Respawn-Punkte.
        let lift = Vec3::Y * 0.3;
        let line = &track.centerline;
        let n = line.samples.len();
        for i in 0..n {
            let a = &line.samples[i];
            let b = &line.samples[(i + 1) % n];
            gizmos.line(
                Vec3::new(a.pos[0], a.height, a.pos[1]) + lift,
                Vec3::new(b.pos[0], b.height, b.pos[1]) + lift,
                Color::srgb(1.0, 1.0, 1.0),
            );
        }
        for (k, gate) in track.gates.iter().enumerate() {
            let color = if k == 0 {
                Color::srgb(1.0, 0.2, 0.2)
            } else {
                Color::srgb(0.2, 0.9, 1.0)
            };
            let (l, r) = (Vec3::from_array(gate.left), Vec3::from_array(gate.right));
            gizmos.line(l + lift, r + lift, color);
            gizmos.line(l, l + Vec3::Y * 3.0, color);
            gizmos.line(r, r + Vec3::Y * 3.0, color);
        }
        for spot in &track.respawns {
            let p = Vec3::from_array(spot.position) + lift;
            let dir = Quat::from_rotation_y(spot.yaw) * Vec3::NEG_Z;
            gizmos.arrow(p, p + dir * 2.5, Color::srgb(1.0, 0.8, 0.2));
        }
    }

    let pose = sim.0.vehicle_pose();
    let params = sim.0.vehicle_params();
    gizmos.cube(
        cube(&pose, params.chassis.half_extents),
        Color::srgb(0.2, 1.0, 0.3),
    );
    let chassis = Transform::from_translation(Vec3::from_array(pose.translation))
        .with_rotation(Quat::from_array(pose.rotation));
    let state = sim.0.vehicle_state();
    for (attach, wheel) in params.wheel_attach_points().iter().zip(&state.wheels) {
        let from = chassis.transform_point(Vec3::from_array(*attach));
        if wheel.grounded {
            let contact = Vec3::from_array(wheel.contact_point);
            gizmos.line(from, contact, Color::srgb(1.0, 0.9, 0.2));
            // Radlast als senkrechter Balken (1 m je 10 kN).
            gizmos.line(
                contact,
                contact + Vec3::Y * wheel.load / 10_000.0,
                Color::srgb(1.0, 0.3, 0.2),
            );
        } else {
            let down = chassis.rotation * Vec3::NEG_Y;
            let len = params.suspension.rest_length + params.suspension.wheel_radius;
            gizmos.line(from, from + down * len, Color::srgb(0.6, 0.6, 0.6));
        }
    }
}
