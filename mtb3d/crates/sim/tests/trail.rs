//! Fahrtests auf dem Trail aus Blender (Abnahme Phase 2: Der Autopilot kommt ohne Sturz an).

use sim::{Autopilot, BikeSpec, ControlInput, Pose, Sim, TICK_HZ, check_ride, track};
use track::course::Course;

fn load(json: &str, png: &[u8]) -> Course {
    let desc = track::schema::TrailDesc::from_json(json).unwrap();
    track::trail::build(&desc, png).unwrap()
}

macro_rules! trail {
    ($id:literal) => {
        load(
            include_str!(concat!("../../../content/tracks/", $id, ".json")),
            include_bytes!(concat!("../../../content/tracks/", $id, ".png")),
        )
    };
}

fn course() -> Course {
    trail!("abschnitt1")
}

/// Fährt den Trail mit jedem Tempo einmal ganz ab und erwartet keinen Sturz.
fn ride(course: &Course, speeds: &[f32]) {
    std::thread::scope(|scope| {
        for &max_speed in speeds {
            scope.spawn(move || {
                let mut s = Sim::new(course.clone(), BikeSpec::default());
                let pilot = Autopilot {
                    max_speed,
                    ..Default::default()
                };
                let end = s.course().goal();
                for _ in 0..300 * TICK_HZ {
                    let input = pilot.drive(&s);
                    s.step(&input);
                    let at = s.progress().0;
                    assert_eq!(s.state().crash, None, "Tempo {max_speed}, bei {at:.0} m");
                    if at > end {
                        return;
                    }
                }
                panic!("Tempo {max_speed}: nur bis {:.0} m", s.progress().0);
            });
        }
    });
}

/// Auf der Fahrbahn steht kein Baum, auch keiner als Slalom.
fn assert_no_tree_on_track(course: &Course) {
    for tree in &course.trees {
        let [x, _, z] = tree.pos;
        let away = |s: usize| {
            let [px, _, pz] = course.at(s as f32).pos;
            (px - x).hypot(pz - z)
        };
        let nearest = (0..course.length as usize)
            .map(away)
            .fold(f32::MAX, f32::min);
        assert!(nearest > 5.0, "Baum {nearest} m neben der Mitte");
    }
}

#[test]
fn hinter_dem_ziel_bremst_das_bike_von_selbst() {
    for course in [course(), trail!("flow"), trail!("steilhang")] {
        for speed in [5.0, 12.0, 18.0] {
            let mut s = Sim::new(course.clone(), BikeSpec::default());
            s.start_at(s.course().goal() - 15.0, speed);
            assert_eq!(s.finished(), None);
            // Wer einfach weiter tritt, kommt trotzdem vor den Banden zum Stehen.
            for _ in 0..12 * TICK_HZ {
                s.step(&ControlInput {
                    pedal: 1.0,
                    ..Default::default()
                });
                assert_eq!(s.state().crash, None, "{} mit {speed} m/s", course.name);
            }
            assert!(s.finished().is_some_and(|t| t > 5.0));
            assert!(s.state().speed.abs() < 0.3, "{}", s.state().speed);
            assert!(s.progress().0 < s.course().length - 5.0);
        }
    }
}

#[test]
fn sturz_hinter_dem_ziel_fuehrt_nicht_zurueck() {
    let mut s = Sim::new(course(), BikeSpec::default());
    let goal = s.course().goal();
    s.start_at(goal - 9.0, 14.0);
    let mut crashed = false;
    for tick in 0..8 * TICK_HZ {
        // Ein Backflip über die Linie, für den die Höhe nicht reicht.
        s.step(&ControlInput {
            preload: tick < 24,
            flip: tick >= 24,
            ..Default::default()
        });
        crashed |= s.state().crash.is_some();
    }
    assert!(crashed, "der Flip muss misslingen");
    assert!(s.finished().is_some() && s.progress().0 > goal);
    assert_eq!(s.state().drift, None);
}

#[test]
fn banden_am_ziel_halten_das_bike_auf() {
    let mut s = Sim::new(course(), BikeSpec::default());
    let (at, end) = (s.course().goal() - 15.0, 4 * TICK_HZ);
    s.start_at(at, 9.0);
    let mut widest = 0.0f32;
    for _ in 0..end {
        s.step(&ControlInput {
            steer: 1.0,
            pedal: 1.0,
            ..Default::default()
        });
        if s.state().crash.is_some() {
            break;
        }
        widest = widest.max(s.progress().1.abs());
    }
    assert!(widest < 5.6, "{widest} m neben der Mitte");
}

#[test]
fn autopilot_kommt_in_jedem_tempo_an() {
    // Unter 10 m/s reicht der Schwung nicht über den Double, das ist gewollt.
    ride(&course(), &[10.0, 12.0, 14.0, 17.0]);
}

#[test]
fn flowtrail_verzeiht_jedes_tempo() {
    let course = trail!("flow");
    ride(&course, &[6.0, 9.0, 12.0, 14.0, 17.0]);
    let report = check_ride(&course, &BikeSpec::default());
    assert_eq!(report.crash, None);
    assert_eq!(report.stuck, Vec::<String>::new());
    for (name, runs) in &report.jumps {
        assert!(runs.iter().all(|r| r.crash.is_none()), "{name}: {runs:?}");
        assert_eq!(runs[2].miss, 0.0, "{name}: schnell trifft die Landung");
    }
}

#[test]
fn steilhang_ist_schwerer_aber_fahrbar() {
    let course = trail!("steilhang");
    ride(&course, &[11.0, 12.5, 14.0, 16.0]);
    let report = check_ride(&course, &BikeSpec::default());
    assert_eq!(report.crash, None);
    assert_eq!(report.stuck, Vec::<String>::new());
    let too_slow = report.jumps.iter().filter(|(_, r)| r[0].crash.is_some());
    assert_eq!(
        too_slow.count(),
        3,
        "nur die drei Doubles bestrafen zu wenig Tempo"
    );
    for (name, runs) in &report.jumps {
        assert!(
            runs[1..].iter().all(|r| r.crash.is_none()),
            "{name}: {runs:?}"
        );
    }
    // Schwerer heißt: steiler, enger und schmaler als der Flowtrail.
    let flow = trail!("flow");
    let tightest = |c: &Course| {
        c.stations
            .iter()
            .map(|p| p.curvature.abs())
            .fold(0.0, f32::max)
    };
    let grade = |c: &Course| (c.at(0.0).pos[1] - c.at(c.length).pos[1]) / c.length;
    assert!(tightest(&course) > 1.8 * tightest(&flow));
    assert!(grade(&course) > 1.2 * grade(&flow));
}

#[test]
fn abfahrt_dauert_rund_fuenf_minuten() {
    let course = trail!("abfahrt");
    let minutes = &|speed: f32| {
        let mut s = Sim::new(course.clone(), BikeSpec::default());
        let pilot = Autopilot {
            max_speed: speed,
            ..Default::default()
        };
        let mut splits = Vec::new();
        while s.finished().is_none() {
            let input = pilot.drive(&s);
            s.step(&input);
            let at = s.progress().0;
            assert_eq!(s.state().crash, None, "Tempo {speed}, bei {at:.0} m");
            assert!(s.tick() < u64::from(500 * TICK_HZ), "nur bis {at:.0} m");
            if let Some(next) = course.sections.get(splits.len() + 1)
                && at >= next.s
            {
                splits.push(s.tick() as f32 / TICK_HZ as f32);
            }
        }
        let total = s.tick() as f32 / TICK_HZ as f32;
        println!("Tempo {speed}: {total:.0} s, Zwischenzeiten {splits:.0?}");
        total / 60.0
    };
    let speeds = [10.5, 12.0, 14.0, 16.5];
    let times: Vec<f32> = std::thread::scope(|scope| {
        let runs = speeds.map(|v| scope.spawn(move || minutes(v)));
        runs.map(|run| run.join().unwrap()).to_vec()
    });
    // Abnahme Phase 4: Eine normale Fahrt dauert 4:30 bis 5:30.
    assert!((4.5..5.5).contains(&times[1]), "{times:?}");
    assert!((4.5..5.5).contains(&times[2]), "{times:?}");
}

#[test]
fn abfahrt_ist_ueberall_fahrbar() {
    let course = trail!("abfahrt");
    let report = check_ride(&course, &BikeSpec::default());
    assert_eq!(report.crash, None);
    assert_eq!(report.stuck, Vec::<String>::new());
    let doubles = report.jumps.iter().filter(|(_, r)| r[0].crash.is_some());
    assert_eq!(
        doubles.count(),
        3,
        "nur die drei Lücken bestrafen zu wenig Tempo"
    );
    for (name, runs) in &report.jumps {
        assert!(
            runs[1..].iter().all(|r| r.crash.is_none()),
            "{name}: {runs:?}"
        );
        assert_eq!(runs[2].miss, 0.0, "{name}: schnell trifft die Landung");
    }
}

/// Sehr schwer heißt: Nur wer zwischen 43 und 61 km/h bleibt, kommt ohne Sturz an.
#[test]
fn luftlinie_verlangt_das_richtige_tempo() {
    let course = trail!("luftlinie");
    assert!((2450.0..2600.0).contains(&course.goal()));
    ride(&course, &[12.0, 13.0, 14.0, 15.5, 17.0]);
}

#[test]
fn luftlinie_hat_grosse_schanzen_und_bleibt_fahrbar() {
    let course = trail!("luftlinie");
    let report = check_ride(&course, &BikeSpec::default());
    assert_eq!(report.crash, None);
    assert_eq!(report.stuck, Vec::<String>::new());
    let gaps = report.jumps.iter().filter(|(_, r)| r[0].crash.is_some());
    assert_eq!(
        gaps.count(),
        7,
        "alle sieben Lücken bestrafen zu wenig Tempo"
    );
    for (name, runs) in &report.jumps {
        assert_eq!(runs[2].crash, None, "{name}: {runs:?}");
        assert_eq!(runs[2].miss, 0.0, "{name}: schnell trifft die Landung");
    }
    assert_no_tree_on_track(&course);
    // Weiter als auf jedem anderen Trail.
    let far = |report: &sim::RideReport| {
        let runs = report.jumps.iter().filter(|(_, r)| r[2].distance > 12.0);
        runs.count()
    };
    assert!(far(&report) >= 11);
}

/// Schwer, aber mit mehr Spielraum als die Luftlinie: ohne Sturz mit 40 bis 65 km/h.
#[test]
fn talschuss_ist_schnell_und_fahrbar() {
    let course = trail!("talschuss");
    let goal = course.goal();
    assert!((1450.0..1550.0).contains(&goal), "{goal}");
    ride(&course, &[11.0, 12.0, 13.0, 14.0, 15.0, 16.0, 17.0, 18.0]);
    let report = check_ride(&course, &BikeSpec::default());
    assert_eq!(report.crash, None);
    assert_eq!(report.stuck, Vec::<String>::new());
    for (name, runs) in &report.jumps {
        assert_eq!(runs[2].crash, None, "{name}: {runs:?}");
        assert_eq!(runs[2].miss, 0.0, "{name}: schnell trifft die Landung");
    }
    assert_no_tree_on_track(&course);
}

/// Wurzeln sind zu spüren, werfen aber niemanden ab und kosten nur etwas Tempo.
#[test]
fn wurzelfelder_ruetteln_ohne_sturz() {
    let course = trail!("talschuss");
    assert_eq!(course.roots.len(), 3);
    let mut smooth = course.clone();
    smooth.roots.clear();
    let fields: Vec<_> = course
        .jumps
        .iter()
        .filter(|j| matches!(j.feature, track::course::Feature::Roots { .. }))
        .map(|j| (j.s, j.s + j.feature.length()))
        .collect();
    assert_eq!(fields.len(), 3);
    // Stärkster Stoß in m/s² und Tempo am Ende.
    let cross = |course: &Course, (from, to): (f32, f32), speed: f32| {
        let mut sim = Sim::new(course.clone(), BikeSpec::default());
        sim.start_at(from - 4.0, speed);
        let pilot = Autopilot {
            max_speed: speed,
            ..Default::default()
        };
        let (mut hardest, mut last) = (0.0f32, sim.velocity()[1]);
        while sim.progress().0 < to {
            let input = pilot.drive(&sim);
            sim.step(&input);
            assert_eq!(sim.state().crash, None, "bei {:.0} m", sim.progress().0);
            assert!(sim.tick() < 3000, "bleibt an einer Wurzel hängen");
            let now = sim.velocity()[1];
            if sim.progress().0 > from {
                hardest = hardest.max((now - last).abs() * TICK_HZ as f32);
            }
            last = now;
        }
        (hardest, sim.state().speed)
    };
    for field in fields {
        for speed in [2.5, 6.0, 10.0, 14.0, 18.0] {
            let (jolt, end) = cross(&course, field, speed);
            let (calm, free) = cross(&smooth, field, speed);
            assert!(jolt > 6.0 && jolt > 3.0 * calm, "{jolt} statt {calm} m/s²");
            assert!(end > 0.85 * free, "{end} statt {free} m/s");
        }
    }
}

#[test]
fn pumptrack_belohnt_pumpen_und_verzeiht_alles() {
    let course = trail!("pumptrack");
    ride(&course, &[5.0, 8.0, 11.0, 14.0, 17.0]);
    let report = check_ride(&course, &BikeSpec::default());
    assert_eq!(report.stuck, Vec::<String>::new());
    // Nach dem Anrollen tritt niemand mehr. Pumpen: auf jeder Welle tief gehen und oben abdrücken.
    let coast = |pump: bool| {
        let mut sim = Sim::new(course.clone(), BikeSpec::default());
        while sim.finished().is_none() {
            let s = sim.progress().0;
            let mut input = Autopilot::default().drive(&sim);
            if s > 16.0 {
                input.pedal = 0.0;
            }
            input.preload = pump
                && course.jumps.iter().any(|jump| match jump.feature {
                    track::course::Feature::Waves { length, .. } => {
                        let next = course.jumps.iter().map(|j| j.s).find(|at| *at > jump.s);
                        let along = (s - jump.s) / length;
                        s > jump.s
                            && s < next.unwrap_or(f32::MAX).min(jump.s + 6.0 * length)
                            && (0.15..0.7).contains(&along.fract())
                    }
                    _ => false,
                });
            sim.step(&input);
            assert_eq!(sim.state().crash, None, "bei {s:.0} m");
            assert!(sim.tick() < 8000, "bleibt bei {s:.0} m liegen");
        }
        sim.tick() as f32 / TICK_HZ as f32
    };
    let (rolling, pumping) = (coast(false), coast(true));
    println!("Rollen {rolling:.0} s, Pumpen {pumping:.0} s");
    assert!(pumping < 0.85 * rolling, "{pumping} statt {rolling} s");
}

#[test]
fn pruefbericht_meldet_landungen() {
    let report = check_ride(&course(), &BikeSpec::default());
    assert_eq!(report.crash, None);
    assert_eq!(report.stuck, Vec::<String>::new());
    assert!(report.time.is_some_and(|t| (35.0..90.0).contains(&t)));
    assert_eq!(report.jumps.len(), 3, "Table, Double, Drop");
    for (name, runs) in &report.jumps {
        assert_eq!(runs.len(), 3);
        for run in &runs[1..] {
            assert_eq!(run.crash, None, "{name} mit {} m/s", run.speed);
        }
        // Zu langsam über den Double endet im Gegenhang, alles andere rollt durch.
        assert_eq!(runs[0].crash.is_some(), name == "Double", "{name}");
        assert_eq!(runs[2].miss, 0.0, "{name}: schnell trifft die Landung");
        assert!(runs[2].distance > runs[1].distance);
    }
}

#[test]
fn neben_dem_trail_traegt_das_gelaende() {
    let mut s = Sim::new(course(), BikeSpec::default());
    let here = s.course().at(150.0);
    // 25 m links neben dem Trail, einen halben Meter über dem Boden.
    let (x, z) = (
        here.pos[0] - here.heading.cos() * 25.0,
        here.pos[2] + here.heading.sin() * 25.0,
    );
    let ground = s.course().terrain.as_ref().unwrap().sample(x, z);
    s.start_at(150.0, 0.0);
    let rotation = s.bike_pose().rotation;
    s.place(
        Pose {
            translation: [x, ground + 1.5, z],
            rotation,
        },
        [0.0; 3],
    );
    for _ in 0..TICK_HZ {
        s.step(&ControlInput {
            brake: 1.0,
            ..Default::default()
        });
    }
    let [x, y, z] = s.bike_pose().translation;
    let above = y - s.course().terrain.as_ref().unwrap().sample(x, z);
    assert!((0.2..1.2).contains(&above), "{above} m über dem Gelände");
}
