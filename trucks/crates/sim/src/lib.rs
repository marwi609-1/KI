//! Headless-Simulation des Spiels.
//!
//! Regeln (siehe `CLAUDE.md`):
//! - Kein Bevy. Die öffentliche API nutzt nur einfache Typen (`[f32; 3]`, `[f32; 4]`),
//!   damit `game` nicht von Rapiers Mathe-Typen abhängt.
//! - Fester Takt: [`Sim::step`] rückt immer genau [`DT`] Sekunden vor.
//! - Koordinaten: Meter, Y nach oben, Norden = −Z, Fahrzeug-Vorwärts = lokales −Z.

pub mod scenes;
mod vehicle;

use rapier3d::math::{Pose as RPose, Rotation, Vector};
use rapier3d::prelude::*;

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
    /// Wände, Blöcke, Pfosten.
    Obstacle,
}

/// Form eines Körpers (für Darstellung und Debug-Gizmos).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Cuboid { half_extents: [f32; 3] },
}

/// Beschreibung eines statischen Körpers einer Szene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StaticDesc {
    pub role: BodyRole,
    pub shape: Shape,
    pub pose: Pose,
    pub surface: SurfaceKind,
}

/// Eine Szene: statische Körper und Startpunkt. In Phase 3 erzeugt die Crate `track`
/// solche Szenen aus Streckendaten.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneDesc {
    pub name: String,
    pub statics: Vec<StaticDesc>,
    pub spawn: Pose,
}

/// Die Simulation einer Szene mit einem Fahrzeug.
pub struct Sim {
    world: PhysicsWorld,
    statics: Vec<StaticDesc>,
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
            let Shape::Cuboid {
                half_extents: [hx, hy, hz],
            } = s.shape;
            let rb = RigidBodyBuilder::fixed().pose(s.pose.to_rapier());
            let collider = ColliderBuilder::cuboid(hx, hy, hz)
                .friction(0.8)
                .user_data(s.surface.to_user_data());
            world.insert(rb, collider);
        }

        let vehicle = vehicle::Vehicle::spawn(&mut world, params, scene.spawn.to_rapier());
        Self {
            world,
            statics: scene.statics.clone(),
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

    /// Setzt das Fahrzeug auf den Startpunkt zurück.
    pub fn reset_vehicle(&mut self) {
        self.vehicle.reset(&mut self.world, self.spawn.to_rapier());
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
