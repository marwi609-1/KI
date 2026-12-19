//! Darstellung des Spielerfahrzeugs: Chassis, Kabine, vier Räder, Bodenschatten.
//!
//! Lesbarkeit von oben (GDD, Abschnitt 2): Ein dunkler Schatten direkt unter dem Truck
//! bleibt am Boden, in der Luft wird der Truck leicht vergrößert (bis +15 %).

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

use crate::scene::palette;
use crate::sim_bridge::{PlayerVisual, SimState, pose_to_transform};

pub struct TruckPlugin;

impl Plugin for TruckPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_truck).add_systems(
            RunFixedMainLoop,
            (update_wheels, update_air_scale, update_blob_shadow)
                .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop)
                .after(crate::sim_bridge::interpolate_player),
        );
    }
}

/// Zwischenknoten unter dem Chassis, der für die Luft-Vergrößerung skaliert wird.
#[derive(Component)]
struct TruckModel;

/// Rad mit Index (0 = VL, 1 = VR, 2 = HL, 3 = HR).
#[derive(Component)]
struct WheelVisual(usize);

#[derive(Component)]
struct BlobShadow;

/// Maximale Vergrößerung in der Luft (GDD: +15 %).
const AIR_SCALE_MAX: f32 = 0.15;
/// Höhe über der Ruhelage, bei der die volle Vergrößerung erreicht ist, in m.
const AIR_SCALE_HEIGHT: f32 = 3.0;

fn spawn_truck(
    mut commands: Commands,
    sim: Res<SimState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let params = sim.0.vehicle_params();
    let size = Vec3::from_array(params.chassis.half_extents) * 2.0;
    let mat = |materials: &mut Assets<StandardMaterial>, color: Color, rough: f32| {
        materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: rough,
            ..default()
        })
    };
    let body = mat(&mut materials, palette::TRUCK_RED, 0.7);
    let cabin = mat(&mut materials, palette::SHADOW, 0.5);
    let tire = mat(&mut materials, palette::TIRE, 0.95);
    let hub = mat(&mut materials, palette::CONCRETE, 0.6);
    let radius = params.suspension.wheel_radius;
    let tire_mesh = meshes.add(Cylinder::new(radius, 0.4));
    let hub_mesh = meshes.add(Cuboid::new(0.42, radius * 1.2, 0.18));

    commands
        .spawn((
            Name::new("Truck"),
            PlayerVisual,
            pose_to_transform(&sim.0.vehicle_pose()),
            Visibility::default(),
        ))
        .with_children(|root| {
            root.spawn((TruckModel, Transform::default(), Visibility::default()))
                .with_children(|model| {
                    // Ladefläche/Karosserie etwas flacher als der Collider, Kabine vorn (lokal −Z).
                    model.spawn((
                        Mesh3d(meshes.add(Cuboid::new(size.x, size.y * 0.7, size.z))),
                        MeshMaterial3d(body.clone()),
                        Transform::from_xyz(0.0, -size.y * 0.15, 0.0),
                    ));
                    model.spawn((
                        Mesh3d(meshes.add(Cuboid::new(size.x * 0.9, size.y * 0.55, size.z * 0.38))),
                        MeshMaterial3d(cabin),
                        Transform::from_xyz(0.0, size.y * 0.45, -size.z * 0.12),
                    ));
                    for (i, attach) in params.wheel_attach_points().into_iter().enumerate() {
                        model
                            .spawn((
                                WheelVisual(i),
                                Transform::from_translation(Vec3::from_array(attach)),
                                Visibility::default(),
                            ))
                            .with_children(|wheel| {
                                // Zylinder liegt mit der Achse entlang X.
                                wheel.spawn((
                                    Mesh3d(tire_mesh.clone()),
                                    MeshMaterial3d(tire.clone()),
                                    Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                                ));
                                // Nabe als Markierung, damit die Raddrehung sichtbar ist.
                                wheel.spawn((
                                    Mesh3d(hub_mesh.clone()),
                                    MeshMaterial3d(hub.clone()),
                                    Transform::default(),
                                ));
                            });
                    }
                });
        });

    commands.spawn((
        Name::new("Bodenschatten"),
        BlobShadow,
        Mesh3d(meshes.add(Circle::new(1.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.1, 0.08, 0.12, 0.45),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
        Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
    ));
}

fn update_wheels(sim: Res<SimState>, mut wheels: Query<(&WheelVisual, &mut Transform)>) {
    let params = sim.0.vehicle_params();
    let attach = params.wheel_attach_points();
    let state = sim.0.vehicle_state();
    for (wheel, mut transform) in &mut wheels {
        let w = &state.wheels[wheel.0];
        let a = Vec3::from_array(attach[wheel.0]);
        transform.translation = a - Vec3::Y * w.suspension_length;
        // Lenken: rechts (+) = im Uhrzeigersinn von oben; Rollen vorwärts = negative Drehung um X.
        transform.rotation = Quat::from_rotation_y(-w.steer_angle) * Quat::from_rotation_x(-w.spin);
    }
}

fn update_air_scale(
    time: Res<Time>,
    sim: Res<SimState>,
    mut model: Query<&mut Transform, With<TruckModel>>,
) {
    let state = sim.0.vehicle_state();
    let pose = sim.0.vehicle_pose();
    let rest_height = 1.1;
    let target = match state.ground_below {
        Some(ground) if state.grounded_wheels == 0 => {
            let height = pose.translation[1] - ground[1] - rest_height;
            1.0 + AIR_SCALE_MAX * (height / AIR_SCALE_HEIGHT).clamp(0.0, 1.0)
        }
        _ => 1.0,
    };
    for mut t in &mut model {
        let mut s = t.scale.x;
        s.smooth_nudge(&target, 8.0, time.delta_secs());
        t.scale = Vec3::splat(s);
    }
}

fn update_blob_shadow(
    sim: Res<SimState>,
    truck: Query<&Transform, (With<PlayerVisual>, Without<BlobShadow>)>,
    mut shadow: Query<(&mut Transform, &mut Visibility), With<BlobShadow>>,
) {
    let Ok(truck) = truck.single() else { return };
    let Ok((mut t, mut vis)) = shadow.single_mut() else {
        return;
    };
    let state = sim.0.vehicle_state();
    match state.ground_below {
        Some(ground) => {
            *vis = Visibility::Inherited;
            let height = (truck.translation.y - ground[1]).max(0.0);
            // Je höher der Truck, desto kleiner und blasser wirkt der Schatten.
            let size = 2.6 / (1.0 + height * 0.08);
            t.translation = Vec3::new(truck.translation.x, ground[1] + 0.05, truck.translation.z);
            t.scale = Vec3::new(size * 0.75, size * 1.25, 1.0);
            // Ausrichtung nach der Fahrzeug-Gierung (Kreis wird zur Ellipse in Längsrichtung).
            let (yaw, _, _) = truck.rotation.to_euler(EulerRot::YXZ);
            t.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-FRAC_PI_2);
        }
        None => *vis = Visibility::Hidden,
    }
}
