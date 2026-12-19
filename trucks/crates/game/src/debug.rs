//! Entwicklerwerkzeuge (nur mit Feature `dev`): FPS-Anzeige und Collider-Gizmos (F1).

use bevy::dev_tools::fps_overlay::FpsOverlayPlugin;
use bevy::prelude::*;
use sim::Shape;

use crate::sim_bridge::SimState;

pub struct DebugPlugin;

impl Plugin for DebugPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FpsOverlayPlugin::default())
            .insert_resource(ShowColliders(false))
            .add_systems(Update, (toggle_colliders, draw_colliders));
    }
}

#[derive(Resource)]
struct ShowColliders(bool);

fn toggle_colliders(keys: Res<ButtonInput<KeyCode>>, mut show: ResMut<ShowColliders>) {
    if keys.just_pressed(KeyCode::F1) {
        show.0 = !show.0;
    }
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
