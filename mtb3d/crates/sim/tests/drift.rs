//! Drift nach dem Zieleinlauf: quer rutschen, ohne Sturz und mit Abstand zu den Banden.

use sim::{BikeSpec, ControlInput, Sim, TICK_HZ, track};

fn courses() -> Vec<track::course::Course> {
    let load = |json: &str, png: &[u8]| {
        let desc = track::schema::TrailDesc::from_json(json).unwrap();
        track::trail::build(&desc, png).unwrap()
    };
    macro_rules! trail {
        ($id:literal) => {
            load(
                include_str!(concat!("../../../content/tracks/", $id, ".json")),
                include_bytes!(concat!("../../../content/tracks/", $id, ".png")),
            )
        };
    }
    vec![
        trail!("pumptrack"),
        trail!("abschnitt1"),
        trail!("flow"),
        trail!("steilhang"),
        trail!("abfahrt"),
        trail!("luftlinie"),
        trail!("talschuss"),
    ]
}

struct Run {
    /// Größter Winkel der Nase zur Fahrt in Grad, positiv = nach rechts.
    angle: f32,
    /// Größte Neigung in Grad.
    lean: f32,
    /// Weg hinter der Linie und größter Abstand von der Mitte in Metern.
    way: f32,
    across: f32,
    /// Zeit von der Linie bis zum Stand in Sekunden.
    time: f32,
}

/// Rollt mit `speed` ins Ziel, lenkt vorher `steer` und dahinter `choice`.
fn finish(sim: &mut Sim, speed: f32, steer: f32, choice: f32) -> Run {
    let label = format!("{} mit {speed} m/s, Lenkung {steer}", sim.course().name);
    let goal = sim.course().goal();
    sim.start_at(goal - 14.0, speed);
    let mut run = Run {
        angle: 0.0,
        lean: 0.0,
        way: 0.0,
        across: 0.0,
        time: 0.0,
    };
    for tick in 0..20 * TICK_HZ {
        let over = sim.finished().is_some();
        sim.step(&ControlInput {
            steer: match over {
                true => choice,
                // Kurz einlenken, dann schräg über die Linie.
                false if tick < 20 => steer,
                false => 0.0,
            },
            pedal: if speed < 4.0 { 1.0 } else { 0.0 },
            ..Default::default()
        });
        assert_eq!(sim.state().crash, None, "{label}");
        if !over {
            continue;
        }
        run.across = run.across.max(sim.progress().1.abs());
        run.lean = run.lean.max(sim.state().lean.abs().to_degrees());
        let Some(drift) = sim.state().drift else {
            continue;
        };
        let [x, y, z, w] = sim.bike_pose().rotation;
        // Blickrichtung −Z des Bikes, waagerecht.
        let nose = [-2.0 * (x * z + w * y), -(1.0 - 2.0 * (x * x + y * y))];
        let [tx, _, tz] = drift.travel;
        let angle = (tx * nose[1] - tz * nose[0]).atan2(tx * nose[0] + tz * nose[1]);
        let angle = angle.to_degrees();
        if angle.abs() > run.angle.abs() {
            run.angle = angle;
        }
        if drift.stopped.is_some_and(|t| t > 1.0) {
            run.way = sim.progress().0 - goal;
            run.time = sim.finished().unwrap() - 1.0;
            let v = sim.velocity().map(f32::abs).into_iter().sum::<f32>();
            assert!(v < 0.2, "{label}: rollt noch mit {v}");
            return run;
        }
    }
    panic!("{label}: kommt nicht zum Stehen");
}

#[test]
fn drift_gelingt_auf_jedem_trail_mit_jedem_tempo() {
    std::thread::scope(|scope| {
        for course in courses() {
            scope.spawn(move || {
                let end = course.length - course.goal();
                let mut sim = Sim::new(course, BikeSpec::default());
                for speed in [2.0, 5.0, 8.0, 12.0, 16.0, 20.0] {
                    for steer in [-0.25, 0.0, 0.25] {
                        let run = finish(&mut sim, speed, steer, 0.0);
                        println!(
                            "{:12} {speed:4} m/s {steer:5}: {:4.0}°, Neigung {:2.0}°, {:4.1} m, {:.1} s, Mitte {:.1} m",
                            sim.course().name, run.angle, run.lean, run.way, run.time, run.across
                        );
                        assert!(run.way < end - 6.0, "zu nah an den Banden: {} m", run.way);
                        assert!(run.across < 4.2, "{} m neben der Mitte", run.across);
                        assert!(run.time < 6.0, "dauert {} s", run.time);
                        if speed >= 8.0 {
                            assert!((70.0..100.0).contains(&run.angle.abs()), "{}°", run.angle);
                            assert!((15.0..45.0).contains(&run.lean), "Neigung {}°", run.lean);
                            assert!(run.way > 8.0, "steht noch im Bogen: {} m", run.way);
                        }
                    }
                }
            });
        }
    });
}

#[test]
fn lenkung_bestimmt_die_seite() {
    let mut sim = Sim::new(courses().remove(0), BikeSpec::default());
    assert!(finish(&mut sim, 12.0, 0.0, 1.0).angle > 70.0);
    assert!(finish(&mut sim, 12.0, 0.0, -1.0).angle < -70.0);
}

#[test]
fn zielzeit_bleibt_beim_drift_stehen() {
    let mut sim = Sim::new(courses().remove(0), BikeSpec::default());
    sim.start_race();
    let pilot = sim::Autopilot::default();
    while sim.finished().is_none() {
        let input = pilot.drive(&sim);
        sim.step(&input);
    }
    let time = sim.race().unwrap().time();
    for _ in 0..5 * TICK_HZ {
        sim.step(&ControlInput::default());
    }
    assert!(sim.state().drift.unwrap().stopped.is_some());
    assert_eq!(sim.race().unwrap().time(), time);
}

/// Voll nach außen lenkend über die Linie: Das Bike bleibt vor den Banden oder stürzt an ihnen,
/// es rutscht aber nie hindurch.
#[test]
fn harter_einschlag_endet_vor_der_bande() {
    let mut sim = Sim::new(courses().remove(0), BikeSpec::default());
    let goal = sim.course().goal();
    let (mut runs, mut crashes) = (0, 0);
    for speed in [6.0, 9.0, 11.0, 14.0, 18.0] {
        for before in [2.0, 4.0, 6.0, 8.0, 10.0, 12.0] {
            for steer in [-1.0, 1.0] {
                let label = format!("{speed} m/s, Lenkung {steer} ab {before} m");
                sim.start_at(goal - 14.0, speed);
                let mut across = 0.0f32;
                for _ in 0..7 * TICK_HZ {
                    let turn = sim.progress().0 > goal - before;
                    sim.step(&ControlInput {
                        steer: if turn { steer } else { 0.0 },
                        ..Default::default()
                    });
                    if sim.state().crash.is_some() {
                        break;
                    }
                    if sim.state().drift.is_some() {
                        across = across.max(sim.progress().1.abs());
                    }
                }
                // Wer schon vor der Linie die Bande trifft, zählt hier nicht.
                if sim.finished().is_none() {
                    continue;
                }
                runs += 1;
                let crashed = sim.state().crash.is_some();
                println!("{label}: Mitte {across:.1} m, Sturz {crashed}");
                crashes += u32::from(crashed);
                assert!(across < 4.7, "{label}: {across} m neben der Mitte");
                if !crashed {
                    let end = sim.progress().1.abs();
                    assert!(end < 4.0, "{label}: steht {end} m neben der Mitte");
                    assert!(
                        sim.state().drift.is_some_and(|d| d.stopped.is_some()),
                        "{label}"
                    );
                }
            }
        }
    }
    assert!(runs >= 40, "nur {runs} Fahrten im Ziel");
    assert!(crashes * 5 <= runs, "{crashes} Stürze bei {runs} Fahrten");
}
