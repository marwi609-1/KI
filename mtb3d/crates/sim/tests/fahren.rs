//! Fahrtests aus PLAN.md, Phase 1. Sie prüfen Verhalten, nicht das Fahrgefühl.

use sim::{
    Autopilot, BikeSpec, ControlInput, CrashReason, Pose, Sim, TICK_HZ,
    track::testhang::{build, flat, start_of},
};

const NONE: ControlInput = ControlInput {
    steer: 0.0,
    weight: 0.0,
    pedal: 0.0,
    brake: 0.0,
    preload: false,
    flip: false,
    reset: false,
};

fn ticks(seconds: f32) -> u32 {
    (seconds * TICK_HZ as f32).round() as u32
}

fn run(sim: &mut Sim, seconds: f32, input: ControlInput) {
    for _ in 0..ticks(seconds) {
        sim.step(&input);
    }
}

fn plain(length: f32) -> Sim {
    Sim::new(flat(length), BikeSpec::default())
}

/// Aufrecht nach Norden, Schwerpunkt `height` über der Ebene, leicht gedreht.
fn drop_in(sim: &mut Sim, height: f32, velocity: [f32; 3], axis: [f32; 3], degrees: f32) {
    let (sin, cos) = (degrees.to_radians() * 0.5).sin_cos();
    let pose = Pose {
        translation: [0.0, height, -20.0],
        rotation: [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos],
    };
    sim.place(pose, velocity);
}

/// Name des Segments, in dem das Bike gerade ist, über die Checkpoints.
fn checkpoint(sim: &Sim, name: &str) -> usize {
    let list = &sim.course().checkpoints;
    list.iter().position(|c| c.name == name).unwrap()
}

#[test]
fn steht_ruhig_und_kippt_nicht() {
    let mut s = plain(60.0);
    run(&mut s, 5.0, NONE);
    let y = s.bike_pose().translation[1];
    assert!((y - s.spec().body.com_height).abs() < 0.02, "Höhe {y}");
    assert!(s.state().lean.abs() < 0.01 && s.state().speed.abs() < 0.05);
    assert_eq!(s.state().crash, None);
}

#[test]
fn rollt_geradeaus() {
    let mut s = plain(200.0);
    run(&mut s, 15.0, ControlInput { pedal: 1.0, ..NONE });
    let (along, across) = s.progress();
    assert!(along > 90.0 && across.abs() < 0.05, "s {along}, u {across}");
    assert!(s.state().lean.abs() < 0.01);
    // Treten allein bringt höchstens rund 30 km/h.
    assert!((7.0..9.0).contains(&s.state().speed), "{}", s.state().speed);
}

#[test]
fn bremsweg_aus_10_ms() {
    let mut s = plain(120.0);
    drop_in(&mut s, 0.96, [0.0, 0.0, -10.0], [1.0, 0.0, 0.0], 0.0);
    let start = s.bike_pose().translation[2];
    run(&mut s, 3.0, ControlInput { brake: 1.0, ..NONE });
    let way = start - s.bike_pose().translation[2];
    assert!(s.state().speed.abs() < 0.05);
    assert!((6.0..11.0).contains(&way), "Bremsweg {way}");
    assert_eq!(s.state().crash, None);
}

#[test]
fn lenkt_in_beide_richtungen_gleich() {
    let drive = |steer: f32| {
        let mut s = plain(120.0);
        drop_in(&mut s, 0.96, [0.0, 0.0, -9.0], [1.0, 0.0, 0.0], 0.0);
        run(&mut s, 0.8, ControlInput { steer, ..NONE });
        (s.bike_pose().translation[0], s.state().lean.to_degrees())
    };
    let ((right, lean_r), (left, lean_l)) = (drive(1.0), drive(-1.0));
    assert!(
        right > 1.0 && lean_r > 30.0,
        "x {right}, Schräglage {lean_r}"
    );
    assert!((right + left).abs() < 0.05 && (lean_r + lean_l).abs() < 0.5);
}

#[test]
fn kurzer_tastendruck_ist_kleine_korrektur() {
    let mut s = plain(120.0);
    drop_in(&mut s, 0.96, [0.0, 0.0, -10.0], [1.0, 0.0, 0.0], 0.0);
    run(&mut s, 0.08, ControlInput { steer: 1.0, ..NONE });
    let mut most = 0.0f32;
    for _ in 0..ticks(1.0) {
        s.step(&NONE);
        most = most.max(s.state().lean.to_degrees());
    }
    assert!((1.0..15.0).contains(&most), "Schräglage {most}");
    assert!(s.state().lean.abs() < 0.01, "richtet sich wieder auf");
}

#[test]
fn autopilot_faehrt_den_testhang_ohne_sturz() {
    // Langsam reicht der Schwung nicht über den Double, das ist gewollt.
    for max_speed in [12.0, 14.0, 16.0] {
        let mut s = Sim::default();
        let pilot = Autopilot {
            max_speed,
            ..Default::default()
        };
        let end = s.course().length - 25.0;
        for _ in 0..ticks(90.0) {
            let input = pilot.drive(&s);
            s.step(&input);
            assert_eq!(
                s.state().crash,
                None,
                "Tempo {max_speed}, s {:.1}",
                s.progress().0
            );
            if s.progress().0 > end {
                break;
            }
        }
        assert!(
            s.progress().0 > end,
            "Tempo {max_speed}: nur bis {:.0}",
            s.progress().0
        );
        assert_eq!(s.checkpoint(), s.course().checkpoints.len() - 1);
    }
}

#[test]
fn steilkurve_haelt_hoeheres_tempo_als_die_ebene() {
    // Eine 24-m-Kurve mit 16 m/s braucht 47 Grad, auf der Ebene ist bei 46 Schluss.
    let mut s = Sim::default();
    let cp = checkpoint(&s, "Anlauf Steilkurve");
    s.go_to_checkpoint(cp, 16.0);
    let pilot = Autopilot {
        max_speed: 16.5,
        ..Default::default()
    };
    let mut widest = 0.0f32;
    while s.progress().0 < start_of("Anlauf Table") {
        let input = pilot.drive(&s);
        s.step(&input);
        widest = widest.max(s.progress().1.abs());
        assert_eq!(s.state().crash, None);
    }
    assert!(widest < 5.0, "Abstand von der Mitte {widest}");
}

/// Fährt die Wellenbahn ohne Treten und drückt nach der Regel `push` ab.
fn pump_track(push: impl Fn(f32, f32) -> bool) -> f32 {
    let mut s = Sim::default();
    let cp = checkpoint(&s, "Wellenbahn");
    s.go_to_checkpoint(cp, 6.0);
    let start = s.progress().0;
    for _ in 0..ticks(20.0) {
        let (along, _) = s.progress();
        if along > start + 70.0 {
            return s.state().speed;
        }
        // Stelle in der Welle: 0 = Tal, 0,5 = Kuppe.
        let phase = ((along - start) / 12.0).fract();
        s.step(&ControlInput {
            preload: push(phase, along),
            ..NONE
        });
        assert_eq!(s.state().crash, None);
    }
    s.state().speed
}

#[test]
fn pumpen_bringt_tempo_und_falsches_timing_nicht() {
    let rolling = pump_track(|_, _| false);
    // Auf der Vorderseite tief gehen, auf der Rückseite abdrücken.
    let right = pump_track(|phase, _| (0.15..0.68).contains(&phase));
    // Genau verkehrt: auf der Vorderseite abdrücken.
    let wrong = pump_track(|phase, _| !(0.18..0.65).contains(&phase));
    assert!(right > rolling + 0.8, "rollen {rolling}, richtig {right}");
    assert!(wrong < rolling + 0.1, "rollen {rolling}, falsch {wrong}");
}

#[test]
fn dauerndes_abdruecken_auf_der_ebene_bringt_kein_tempo() {
    let drive = |pump: bool| {
        let mut s = plain(150.0);
        drop_in(&mut s, 0.96, [0.0, 0.0, -8.0], [1.0, 0.0, 0.0], 0.0);
        for i in 0..ticks(6.0) {
            s.step(&ControlInput {
                preload: pump && i % 40 < 24,
                ..NONE
            });
        }
        assert_eq!(s.state().crash, None);
        s.state().speed
    };
    assert!(drive(true) < drive(false) + 0.1);
}

#[test]
fn springen_nur_vom_boden() {
    let mut s = plain(60.0);
    run(&mut s, 0.5, NONE);
    let rest = s.bike_pose().translation[1];
    run(
        &mut s,
        0.4,
        ControlInput {
            preload: true,
            ..NONE
        },
    );
    assert!(s.bike_pose().translation[1] < rest - 0.1, "geht tief");
    let mut top = 0.0f32;
    for _ in 0..ticks(1.0) {
        s.step(&NONE);
        top = top.max(s.bike_pose().translation[1] - rest);
    }
    assert!((0.25..0.9).contains(&top), "Sprunghöhe {top}");
    // In der Luft bringt Abdrücken nichts.
    drop_in(&mut s, 3.0, [0.0; 3], [1.0, 0.0, 0.0], 0.0);
    run(
        &mut s,
        0.1,
        ControlInput {
            preload: true,
            ..NONE
        },
    );
    let before = s.velocity()[1];
    s.step(&NONE);
    assert!(s.velocity()[1] < before);
}

#[test]
fn table_landet_auf_der_landung() {
    let mut s = Sim::default();
    let cp = checkpoint(&s, "Anlauf Table");
    s.go_to_checkpoint(cp, 12.0);
    let pilot = Autopilot::default();
    let mut landed_at = None;
    for _ in 0..ticks(8.0) {
        let input = pilot.drive(&s);
        s.step(&input);
        assert_eq!(s.state().crash, None);
        if landed_at.is_none() && s.state().last_air_time > 0.4 {
            landed_at = Some(s.progress().0);
        }
    }
    // Absprung 7 m, Plateau 8 m, Landung 13 m.
    let plateau_end = start_of("Table") + 15.0;
    let at = landed_at.expect("fliegt überhaupt");
    assert!(
        (plateau_end - 1.0..plateau_end + 13.0).contains(&at),
        "Landung bei {at}"
    );
    assert!(s.state().last_landing_speed < 5.0);
}

#[test]
fn landungen_stuerzen_nur_ueber_dem_grenzwert() {
    let land = |height, velocity, axis, degrees, hands: ControlInput| {
        let mut s = plain(120.0);
        drop_in(&mut s, height, velocity, axis, degrees);
        for _ in 0..ticks(3.0) {
            s.step(&hands);
            if s.state().crash.is_some() {
                break;
            }
        }
        s.state().crash
    };
    let ahead = [0.0, 0.0, -8.0];
    let (pitch, yaw) = ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
    // Auch ein Fall aus sechs Metern geht gut, 25 Meter nicht.
    assert_eq!(land(3.0, ahead, pitch, 0.0, NONE), None);
    assert_eq!(land(7.0, ahead, pitch, 0.0, NONE), None);
    assert_eq!(
        land(26.0, ahead, pitch, 0.0, NONE),
        Some(CrashReason::HardLanding)
    );
    // Wer die Front voll nach unten drückt, landet auf der Nase.
    let nose_down = ControlInput {
        weight: 1.0,
        ..NONE
    };
    assert_eq!(
        land(3.2, ahead, pitch, -20.0, nose_down),
        Some(CrashReason::PitchLanding)
    );
    // Quer gelandet.
    let twist = ControlInput {
        steer: -1.0,
        ..NONE
    };
    assert_eq!(
        land(2.6, ahead, yaw, 45.0, twist),
        Some(CrashReason::SidewaysLanding)
    );
}

#[test]
fn seitlich_gekippte_landung_stuerzt() {
    let mut s = plain(120.0);
    drop_in(&mut s, 1.5, [0.0, -2.0, -8.0], [0.0, 0.0, 1.0], 75.0);
    run(&mut s, 0.5, NONE);
    assert!(s.state().crash.is_some());
}

#[test]
fn baum_stoppt_das_bike_und_der_reset_folgt() {
    let mut s = Sim::default();
    let cp = checkpoint(&s, "Bäume");
    s.go_to_checkpoint(cp, 0.0);
    let start = s.bike_pose();
    // Vier Meter vor den ersten Baum auf dem Trail, genau darauf zu.
    let tree = s.course().trees[0];
    let heading = s.course().checkpoints[cp].heading;
    let (fx, fz) = (-heading.sin(), -heading.cos());
    let pose = Pose {
        translation: [
            tree.pos[0] - fx * 4.0,
            tree.pos[1] + 1.4,
            tree.pos[2] - fz * 4.0,
        ],
        rotation: start.rotation,
    };
    s.place(pose, [fx * 9.0, 0.0, fz * 9.0]);
    run(&mut s, 0.7, NONE);
    assert_eq!(s.state().crash, Some(CrashReason::Impact));
    let p = s.bike_pose().translation;
    let passed = (p[0] - tree.pos[0]) * fx + (p[2] - tree.pos[2]) * fz;
    assert!(passed < 0.5, "nicht durch den Baum hindurch: {passed}");
    run(&mut s, 1.0, NONE);
    assert_eq!(s.state().crash, None);
    assert_eq!(s.checkpoint(), cp);
}

#[test]
fn kein_durchtunneln_bei_hoechsttempo() {
    for speed in [16.0, 22.0, 30.0] {
        let mut s = plain(200.0);
        drop_in(&mut s, 2.0, [0.0, -8.0, -speed], [1.0, 0.0, 0.0], 0.0);
        for _ in 0..ticks(1.0) {
            s.step(&NONE);
            let y = s.bike_pose().translation[1];
            assert!(y > 0.2, "Tempo {speed}: Höhe {y}");
        }
    }
}

#[test]
fn reset_fuehrt_zum_letzten_checkpoint() {
    let mut s = Sim::default();
    let pilot = Autopilot::default();
    while s.checkpoint() < 2 {
        let input = pilot.drive(&s);
        s.step(&input);
    }
    run(&mut s, 0.5, NONE);
    s.step(&ControlInput {
        reset: true,
        ..NONE
    });
    let cp = s.course().checkpoints[2].s;
    assert!((s.progress().0 - cp).abs() < 1.0);
    assert!((s.state().speed - s.spec().crash.restart_speed).abs() < 0.5);
}

#[test]
fn gleiche_eingaben_gleiches_ergebnis() {
    let ride = || {
        let mut s = Sim::new(build(), BikeSpec::default());
        for i in 0..ticks(12.0) {
            let input = ControlInput {
                pedal: 1.0,
                steer: (i as f32 * 0.05).sin() * 0.3,
                preload: i % 70 < 30,
                ..NONE
            };
            s.step(&input);
        }
        s.bike_pose()
    };
    assert_eq!(ride(), ride());
}

#[test]
fn neue_werte_wirken_sofort_und_ungueltige_nicht() {
    let mut s = plain(120.0);
    let mut spec = s.spec().clone();
    spec.body.mass = 60.0;
    spec.drive.pedal_accel = 5.0;
    s.set_spec(spec.clone()).unwrap();
    run(&mut s, 2.0, ControlInput { pedal: 1.0, ..NONE });
    assert!(s.state().speed > 5.0);
    spec.suspension.travel = 0.0;
    assert!(s.set_spec(spec).is_err());
    assert_eq!(s.spec().body.mass, 60.0);
}
