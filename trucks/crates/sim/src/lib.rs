//! Headless-Simulation des Spiels.
//!
//! Regeln (siehe `CLAUDE.md`):
//! - Kein Bevy. Die öffentliche API nutzt nur einfache Typen (`[f32; 3]`, `[f32; 4]`),
//!   damit `game` nicht von Rapiers Mathe-Typen abhängt.
//! - Fester Takt: [`Sim::step`] rückt immer genau [`DT`] Sekunden vor.
//! - Koordinaten: Meter, Y nach oben, Norden = −Z, Fahrzeug-Vorwärts = lokales −Z.

pub mod scenes;
mod vehicle;

use std::sync::Arc;

use rapier3d::math::{Pose as RPose, Rotation, Vector};
use rapier3d::prelude::*;

/// Streckendaten (Crate `track`), damit `game` nur von `sim` abhängt.
pub use track;

pub use vehicle::{
    AssistParams, ChassisParams, EngineParams, NitroParams, SteeringParams, SuspensionParams,
    TireParams, VehicleParams, VehicleState, WheelState,
};

/// Physik-Takt in Hertz.
pub const TICK_HZ: u32 = 60;
/// Dauer eines Physik-Schritts in Sekunden.
pub const DT: f32 = 1.0 / TICK_HZ as f32;

/// Steuerbefehle für ein Fahrzeug. Spieler und KI erzeugen dieselbe Struktur.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ControlInput {
    /// Gas, 0..=1.
    pub throttle: f32,
    /// Bremse / Rückwärts, 0..=1.
    pub brake: f32,
    /// Lenkung, −1 (links) ..= 1 (rechts).
    pub steer: f32,
    pub nitro: bool,
    pub handbrake: bool,
    /// Zurücksetzen angefordert (wird im nächsten Schritt ausgeführt).
    pub reset: bool,
}

impl ControlInput {
    /// Begrenzt alle Achsen auf ihren gültigen Bereich.
    pub fn clamped(self) -> Self {
        Self {
            throttle: self.throttle.clamp(0.0, 1.0),
            brake: self.brake.clamp(0.0, 1.0),
            steer: self.steer.clamp(-1.0, 1.0),
            ..self
        }
    }
}

/// Lage eines Körpers: Position und Rotation als Quaternion `[x, y, z, w]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
}

impl Pose {
    pub const IDENTITY: Self = Self {
        translation: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0],
    };

    /// Lage mit Drehung um die Hochachse (Grad, positiv = gegen den Uhrzeigersinn von oben).
    pub fn at(translation: [f32; 3], yaw_deg: f32) -> Self {
        Self {
            translation,
            rotation: Rotation::from_rotation_y(yaw_deg.to_radians()).to_array(),
        }
    }

    fn to_rapier(self) -> RPose {
        RPose::from_parts(
            Vector::from_array(self.translation),
            Rotation::from_array(self.rotation).normalize(),
        )
    }

    fn from_rapier(p: &RPose) -> Self {
        Self {
            translation: p.translation.to_array(),
            rotation: p.rotation.to_array(),
        }
    }
}

/// Untergrund laut GDD, Abschnitt 4.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SurfaceKind {
    #[default]
    Gravel,
    Asphalt,
    Mud,
    Grass,
}

impl SurfaceKind {
    pub const ALL: [Self; 4] = [Self::Gravel, Self::Asphalt, Self::Mud, Self::Grass];

    /// Faktor auf Seitengrip und Reibungsgrenzen.
    pub fn grip_factor(self) -> f32 {
        match self {
            Self::Gravel => 1.0,
            Self::Asphalt => 1.3,
            Self::Mud => 0.6,
            Self::Grass => 0.7,
        }
    }

    /// Faktor auf die Höchstgeschwindigkeit.
    pub fn speed_factor(self) -> f32 {
        match self {
            Self::Gravel | Self::Asphalt => 1.0,
            Self::Mud => 0.7,
            Self::Grass => 0.75,
        }
    }

    /// Untergrund einer Streckendatei.
    pub fn from_track(surface: track::Surface) -> Self {
        match surface {
            track::Surface::Gravel => Self::Gravel,
            track::Surface::Asphalt => Self::Asphalt,
            track::Surface::Mud => Self::Mud,
            track::Surface::Grass => Self::Grass,
        }
    }

    fn to_user_data(self) -> u128 {
        Self::ALL.iter().position(|s| *s == self).unwrap_or(0) as u128
    }

    fn from_user_data(data: u128) -> Self {
        Self::ALL.get(data as usize).copied().unwrap_or_default()
    }
}

/// Rolle eines statischen Körpers, damit die Darstellung weiß, wie sie ihn zeichnen soll.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyRole {
    /// Großer Boden.
    Ground,
    /// Fahrbare Fläche mit eigenem Untergrund (Asphaltstreifen, Schlammfeld).
    Surface,
    /// Rampen, Plattformen, Steilkurven-Segmente.
    Ramp,
    /// Blöcke, Pfosten, Felsen.
    Obstacle,
    /// Wand am Streckenrand.
    Wall,
    /// Reifenstapel.
    Tires,
}

/// Form eines Körpers (für Darstellung und Debug-Gizmos).
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Cuboid {
        half_extents: [f32; 3],
    },
    /// Dreiecksnetz in Weltkoordinaten (die Lage des Körpers bleibt [`Pose::IDENTITY`]).
    /// Dreiecke zeigen nach oben (gegen den Uhrzeigersinn von oben gesehen).
    TriMesh {
        vertices: Vec<[f32; 3]>,
        indices: Vec<[u32; 3]>,
    },
    /// Höhenraster in Weltkoordinaten: Punkt (Spalte, Zeile) liegt bei
    /// `origin + (Spalte, Zeile) · cell_size` (X, Z), Höhen zeilenweise.
    /// Die Lage des Körpers bleibt [`Pose::IDENTITY`].
    HeightField {
        origin: [f32; 2],
        cell_size: f32,
        cols: usize,
        rows: usize,
        heights: Vec<f32>,
    },
}

/// Beschreibung eines statischen Körpers einer Szene.
#[derive(Clone, Debug, PartialEq)]
pub struct StaticDesc {
    pub role: BodyRole,
    pub shape: Shape,
    pub pose: Pose,
    pub surface: SurfaceKind,
}

/// Eine Szene: statische Körper und Startpunkt. Spielstrecken entstehen über
/// [`scenes::from_track`] aus Streckendaten, Prüfstände direkt in [`scenes`].
#[derive(Clone, Debug, PartialEq)]
pub struct SceneDesc {
    pub name: String,
    pub statics: Vec<StaticDesc>,
    pub spawn: Pose,
    /// Geometrie der Strecke, falls die Szene aus einer Streckendatei stammt.
    pub track: Option<Arc<track::TrackGeometry>>,
}

/// Höhe der Chassis-Mitte über der Fahrbahn beim Absetzen eines Fahrzeugs.
pub const SPAWN_LIFT: f32 = 1.2;

/// Lage eines Fahrzeugs, das auf einem Streckenplatz abgesetzt wird.
pub fn spot_pose(spot: &track::Spot) -> Pose {
    let [x, y, z] = spot.position;
    Pose {
        translation: [x, y + SPAWN_LIFT, z],
        rotation: Rotation::from_rotation_y(spot.yaw).to_array(),
    }
}

/// Die Simulation einer Szene mit einem Fahrzeug.
pub struct Sim {
    world: PhysicsWorld,
    statics: Vec<StaticDesc>,
    track: Option<Arc<track::TrackGeometry>>,
    vehicle: vehicle::Vehicle,
    spawn: Pose,
    tick: u64,
}

impl Sim {
    pub fn new(scene: &SceneDesc, params: VehicleParams) -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -9.81, 0.0);
        world.integration_parameters.dt = DT;

        for s in &scene.statics {
            let mut pose = s.pose.to_rapier();
            let builder = match &s.shape {
                Shape::Cuboid {
                    half_extents: [hx, hy, hz],
                } => ColliderBuilder::cuboid(*hx, *hy, *hz),
                Shape::TriMesh { vertices, indices } => {
                    let vertices = vertices.iter().map(|v| Vector::from_array(*v)).collect();
                    match ColliderBuilder::trimesh(vertices, indices.clone()) {
                        Ok(b) => b,
                        // Ein leeres oder kaputtes Netz bekommt keinen Collider.
                        Err(_) => continue,
                    }
                }
                Shape::HeightField {
                    origin,
                    cell_size,
                    cols,
                    rows,
                    heights,
                } => {
                    if *cols < 2 || *rows < 2 || heights.len() != cols * rows {
                        continue;
                    }
                    // Parry erwartet Zeilen entlang Z, Spalten entlang X, spaltenweise gespeichert,
                    // und zentriert das Raster um die Lage des Körpers.
                    let mut data = Vec::with_capacity(heights.len());
                    for col in 0..*cols {
                        for row in 0..*rows {
                            data.push(heights[row * cols + col]);
                        }
                    }
                    let extent = Vector::new(
                        (cols - 1) as f32 * cell_size,
                        1.0,
                        (rows - 1) as f32 * cell_size,
                    );
                    pose.translation =
                        Vector::new(origin[0] + extent.x * 0.5, 0.0, origin[1] + extent.z * 0.5);
                    ColliderBuilder::heightfield(Array2::new(*rows, *cols, data), extent)
                }
            };
            let rb = RigidBodyBuilder::fixed().pose(pose);
            let collider = builder.friction(0.8).user_data(s.surface.to_user_data());
            world.insert(rb, collider);
        }

        let vehicle = vehicle::Vehicle::spawn(&mut world, params, scene.spawn.to_rapier());
        Self {
            world,
            statics: scene.statics.clone(),
            track: scene.track.clone(),
            vehicle,
            spawn: scene.spawn,
            tick: 0,
        }
    }

    /// Rückt die Simulation um genau einen Takt ([`DT`]) vor.
    pub fn step(&mut self, input: &ControlInput) {
        let input = input.clamped();
        if input.reset {
            self.reset_vehicle();
        }
        self.vehicle.apply_forces(&mut self.world, &input);
        self.world.step();
        self.tick += 1;
    }

    /// Setzt das Fahrzeug zurück: auf einer Strecke auf den letzten Respawn-Punkt vor der
    /// aktuellen Lage (in Fahrtrichtung gesehen), sonst auf den Startpunkt.
    pub fn reset_vehicle(&mut self) {
        let pose = self.respawn_pose().unwrap_or(self.spawn);
        self.vehicle.reset(&mut self.world, pose.to_rapier());
    }

    /// Respawn-Lage für die aktuelle Fahrzeugposition, falls die Szene eine Strecke hat.
    pub fn respawn_pose(&self) -> Option<Pose> {
        let geo = self.track.as_ref()?;
        let p = self.vehicle_pose().translation;
        let near = geo.centerline.nearest([p[0], p[2]]);
        let line = &geo.centerline;
        // Letzter Punkt mit s ≤ aktueller Lage (über die Ziellinie hinweg umgebrochen).
        let behind = |spot: &&track::Spot| line.wrap(near.s - spot.s);
        let spot = geo
            .respawns
            .iter()
            .min_by(|a, b| behind(a).total_cmp(&behind(b)))?;
        Some(spot_pose(spot))
    }

    /// Streckengeometrie, falls die Szene aus einer Streckendatei stammt.
    pub fn track(&self) -> Option<&track::TrackGeometry> {
        self.track.as_deref()
    }

    /// Setzt das Fahrzeug an eine beliebige Lage (für Tests und Werkzeuge).
    pub fn place_vehicle(&mut self, pose: Pose, forward_speed: f32) {
        self.vehicle.reset(&mut self.world, pose.to_rapier());
        let body = &mut self.world.bodies[self.vehicle.handle];
        let forward = *body.rotation() * Vector::NEG_Z;
        body.set_linvel(forward * forward_speed, true);
    }

    /// Ersetzt die Fahrzeugparameter (z. B. aus dem Tuning-Panel).
    pub fn set_vehicle_params(&mut self, params: VehicleParams) {
        self.vehicle.set_params(&mut self.world, params);
    }

    pub fn vehicle_params(&self) -> &VehicleParams {
        &self.vehicle.params
    }

    pub fn vehicle_state(&self) -> &VehicleState {
        &self.vehicle.state
    }

    /// Lage des Fahrzeug-Chassis (Mitte des Quaders).
    pub fn vehicle_pose(&self) -> Pose {
        Pose::from_rapier(self.world.bodies[self.vehicle.handle].position())
    }

    /// Geschwindigkeit des Fahrzeugs in m/s.
    pub fn vehicle_velocity(&self) -> [f32; 3] {
        self.world.bodies[self.vehicle.handle].linvel().to_array()
    }

    /// Winkelgeschwindigkeit des Fahrzeugs in rad/s.
    pub fn vehicle_angular_velocity(&self) -> [f32; 3] {
        self.world.bodies[self.vehicle.handle].angvel().to_array()
    }

    /// Statische Körper der Szene.
    pub fn statics(&self) -> &[StaticDesc] {
        &self.statics
    }

    /// Anzahl der bisher ausgeführten Takte.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Simulierte Zeit in Sekunden.
    pub fn time(&self) -> f64 {
        self.tick as f64 * f64::from(DT)
    }
}
