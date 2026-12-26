//! Sichtbarer Teil des Bikes in der Ego-Sicht: Lenker, Hände, Gabel, Vorderrad.
//! Grundkörper als Platzhalter, das Modell aus Blender folgt in Phase 3.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::look::{TrailMaterial, trail_material};
use crate::sim_bridge::{self, BikeView};

pub struct CockpitPlugin;

impl Plugin for CockpitPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_cockpit).add_systems(
            RunFixedMainLoop,
            update_cockpit
                .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop)
                .after(sim_bridge::interpolate),
        );
    }
}

/// Neigung der Lenkachse gegenüber der Senkrechten.
const HEAD_ANGLE_DEG: f32 = 25.0;

#[derive(Component)]
struct Cockpit;

/// Alles, was sich mit dem Lenker dreht.
#[derive(Component)]
struct FrontAssembly;

fn spawn_cockpit(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TrailMaterial>>,
) {
    let mut mat = |color: Color, rough: f32, metallic: f32| {
        materials.add(trail_material(StandardMaterial {
            base_color: color,
            perceptual_roughness: rough,
            metallic,
            ..default()
        }))
    };
    let black = mat(Color::srgb(0.03, 0.03, 0.035), 0.45, 0.0);
    let metal = mat(Color::srgb(0.55, 0.57, 0.6), 0.35, 0.9);
    let accent = mat(Color::srgb(0.85, 0.32, 0.08), 0.4, 0.0);
    let glove = mat(Color::srgb(0.12, 0.13, 0.16), 0.9, 0.0);
    let sleeve = mat(Color::srgb(0.1, 0.28, 0.42), 0.95, 0.0);
    let rubber = mat(Color::srgb(0.045, 0.042, 0.04), 0.95, 0.0);

    let along_x = Quat::from_rotation_z(FRAC_PI_2);
    let mut parts: Vec<(Mesh, Handle<TrailMaterial>, Transform)> = vec![
        // Lenkerstange und Vorbau.
        (
            Cylinder::new(0.016, 0.76).into(),
            black.clone(),
            Transform::from_xyz(0.0, 0.08, -0.05).with_rotation(along_x),
        ),
        (
            Cuboid::new(0.05, 0.045, 0.1).into(),
            metal.clone(),
            Transform::from_xyz(0.0, 0.075, -0.02),
        ),
        // Gabelkrone und Vorderrad.
        (
            Cuboid::new(0.2, 0.05, 0.07).into(),
            accent.clone(),
            Transform::from_xyz(0.0, -0.17, -0.02),
        ),
        (
            Torus {
                minor_radius: 0.032,
                major_radius: 0.338,
            }
            .into(),
            rubber,
            Transform::from_xyz(0.0, -0.64, 0.0).with_rotation(along_x),
        ),
    ];
    for side in [-1.0f32, 1.0] {
        parts.push((
            Cylinder::new(0.018, 0.5).into(),
            accent.clone(),
            Transform::from_xyz(side * 0.075, -0.41, 0.0),
        ));
        parts.push((
            Cylinder::new(0.021, 0.14).into(),
            metal.clone(),
            Transform::from_xyz(side * 0.31, 0.08, -0.05).with_rotation(along_x),
        ));
        parts.push((
            Capsule3d::new(0.042, 0.06).into(),
            glove.clone(),
            Transform::from_xyz(side * 0.31, 0.095, -0.05).with_rotation(along_x),
        ));
        // Unterarm von der Hand schräg nach hinten außen.
        let (hand, elbow) = (
            Vec3::new(side * 0.31, 0.11, -0.02),
            Vec3::new(side * 0.43, 0.2, 0.32),
        );
        parts.push((
            Capsule3d::new(0.04, hand.distance(elbow)).into(),
            sleeve.clone(),
            Transform::from_translation((hand + elbow) * 0.5)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, (elbow - hand).normalize())),
        ));
    }

    commands
        .spawn((Cockpit, Transform::default(), Visibility::default()))
        .with_children(|bike| {
            bike.spawn((FrontAssembly, front_transform(0.0), Visibility::default()))
                .with_children(|front| {
                    for (mesh, material, transform) in parts {
                        // Gleiche Vertex-Attribute wie die Bäume, damit beide denselben Shader nutzen.
                        let n = mesh.count_vertices();
                        let mesh = mesh
                            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; n]);
                        front.spawn((
                            Mesh3d(meshes.add(mesh)),
                            MeshMaterial3d(material),
                            transform,
                        ));
                    }
                });
        });
}

fn front_transform(steer_angle: f32) -> Transform {
    Transform::from_xyz(0.0, 0.95, -0.42).with_rotation(
        Quat::from_rotation_x(HEAD_ANGLE_DEG.to_radians()) * Quat::from_rotation_y(-steer_angle),
    )
}

fn update_cockpit(
    view: Res<BikeView>,
    mut bike: Query<&mut Transform, (With<Cockpit>, Without<FrontAssembly>)>,
    mut front: Query<&mut Transform, With<FrontAssembly>>,
) {
    for mut t in &mut bike {
        *t = view.ground;
        t.rotation *= Quat::from_rotation_z(-view.lean);
    }
    for mut t in &mut front {
        *t = front_transform(view.steer_angle);
    }
}
