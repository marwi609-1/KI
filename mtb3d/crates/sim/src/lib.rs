//! Headless-Simulation des Spiels.
//!
//! Regeln (siehe `CLAUDE.md`):
//! - Kein Bevy. Die öffentliche API nutzt nur einfache Typen (`[f32; 3]`, `[f32; 4]`).
//! - Fester Takt: [`Sim::step`] rückt immer genau [`DT`] Sekunden vor.
//! - Koordinaten: Meter, Y nach oben, Norden = −Z, Bike-Vorwärts = lokales −Z.
//!
//! **Stand Phase 0:** Das Bike ist ein Platzhalter (aufrechter Körper mit vorgegebenem Tempo
//! und Kurs), damit Eingabe, Kamera und Takt prüfbar sind. Federung, Balance, Pumpen und
//! Sturz ersetzen ihn in Phase 1. Fahrgefühl ist hier noch keins zu beurteilen.

use rapier3d::math::{Pose as RPose, Rotation, Vector};
use rapier3d::prelude::*;

/// Traildaten (Crate `track`), damit `game` nur von `sim` abhängt.
pub use track;

/// Physik-Takt in Hertz.
pub const TICK_HZ: u32 = 60;
/// Dauer eines Physik-Schritts in Sekunden.
pub const DT: f32 = 1.0 / TICK_HZ as f32;
pub const GRAVITY: f32 = 9.81;

/// Halbe Kantenlänge der Testplatte in Metern.
pub const PLATE_HALF: f32 = 250.0;

// Werte des Platzhalters. Die echten Bikewerte kommen ab Phase 1 aus `content/bikes/`.
const HALF_HEIGHT: f32 = 0.5;
const MASS: f32 = 95.0;
const TOP_SPEED: f32 = 11.0;
const PEDAL_ACCEL: f32 = 3.0;
const BRAKE_DECEL: f32 = 7.0;
const ROLL_DECEL: f32 = 0.35;
const MAX_LATERAL_ACCEL: f32 = 6.0;
const MAX_YAW_RATE: f32 = 1.6;
const HOP_SPEED: f32 = 3.2;

/// Steuerbefehle für einen Takt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ControlInput {
    /// Lenkung, −1 (links) ..= 1 (rechts).
    pub steer: f32,
    /// Gewicht, −1 (nach hinten) ..= 1 (nach vorne).
    pub weight: f32,
    /// Treten, 0..=1.
    pub pedal: f32,
    /// Bremse, 0..=1.
    pub brake: f32,
    /// Pumpen/Springen: gehalten = tief gehen, losgelassen = abdrücken.
    pub preload: bool,
    /// Zurücksetzen angefordert (gilt für einen Takt).
    pub reset: bool,
}

impl ControlInput {
    /// Begrenzt alle Achsen auf ihren gültigen Bereich.
    pub fn clamped(self) -> Self {
        Self {
            steer: self.steer.clamp(-1.0, 1.0),
            weight: self.weight.clamp(-1.0, 1.0),
            pedal: self.pedal.clamp(0.0, 1.0),
            brake: self.brake.clamp(0.0, 1.0),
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

/// Zustand des Bikes für Darstellung und HUD.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BikeState {
    /// Tempo in Fahrtrichtung in m/s.
    pub speed: f32,
    /// Schräglage in Radiant, positiv = nach rechts.
    pub lean: f32,
    /// Lenkeinschlag in Radiant, positiv = nach rechts.
    pub steer_angle: f32,
    pub grounded: bool,
}

pub struct Sim {
    world: PhysicsWorld,
    bike: RigidBodyHandle,
    state: BikeState,
    /// Kurs in Radiant, positiv = gegen den Uhrzeigersinn von oben.
    yaw: f32,
    was_preloaded: bool,
    tick: u64,
}

impl Default for Sim {
    fn default() -> Self {
        Self::new()
    }
}

impl Sim {
    /// Ebene Platte mit dem Bike in der Mitte, Blick nach Norden.
    pub fn new() -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -GRAVITY, 0.0);
        world.integration_parameters.dt = DT;
        world.insert(
            RigidBodyBuilder::fixed().translation(Vector::new(0.0, -0.5, 0.0)),
            ColliderBuilder::cuboid(PLATE_HALF, 0.5, PLATE_HALF),
        );
        let (bike, _) = world.insert(
            RigidBodyBuilder::dynamic()
                .pose(spawn_pose())
                .lock_rotations()
                .ccd_enabled(true)
                .can_sleep(false),
            ColliderBuilder::cuboid(0.15, HALF_HEIGHT, 0.6)
                .mass(MASS)
                .friction(0.0),
        );
        Self {
            world,
            bike,
            state: BikeState::default(),
            yaw: 0.0,
            was_preloaded: false,
            tick: 0,
        }
    }

    /// Rückt die Simulation um genau einen Takt ([`DT`]) vor.
    pub fn step(&mut self, input: &ControlInput) {
        let input = input.clamped();
        if input.reset {
            self.reset();
        }
        let filter = QueryFilter::default().exclude_rigid_body(self.bike);
        let origin = self.world.bodies[self.bike].translation();
        let grounded = self
            .world
            .cast_ray(
                &Ray::new(origin, Vector::NEG_Y),
                HALF_HEIGHT + 0.05,
                true,
                filter,
            )
            .is_some();

        let mut speed = self.state.speed;
        if grounded {
            let ratio = (speed / TOP_SPEED).clamp(0.0, 1.0);
            speed += input.pedal * PEDAL_ACCEL * (1.0 - ratio * ratio) * DT;
            speed -= (input.brake * BRAKE_DECEL + ROLL_DECEL) * DT;
            speed = speed.max(0.0);
        }
        // Kurvenfahrt über die Querbeschleunigung, bei wenig Tempo über die Drehrate begrenzt.
        let yaw_rate = if speed > 0.1 {
            input.steer * (MAX_LATERAL_ACCEL / speed).min(MAX_YAW_RATE) * (speed / 2.0).min(1.0)
        } else {
            0.0
        };
        self.yaw -= yaw_rate * DT;
        let target_lean = (speed * yaw_rate / GRAVITY).atan();
        let smooth = 1.0 - (-8.0 * DT).exp();
        self.state.lean += (target_lean - self.state.lean) * smooth;
        self.state.steer_angle +=
            (input.steer * 0.5 / (1.0 + speed * 0.4) - self.state.steer_angle) * smooth;

        let hop = self.was_preloaded && !input.preload && grounded;
        self.was_preloaded = input.preload;

        let rotation = Rotation::from_rotation_y(self.yaw);
        let forward = rotation * Vector::NEG_Z;
        let body = &mut self.world.bodies[self.bike];
        let vertical = if hop { HOP_SPEED } else { body.linvel().y };
        body.set_rotation(rotation, true);
        body.set_linvel(forward * speed + Vector::Y * vertical, true);
        self.world.step();

        self.state.speed = speed;
        self.state.grounded = grounded;
        self.tick += 1;
        if self.world.bodies[self.bike].translation().y < -20.0 {
            self.reset();
        }
    }

    /// Setzt das Bike an den Start zurück.
    pub fn reset(&mut self) {
        let body = &mut self.world.bodies[self.bike];
        body.set_position(spawn_pose(), true);
        body.set_linvel(Vector::ZERO, true);
        self.yaw = 0.0;
        self.was_preloaded = false;
        self.state = BikeState::default();
    }

    /// Lage des Bikes: Punkt auf dem Boden zwischen den Rädern, ohne Schräglage.
    pub fn bike_pose(&self) -> Pose {
        let p = self.world.bodies[self.bike].position();
        let mut translation = p.translation.to_array();
        translation[1] -= HALF_HEIGHT;
        Pose {
            translation,
            rotation: p.rotation.to_array(),
        }
    }

    pub fn state(&self) -> &BikeState {
        &self.state
    }

    /// Anzahl der bisher ausgeführten Takte.
    pub fn tick(&self) -> u64 {
        self.tick
    }
}

fn spawn_pose() -> RPose {
    RPose::from_parts(Vector::new(0.0, HALF_HEIGHT + 0.5, 0.0), Rotation::IDENTITY)
}
