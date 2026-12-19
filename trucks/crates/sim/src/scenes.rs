//! Vordefinierte Szenen und Bausteine.
//!
//! Testkurs und flache Welt sind Prüfstände für Fahrtests (GDD, Abschnitt 9), keine
//! Spielstrecken, und bleiben deshalb im Code. Spielstrecken kommen als Daten aus
//! `content/tracks/` und werden mit [`from_track`] zur Szene.
//!
//! Lageplan des Testkurses (Norden = −Z, oben auf dem Bildschirm):
//!
//! ```text
//!            Haarnadel-Pfosten (0, −275)
//!   Wand 90°   Hang      Gras  │Asphalt│  Rampen   Sprung über Lücke
//!   x = −130   x = −80   x=−30 │ x = 0 │  x = +30  x = +60
//!                        Schlamm│       │
//!                               Start (0, 0)
//!          Wand 30° (−40, +60)                  Steilkurven-Ring (90, 70)
//! ```

use std::f32::consts::{PI, TAU};

use rapier3d::math::{Rotation, Vector};

use std::sync::Arc;

use crate::track::{self, MeshKind, SolidKind, TrackDesc};
use crate::{BodyRole, Pose, SceneDesc, Shape, StaticDesc, SurfaceKind, spot_pose};

/// Startpunkt: Mitte, Blick nach Norden, knapp über dem Boden.
pub const SPAWN: [f32; 3] = [0.0, 1.2, 0.0];

/// Großer, flacher Schotterboden. Oberkante bei y = 0.
pub fn ground(half_size: f32) -> StaticDesc {
    StaticDesc {
        role: BodyRole::Ground,
        shape: Shape::Cuboid {
            half_extents: [half_size, 0.5, half_size],
        },
        pose: Pose::at([0.0, -0.5, 0.0], 0.0),
        surface: SurfaceKind::Gravel,
    }
}

/// Flache Fläche mit eigenem Untergrund (2 cm hoch).
pub fn surface_patch(center_xz: [f32; 2], half_xz: [f32; 2], surface: SurfaceKind) -> StaticDesc {
    StaticDesc {
        role: BodyRole::Surface,
        shape: Shape::Cuboid {
            half_extents: [half_xz[0], 0.01, half_xz[1]],
        },
        pose: Pose::at([center_xz[0], 0.01, center_xz[1]], 0.0),
        surface,
    }
}

/// Rampe in Nord-Süd-Richtung. `z_low` ist die Kante am Boden. Steigt nach Norden (−Z),
/// wenn `rising_north`, sonst nach Süden.
pub fn ramp(
    x: f32,
    z_low: f32,
    length: f32,
    height: f32,
    width: f32,
    rising_north: bool,
) -> StaticDesc {
    ramp_at(x, 0.0, z_low, length, height, width, rising_north)
}

/// Wie [`ramp`], aber mit der unteren Kante auf Höhe `base_y` (z. B. Absprung auf einer Plattform).
pub fn ramp_at(
    x: f32,
    base_y: f32,
    z_low: f32,
    length: f32,
    height: f32,
    width: f32,
    rising_north: bool,
) -> StaticDesc {
    let angle = (height / length).atan();
    let half_len = (length * length + height * height).sqrt() / 2.0;
    let thick = 0.25;
    let (dir, rot_angle) = if rising_north {
        (-1.0, angle)
    } else {
        (1.0, -angle)
    };
    let rotation = Rotation::from_rotation_x(rot_angle);
    let top_center = Vector::new(x, base_y + height / 2.0, z_low + dir * length / 2.0);
    let center = top_center - rotation * Vector::Y * thick;
    StaticDesc {
        role: BodyRole::Ramp,
        shape: Shape::Cuboid {
            half_extents: [width / 2.0, thick, half_len],
        },
        pose: Pose {
            translation: center.to_array(),
            rotation: rotation.to_array(),
        },
        surface: SurfaceKind::Gravel,
    }
}

/// Plattform (Quader auf dem Boden) von `z_south` bis `z_north` (z_north < z_south).
pub fn platform(x: f32, z_south: f32, z_north: f32, height: f32, width: f32) -> StaticDesc {
    StaticDesc {
        role: BodyRole::Ramp,
        shape: Shape::Cuboid {
            half_extents: [width / 2.0, height / 2.0, (z_south - z_north) / 2.0],
        },
        pose: Pose::at([x, height / 2.0, (z_south + z_north) / 2.0], 0.0),
        surface: SurfaceKind::Gravel,
    }
}

/// Wand oder Block auf dem Boden, um die Hochachse gedreht.
pub fn wall(center_xz: [f32; 2], half_extents: [f32; 3], yaw_deg: f32) -> StaticDesc {
    StaticDesc {
        role: BodyRole::Obstacle,
        shape: Shape::Cuboid { half_extents },
        pose: Pose::at([center_xz[0], half_extents[1], center_xz[1]], yaw_deg),
        surface: SurfaceKind::Gravel,
    }
}

/// Geschlossener Ring aus überhöhten Segmenten (Steilkurve). Innenkante auf Bodenhöhe.
pub fn banked_ring(
    center_xz: [f32; 2],
    radius: f32,
    width: f32,
    bank_deg: f32,
    segments: u32,
) -> Vec<StaticDesc> {
    let bank = bank_deg.to_radians();
    let thick = 0.25;
    let half_len = radius * (PI / segments as f32).sin() * 1.1;
    (0..segments)
        .map(|i| {
            let theta = TAU * i as f32 / segments as f32;
            let outward = Vector::new(theta.cos(), 0.0, theta.sin());
            // Lokales Z entlang der Tangente, lokales X nach außen, dann um Z rollen (außen höher).
            let rotation = Rotation::from_rotation_y(-theta) * Rotation::from_rotation_z(bank);
            let top_center = Vector::new(center_xz[0], 0.0, center_xz[1])
                + outward * (radius + width / 2.0 * bank.cos())
                + Vector::Y * (width / 2.0 * bank.sin());
            let center = top_center - rotation * Vector::Y * thick;
            StaticDesc {
                role: BodyRole::Ramp,
                shape: Shape::Cuboid {
                    half_extents: [width / 2.0, thick, half_len],
                },
                pose: Pose {
                    translation: center.to_array(),
                    rotation: rotation.to_array(),
                },
                surface: SurfaceKind::Asphalt,
            }
        })
        .collect()
}

/// Flache Welt ohne Hindernisse, 2 km × 2 km. Für Messfahrten.
pub fn flat() -> SceneDesc {
    SceneDesc {
        name: "Flache Testwelt".into(),
        statics: vec![ground(1000.0)],
        spawn: Pose::at(SPAWN, 0.0),
        track: None,
    }
}

/// Testkurs mit allen Prüfstationen aus GDD, Abschnitt 9.
pub fn test_course() -> SceneDesc {
    let mut s = vec![ground(300.0)];

    // Asphalt-Gerade nach Norden mit Haarnadel-Pfosten am Ende.
    s.push(surface_patch(
        [0.0, -120.0],
        [6.0, 140.0],
        SurfaceKind::Asphalt,
    ));
    s.push(wall([0.0, -275.0], [1.0, 1.5, 1.0], 0.0));

    // Rampen: klein und groß.
    s.push(ramp(30.0, -40.0, 6.0, 0.8, 8.0, true));
    s.push(ramp(30.0, -120.0, 12.0, 2.5, 10.0, true));

    // Sprung über eine 12-m-Lücke zwischen zwei Plattformen.
    s.push(ramp(60.0, -20.0, 15.0, 2.5, 10.0, true));
    s.push(platform(60.0, -35.0, -75.0, 2.5, 10.0));
    s.push(ramp_at(60.0, 2.5, -67.0, 8.0, 0.8, 10.0, true));
    s.push(platform(60.0, -87.0, -127.0, 2.5, 10.0));
    s.push(ramp(60.0, -142.0, 15.0, 2.5, 10.0, false));

    // Untergründe.
    s.push(surface_patch(
        [-30.0, -80.0],
        [12.0, 20.0],
        SurfaceKind::Mud,
    ));
    s.push(surface_patch(
        [-30.0, -140.0],
        [12.0, 20.0],
        SurfaceKind::Grass,
    ));

    // Hang: 50 m hinauf auf 8 m, Plateau, 50 m hinunter. Quer befahrbar für Seitenhang.
    s.push(ramp(-80.0, -20.0, 50.0, 8.0, 24.0, true));
    s.push(platform(-80.0, -70.0, -100.0, 8.0, 24.0));
    s.push(ramp(-80.0, -150.0, 50.0, 8.0, 24.0, false));

    // Wände: frontal (90°) und schräg (30°).
    s.push(wall([-130.0, -60.0], [1.0, 1.5, 40.0], 0.0));
    s.push(wall([-40.0, 60.0], [20.0, 1.5, 1.0], 30.0));

    // Steilkurven-Ring.
    s.extend(banked_ring([90.0, 70.0], 40.0, 12.0, 18.0, 24));

    SceneDesc {
        name: "Testkurs".into(),
        statics: s,
        spawn: Pose::at(SPAWN, 0.0),
        track: None,
    }
}

/// Startplatz des Spielers (GDD: Spieler startet hinten, bei 4 Trucks Platz 4).
pub const PLAYER_GRID_SLOT: usize = 3;

/// Baut die Szene einer Strecke: Gelände, Fahrbahn, Flächen, Quader. Erwartet eine gültige
/// Strecke (siehe [`track::validate`]).
pub fn from_track(desc: &TrackDesc) -> SceneDesc {
    let geo = track::build(desc);
    let mut statics = Vec::with_capacity(geo.road.len() + geo.solids.len() + 1);
    let t = &geo.terrain;
    statics.push(StaticDesc {
        role: BodyRole::Ground,
        shape: Shape::HeightField {
            origin: t.origin,
            cell_size: t.cell_size,
            cols: t.cols,
            rows: t.rows,
            heights: t.heights.clone(),
        },
        pose: Pose::IDENTITY,
        surface: SurfaceKind::from_track(t.surface),
    });
    for mesh in &geo.road {
        statics.push(StaticDesc {
            role: match mesh.kind {
                MeshKind::Road | MeshKind::Patch => BodyRole::Surface,
            },
            shape: Shape::TriMesh {
                vertices: mesh.vertices.clone(),
                indices: mesh.indices.clone(),
            },
            pose: Pose::IDENTITY,
            surface: SurfaceKind::from_track(mesh.surface),
        });
    }
    for solid in &geo.solids {
        statics.push(StaticDesc {
            role: match solid.kind {
                SolidKind::Wall => BodyRole::Wall,
                SolidKind::Tires => BodyRole::Tires,
                SolidKind::Rock => BodyRole::Obstacle,
                SolidKind::Ramp => BodyRole::Ramp,
            },
            shape: Shape::Cuboid {
                half_extents: solid.half_extents,
            },
            pose: Pose {
                translation: solid.center,
                rotation: solid.rotation(),
            },
            surface: SurfaceKind::Gravel,
        });
    }
    let spawn = spot_pose(&geo.grid_slot(PLAYER_GRID_SLOT));
    SceneDesc {
        name: desc.display_name.clone(),
        statics,
        spawn,
        track: Some(Arc::new(geo)),
    }
}
