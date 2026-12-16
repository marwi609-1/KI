//! Entwicklerwerkzeuge (nur mit Feature `dev`): FPS-Anzeige und Collider-Gizmos (F1).

use bevy::dev_tools::fps_overlay::FpsOverlayPlugin;
use bevy::prelude::*;
use sim::{BodyRole, Shape};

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

/// Zeichnet die Collider so, wie die Simulation sie sieht (ohne Interpolation).
fn draw_colliders(show: Res<ShowColliders>, sim: Res<SimState>, mut gizmos: Gizmos) {
    if !show.0 {
        return;
    }
    for body in sim.0.bodies() {
        let Shape::Cuboid { half_extents } = body.shape;
        let color = match body.role {
            BodyRole::Player => Color::srgb(0.2, 1.0, 0.3),
            _ => Color::srgb(0.2, 0.8, 1.0),
        };
        let transform = Transform {
            translation: Vec3::from_array(body.pose.translation),
            rotation: Quat::from_array(body.pose.rotation),
            scale: Vec3::from_array(half_extents) * 2.0,
        };
        gizmos.cube(transform, color);
    }
}
