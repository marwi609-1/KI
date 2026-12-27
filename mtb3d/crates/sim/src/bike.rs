//! Kräfte am Bike: Federung, Balance, Reifen, Pumpen, Luft und Sturz.
//!
//! Ein Starrkörper mit zwei Strahlen in einer Linie. Seitlich gibt das keinen Halt, deshalb
//! regelt der Fahrer die Schräglage aktiv. Kräfte greifen am Schwerpunkt an, nur das Nicken
//! entsteht aus den Hebelarmen der Räder. So stören sich Federung und Balance nicht.

use std::f32::consts::{PI, TAU};

use rapier3d::math::Vector;
use rapier3d::prelude::*;

use crate::{BikeSpec, BikeState, ControlInput, CrashReason, Drift, GRAVITY};

/// Kürzere Flüge zählen nicht als Sprung.
const MIN_FLIGHT: f32 = 0.15;
/// So lange nach dem letzten Bodenkontakt wirkt Abdrücken noch.
const COYOTE_TIME: f32 = 0.08;
/// Zeit für das Mittel der Trailneigung, gegen das Wellen gemessen werden.
const SLOPE_TIME: f32 = 1.2;
/// Neigung gegenüber dem Mittel, ab der Pumpen voll wirkt.
const FULL_PUMP_SLOPE: f32 = 0.13;
/// Ab hier gilt ein Backflip als fertig gedreht, den Rest richtet die Landehilfe.
const FLIP_DONE: f32 = TAU - 0.15;
/// So sanft endet die Drehung: Drehtempo je Radiant Rest, in 1/s.
const FLIP_EASE: f32 = 5.0;
/// Flacher als dieser Wert (Normale · oben) gilt als Wand und trägt das Rad nicht.
const WALL: f32 = 0.2;

/// Zustand des Fahrers zwischen den Takten.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rider {
    steer: f32,
    weight: f32,
    pedal: f32,
    brake: f32,
    preload: bool,
    release: bool,
    flip: bool,
    /// Seit dem Druck auf die Tricktaste gab es noch keinen Flip.
    flip_ready: bool,
    /// Die Drehung im laufenden Flug ist fertig.
    flipped: bool,
    crouch: f32,
    since_ground: f32,
    average_slope: Option<f32>,
}

fn approach(value: &mut f32, target: f32, step: f32) {
    *value += (target - *value).clamp(-step, step);
}

impl Rider {
    /// Glättet die Eingaben: Tasten kennen nur an und aus.
    pub fn read_input(&mut self, input: &ControlInput, spec: &BikeSpec, dt: f32) {
        let s = &spec.steering;
        // Gegenlenken geht so schnell wie Loslassen plus Einlenken, nicht sofort.
        let returning = input.steer.abs() < self.steer.abs() || input.steer * self.steer < 0.0;
        let time = if returning {
            s.return_time
        } else {
            s.rise_time
        };
        approach(&mut self.steer, input.steer, dt / time.max(0.01));
        approach(&mut self.weight, input.weight, dt / 0.15);
        approach(
            &mut self.brake,
            input.brake,
            dt / spec.brake.rise_time.max(0.01),
        );
        self.pedal = input.pedal;
        self.release = self.preload && !input.preload;
        self.preload = input.preload;
        self.flip_ready = input.flip && (self.flip_ready || !self.flip);
        self.flip = input.flip;
    }

    pub fn crash(&mut self, state: &mut BikeState, reason: CrashReason, impact: f32) {
        if state.crash.is_none() {
            state.crash = Some(reason);
            state.crash_time = 0.0;
            state.crash_impact = impact;
        }
    }
}

/// Bodenkontakt eines Rads.
struct Contact {
    normal: Vector,
    /// Kraft entlang der Normalen in Newton.
    load: f32,
    /// Vom Schwerpunkt zum Aufstandspunkt.
    lever: Vector,
}

/// Setzt alle Kräfte für einen Teilschritt und liefert das danach erwartete Tempo.
pub fn apply_forces(
    world: &mut PhysicsWorld,
    bike: RigidBodyHandle,
    spec: &BikeSpec,
    rider: &mut Rider,
    state: &mut BikeState,
    dt: f32,
) -> Vector {
    let (mass, inertia) = (spec.body.mass, spec.body.inertia);
    let weight = mass * GRAVITY;
    let body = &world.bodies[bike];
    let (p, q) = (body.translation(), *body.rotation());
    let (mut v, w) = (body.linvel(), body.angvel());
    let (up, fwd, right) = (q * Vector::Y, q * Vector::NEG_Z, q * Vector::X);

    // Tief gehen beim Halten, beim Loslassen schnell strecken.
    let crouch_before = rider.crouch;
    let crouching = rider.preload && state.crash.is_none();
    let (target, rate) = if crouching {
        (spec.pump.crouch_depth, 2.0)
    } else {
        (0.0, 1.6)
    };
    approach(&mut rider.crouch, target, rate * dt);
    if crouching {
        state.charge = (state.charge + dt / spec.pump.charge_time).min(1.0);
    }
    let crouch_rate = (rider.crouch - crouch_before) / dt;

    // Federung: je Rad ein Strahl vom Schwerpunkt aus nach unten.
    let sus = &spec.suspension;
    let reach = spec.body.com_height + sus.sag - rider.crouch;
    let shape = 1.0 + sus.progression * (sus.sag / sus.travel).powi(2);
    let stiffness = weight * 0.5 / (sus.sag * shape);
    let damper = 2.0 * (stiffness * mass * 0.5).sqrt();
    let mut contacts: [Option<Contact>; 2] = [None, None];
    for (i, side) in [1.0f32, -1.0].into_iter().enumerate() {
        let offset = fwd * (side * spec.body.wheelbase * 0.5);
        let ray = Ray::new(p + offset, -up);
        let filter = QueryFilter::default().exclude_rigid_body(bike);
        state.compression[i] = 0.0;
        let Some((_, hit)) = world.cast_ray_and_get_normal(&ray, reach, true, filter) else {
            continue;
        };
        let normal = if hit.normal.dot(up) < 0.0 {
            -hit.normal
        } else {
            hit.normal
        };
        let facing = normal.dot(up);
        if facing < WALL {
            continue;
        }
        let x = reach - hit.time_of_impact;
        // Einfedergeschwindigkeit aus der Bewegung zum Boden hin.
        let at_wheel = v + w.cross(offset);
        let closing = -at_wheel.dot(normal) / facing - crouch_rate;
        let damping = if closing > 0.0 {
            sus.compression_damping
        } else {
            sus.rebound_damping
        };
        let mut force = stiffness * x * (1.0 + sus.progression * (x / sus.travel).powi(2))
            + damping * damper * closing;
        if x > sus.travel {
            // Endanschlag: hart, aber stark gedämpft, damit nichts zurückspringt.
            force += 10.0 * stiffness * (x - sus.travel) + 2.0 * damper * closing.max(0.0);
        }
        state.compression[i] = x.min(sus.travel);
        let load = force.clamp(0.0, sus.max_load_g * weight * 0.5) * facing;
        contacts[i] = Some(Contact {
            normal,
            load,
            lever: offset - up * hit.time_of_impact,
        });
    }

    let mut force = Vector::ZERO;
    let mut alpha = Vector::ZERO;
    let mut normal = Vector::ZERO;
    let mut load = 0.0;
    for c in contacts.iter().flatten() {
        force += c.normal * c.load;
        load += c.load;
        normal += c.normal;
        alpha += right * (c.lever.cross(c.normal * c.load).dot(right) / inertia);
    }
    let grounded = contacts.iter().any(Option::is_some);
    let level = Vector::new(fwd.x, 0.0, fwd.z).normalize_or(Vector::NEG_Z);

    if grounded {
        let normal = normal.normalize_or(Vector::Y);
        if state.air_time > MIN_FLIGHT {
            land(spec, rider, state, normal, v, up, fwd, right);
        }
        state.air_time = 0.0;
        state.flip = None;
        rider.flipped = false;
        rider.since_ground = 0.0;
        if let Some(mut plan) = state.drift.filter(|_| state.crash.is_none()) {
            drift(
                spec, &mut plan, state, &mut force, &mut alpha, normal, p, v, w, up, fwd, dt,
            );
            state.drift = Some(plan);
        } else if state.crash.is_none() {
            ride(
                spec, rider, state, &mut force, &mut alpha, normal, load, v, w, up, fwd,
            );
        } else {
            // Nach dem Sturz rutscht das Bike aus.
            force -= v * (mass * 2.5);
            alpha -= w * 4.0;
        }
    } else {
        state.air_time += dt;
        rider.since_ground += dt;
        state.slide = 0.0;
        if state.crash.is_none() {
            // Erst nach dem Absprung, sonst löst schon jede Welle den Flip aus.
            if rider.flip_ready && state.flip.is_none() && rider.since_ground > COYOTE_TIME {
                rider.flip_ready = false;
                rider.flipped = false;
                state.flip = Some(0.0);
            }
            if let Some(turned) = &mut state.flip {
                *turned += w.dot(right) * dt;
                alpha += flip(spec, *turned, v, w, right);
                if *turned > FLIP_DONE {
                    state.flip = None;
                    rider.flipped = true;
                }
            } else {
                alpha += fly(world, bike, spec, rider, p, v, w, up, fwd, right, level);
            }
        }
    }

    // Pumpen und Springen: ein Impuls beim Loslassen.
    let slope = fwd.y;
    let average = rider.average_slope.get_or_insert(slope);
    if grounded {
        *average += (slope - *average) * (1.0 - (-dt / SLOPE_TIME).exp());
    }
    let relative = slope - *average;
    if std::mem::take(&mut rider.release) {
        if rider.since_ground < COYOTE_TIME && state.crash.is_none() {
            // Rückseite einer Welle (steiler bergab als im Mittel) bringt Tempo,
            // Vorderseite und Ebene bringen Höhe.
            let back = (-relative / FULL_PUMP_SLOPE).clamp(-1.0, 1.0);
            let gain = if back > 0.0 {
                spec.pump.pump_gain
            } else {
                spec.pump.pump_loss
            };
            let push = state.charge * back * gain;
            let jump = state.charge * spec.pump.jump_speed * (1.0 - 0.85 * back.max(0.0));
            v += fwd * push + (Vector::Y + up) * (0.5 * jump);
            state.last_pump = push;
        }
        state.charge = 0.0;
    }

    // Luftwiderstand. In der Luft gilt auch der Rollwiderstand weiter, sonst wäre Dauerhüpfen
    // schneller als Rollen.
    let rolling = if grounded {
        0.0
    } else {
        spec.drive.rolling_resistance * GRAVITY
    };
    force -= v * (v.length() * spec.drive.air_drag * mass);
    force -= v.normalize_or_zero() * (rolling * mass);

    if state.crash.is_none() && up.y < 0.2 && grounded {
        rider.crash(state, CrashReason::Tipped, v.length());
    }
    let flipping = state.flip.is_some();
    // Kopfüber zeigt das Vorderrad nach hinten, das Tempo bleibt.
    state.speed = if flipping { v.length() } else { v.dot(fwd) };
    state.grounded = grounded;
    state.crouch = rider.crouch;
    state.lean = if flipping { 0.0 } else { lean_of(up, level) };

    let body = &mut world.bodies[bike];
    body.set_linvel(v, true);
    body.reset_forces(true);
    body.reset_torques(true);
    body.add_force(force, true);
    body.add_torque(alpha * inertia, true);
    v + (force / mass - Vector::Y * GRAVITY) * dt
}

/// Schräglage um die waagerechte Fahrtrichtung, positiv = nach rechts.
fn lean_of(up: Vector, level: Vector) -> f32 {
    let side = level.cross(Vector::Y);
    up.dot(side).atan2(up.y)
}

/// Fahren am Boden: Schräglage, Kurve, Antrieb, Bremse.
#[allow(clippy::too_many_arguments)]
fn ride(
    spec: &BikeSpec,
    rider: &mut Rider,
    state: &mut BikeState,
    force: &mut Vector,
    alpha: &mut Vector,
    normal: Vector,
    load: f32,
    v: Vector,
    w: Vector,
    up: Vector,
    fwd: Vector,
) {
    let mass = spec.body.mass;
    let ahead = (fwd - normal * fwd.dot(normal)).normalize_or(fwd);
    let side = ahead.cross(normal);
    // Waagerechte Querrichtung, senkrecht zur Fahrt.
    let level_side = Vector::new(side.x, 0.0, side.z).normalize_or(side);
    let level_up = level_side.cross(ahead);
    let speed = v.dot(ahead);
    let sideways = v.dot(side);

    // Schräglage: Der Boden stützt, eine Steilkurve erhöht die Grenze, ein Querhang senkt sie.
    let st = &spec.steering;
    let bank = normal.dot(level_side).clamp(-0.9, 0.9).asin();
    let limit = |support: f32| (st.max_lean_deg.to_radians() + support).clamp(0.05, 1.15);
    let mut target = if rider.steer >= 0.0 {
        rider.steer * limit(bank)
    } else {
        rider.steer * limit(-bank)
    };
    let slow = (speed * speed / (st.min_radius * GRAVITY)).atan();
    target = target.clamp(-slow, slow);
    let lean = up.dot(level_side).atan2(up.dot(level_up));
    let roll = w.dot(ahead);
    *alpha += ahead
        * (st.lean_speed * st.lean_speed * (target - lean)
            - 2.0 * st.lean_damping * st.lean_speed * roll);

    // Die Kurve folgt überwiegend aus der tatsächlichen Schräglage, nicht direkt aus der Taste.
    let felt = lean + st.directness * (target - lean);
    let turn = GRAVITY * felt.clamp(-slow, slow).clamp(-1.2, 1.2).tan();
    let yaw_rate = -turn / speed.abs().max(1.0);
    *alpha += normal * ((yaw_rate - w.dot(normal)) / 0.05);
    state.steer_angle =
        (spec.body.wheelbase * turn / (speed * speed).max(4.0)).atan() + rider.steer * 0.12;

    // Reifen quer: Kurvenkraft, Hangabtrieb ausgleichen, Rutschen abbauen.
    let grip = spec.tires.grip * load.max(spec.tires.load_floor * mass * GRAVITY);
    let wanted =
        mass * (turn * level_side.dot(side) + GRAVITY * side.y - sideways / spec.tires.slide_time);
    let lateral = wanted.clamp(-grip, grip);
    state.slide = sideways;

    // Längs: Treten, Rollwiderstand, Bremse. Rückwärts rollt das Bike nie.
    let d = &spec.drive;
    let ratio = (speed / d.pedal_top_speed).max(0.0);
    let mut accel = rider.pedal * d.pedal_accel * (1.0 - ratio * ratio).max(0.0);
    let stop = (speed.abs() / 0.03).min(1.0) * speed.signum();
    let mut resist = d.rolling_resistance * GRAVITY + rider.brake * spec.brake.decel;
    if speed < 0.0 {
        resist += 6.0;
    }
    accel -= resist * stop;
    if speed.abs() < 0.3 && rider.brake > 0.1 {
        // Im Stand hält die Bremse auch am Hang.
        accel += GRAVITY * ahead.y - speed / 0.05;
    }
    let room = (grip * grip - lateral * lateral)
        .max(0.0)
        .sqrt()
        .max(0.35 * grip);
    let along = (mass * accel).clamp(-room, room);

    *force += side * lateral + ahead * along;
    let right = ahead.cross(up).normalize_or(side);
    // Bremsen drückt die Front, Treten entlastet sie. Gewicht verlagert der Fahrer.
    let nod = along * spec.body.com_height * spec.brake.pitch * (1.0 + 0.4 * rider.weight)
        - rider.weight * 0.16 * mass * GRAVITY;
    *alpha += right * (nod / spec.body.inertia);
}

/// So lange dauert es, bis das Bike quer steht, in Sekunden.
const SWING_TIME: f32 = 0.6;
/// Darunter steht das Bike, in m/s.
const STANDING: f32 = 0.35;
/// So weit darf der Schwerpunkt im Drift von der Bahnmitte weg, in Metern. Die Banden stehen bei
/// 5 m, das quer stehende Bike braucht einen davon. Dazu die Verzögerung davor in m/s².
const LANE_LIMIT: f32 = 3.6;
const CATCH_DECEL: f32 = 12.0;

/// Drift am Ziel: Das Bike stellt sich quer, der Fahrer lehnt sich gegen die Fahrt.
#[allow(clippy::too_many_arguments)]
fn drift(
    spec: &BikeSpec,
    plan: &mut Drift,
    state: &mut BikeState,
    force: &mut Vector,
    alpha: &mut Vector,
    normal: Vector,
    p: Vector,
    v: Vector,
    w: Vector,
    up: Vector,
    fwd: Vector,
    dt: f32,
) {
    let mass = spec.body.mass;
    let flat = |a: Vector| a - normal * a.dot(normal);
    let sliding = flat(v);
    let speed = sliding.length();
    let to = flat(Vector::from_array(plan.stop) - p);
    plan.time += dt;
    if speed > 1.0 {
        plan.travel = Vector::new(v.x, 0.0, v.z).normalize_or_zero().to_array();
    }
    let travel = flat(Vector::from_array(plan.travel)).normalize_or(fwd);
    let way = to.dot(travel);

    // Rutschen: am geplanten Punkt stehen, dabei sanft auf ihn zu halten.
    let mut decel = 0.0;
    let mut accel = if let Some(time) = &mut plan.stopped {
        *time += dt;
        sliding / -0.08
    } else {
        decel = (speed * speed / (2.0 * way.max(0.2))).clamp(2.5, 9.0);
        let aim = if way > 1.5 {
            to.normalize_or(travel)
        } else {
            travel
        };
        let across = aim * speed - sliding;
        let across = (across - travel * across.dot(travel)) / 0.4;
        if speed < STANDING {
            plan.stopped = Some(0.0);
        }
        across.clamp_length_max(5.0) - travel * decel
    };
    // Das Gefälle zählt schon mit.
    accel += flat(Vector::Y) * GRAVITY;
    accel = accel.clamp_length_max(spec.tires.grip * GRAVITY);
    // Vor den Banden abfangen, notfalls stärker, als Reifen es könnten.
    let right = Vector::from_array(plan.right);
    let across = plan.lane + (p - Vector::from_array(plan.stop)).dot(right);
    let outward = right * across.signum();
    let room = LANE_LIMIT - across.abs();
    let allowed = if room > 0.0 {
        (2.0 * CATCH_DECEL * room).sqrt()
    } else {
        4.0 * room
    };
    let excess = v.dot(outward) - allowed;
    if excess > 0.0 {
        accel -= outward * (excess / 0.08).min(3.0 * CATCH_DECEL);
    }
    *force += accel * mass;

    // Querstellen: Winkel der Nase zur Fahrt um die Bodennormale, positiv = nach links.
    let ahead = flat(fwd).normalize_or(fwd);
    let side = ahead.cross(normal);
    let t = (plan.time / SWING_TIME).min(1.0);
    let wanted = -plan.side * plan.angle * t * t * (3.0 - 2.0 * t);
    let turned = travel.cross(ahead).dot(normal).atan2(travel.dot(ahead));
    *alpha += normal * (12.0 * 12.0 * (wanted - turned) - 2.0 * 12.0 * w.dot(normal));

    // Gegen die Fahrt lehnen, im Stand nur noch leicht, dort trägt der Fuß.
    let broadside = travel.dot(side);
    let target = if plan.stopped.is_some() {
        -0.12 * broadside
    } else {
        -(decel / GRAVITY).atan() * 1.25 * broadside
    };
    let level_side = Vector::new(side.x, 0.0, side.z).normalize_or(side);
    let lean = up.dot(level_side).atan2(up.dot(level_side.cross(ahead)));
    *alpha += ahead * (7.0 * 7.0 * (target - lean) - 2.0 * 7.0 * w.dot(ahead));

    state.slide = v.dot(side);
    // Das Vorderrad zeigt dorthin, wohin das Bike rutscht.
    state.steer_angle = 0.5 * broadside * (speed / 4.0).min(1.0);
}

/// Prüft die Landung nach einem Flug.
#[allow(clippy::too_many_arguments)]
fn land(
    spec: &BikeSpec,
    rider: &mut Rider,
    state: &mut BikeState,
    normal: Vector,
    v: Vector,
    up: Vector,
    fwd: Vector,
    right: Vector,
) {
    let hit = -v.dot(normal);
    state.last_air_time = state.air_time;
    state.last_landing_speed = hit;
    state.landings += 1;
    let c = &spec.crash;
    let lean = normal.dot(right).atan2(normal.dot(up)).to_degrees().abs();
    let pitch = normal.dot(fwd).atan2(normal.dot(up)).to_degrees().abs();
    let flat = v - normal * v.dot(normal);
    let ahead = fwd - normal * fwd.dot(normal);
    let yaw = if flat.length() > 3.0 {
        flat.angle_between(ahead).to_degrees()
    } else {
        0.0
    };
    let reason = if hit > c.landing_speed {
        CrashReason::HardLanding
    } else if lean > c.lean_deg {
        CrashReason::LeanLanding
    } else if pitch > c.pitch_deg {
        CrashReason::PitchLanding
    } else if yaw > c.yaw_deg {
        CrashReason::SidewaysLanding
    } else {
        // Knapp zu wenig gedreht zählt auch, wenn die Landung hält. Ein Hüpfer mit gehaltener
        // Tricktaste ist dagegen kein Backflip.
        if rider.flipped || state.flip.is_some_and(|turned| turned > PI) {
            state.flips += 1;
        }
        return;
    };
    rider.crash(state, reason, hit);
}

/// Drehung in der Luft: Eingaben, sonst Ausrichtung an der voraussichtlichen Landung.
#[allow(clippy::too_many_arguments)]
fn fly(
    world: &PhysicsWorld,
    bike: RigidBodyHandle,
    spec: &BikeSpec,
    rider: &Rider,
    p: Vector,
    v: Vector,
    w: Vector,
    up: Vector,
    fwd: Vector,
    right: Vector,
    level: Vector,
) -> Vector {
    let air = &spec.air;
    let assist = air.landing_assist;
    let normal = landing_normal(world, bike, p, v).unwrap_or(Vector::Y);

    // Nicken: positives Drehen um `right` hebt die Front.
    let goal = (level - normal * level.dot(normal)).normalize_or(level);
    let pitch_error = fwd.cross(goal).dot(right).atan2(fwd.dot(goal));
    // Jede Eingabe hat sofort Vorrang vor der Hilfe.
    let hands_off = 1.0 - (4.0 * rider.weight.abs()).min(1.0);
    let pitch_rate = -rider.weight * air.pitch_rate_deg.to_radians()
        + hands_off * assist * (5.0 * pitch_error).clamp(-3.0, 3.0);

    // Drehen: ohne Eingabe zeigt das Vorderrad wieder in Flugrichtung.
    let course = Vector::new(v.x, 0.0, v.z);
    let yaw_error = if course.length() > 2.0 {
        level.cross(course).y.atan2(level.dot(course))
    } else {
        0.0
    };
    let yaw_rate = -rider.steer * air.yaw_rate_deg.to_radians()
        + (1.0 - (4.0 * rider.steer.abs()).min(1.0)) * assist * (4.0 * yaw_error).clamp(-2.0, 2.0);

    // Kippen: aufrecht zur Landung, mit etwas Schräglage in die Drehung hinein.
    let side = level.cross(Vector::Y);
    let bank = normal.dot(side).clamp(-0.6, 0.6) * assist;
    let roll_error = bank + rider.steer * 0.25 - lean_of(up, level);
    let roll_rate = (5.0 * roll_error).clamp(-3.0, 3.0);

    let wanted = right * pitch_rate + Vector::Y * yaw_rate + fwd * roll_rate;
    (wanted - w) / air.response
}

/// Backflip: volle Drehung nach hinten, die Querachse bleibt dabei waagerecht und quer zum Flug.
fn flip(spec: &BikeSpec, turned: f32, v: Vector, w: Vector, right: Vector) -> Vector {
    let rate = spec.air.flip_rate_deg.to_radians();
    let turn = (FLIP_EASE * (TAU - turned)).min(rate);
    let across = Vector::new(v.x, 0.0, v.z).cross(Vector::Y);
    let across = across.normalize_or(right);
    let wanted = right * turn + right.cross(across) * 5.0;
    (wanted - w) / spec.air.flip_response
}

/// Bodennormale dort, wo die Flugbahn den Boden trifft.
fn landing_normal(
    world: &PhysicsWorld,
    bike: RigidBodyHandle,
    p: Vector,
    v: Vector,
) -> Option<Vector> {
    const STEP: f32 = 0.12;
    let filter = QueryFilter::default().exclude_rigid_body(bike);
    let at = |t: f32| p + v * t - Vector::Y * (0.5 * GRAVITY * t * t);
    let mut from = p;
    for i in 1..=16 {
        // Etwas unter dem Schwerpunkt suchen, dort sind die Räder.
        let to = at(i as f32 * STEP);
        let ray = Ray::new(from, to - from - Vector::Y * 0.15);
        if let Some((_, hit)) = world.cast_ray_and_get_normal(&ray, 1.0, true, filter) {
            return (hit.normal.y > WALL).then_some(hit.normal);
        }
        from = to;
    }
    None
}
