//! Erzeugt die sichtbare Szene aus den Körpern der Simulation.
//!
//! Farben aus GDD, Abschnitt 10.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use sim::{BodyRole, Shape};

use crate::sim_bridge::{PlayerVisual, SimBody, SimState, pose_to_transform};

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(palette::SHADOW))
            .insert_resource(GlobalAmbientLight {
                color: palette::AMBIENT,
                brightness: 400.0,
                ..default()
            })
            .add_systems(Startup, spawn_scene)
            .add_systems(Update, draw_orientation_grid);
    }
}

/// Farbpalette laut GDD.
pub mod palette {
    use bevy::color::Color;

    pub const GRAVEL: Color = Color::srgb_u8(0xD9, 0xC3, 0xA0);
    pub const ROCK: Color = Color::srgb_u8(0x8E, 0x85, 0x80);
    pub const SHADOW: Color = Color::srgb_u8(0x4B, 0x4A, 0x5C);
    pub const TRUCK_RED: Color = Color::srgb_u8(0xE8, 0x48, 0x3B);
    pub const AMBIENT: Color = Color::srgb(0.75, 0.8, 1.0);
    pub const SUN: Color = Color::srgb(1.0, 0.95, 0.85);
}

fn spawn_scene(
    mut commands: Commands,
    sim: Res<SimState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for body in sim.0.bodies() {
        let Shape::Cuboid { half_extents } = body.shape;
        let size = Vec3::from_array(half_extents) * 2.0;
        let color = match body.role {
            BodyRole::Ground => palette::GRAVEL,
            BodyRole::Obstacle => palette::ROCK,
            BodyRole::Player => palette::TRUCK_RED,
        };
        let material = materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.9,
            ..default()
        });
        let mut entity = commands.spawn((
            Name::new(format!("{:?}", body.role)),
            SimBody(body.id),
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(material),
            pose_to_transform(&body.pose),
        ));
        if body.role == BodyRole::Player {
            entity.insert(PlayerVisual);
            // Kabine vorn (lokal −Z), damit die Fahrtrichtung von oben erkennbar ist.
            let cabin = materials.add(StandardMaterial {
                base_color: palette::SHADOW,
                perceptual_roughness: 0.6,
                ..default()
            });
            entity.with_child((
                Mesh3d(meshes.add(Cuboid::new(size.x * 0.8, 0.6, size.z * 0.3))),
                MeshMaterial3d(cabin),
                Transform::from_xyz(0.0, size.y * 0.5 + 0.3, -size.z * 0.2),
            ));
        }
    }

    // Sonne am frühen Nachmittag, schräg von Süd-West.
    commands.spawn((
        DirectionalLight {
            color: palette::SUN,
            illuminance: 9_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(0.6, -1.6, -0.8), Vec3::Y),
    ));
}

/// Raster im 10-m-Abstand, damit Bewegung in der leeren Testszene sichtbar ist (nur Phase 1).
fn draw_orientation_grid(mut gizmos: Gizmos) {
    gizmos.grid(
        Isometry3d::new(Vec3::new(0.0, 0.02, 0.0), Quat::from_rotation_x(-FRAC_PI_2)),
        UVec2::splat(20),
        Vec2::splat(10.0),
        palette::ROCK.with_alpha(0.35),
    );
}
