//! Erzeugt die sichtbare Szene aus den statischen Körpern der Simulation.
//!
//! Farben aus GDD, Abschnitt 10.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use sim::{BodyRole, Shape, SurfaceKind};

use crate::sim_bridge::{SimState, pose_to_transform};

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
    pub const EARTH: Color = Color::srgb_u8(0xB9, 0x8B, 0x5E);
    pub const ROCK: Color = Color::srgb_u8(0x8E, 0x85, 0x80);
    pub const MUD: Color = Color::srgb_u8(0x5A, 0x42, 0x33);
    pub const CONCRETE: Color = Color::srgb_u8(0xC9, 0xC9, 0xC4);
    pub const VEGETATION: Color = Color::srgb_u8(0x7D, 0x8F, 0x4E);
    pub const SHADOW: Color = Color::srgb_u8(0x4B, 0x4A, 0x5C);
    pub const TRUCK_RED: Color = Color::srgb_u8(0xE8, 0x48, 0x3B);
    pub const TIRE: Color = Color::srgb_u8(0x2A, 0x29, 0x30);
    pub const NITRO: Color = Color::srgb_u8(0x2F, 0xD4, 0xE0);
    pub const AMBIENT: Color = Color::srgb(0.75, 0.8, 1.0);
    pub const SUN: Color = Color::srgb(1.0, 0.95, 0.85);
}

fn surface_color(surface: SurfaceKind) -> Color {
    match surface {
        SurfaceKind::Gravel => palette::GRAVEL,
        SurfaceKind::Asphalt => palette::CONCRETE,
        SurfaceKind::Mud => palette::MUD,
        SurfaceKind::Grass => palette::VEGETATION,
    }
}

fn spawn_scene(
    mut commands: Commands,
    sim: Res<SimState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for body in sim.0.statics() {
        let Shape::Cuboid { half_extents } = body.shape else {
            continue;
        };
        let size = Vec3::from_array(half_extents) * 2.0;
        let color = match (body.role, body.surface) {
            (BodyRole::Ground, s) | (BodyRole::Surface, s) => surface_color(s),
            (BodyRole::Ramp, SurfaceKind::Gravel) => palette::EARTH,
            (BodyRole::Ramp, s) => surface_color(s),
            (BodyRole::Obstacle | BodyRole::Wall, _) => palette::ROCK,
            (BodyRole::Tires, _) => palette::TIRE,
        };
        commands.spawn((
            Name::new(format!("{:?}", body.role)),
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: color,
                perceptual_roughness: 0.9,
                ..default()
            })),
            pose_to_transform(&body.pose),
        ));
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

/// Raster im 10-m-Abstand zur Orientierung im Testkurs.
fn draw_orientation_grid(mut gizmos: Gizmos) {
    gizmos.grid(
        Isometry3d::new(Vec3::new(0.0, 0.03, 0.0), Quat::from_rotation_x(-FRAC_PI_2)),
        UVec2::splat(60),
        Vec2::splat(10.0),
        palette::ROCK.with_alpha(0.25),
    );
}
