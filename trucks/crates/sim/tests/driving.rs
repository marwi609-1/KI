//! Fahrtests mit Zielwerten aus dem GDD (Abschnitt 4).
//!
//! Die Tests prüfen messbare Eigenschaften, nicht das Fahrgefühl. Das beurteilt der Mensch.
//! Toleranzbänder sind bewusst breit: Sie sollen grobe Regressionen beim Tuning fangen.

use sim::scenes::{self, SPAWN};
use sim::{ControlInput, DT, Pose, SceneDesc, Sim, SurfaceKind, TICK_HZ, VehicleParams};

fn sim(scene: &SceneDesc) -> Sim {
    Sim::new(scene, VehicleParams::pickup())
}

fn run(sim: &mut Sim, input: ControlInput, seconds: f32) {
    for _ in 0..(seconds * TICK_HZ as f32).round() as u32 {
        sim.step(&input);
    }
}

fn gas(t: f32) -> ControlInput {
    ControlInput {
        throttle: t,
        ..Default::default()
    }
}

fn up_y(sim: &Sim) -> f32 {
    let [x, _, z, _] = sim.vehicle_pose().rotation;
    // Y-Komponente der gedrehten Hochachse.
    1.0 - 2.0 * (x * x + z * z)
}

fn yaw(sim: &Sim) -> f32 {
    let [x, y, z, w] = sim.vehicle_pose().rotation;
    // Vorwärtsvektor (−Z) gedreht, Winkel in der Ebene.
    let fx = -(2.0 * (x * z + w * y));
    let fz = -(1.0 - 2.0 * (x * x + y * y));
    fx.atan2(-fz)
}

fn settle(sim: &mut Sim) {
    run(sim, ControlInput::default(), 2.0);
}

fn accelerate_to(sim: &mut Sim, speed: f32, max_seconds: f32) -> f32 {
    let mut t = 0.0;
    while sim.vehicle_state().forward_speed < speed && t < max_seconds {
        sim.step(&gas(1.0));
        t += DT;
    }
    t
}

#[test]
fn pickup_json_roundtrip() {
    let p = VehicleParams::pickup();
    assert_eq!(VehicleParams::from_json(&p.to_json()).unwrap(), p);
}

#[test]
fn rests_on_suspension() {
    let mut s = sim(&scenes::flat());
    run(&mut s, ControlInput::default(), 3.0);
    let st = s.vehicle_state();
    assert_eq!(st.grounded_wheels, 4);
    assert!(st.speed < 0.05, "rollt: {} m/s", st.speed);
    assert!(up_y(&s) > 0.999, "schief: {}", up_y(&s));
    let y = s.vehicle_pose().translation[1];
    assert!((0.9..1.4).contains(&y), "Chassis-Höhe {y}");
}

#[test]
fn top_speed_matches_gdd() {
    let mut s = sim(&scenes::flat());
    settle(&mut s);
    run(&mut s, gas(1.0), 15.0);
    let v = s.vehicle_state().forward_speed;
    assert!(
        (28.5..=30.5).contains(&v),
        "Höchstgeschwindigkeit {v} m/s, Ziel 30"
    );
}

#[test]
fn acceleration_time_matches_gdd() {
    let mut s = sim(&scenes::flat());
    settle(&mut s);
    let t = accelerate_to(&mut s, 27.0, 10.0);
    assert!(
        (2.0..=4.0).contains(&t),
        "0 → 27 m/s in {t:.2} s, Ziel ca. 3 s"
    );
}

#[test]
fn braking_distance_matches_gdd() {
    let mut s = sim(&scenes::flat());
    settle(&mut s);
    run(&mut s, gas(1.0), 15.0);
    let start = s.vehicle_pose().translation;
    let brake = ControlInput {
        brake: 1.0,
        ..Default::default()
    };
    let mut t = 0.0;
    while s.vehicle_state().forward_speed > 0.5 && t < 10.0 {
        s.step(&brake);
        t += DT;
    }
    let end = s.vehicle_pose().translation;
    let d = ((end[0] - start[0]).powi(2) + (end[2] - start[2]).powi(2)).sqrt();
    assert!(
        (18.0..=32.0).contains(&d),
        "Bremsweg {d:.1} m, Ziel ca. 25 m"
    );
}

#[test]
fn nitro_boosts_and_uses_charge() {
    let mut s = sim(&scenes::flat());
    settle(&mut s);
    run(&mut s, gas(1.0), 12.0);
    let charges = s.vehicle_state().nitro_charges;
    let nitro = ControlInput {
        throttle: 1.0,
        nitro: true,
        ..Default::default()
    };
    run(&mut s, nitro, 1.5);
    let v = s.vehicle_state().forward_speed;
    assert_eq!(s.vehicle_state().nitro_charges, charges - 1);
    assert!(v > 33.0, "mit Nitro nur {v} m/s");
    // Gedrückt halten startet keine zweite Ladung.
    run(&mut s, nitro, 0.5);
    assert_eq!(s.vehicle_state().nitro_charges, charges - 1);
}

#[test]
fn turning_circle_matches_gdd() {
    let mut s = sim(&scenes::flat());
    settle(&mut s);
    let mut points = Vec::new();
    for i in 0..(10 * TICK_HZ) {
        let v = s.vehicle_state().forward_speed;
        let input = ControlInput {
            throttle: ((5.0 - v) * 0.5).clamp(0.0, 1.0),
            brake: if v > 6.0 { 0.5 } else { 0.0 },
            steer: 1.0,
            ..Default::default()
        };
        s.step(&input);
        if i > 5 * TICK_HZ {
            let p = s.vehicle_pose().translation;
            points.push((p[0], p[2]));
        }
    }
    let mut diameter: f32 = 0.0;
    for a in &points {
        for b in &points {
            diameter = diameter.max(((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt());
        }
    }
    assert!(
        (6.0..=16.0).contains(&diameter),
        "Wendekreis {diameter:.1} m, Ziel ca. 10 m"
    );
}

#[test]
fn handbrake_turns_tighter_at_speed() {
    let yaw_change = |handbrake: bool| {
        let mut s = sim(&scenes::flat());
        settle(&mut s);
        accelerate_to(&mut s, 20.0, 10.0);
        let start = yaw(&s);
        run(
            &mut s,
            ControlInput {
                throttle: 0.5,
                steer: 1.0,
                handbrake,
                ..Default::default()
            },
            0.8,
        );
        (yaw(&s) - start).abs()
    };
    let normal = yaw_change(false);
    let drift = yaw_change(true);
    assert!(
        drift > normal * 1.15,
        "Handbremse {drift:.2} rad vs. normal {normal:.2} rad"
    );
}

#[test]
fn steering_right_turns_clockwise() {
    let mut s = sim(&scenes::flat());
    settle(&mut s);
    accelerate_to(&mut s, 10.0, 5.0);
    run(
        &mut s,
        ControlInput {
            throttle: 0.5,
            steer: 1.0,
            ..Default::default()
        },
        1.0,
    );
    // Im Uhrzeigersinn von oben: Fahrtrichtung dreht von Norden (−Z) nach Osten (+X).
    assert!(
        s.vehicle_velocity()[0] > 1.0,
        "v = {:?}",
        s.vehicle_velocity()
    );
}

/// Fährt in der flachen Welt auf etwa `speed` und hält das Tempo, Lenkung je Takt aus `steer(t)`.
fn cruise_with(speed: f32, seconds: f32, steer: impl Fn(f32) -> f32) -> Sim {
    let mut s = sim(&scenes::flat());
    settle(&mut s);
    let hold = |s: &Sim, steer: f32| {
        let dv = speed - s.vehicle_state().forward_speed;
        ControlInput {
            throttle: (dv * 0.5 + 0.3).clamp(0.0, 1.0),
            brake: (-dv * 0.3).clamp(0.0, 1.0),
            steer,
            ..Default::default()
        }
    };
    for _ in 0..(8 * TICK_HZ) {
        let c = hold(&s, 0.0);
        s.step(&c);
    }
    for i in 0..(seconds * TICK_HZ as f32) as u32 {
        let c = hold(&s, steer(i as f32 * DT));
        s.step(&c);
    }
    s
}

fn heading(s: &Sim) -> f32 {
    let v = s.vehicle_velocity();
    v[0].atan2(-v[2]).to_degrees()
}

#[test]
fn short_steer_tap_changes_course_gently() {
    // Ein Tastendruck von 0,1 s bei 72 km/h soll den Kurs nur leicht ändern
    // (vor der Abstimmung nach dem ersten Fahrtest waren es 6,5°).
    let s = cruise_with(20.0, 1.6, |t| if t < 0.1 { 1.0 } else { 0.0 });
    let change = heading(&s);
    assert!(
        (0.3..=3.0).contains(&change),
        "Kurswechsel {change:.1}°, Ziel ca. 1–2°"
    );
}

#[test]
fn full_steer_at_speed_turns_without_spinning() {
    // Volle Lenkung bei 72 km/h: deutliche Kurve, aber nur leichtes Rutschen am Heck.
    let s = cruise_with(20.0, 3.0, |_| 1.0);
    let yaw_rate = -s.vehicle_angular_velocity()[1].to_degrees();
    let w = s.vehicle_state().wheels;
    let rear_slip = (w[2].lateral_slip.abs() + w[3].lateral_slip.abs()) / 2.0;
    assert!(
        (12.0..=40.0).contains(&yaw_rate),
        "Gierrate {yaw_rate:.0} °/s"
    );
    assert!(rear_slip < 4.0, "Heck rutscht {rear_slip:.1} m/s");
    assert!(
        s.vehicle_state().forward_speed > 15.0,
        "Tempo bricht ein: {:.1} m/s",
        s.vehicle_state().forward_speed
    );
}

#[test]
fn wall_at_nitro_speed_does_not_tunnel() {
    let mut scene = scenes::flat();
    scene
        .statics
        .push(scenes::wall([0.0, -200.0], [20.0, 1.5, 0.5], 0.0));
    let mut s = sim(&scene);
    settle(&mut s);
    run(
        &mut s,
        ControlInput {
            throttle: 1.0,
            nitro: true,
            ..Default::default()
        },
        15.0,
    );
    let p = s.vehicle_pose().translation;
    assert!(p[2] > -200.0, "durch die Wand: z = {}", p[2]);
    assert!(p[1] < 4.0, "über die Wand: y = {}", p[1]);
}

#[test]
fn big_ramp_jump_lands_on_wheels() {
    let mut s = sim(&scenes::test_course());
    s.place_vehicle(Pose::at([30.0, 1.2, -70.0], 0.0), 24.0);
    let mut max_air = 0.0f32;
    for _ in 0..(6 * TICK_HZ) {
        s.step(&gas(0.6));
        max_air = max_air.max(s.vehicle_state().airborne_time);
    }
    assert!(max_air > 0.5, "kein Sprung, Flugzeit {max_air:.2} s");
    assert!(up_y(&s) > 0.95, "nicht aufrecht: {}", up_y(&s));
    assert_eq!(s.vehicle_state().grounded_wheels, 4);
}

#[test]
fn gap_jump_clears_gap() {
    let mut s = sim(&scenes::test_course());
    s.place_vehicle(Pose::at([60.0, 1.2, 10.0], 0.0), 26.0);
    for _ in 0..(5 * TICK_HZ) {
        s.step(&gas(1.0));
        if s.vehicle_pose().translation[2] < -100.0 {
            break;
        }
    }
    let p = s.vehicle_pose().translation;
    assert!(p[2] < -95.0, "Lücke nicht überquert: z = {}", p[2]);
    assert!(p[1] > 2.5, "in die Lücke gefallen: y = {}", p[1]);
    assert!(up_y(&s) > 0.9, "nicht aufrecht: {}", up_y(&s));
}

#[test]
fn mud_limits_top_speed() {
    let mut scene = scenes::flat();
    scene.statics.push(scenes::surface_patch(
        [0.0, -500.0],
        [50.0, 600.0],
        SurfaceKind::Mud,
    ));
    let mut s = sim(&scene);
    settle(&mut s);
    run(&mut s, gas(1.0), 15.0);
    let v = s.vehicle_state().forward_speed;
    assert!(
        (18.0..23.0).contains(&v),
        "Schlamm-Höchsttempo {v} m/s, Ziel ca. 21"
    );
    assert_eq!(s.vehicle_state().wheels[0].surface, Some(SurfaceKind::Mud));
}

#[test]
fn reset_restores_spawn_and_nitro() {
    let mut s = sim(&scenes::flat());
    settle(&mut s);
    run(
        &mut s,
        ControlInput {
            throttle: 1.0,
            nitro: true,
            ..Default::default()
        },
        3.0,
    );
    s.step(&ControlInput {
        reset: true,
        ..Default::default()
    });
    let p = s.vehicle_pose().translation;
    assert!((p[2] - SPAWN[2]).abs() < 0.2, "z = {}", p[2]);
    assert_eq!(
        s.vehicle_state().nitro_charges,
        s.vehicle_params().nitro.max_charges
    );
}

#[test]
fn simulation_is_deterministic() {
    let script = |i: u32| ControlInput {
        throttle: if (i / 120).is_multiple_of(2) {
            1.0
        } else {
            0.3
        },
        steer: ((i as f32) * 0.02).sin(),
        handbrake: (i / 200) % 3 == 1,
        nitro: i == 300,
        ..Default::default()
    };
    let mut a = sim(&scenes::test_course());
    let mut b = sim(&scenes::test_course());
    for i in 0..900 {
        a.step(&script(i));
        b.step(&script(i));
    }
    assert_eq!(a.vehicle_pose(), b.vehicle_pose());
    assert_eq!(a.vehicle_state(), b.vehicle_state());
}

#[test]
fn param_change_keeps_motion() {
    let mut s = sim(&scenes::flat());
    settle(&mut s);
    run(&mut s, gas(1.0), 3.0);
    let v_before = s.vehicle_state().forward_speed;
    let mut p = s.vehicle_params().clone();
    p.chassis.mass = 1800.0;
    s.set_vehicle_params(p);
    s.step(&gas(1.0));
    let v_after = s.vehicle_state().forward_speed;
    assert!((v_after - v_before).abs() < 1.0, "{v_before} → {v_after}");
    assert_eq!(s.vehicle_params().chassis.mass, 1800.0);
}
