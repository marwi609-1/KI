//! Headless-Simulation des Spiels.
//!
//! Regeln (siehe `CLAUDE.md`):
//! - Kein Bevy. Die öffentliche API nutzt nur einfache Typen (`[f32; 3]`, `[f32; 4]`),
//!   damit `game` nicht von Rapiers Mathe-Typen abhängt.
//! - Fester Takt: [`Sim::step`] rückt immer genau [`DT`] Sekunden vor.
//! - Koordinaten: Meter, Y nach oben, Norden = −Z, Fahrzeug-Vorwärts = lokales −Z.
//!
//! Phase 1: Testszene mit Boden, Hindernissen und einem Testkörper in Truck-Größe,
//! der mit einfachen Kräften geschoben wird. Die echte Fahrphysik folgt in Phase 2.

use rapier3d::prelude::*;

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

/// Rolle eines Körpers, damit die Darstellung weiß, wie sie ihn zeichnen soll.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BodyRole {
    Ground,
    Obstacle,
    Player,
}

/// Form eines Körpers (für Darstellung und Debug-Gizmos).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Cuboid { half_extents: [f32; 3] },
}

/// Stabile ID eines Körpers innerhalb einer [`Sim`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BodyId(usize);

/// Beschreibung eines Körpers für die Darstellung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BodyDesc {
    pub id: BodyId,
    pub role: BodyRole,
    pub shape: Shape,
    pub pose: Pose,
}

struct Body {
    handle: RigidBodyHandle,
    role: BodyRole,
    shape: Shape,
}

/// Abmessungen des Testkörpers (entspricht dem Truck aus dem GDD: 4,5 m × 2,3 m).
pub const TEST_BODY_HALF_EXTENTS: [f32; 3] = [1.15, 0.75, 2.25];
/// Startposition des Testkörpers.
pub const TEST_BODY_SPAWN: [f32; 3] = [0.0, 4.0, 0.0];

const TEST_BODY_MASS: f32 = 1500.0;
/// Antriebsbeschleunigung des Testkörpers in m/s².
const TEST_DRIVE_ACCEL: f32 = 10.0;
/// Giermoment pro Lenkeinheit in N·m.
const TEST_STEER_TORQUE: f32 = 30_000.0;

/// Die Simulation einer Szene.
pub struct Sim {
    world: PhysicsWorld,
    bodies: Vec<Body>,
    player: BodyId,
    tick: u64,
}

impl Sim {
    /// Testszene für Phase 1: 200 m × 200 m Boden, einige Blöcke, ein Testkörper.
    pub fn test_scene() -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -9.81, 0.0);
        world.integration_parameters.dt = DT;

        let mut sim = Self {
            world,
            bodies: Vec::new(),
            player: BodyId(0),
            tick: 0,
        };

        // Boden: Oberkante bei y = 0.
        sim.add_fixed_cuboid(BodyRole::Ground, [100.0, 0.5, 100.0], [0.0, -0.5, 0.0], 0.8);

        // Hindernisse zur Orientierung und für Kollisionstests.
        let obstacles: [([f32; 3], [f32; 3]); 6] = [
            ([3.0, 1.0, 3.0], [15.0, 1.0, -20.0]),
            ([3.0, 1.0, 3.0], [-18.0, 1.0, -35.0]),
            ([10.0, 1.0, 1.0], [0.0, 1.0, -60.0]),
            ([1.0, 1.0, 10.0], [35.0, 1.0, 0.0]),
            ([1.0, 1.0, 10.0], [-35.0, 1.0, 0.0]),
            ([5.0, 1.5, 5.0], [20.0, 1.5, 30.0]),
        ];
        for (half, pos) in obstacles {
            sim.add_fixed_cuboid(BodyRole::Obstacle, half, pos, 0.6);
        }

        sim.player = sim.add_test_body();
        sim
    }

    fn add_fixed_cuboid(
        &mut self,
        role: BodyRole,
        half: [f32; 3],
        pos: [f32; 3],
        friction: f32,
    ) -> BodyId {
        let rb = RigidBodyBuilder::fixed().translation(Vector::from_array(pos));
        let collider = ColliderBuilder::cuboid(half[0], half[1], half[2]).friction(friction);
        let (handle, _) = self.world.insert(rb, collider);
        self.push_body(handle, role, Shape::Cuboid { half_extents: half })
    }

    fn add_test_body(&mut self) -> BodyId {
        let [hx, hy, hz] = TEST_BODY_HALF_EXTENTS;
        let volume = 8.0 * hx * hy * hz;
        let rb = RigidBodyBuilder::dynamic()
            .translation(Vector::from_array(TEST_BODY_SPAWN))
            .linear_damping(0.4)
            .angular_damping(3.0)
            .ccd_enabled(true)
            .can_sleep(false);
        let collider = ColliderBuilder::cuboid(hx, hy, hz)
            .density(TEST_BODY_MASS / volume)
            .friction(0.15)
            // Platzhalter rutscht auf jedem Untergrund gleich, unabhängig von dessen Reibung.
            .friction_combine_rule(CoefficientCombineRule::Min);
        let (handle, _) = self.world.insert(rb, collider);
        self.push_body(
            handle,
            BodyRole::Player,
            Shape::Cuboid {
                half_extents: TEST_BODY_HALF_EXTENTS,
            },
        )
    }

    fn push_body(&mut self, handle: RigidBodyHandle, role: BodyRole, shape: Shape) -> BodyId {
        self.bodies.push(Body {
            handle,
            role,
            shape,
        });
        BodyId(self.bodies.len() - 1)
    }

    /// Rückt die Simulation um genau einen Takt ([`DT`]) vor.
    pub fn step(&mut self, input: &ControlInput) {
        let input = input.clamped();
        let handle = self.bodies[self.player.0].handle;

        if input.reset {
            self.reset_player();
        }

        let body = &mut self.world.bodies[handle];
        body.reset_forces(false);
        body.reset_torques(false);

        let forward = *body.rotation() * Vector::new(0.0, 0.0, -1.0);
        let flat_forward = Vector::new(forward.x, 0.0, forward.z).normalize_or_zero();
        let drive = (input.throttle - input.brake) * TEST_DRIVE_ACCEL * body.mass();
        body.add_force(flat_forward * drive, true);
        // Lenkung rechts (+1) = im Uhrzeigersinn von oben = negative Drehung um Y.
        body.add_torque(
            Vector::new(0.0, -input.steer * TEST_STEER_TORQUE, 0.0),
            true,
        );

        self.world.step();
        self.tick += 1;
    }

    /// Setzt den Testkörper auf den Startpunkt zurück.
    pub fn reset_player(&mut self) {
        let handle = self.bodies[self.player.0].handle;
        let body = &mut self.world.bodies[handle];
        body.set_position(
            Pose3::from_translation(Vector::from_array(TEST_BODY_SPAWN)),
            true,
        );
        body.set_linvel(Vector::ZERO, true);
        body.set_angvel(Vector::ZERO, true);
    }

    /// Anzahl der bisher ausgeführten Takte.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Simulierte Zeit in Sekunden.
    pub fn time(&self) -> f64 {
        self.tick as f64 * f64::from(DT)
    }

    /// ID des vom Spieler gesteuerten Körpers.
    pub fn player(&self) -> BodyId {
        self.player
    }

    /// Lage eines Körpers.
    pub fn pose(&self, id: BodyId) -> Pose {
        let pos = self.world.bodies[self.bodies[id.0].handle].position();
        Pose {
            translation: pos.translation.to_array(),
            rotation: pos.rotation.to_array(),
        }
    }

    /// Lineare Geschwindigkeit eines Körpers in m/s.
    pub fn velocity(&self, id: BodyId) -> [f32; 3] {
        self.world.bodies[self.bodies[id.0].handle]
            .linvel()
            .to_array()
    }

    /// Alle Körper mit Rolle, Form und aktueller Lage.
    pub fn bodies(&self) -> impl Iterator<Item = BodyDesc> + '_ {
        self.bodies.iter().enumerate().map(|(i, b)| BodyDesc {
            id: BodyId(i),
            role: b.role,
            shape: b.shape,
            pose: self.pose(BodyId(i)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(sim: &mut Sim, input: ControlInput, seconds: f32) {
        let steps = (seconds * TICK_HZ as f32).round() as u32;
        for _ in 0..steps {
            sim.step(&input);
        }
    }

    #[test]
    fn test_body_falls_and_rests_on_ground() {
        let mut sim = Sim::test_scene();
        run(&mut sim, ControlInput::default(), 3.0);
        let pose = sim.pose(sim.player());
        let half_height = TEST_BODY_HALF_EXTENTS[1];
        assert!(
            (pose.translation[1] - half_height).abs() < 0.05,
            "y = {}, erwartet ≈ {half_height}",
            pose.translation[1]
        );
        let v = sim.velocity(sim.player());
        let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        assert!(speed < 0.05, "Körper ruht nicht: {speed} m/s");
    }

    #[test]
    fn throttle_moves_body_north() {
        let mut sim = Sim::test_scene();
        run(&mut sim, ControlInput::default(), 2.0);
        let start = sim.pose(sim.player()).translation;
        let gas = ControlInput {
            throttle: 1.0,
            ..Default::default()
        };
        run(&mut sim, gas, 1.5);
        let end = sim.pose(sim.player()).translation;
        assert!(end[2] < start[2] - 3.0, "z: {} -> {}", start[2], end[2]);
        assert!(
            (end[0] - start[0]).abs() < 0.5,
            "seitliche Drift: {}",
            end[0] - start[0]
        );
    }

    #[test]
    fn steering_right_turns_clockwise() {
        let mut sim = Sim::test_scene();
        run(&mut sim, ControlInput::default(), 2.0);
        let right = ControlInput {
            steer: 1.0,
            ..Default::default()
        };
        run(&mut sim, right, 0.5);
        let r = sim.pose(sim.player()).rotation;
        // Vorwärtsvektor (lokal −Z) zeigt nach Rechtsdrehung Richtung +X.
        let q = Rot3::from_array(r);
        let forward = q * Vector::new(0.0, 0.0, -1.0);
        assert!(forward.x > 0.1, "Vorwärts = {forward:?}");
    }

    #[test]
    fn simulation_is_deterministic() {
        let inputs = [
            ControlInput {
                throttle: 1.0,
                steer: 0.3,
                ..Default::default()
            },
            ControlInput {
                brake: 1.0,
                steer: -1.0,
                ..Default::default()
            },
        ];
        let mut a = Sim::test_scene();
        let mut b = Sim::test_scene();
        for i in 0..600 {
            let input = inputs[(i / 90) % inputs.len()];
            a.step(&input);
            b.step(&input);
        }
        assert_eq!(a.pose(a.player()), b.pose(b.player()));
        assert_eq!(a.tick(), 600);
    }

    #[test]
    fn reset_returns_to_spawn() {
        let mut sim = Sim::test_scene();
        run(
            &mut sim,
            ControlInput {
                throttle: 1.0,
                ..Default::default()
            },
            3.0,
        );
        sim.step(&ControlInput {
            reset: true,
            ..Default::default()
        });
        let p = sim.pose(sim.player()).translation;
        assert!((p[2] - TEST_BODY_SPAWN[2]).abs() < 0.1, "z = {}", p[2]);
    }

    #[test]
    fn body_list_matches_scene() {
        let sim = Sim::test_scene();
        let roles: Vec<_> = sim.bodies().map(|b| b.role).collect();
        assert_eq!(roles.iter().filter(|r| **r == BodyRole::Ground).count(), 1);
        assert_eq!(roles.iter().filter(|r| **r == BodyRole::Player).count(), 1);
        assert!(roles.iter().filter(|r| **r == BodyRole::Obstacle).count() >= 1);
    }
}
