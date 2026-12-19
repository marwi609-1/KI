//! Tests auf der Strecke „Steinbruch“: Absetzen, Untergründe, Respawn und eine ganze Runde
//! mit einem einfachen Autopiloten (Vorläufer der KI aus Phase 5).

use sim::track::{self, TrackObject};
use sim::{ControlInput, DT, Pose, Sim, SurfaceKind, TICK_HZ, VehicleParams, scenes};

fn steinbruch() -> Sim {
    let desc = track::builtin("steinbruch").expect("Steinbruch");
    Sim::new(&scenes::from_track(&desc), VehicleParams::pickup())
}

fn run(sim: &mut Sim, input: ControlInput, seconds: f32) {
    for _ in 0..(seconds * TICK_HZ as f32).round() as u32 {
        sim.step(&input);
    }
}

fn forward_xz(sim: &Sim) -> [f32; 2] {
    let [x, y, z, w] = sim.vehicle_pose().rotation;
    // Gedrehte −Z-Achse.
    let fx = -(2.0 * (x * z + w * y));
    let fz = -(1.0 - 2.0 * (x * x + y * y));
    let l = (fx * fx + fz * fz).sqrt().max(1e-6);
    [fx / l, fz / l]
}

fn up_y(sim: &Sim) -> f32 {
    let [x, _, z, _] = sim.vehicle_pose().rotation;
    1.0 - 2.0 * (x * x + z * z)
}

/// Lage bei Bogenlänge `s` und Querversatz `d`, Blick in Fahrtrichtung.
fn pose_on_track(sim: &Sim, s: f32, d: f32) -> Pose {
    let geo = sim.track().expect("Strecke");
    let smp = geo.centerline.at(s);
    sim::spot_pose(&track::Spot {
        position: smp.surface_point(d),
        yaw: smp.yaw(),
        s,
    })
}

fn surfaces(sim: &Sim) -> Vec<SurfaceKind> {
    sim.vehicle_state()
        .wheels
        .iter()
        .filter_map(|w| w.surface)
        .collect()
}

#[test]
fn truck_rests_on_the_start_grid() {
    let mut sim = steinbruch();
    run(&mut sim, ControlInput::default(), 2.0);
    let state = sim.vehicle_state();
    assert_eq!(state.grounded_wheels, 4);
    assert!(state.speed < 0.3, "rollt: {:.2} m/s", state.speed);
    assert!(surfaces(&sim).iter().all(|s| *s == SurfaceKind::Asphalt));
    // Startplatz hinter der Linie, Blick nach Norden (Start-Ziel-Gerade).
    let f = forward_xz(&sim);
    assert!(f[1] < -0.95, "Blickrichtung {f:?}");
}

#[test]
fn offroad_is_terrain_and_mud_patch_is_mud() {
    let mut sim = steinbruch();
    let geo = sim.track().expect("Strecke").clone();
    // 25 m neben der Mittellinie auf der Start-Ziel-Geraden: Gelände (Gras).
    let pose = pose_on_track(&sim, 30.0, -25.0);
    let smp = geo.centerline.at(30.0);
    let p = smp.surface_point(-25.0);
    let near = geo.centerline.nearest([p[0], p[2]]);
    assert!(near.distance > 20.0);
    sim.place_vehicle(
        Pose {
            translation: [p[0], pose.translation[1] + 3.0, p[2]],
            ..pose
        },
        0.0,
    );
    run(&mut sim, ControlInput::default(), 2.0);
    assert!(!surfaces(&sim).is_empty());
    assert!(surfaces(&sim).iter().all(|s| *s == SurfaceKind::Grass));

    // Mitte des Schlammfelds.
    let desc = track::builtin("steinbruch").expect("Steinbruch");
    let (s, length, offset) = desc
        .objects
        .iter()
        .find_map(|o| match o {
            TrackObject::Patch {
                s, length, offset, ..
            } => Some((*s, *length, *offset)),
            _ => None,
        })
        .expect("Schlammfeld");
    let pose = pose_on_track(&sim, s + length * 0.5, offset);
    sim.place_vehicle(pose, 0.0);
    run(&mut sim, ControlInput::default(), 1.5);
    assert!(
        surfaces(&sim).iter().all(|s| *s == SurfaceKind::Mud),
        "{:?}",
        surfaces(&sim)
    );
}

#[test]
fn reset_puts_truck_back_on_track_behind_its_position() {
    let mut sim = steinbruch();
    let geo = sim.track().expect("Strecke").clone();
    for s in [100.0, 330.0, 600.0] {
        // Neben der Strecke auf den Kopf gestellt.
        let mut pose = pose_on_track(&sim, s, 15.0);
        pose.rotation = [1.0, 0.0, 0.0, 0.0];
        pose.translation[1] += 2.0;
        sim.place_vehicle(pose, 0.0);
        run(&mut sim, ControlInput::default(), 1.0);
        sim.step(&ControlInput {
            reset: true,
            ..Default::default()
        });
        run(&mut sim, ControlInput::default(), 1.5);
        let p = sim.vehicle_pose().translation;
        let near = geo.centerline.nearest([p[0], p[2]]);
        assert!(
            near.distance < 3.0,
            "s = {s}: {:.1} m neben der Mitte",
            near.distance
        );
        let back = geo.centerline.wrap(s - near.s);
        assert!(back < 15.0, "s = {s}: Respawn bei {:.0} m", near.s);
        assert!(up_y(&sim) > 0.95);
        assert_eq!(sim.vehicle_state().grounded_wheels, 4);
        let dir = geo.centerline.at(near.s).dir;
        let f = forward_xz(&sim);
        assert!(
            f[0] * dir[0] + f[1] * dir[1] > 0.95,
            "Blickrichtung falsch bei s = {s}"
        );
    }
}

/// Einfacher Autopilot: Ziel auf der Mittellinie voraus, Tempo nach der Krümmung voraus.
struct Autopilot {
    hint: usize,
    last_s: f32,
    progress: f32,
}

impl Autopilot {
    fn new(sim: &Sim) -> Self {
        let geo = sim.track().expect("Strecke");
        let p = sim.vehicle_pose().translation;
        let near = geo.centerline.nearest([p[0], p[2]]);
        Self {
            hint: near.index,
            last_s: near.s,
            progress: 0.0,
        }
    }

    /// Liefert die Eingabe und den aktuellen Querversatz zur Mittellinie.
    fn drive(&mut self, sim: &Sim) -> (ControlInput, f32) {
        let line = &sim.track().expect("Strecke").centerline;
        let p = sim.vehicle_pose().translation;
        let near = line.nearest_near([p[0], p[2]], self.hint, 12);
        self.hint = near.index;
        let ds = line.wrap(near.s - self.last_s);
        self.progress += if ds < line.length * 0.5 {
            ds
        } else {
            ds - line.length
        };
        self.last_s = near.s;

        let v = sim.vehicle_state().forward_speed;
        let target = line.at(near.s + 6.0 + v * 0.45);
        let f = forward_xz(sim);
        let to = [target.pos[0] - p[0], target.pos[1] - p[2]];
        let angle = (f[0] * to[1] - f[1] * to[0]).atan2(f[0] * to[0] + f[1] * to[1]);
        let mut k_max: f32 = 0.0;
        let mut d = 0.0;
        while d < 20.0 + v * 2.0 {
            k_max = k_max.max(line.at(near.s + d).curvature.abs());
            d += 2.0;
        }
        let v_target = (6.5 / k_max.max(1e-3)).sqrt().min(29.0);
        let dv = v_target - v;
        (
            ControlInput {
                throttle: (dv * 0.6 + 0.2).clamp(0.0, 1.0),
                brake: (-dv * 0.4).clamp(0.0, 1.0),
                steer: (angle * 2.5).clamp(-1.0, 1.0),
                ..Default::default()
            },
            near.lateral,
        )
    }
}

#[test]
fn autopilot_completes_a_lap() {
    let mut sim = steinbruch();
    run(&mut sim, ControlInput::default(), 1.0);
    let length = sim.track().expect("Strecke").centerline.length;
    let mut ap = Autopilot::new(&sim);
    let mut t = 0.0;
    let mut off_track = 0.0;
    let mut max_air: f32 = 0.0;
    while ap.progress < length + 10.0 {
        let (input, lateral) = ap.drive(&sim);
        sim.step(&input);
        t += DT;
        let line = &sim.track().expect("Strecke").centerline;
        if lateral.abs() > line.at(ap.last_s).width * 0.5 + 1.0 {
            off_track += DT;
        }
        max_air = max_air.max(sim.vehicle_state().airborne_time);
        assert!(up_y(&sim) > 0.3, "umgekippt bei s = {:.0} m", ap.last_s);
        assert!(
            t < 120.0,
            "Runde nicht geschafft: {:.0} von {length:.0} m nach {t:.0} s (s = {:.0})",
            ap.progress,
            ap.last_s
        );
    }
    println!(
        "Runde in {t:.1} s ({:.0} km/h Schnitt), {off_track:.1} s neben der Fahrbahn, längster Flug {max_air:.2} s",
        length / t * 3.6
    );
    assert!(off_track < 3.0, "{off_track:.1} s neben der Fahrbahn");
    assert!(
        max_air > 0.3,
        "Kein Sprung über den Graben (längster Flug {max_air:.2} s)"
    );
}
