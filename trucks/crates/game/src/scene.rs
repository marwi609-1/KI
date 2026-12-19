//! Erzeugt die sichtbare Szene aus den statischen Körpern der Simulation und baut sie bei
//! jedem Szenenwechsel neu auf.
//!
//! Farben aus GDD, Abschnitt 10.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_2;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use sim::{BodyRole, Shape, SurfaceKind};

use crate::sim_bridge::{ActiveScene, SimState, pose_to_transform};

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(palette::SHADOW))
            .insert_resource(GlobalAmbientLight {
                color: palette::AMBIENT,
                brightness: 400.0,
                ..default()
            })
            .add_systems(Startup, spawn_sun)
            .add_systems(Update, (rebuild_scene, draw_orientation_grid));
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
    pub const RAMP_EDGE: Color = Color::srgb_u8(0xF2, 0xC2, 0x30);
    pub const AMBIENT: Color = Color::srgb(0.75, 0.8, 1.0);
    pub const SUN: Color = Color::srgb(1.0, 0.95, 0.85);
}

/// Markiert alle Entitäten, die zur statischen Szene gehören.
#[derive(Component)]
struct SceneVisual;

fn surface_color(surface: SurfaceKind) -> Color {
    match surface {
        SurfaceKind::Gravel => palette::GRAVEL,
        SurfaceKind::Asphalt => palette::CONCRETE,
        SurfaceKind::Mud => palette::MUD,
        SurfaceKind::Grass => palette::VEGETATION,
    }
}

fn body_color(role: BodyRole, surface: SurfaceKind) -> Color {
    match (role, surface) {
        (BodyRole::Ground | BodyRole::Surface, s) => surface_color(s),
        // GDD: Rampen auffällig gelb (Kanten-Markierung folgt mit echten Modellen).
        (BodyRole::Ramp, SurfaceKind::Gravel) => palette::RAMP_EDGE,
        (BodyRole::Ramp, s) => surface_color(s),
        (BodyRole::Obstacle, _) => palette::ROCK,
        (BodyRole::Wall, _) => palette::ROCK.darker(0.12),
        (BodyRole::Tires, _) => palette::TIRE,
    }
}

fn spawn_sun(mut commands: Commands) {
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

fn rebuild_scene(
    mut commands: Commands,
    active: Res<ActiveScene>,
    sim: Res<SimState>,
    old: Query<Entity, With<SceneVisual>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !active.is_changed() {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }

    let mut material_cache: HashMap<[u8; 4], Handle<StandardMaterial>> = HashMap::new();
    let mut material = |color: Color| {
        let key = color.to_srgba().to_u8_array();
        material_cache
            .entry(key)
            .or_insert_with(|| {
                materials.add(StandardMaterial {
                    base_color: color,
                    perceptual_roughness: 0.9,
                    ..default()
                })
            })
            .clone()
    };
    let unit_cube = meshes.add(Cuboid::from_size(Vec3::ONE));

    for body in sim.0.statics() {
        let color = body_color(body.role, body.surface);
        match &body.shape {
            Shape::Cuboid { half_extents } => {
                let mut transform = pose_to_transform(&body.pose);
                transform.scale = Vec3::from_array(*half_extents) * 2.0;
                commands.spawn((
                    SceneVisual,
                    Name::new(format!("{:?}", body.role)),
                    Mesh3d(unit_cube.clone()),
                    MeshMaterial3d(material(color)),
                    transform,
                ));
            }
            Shape::TriMesh { vertices, indices } => {
                let mut mesh = Mesh::new(
                    PrimitiveTopology::TriangleList,
                    RenderAssetUsages::RENDER_WORLD,
                )
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices.clone())
                .with_inserted_indices(Indices::U32(indices.iter().flatten().copied().collect()));
                mesh.compute_smooth_normals();
                commands.spawn((
                    SceneVisual,
                    Name::new(format!("{:?}", body.role)),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material(color)),
                    pose_to_transform(&body.pose),
                ));
            }
            Shape::HeightField {
                origin,
                cell_size,
                cols,
                rows,
                heights,
            } => {
                let mesh = terrain_mesh(*origin, *cell_size, *cols, *rows, heights);
                commands.spawn((
                    SceneVisual,
                    Name::new("Gelände"),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(material(Color::WHITE)),
                    Transform::IDENTITY,
                ));
            }
        }
    }

    if let Some(track) = sim.0.track() {
        // Start-Ziel-Linie als Schachbrettstreifen.
        let smp = track.centerline.at(0.0);
        commands.spawn((
            SceneVisual,
            Name::new("Start-Ziel-Linie"),
            Mesh3d(meshes.add(checker_mesh(&smp))),
            MeshMaterial3d(material(Color::WHITE)),
            Transform::IDENTITY,
        ));
    }
}

/// Gelände-Netz mit Vertex-Farben: flach = Erde, steil = Fels, hoch und flach = Bewuchs.
/// Dreiecke wie im Höhenraster von Parry: (p00, p10, p01) und (p10, p11, p01).
fn terrain_mesh(origin: [f32; 2], cell: f32, cols: usize, rows: usize, heights: &[f32]) -> Mesh {
    let h = |c: usize, r: usize| heights[r.min(rows - 1) * cols + c.min(cols - 1)];
    let mut positions = Vec::with_capacity(cols * rows);
    let mut normals = Vec::with_capacity(cols * rows);
    let mut colors = Vec::with_capacity(cols * rows);
    let earth = palette::EARTH.to_linear();
    let rock = palette::ROCK.to_linear();
    let green = palette::VEGETATION.to_linear();
    for r in 0..rows {
        for c in 0..cols {
            let y = h(c, r);
            positions.push([origin[0] + c as f32 * cell, y, origin[1] + r as f32 * cell]);
            let dx = h(c + 1, r) - h(c.saturating_sub(1), r);
            let dz = h(c, r + 1) - h(c, r.saturating_sub(1));
            let n = Vec3::new(-dx, 2.0 * cell, -dz).normalize();
            normals.push(n.to_array());
            let steep = smoothstep(0.88, 0.7, n.y);
            let high = smoothstep(4.0, 9.0, y) * (1.0 - steep);
            let base = earth.mix(&rock, steep).mix(&green, high * 0.7);
            colors.push(base.to_f32_array());
        }
    }
    let mut indices = Vec::with_capacity((cols - 1) * (rows - 1) * 6);
    for r in 0..rows - 1 {
        for c in 0..cols - 1 {
            let p00 = (r * cols + c) as u32;
            let p01 = p00 + 1;
            let p10 = p00 + cols as u32;
            let p11 = p10 + 1;
            indices.extend_from_slice(&[p00, p10, p01, p10, p11, p01]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

/// Schachbrettstreifen (2 Reihen à 1 m) quer über die Fahrbahn an der Stelle `smp`.
fn checker_mesh(smp: &sim::track::Sample) -> Mesh {
    const LIFT: f32 = 0.05;
    let cells = (smp.width.round() as usize).max(2);
    let size = smp.width / cells as f32;
    let dir = Vec3::new(smp.dir[0], 0.0, smp.dir[1]);
    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();
    let white = LinearRgba::WHITE.to_f32_array();
    let black = palette::TIRE.to_linear().to_f32_array();
    for row in 0..2 {
        for k in 0..cells {
            let d0 = -smp.width * 0.5 + k as f32 * size;
            let d1 = d0 + size;
            let a0 = row as f32 * size - size;
            let a1 = a0 + size;
            let corner = |d: f32, a: f32| {
                let p = Vec3::from_array(smp.surface_point(d)) + dir * a;
                [p.x, p.y + LIFT, p.z]
            };
            let base = positions.len() as u32;
            positions.extend([
                corner(d0, a0),
                corner(d1, a0),
                corner(d0, a1),
                corner(d1, a1),
            ]);
            let color = if (row + k) % 2 == 0 { white } else { black };
            colors.extend([color; 4]);
            // Oberseite nach oben: (links hinten, rechts hinten, links vorn), (rechts hinten, rechts vorn, links vorn).
            indices.extend_from_slice(&[base, base + 1, base + 2, base + 1, base + 3, base + 2]);
        }
    }
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Raster im 10-m-Abstand zur Orientierung im Testkurs (nicht auf Strecken).
fn draw_orientation_grid(sim: Res<SimState>, mut gizmos: Gizmos) {
    if sim.0.track().is_some() {
        return;
    }
    gizmos.grid(
        Isometry3d::new(Vec3::new(0.0, 0.03, 0.0), Quat::from_rotation_x(-FRAC_PI_2)),
        UVec2::splat(60),
        Vec2::splat(10.0),
        palette::ROCK.with_alpha(0.25),
    );
}
