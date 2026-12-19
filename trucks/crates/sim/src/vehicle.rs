//! Arcade-Raycast-Fahrzeug.
//!
//! Das Chassis ist ein Rapier-Starrkörper (Quader). Räder haben keine eigenen Collider:
//! Jedes Rad tastet den Boden mit einem Strahl entlang der Chassis-Hochachse ab.
//! Daraus entstehen pro Rad:
//!
//! 1. **Federkraft** (Feder + Dämpfer) entlang der Chassis-Hochachse,
//! 2. **Seitenkraft**, die das Querrutschen abbaut (begrenzt durch Reibung × Radlast),
//! 3. **Längskraft** für Antrieb, Bremse und Rollwiderstand.
//!
//! Seiten- und Längsrichtung liegen in der **Bodenebene** (aus der Normalen des Treffers),
//! nicht in der Weltebene. So bleibt das Fahrverhalten an Hängen und in Steilkurven stabil
//! (Lehre aus dem Original, siehe PLAN.md, Fehler #4).
//!
//! Darüber liegt eine Arcade-Schicht: geschwindigkeitsabhängige Lenkung, Handbremse,
//! Anpresskraft, Anti-Roll, Luftsteuerung mit Selbstaufrichtung und Nitro.

use rapier3d::math::{Pose as RPose, Rotation, Vector};
use rapier3d::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{ControlInput, DT, SurfaceKind};

/// Alle Fahrzeugparameter. Quelle: `content/vehicles/<id>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VehicleParams {
    pub id: String,
    pub display_name: String,
    pub chassis: ChassisParams,
    pub suspension: SuspensionParams,
    pub tires: TireParams,
    pub engine: EngineParams,
    pub steering: SteeringParams,
    pub assists: AssistParams,
    pub nitro: NitroParams,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChassisParams {
    /// Masse in kg.
    pub mass: f32,
    /// Halbe Abmessungen des Chassis-Quaders (x = Breite, y = Höhe, z = Länge) in m.
    pub half_extents: [f32; 3],
    /// Schwerpunkt relativ zur Chassis-Mitte in m. Tief = kippt weniger.
    pub center_of_mass: [f32; 3],
    /// Faktor auf das Trägheitsmoment des Quaders. Größer = träger, stabiler.
    pub inertia_scale: f32,
    /// Reibung des Chassis-Colliders (Wände, andere Trucks).
    pub collider_friction: f32,
    /// Rückprall des Chassis-Colliders.
    pub collider_restitution: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuspensionParams {
    /// Halbe Spurweite in m (Abstand Radmitte zur Fahrzeugmitte).
    pub half_track: f32,
    /// Lage der Vorderachse in m (negativ = vorn).
    pub front_z: f32,
    /// Lage der Hinterachse in m.
    pub rear_z: f32,
    /// Höhe der Federaufnahme relativ zur Chassis-Mitte in m.
    pub attach_y: f32,
    /// Ungespannte Federlänge in m.
    pub rest_length: f32,
    pub wheel_radius: f32,
    /// Federrate pro Rad in N/m.
    pub stiffness: f32,
    /// Dämpfung pro Rad in N·s/m.
    pub damping: f32,
    /// Maximale Federkraft pro Rad in N (verhindert Katapulte bei harten Landungen).
    pub max_force: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TireParams {
    /// Wie schnell Querrutschen abgebaut wird, in 1/s.
    pub lateral_grip: f32,
    /// Maximale Seitenkraft als Vielfaches der Radlast.
    pub lateral_friction: f32,
    /// Maximale Antriebs-/Bremskraft als Vielfaches der Radlast.
    pub longitudinal_friction: f32,
    /// Faktor auf den Seitengrip der Hinterräder bei gezogener Handbremse.
    pub handbrake_rear_grip: f32,
    /// Rollwiderstand ohne Gas, in 1/s.
    pub rolling_resistance: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EngineParams {
    /// Höchstgeschwindigkeit in m/s.
    pub top_speed: f32,
    /// Beschleunigung aus dem Stand in m/s².
    pub accel: f32,
    /// Bremsverzögerung in m/s².
    pub brake_decel: f32,
    /// Höchstgeschwindigkeit rückwärts in m/s.
    pub reverse_top_speed: f32,
    /// Beschleunigung rückwärts in m/s².
    pub reverse_accel: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SteeringParams {
    /// Maximaler Lenkwinkel im Stand in Grad.
    pub max_angle_low_deg: f32,
    /// Querbeschleunigung in m/s², die voller Lenkeinschlag bei Tempo höchstens verlangt.
    /// Begrenzt den Lenkwinkel mit steigender Geschwindigkeit (Einspurmodell).
    pub max_lateral_accel: f32,
    /// Lenkgeschwindigkeit beim Einlenken in Grad/s.
    pub rate_deg: f32,
    /// Lenkgeschwindigkeit beim Zurückstellen zur Mitte in Grad/s.
    pub return_rate_deg: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AssistParams {
    /// Anpresskraft in N pro (m/s)².
    pub downforce: f32,
    /// Stabilisator-Steifigkeit pro Achse in N/m.
    pub anti_roll: f32,
    /// Gierstabilisierung am Boden in 1/s: baut Drehen über die vom Lenkwinkel
    /// vorgegebene Kurve hinaus ab. Mit Handbremse aus, damit Driften möglich bleibt.
    pub yaw_stability: f32,
    /// Gier-Beschleunigung in der Luft bei vollem Lenkeinschlag in rad/s².
    pub air_yaw_accel: f32,
    /// Stärke der Selbstaufrichtung in der Luft in 1/s².
    pub air_upright: f32,
    /// Dämpfung der Nick- und Rolldrehung in der Luft in 1/s.
    pub air_upright_damping: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NitroParams {
    /// Zusätzliche Antriebskraft während Nitro (0,4 = +40 %).
    pub accel_bonus: f32,
    /// Höchstgeschwindigkeit während Nitro in m/s.
    pub top_speed: f32,
    /// Dauer einer Ladung in s.
    pub duration: f32,
    /// Maximale Anzahl Ladungen.
    pub max_charges: u32,
}

impl VehicleParams {
    /// Liest Parameter aus JSON.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Schreibt Parameter als formatiertes JSON.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("Parameter sind immer serialisierbar")
    }

    /// Der Pickup aus `content/vehicles/pickup.json`.
    pub fn pickup() -> Self {
        Self::from_json(include_str!("../../../content/vehicles/pickup.json"))
            .expect("content/vehicles/pickup.json ist ungültig")
    }

    /// Lage der vier Federaufnahmen im Chassis-Koordinatensystem: VL, VR, HL, HR.
    pub fn wheel_attach_points(&self) -> [[f32; 3]; 4] {
        self.attach_vectors().map(|v| v.to_array())
    }

    pub(crate) fn attach_vectors(&self) -> [Vector; 4] {
        let s = &self.suspension;
        [
            Vector::new(-s.half_track, s.attach_y, s.front_z),
            Vector::new(s.half_track, s.attach_y, s.front_z),
            Vector::new(-s.half_track, s.attach_y, s.rear_z),
            Vector::new(s.half_track, s.attach_y, s.rear_z),
        ]
    }

    /// Ändert sich bei einem Parameterwechsel der Starrkörper (Masse, Form, Schwerpunkt)?
    pub(crate) fn body_differs(&self, other: &Self) -> bool {
        self.chassis != other.chassis
    }
}

/// Zustand eines Rades nach dem letzten Schritt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WheelState {
    pub grounded: bool,
    /// Abstand Federaufnahme bis Radmitte in m (für die Darstellung).
    pub suspension_length: f32,
    /// Einfederung in m (0 = ungespannt).
    pub compression: f32,
    /// Lenkwinkel in rad (+ = rechts).
    pub steer_angle: f32,
    /// Drehwinkel des Rades in rad (für die Darstellung).
    pub spin: f32,
    /// Radlast in N.
    pub load: f32,
    /// Quergeschwindigkeit am Aufstandspunkt in m/s (Rutschen).
    pub lateral_slip: f32,
    pub surface: Option<SurfaceKind>,
    /// Aufstandspunkt in Weltkoordinaten.
    pub contact_point: [f32; 3],
}

/// Fahrzeugzustand für Darstellung, HUD und Telemetrie.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleState {
    pub wheels: [WheelState; 4],
    /// Geschwindigkeit in Fahrtrichtung in m/s (negativ = rückwärts).
    pub forward_speed: f32,
    /// Betrag der Geschwindigkeit in der Ebene in m/s.
    pub speed: f32,
    pub grounded_wheels: u32,
    /// Zeit seit dem Abheben in s (0, wenn mindestens ein Rad Bodenkontakt hat).
    pub airborne_time: f32,
    pub nitro_charges: u32,
    /// Restdauer des laufenden Nitro-Schubs in s.
    pub nitro_remaining: f32,
    /// Bodenpunkt unter der Fahrzeugmitte (für den Schatten), falls innerhalb von 50 m.
    pub ground_below: Option<[f32; 3]>,
}

/// Das Fahrzeug in einer Simulation.
pub(crate) struct Vehicle {
    pub handle: RigidBodyHandle,
    pub params: VehicleParams,
    pub state: VehicleState,
    steer_angle: f32,
    prev_compression: [f32; 4],
    nitro_was_pressed: bool,
}

/// Trefferdaten eines Rad-Strahls.
struct WheelHit {
    toi: f32,
    normal: Vector,
    surface: SurfaceKind,
}

impl Vehicle {
    pub fn spawn(world: &mut PhysicsWorld, params: VehicleParams, pose: RPose) -> Self {
        let handle = insert_chassis(world, &params, pose);
        let charges = params.nitro.max_charges;
        Self {
            handle,
            params,
            state: VehicleState {
                nitro_charges: charges,
                ..Default::default()
            },
            steer_angle: 0.0,
            prev_compression: [0.0; 4],
            nitro_was_pressed: false,
        }
    }

    /// Setzt neue Parameter. Bei geändertem Chassis wird der Starrkörper ersetzt,
    /// Lage und Geschwindigkeit bleiben erhalten.
    pub fn set_params(&mut self, world: &mut PhysicsWorld, params: VehicleParams) {
        if params.body_differs(&self.params) {
            let body = &world.bodies[self.handle];
            let pose = *body.position();
            let linvel = body.linvel();
            let angvel = body.angvel();
            world.remove_body_with_colliders(self.handle, true);
            self.handle = insert_chassis(world, &params, pose);
            let body = &mut world.bodies[self.handle];
            body.set_linvel(linvel, true);
            body.set_angvel(angvel, true);
        }
        self.state.nitro_charges = self.state.nitro_charges.min(params.nitro.max_charges);
        self.params = params;
    }

    /// Setzt das Fahrzeug aufrecht und stehend an `pose` zurück und füllt Nitro auf.
    pub fn reset(&mut self, world: &mut PhysicsWorld, pose: RPose) {
        let body = &mut world.bodies[self.handle];
        body.set_position(pose, true);
        body.set_linvel(Vector::ZERO, true);
        body.set_angvel(Vector::ZERO, true);
        self.steer_angle = 0.0;
        self.prev_compression = [0.0; 4];
        self.state.nitro_charges = self.params.nitro.max_charges;
        self.state.nitro_remaining = 0.0;
        self.state.airborne_time = 0.0;
    }

    /// Berechnet alle Kräfte für den nächsten Physikschritt und wendet sie an.
    pub fn apply_forces(&mut self, world: &mut PhysicsWorld, input: &ControlInput) {
        let p = &self.params;
        let attach_local = p.attach_vectors();
        let ray_len = p.suspension.rest_length + p.suspension.wheel_radius;

        // 1. Lage lesen und Strahlen werfen (nur lesender Zugriff auf die Welt).
        let body = &world.bodies[self.handle];
        let pose = *body.position();
        let rot = pose.rotation;
        let up = rot * Vector::Y;
        let forward = rot * Vector::NEG_Z;
        let mass = body.mass();
        let filter = QueryFilter::default()
            .exclude_rigid_body(self.handle)
            .exclude_sensors();

        let attach_world: [Vector; 4] = attach_local.map(|a| pose.translation + rot * a);
        let hits: [Option<WheelHit>; 4] = attach_world.map(|origin| {
            let ray = Ray::new(origin, -up);
            world
                .cast_ray_and_get_normal(&ray, ray_len, true, filter)
                .map(|(collider, hit)| WheelHit {
                    toi: hit.time_of_impact,
                    normal: hit.normal,
                    surface: surface_of(world, collider),
                })
        });
        self.state.ground_below = world
            .cast_ray(
                &Ray::new(pose.translation, Vector::NEG_Y),
                50.0,
                true,
                filter,
            )
            .map(|(_, toi)| (pose.translation + Vector::NEG_Y * toi).to_array());

        let linvel = body.linvel();
        let forward_speed = linvel.dot(forward);
        let planar_speed = Vector::new(linvel.x, 0.0, linvel.z).length();
        let grounded = hits.iter().filter(|h| h.is_some()).count() as u32;

        // 2. Nitro.
        let nitro_pressed = input.nitro;
        if nitro_pressed
            && !self.nitro_was_pressed
            && self.state.nitro_remaining <= 0.0
            && self.state.nitro_charges > 0
        {
            self.state.nitro_charges -= 1;
            self.state.nitro_remaining = p.nitro.duration;
        }
        self.nitro_was_pressed = nitro_pressed;
        let nitro_active = self.state.nitro_remaining > 0.0;
        self.state.nitro_remaining = (self.state.nitro_remaining - DT).max(0.0);

        // 3. Lenkung: Grenzwinkel sinkt mit der Geschwindigkeit, Lenkrate begrenzt.
        // Grenzwinkel aus v² · tan(δ) / Radstand ≤ max_lateral_accel.
        let wheelbase = (p.suspension.rear_z - p.suspension.front_z).abs().max(0.1);
        let low = p.steering.max_angle_low_deg.to_radians();
        let max_angle = if planar_speed > 0.1 {
            (p.steering.max_lateral_accel * wheelbase / (planar_speed * planar_speed))
                .atan()
                .min(low)
        } else {
            low
        };
        let target = input.steer * max_angle;
        // Zur Mitte hin (oder über die Mitte hinweg) gilt die schnellere Rückstellrate.
        let returning = target.abs() < self.steer_angle.abs() || target * self.steer_angle < 0.0;
        let rate = if returning {
            p.steering.return_rate_deg
        } else {
            p.steering.rate_deg
        };
        let max_step = rate.to_radians() * DT;
        self.steer_angle += (target - self.steer_angle).clamp(-max_step, max_step);

        // 4. Antrieb als gewünschte Beschleunigung entlang der Fahrtrichtung.
        let surface_speed = if grounded > 0 {
            hits.iter()
                .flatten()
                .map(|h| h.surface.speed_factor())
                .sum::<f32>()
                / grounded as f32
        } else {
            1.0
        };
        let top_speed = if nitro_active {
            p.nitro.top_speed
        } else {
            p.engine.top_speed
        } * surface_speed;
        let accel_scale = if nitro_active {
            1.0 + p.nitro.accel_bonus
        } else {
            1.0
        };
        let mut drive_accel = 0.0;
        let mut braking = false;
        if input.throttle > 0.0 || nitro_active {
            let throttle = if nitro_active { 1.0 } else { input.throttle };
            let ratio = (forward_speed / top_speed).max(0.0);
            // Falloff (1 − v²/v_max²): kräftiger Antritt, weiches Erreichen der Höchstgeschwindigkeit.
            drive_accel = p.engine.accel * accel_scale * throttle * (1.0 - ratio * ratio).max(-0.5);
        }
        if input.brake > 0.0 {
            if forward_speed > 1.0 {
                braking = true;
            } else if input.throttle == 0.0 && !nitro_active {
                let ratio = (-forward_speed / p.engine.reverse_top_speed).max(0.0);
                drive_accel =
                    -p.engine.reverse_accel * input.brake * (1.0 - ratio * ratio).max(-0.5);
            }
        }

        // 5. Federkräfte und Anti-Roll.
        let mut compression = [0.0f32; 4];
        for (i, hit) in hits.iter().enumerate() {
            if let Some(h) = hit {
                compression[i] = (ray_len - h.toi).clamp(0.0, p.suspension.rest_length);
            }
        }
        let mut load = [0.0f32; 4];
        for i in 0..4 {
            if hits[i].is_none() {
                continue;
            }
            let comp_vel = (compression[i] - self.prev_compression[i]) / DT;
            let force = p.suspension.stiffness * compression[i] + p.suspension.damping * comp_vel;
            load[i] = force.clamp(0.0, p.suspension.max_force);
        }
        for (l, r) in [(0, 1), (2, 3)] {
            let roll = (compression[l] - compression[r]) * p.assists.anti_roll;
            if hits[l].is_some() {
                load[l] = (load[l] + roll).max(0.0);
            }
            if hits[r].is_some() {
                load[r] = (load[r] - roll).max(0.0);
            }
        }

        // 6. Kräfte pro Rad.
        let body = &mut world.bodies[self.handle];
        body.reset_forces(false);
        body.reset_torques(false);
        let quarter_mass = mass / 4.0;
        // Antrieb und Bremse nach Radlast verteilen: entlastete Räder bekommen weniger Kraft,
        // statt an ihrer Reibungsgrenze Kraft zu verschenken.
        let total_load: f32 = load.iter().sum();
        let share = |i: usize| {
            if total_load > 1.0 {
                load[i] / total_load
            } else {
                1.0 / grounded.max(1) as f32
            }
        };
        for i in 0..4 {
            let is_front = i < 2;
            let steer = if is_front { self.steer_angle } else { 0.0 };
            let wheel = &mut self.state.wheels[i];
            wheel.steer_angle = steer;
            let Some(hit) = &hits[i] else {
                wheel.grounded = false;
                wheel.suspension_length = p.suspension.rest_length;
                wheel.compression = 0.0;
                wheel.load = 0.0;
                wheel.lateral_slip = 0.0;
                wheel.surface = None;
                continue;
            };
            let contact = attach_world[i] - up * hit.toi;
            let n = hit.normal;
            // Lenkung rechts (+) = Drehung im Uhrzeigersinn von oben = negative Drehung um „oben“.
            let wheel_forward = Rotation::from_axis_angle(up, -steer) * forward;
            let f = (wheel_forward - n * wheel_forward.dot(n)).normalize_or_zero();
            let r = f.cross(n);
            let v = body.velocity_at_point(contact);
            let v_long = v.dot(f);
            let v_lat = v.dot(r);

            // Federkraft.
            body.add_force_at_point(up * load[i], attach_world[i], true);

            // Seitenkraft: baut Querrutschen ab, begrenzt durch Reibung × Last.
            let mut grip = p.tires.lateral_grip * hit.surface.grip_factor();
            if !is_front && input.handbrake {
                grip *= p.tires.handbrake_rear_grip;
            }
            let lat_limit = p.tires.lateral_friction * hit.surface.grip_factor() * load[i];
            let f_lat = (-v_lat * grip * quarter_mass).clamp(-lat_limit, lat_limit);

            // Längskraft: Antrieb (Allrad), Bremse oder Rollwiderstand.
            let long_limit = p.tires.longitudinal_friction * hit.surface.grip_factor() * load[i];
            let f_long = if braking {
                let brake = p.engine.brake_decel * input.brake * mass * share(i);
                -v_long.signum() * brake.min(v_long.abs() / DT * quarter_mass)
            } else if drive_accel != 0.0 {
                drive_accel * mass * share(i)
            } else {
                -v_long * p.tires.rolling_resistance * quarter_mass
            }
            .clamp(-long_limit, long_limit);

            body.add_force_at_point(r * f_lat + f * f_long, contact, true);

            wheel.grounded = true;
            wheel.compression = compression[i];
            wheel.suspension_length = (hit.toi - p.suspension.wheel_radius).max(0.0);
            wheel.load = load[i];
            wheel.lateral_slip = v_lat;
            wheel.surface = Some(hit.surface);
            wheel.contact_point = contact.to_array();
            wheel.spin += v_long / p.suspension.wheel_radius * DT;
        }
        self.prev_compression = compression;

        // 7. Arcade-Hilfen.
        if grounded >= 2 {
            body.add_force(
                -up * p.assists.downforce * forward_speed * forward_speed,
                true,
            );
        }
        if grounded >= 2 && !input.handbrake && p.assists.yaw_stability > 0.0 {
            // Gierrate, die der Lenkwinkel bei dieser Geschwindigkeit vorgibt (Einspurmodell),
            // positiv = im Uhrzeigersinn von oben. Nur das Drehen darüber hinaus wird gedämpft.
            let target = forward_speed * self.steer_angle.tan() / wheelbase;
            let mut angvel = body.angvel();
            let yaw = -angvel.dot(up);
            let excess = if yaw * target < 0.0 {
                yaw
            } else if yaw.abs() > target.abs() {
                yaw - target
            } else {
                0.0
            };
            let k = (p.assists.yaw_stability * DT).min(1.0);
            angvel += up * (excess * k);
            body.set_angvel(angvel, true);
        }
        if grounded == 0 {
            self.state.airborne_time += DT;
            let mut angvel = body.angvel();
            // Gieren per Lenkung (um die Welt-Hochachse).
            angvel.y += -input.steer * p.assists.air_yaw_accel * DT;
            // Selbstaufrichtung: Hochachse zur Welt-Hochachse drehen, Nicken und Rollen dämpfen.
            let correction = up.cross(Vector::Y) * p.assists.air_upright;
            let tilt_rate = Vector::new(angvel.x, 0.0, angvel.z);
            let delta = (correction - tilt_rate * p.assists.air_upright_damping) * DT;
            angvel.x += delta.x;
            angvel.z += delta.z;
            body.set_angvel(angvel, true);
            for w in &mut self.state.wheels {
                // Räder drehen in der Luft mit der letzten Geschwindigkeit weiter.
                w.spin += forward_speed / p.suspension.wheel_radius * DT;
            }
        } else {
            self.state.airborne_time = 0.0;
        }

        self.state.forward_speed = forward_speed;
        self.state.speed = planar_speed;
        self.state.grounded_wheels = grounded;
    }
}

fn insert_chassis(
    world: &mut PhysicsWorld,
    params: &VehicleParams,
    pose: RPose,
) -> RigidBodyHandle {
    let c = &params.chassis;
    let [hx, hy, hz] = c.half_extents;
    let (w, h, l) = (2.0 * hx, 2.0 * hy, 2.0 * hz);
    let m = c.mass;
    let inertia = Vector::new(
        m / 12.0 * (h * h + l * l),
        m / 12.0 * (w * w + l * l),
        m / 12.0 * (w * w + h * h),
    ) * c.inertia_scale;
    let rb = RigidBodyBuilder::dynamic()
        .pose(pose)
        .ccd_enabled(true)
        .can_sleep(false);
    let collider = ColliderBuilder::cuboid(hx, hy, hz)
        .mass_properties(MassProperties::new(
            Vector::from_array(c.center_of_mass),
            m,
            inertia,
        ))
        .friction(c.collider_friction)
        .restitution(c.collider_restitution);
    world.insert(rb, collider).0
}

fn surface_of(world: &PhysicsWorld, collider: ColliderHandle) -> SurfaceKind {
    world
        .colliders
        .get(collider)
        .map(|c| SurfaceKind::from_user_data(c.user_data))
        .unwrap_or_default()
}
