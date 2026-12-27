//! Backflip: gelingt mit genug Höhe, sonst stürzt man.

use sim::track::course::Course;
use sim::track::{schema::TrailDesc, trail};
use sim::{Autopilot, BikeSpec, ControlInput, CrashReason, Pose, Sim, TICK_HZ, check_ride};

macro_rules! trail {
    ($id:literal) => {
        load(
            include_str!(concat!("../../../content/tracks/", $id, ".json")),
            include_bytes!(concat!("../../../content/tracks/", $id, ".png")),
        )
    };
}

fn load(json: &str, png: &[u8]) -> Course {
    trail::build(&TrailDesc::from_json(json).unwrap(), png).unwrap()
}

const FLIP: ControlInput = ControlInput {
    steer: 0.0,
    weight: 0.0,
    pedal: 0.0,
    brake: 0.0,
    preload: false,
    flip: true,
    reset: false,
};

/// Fährt über die Schanze `name`, ab der Kante mit der Tricktaste. `hop`: zusätzlich abspringen.
fn jump(course: &Course, name: &str, speed: f32, hop: bool) -> Sim {
    let mut sim = Sim::new(course.clone(), BikeSpec::default());
    let jump = course.jumps.iter().find(|j| j.name == name).unwrap();
    let (lip, end) = (jump.lip().unwrap(), jump.landing().unwrap().end);
    sim.start_at(lip - 12.0, speed);
    let pilot = Autopilot {
        max_speed: speed,
        ..Autopilot::default()
    };
    for _ in 0..5 * TICK_HZ {
        let s = sim.progress().0;
        let mut input = pilot.drive(&sim);
        input.flip = s > lip - 0.5;
        input.preload = hop && s < lip - 0.4;
        sim.step(&input);
        if sim.state().crash.is_some() || s > end + 5.0 {
            break;
        }
    }
    sim
}

#[test]
fn gelingt_an_grossen_spruengen() {
    let course = trail!("abschnitt1");
    let report = check_ride(&course, &BikeSpec::default());
    assert_eq!(report.flips, ["Table", "Double"]);
    let sim = jump(&course, "Double", 14.0, false);
    assert_eq!((sim.state().flips, sim.state().crash), (1, None));
    // Danach fährt das Bike normal weiter.
    assert_eq!(sim.state().flip, None);
    assert!(sim.state().lean.abs() < 0.3 && sim.state().speed > 10.0);
}

#[test]
fn misslingt_an_kleinen_und_mit_zu_wenig_tempo() {
    let flow = trail!("flow");
    for name in ["Table 1", "Table 4", "Zieltable"] {
        let sim = jump(&flow, name, 14.0, false);
        assert!(sim.state().crash.is_some(), "{name} ist zu klein");
        assert_eq!(sim.state().flips, 0);
    }
    let sim = jump(&trail!("abschnitt1"), "Double", 9.0, false);
    assert!(sim.state().crash.is_some());
}

#[test]
fn abspringen_macht_mittlere_tables_moeglich() {
    let sim = jump(&trail!("flow"), "Table 2", 14.0, true);
    assert_eq!((sim.state().flips, sim.state().crash), (1, None));
}

/// Drückt die Tricktaste im Flug zweimal. Liefert auch, wie oft eine Drehung begann.
fn double(course: &Course, name: &str, speed: f32, hop: bool) -> (Sim, u32) {
    let mut sim = Sim::new(course.clone(), BikeSpec::default());
    let jump = course.jumps.iter().find(|j| j.name == name).unwrap();
    let lip = jump.lip().unwrap();
    let end = jump.landing().map_or(lip + 20.0, |l| l.end);
    sim.start_at(lip - 12.0, speed);
    let pilot = Autopilot {
        max_speed: speed,
        ..Autopilot::default()
    };
    let (mut starts, mut last) = (0, None);
    while sim.state().crash.is_none() && sim.progress().0 < end + 5.0 {
        let s = sim.progress().0;
        let mut input = pilot.drive(&sim);
        input.preload = hop && s < lip - 0.4;
        // Die zweite Drehung kann im selben Takt beginnen, in dem die erste endet.
        let flip = sim.state().flip;
        let started = flip.is_some_and(|turned| last.is_none_or(|before| turned < before));
        last = flip;
        starts += u32::from(started);
        input.flip = s > lip - 1.0 && !started && starts < 2;
        sim.step(&input);
        assert!(sim.tick() < 600, "kommt nicht an");
    }
    (sim, starts)
}

#[test]
fn doppelter_zaehlt_an_grossen_schanzen_zwei() {
    let course = trail!("luftlinie");
    let report = check_ride(&course, &BikeSpec::default());
    assert!(
        report.double_flips.len() >= 8,
        "nur {:?}",
        report.double_flips
    );
    assert!(report.double_flips.iter().any(|name| name == "Riesentable"));
    let (sim, starts) = double(&course, "Riesentable", 14.0, true);
    assert_eq!((sim.state().flips, sim.state().crash, starts), (2, None, 2));
}

#[test]
fn abgebrochener_zweiter_laesst_den_ersten_gelten() {
    let course = trail!("luftlinie");
    let jump = course.jumps.iter().find(|j| j.name == "Riesentable");
    let lip = jump.unwrap().lip().unwrap();
    let mut sim = Sim::new(course.clone(), BikeSpec::default());
    let mut aborted = 0;
    // Zweiter Druck so viele Takte nach dem ersten Flip, die späten kurz vor der Landung.
    for wait in 0..40 {
        sim.start_at(lip - 12.0, 14.0);
        let started = sim.tick();
        let (mut first, mut done) = (false, 0);
        let mut turned = None;
        while sim.state().landings == 0 && sim.state().crash.is_none() {
            let flip = sim.state().flip;
            first |= flip.is_some();
            done += u32::from(first && flip.is_none());
            let mut input = Autopilot::default().drive(&sim);
            input.flip = sim.progress().0 > lip - 1.0 && (!first || done > wait);
            turned = flip.filter(|_| done > 0);
            sim.step(&input);
            assert!(sim.tick() - started < 600, "landet nie");
        }
        if turned.is_some() && sim.state().crash.is_none() {
            aborted += 1;
            assert_eq!(
                sim.state().flips,
                1,
                "{wait} Takte gewartet, {turned:?} rad"
            );
        }
    }
    assert!(aborted > 0, "nirgends eine zweite Drehung abgebrochen");
}

/// Lässt das Bike aus dieser Höhe über dem Testhang fallen, mit `speed` nach vorne.
fn drop_from(height: f32, speed: f32, lean_deg: f32) -> Sim {
    let mut sim = Sim::default();
    sim.start_at(60.0, speed);
    let mut pose = sim.bike_pose();
    let velocity = sim.velocity();
    pose.translation[1] += height;
    // Schräglage um die Fahrtrichtung (lokales Z).
    let half = lean_deg.to_radians() * 0.5;
    let [x, y, z, w] = pose.rotation;
    let (s, c) = half.sin_cos();
    let rotation = [x * c + y * s, y * c - x * s, z * c + w * s, w * c - z * s];
    sim.place(Pose { rotation, ..pose }, velocity);
    sim
}

#[test]
fn ein_druck_ergibt_genau_eine_drehung() {
    let mut sim = drop_from(12.0, 8.0, 0.0);
    let (mut turning, mut starts, mut last) = (0, 0, None);
    while sim.state().landings == 0 {
        sim.step(&FLIP);
        let flip = sim.state().flip;
        starts += u32::from(flip.is_some() && last.is_none());
        turning += u32::from(flip.is_some());
        last = flip;
        assert!(sim.tick() < 300, "landet nie");
    }
    assert_eq!(starts, 1, "gehaltene Taste dreht nur einmal");
    let seconds = turning as f32 / TICK_HZ as f32;
    assert!((0.8..1.4).contains(&seconds), "Drehung dauert {seconds} s");
}

#[test]
fn achse_bleibt_waagerecht_auch_mit_schraeglage() {
    let mut sim = drop_from(12.0, 10.0, 25.0);
    for _ in 0..80 {
        sim.step(&FLIP);
        if sim.state().flip.is_some_and(|turned| turned > 2.0) {
            // Rechte Achse des Bikes in der Welt: Höhe der ersten Spalte der Drehmatrix.
            let [x, y, z, w] = sim.bike_pose().rotation;
            let tilt = 2.0 * (x * y + z * w);
            assert!(tilt.abs() < 0.12, "Querachse kippt um {tilt}");
        }
    }
}

#[test]
fn am_boden_passiert_nichts() {
    let mut with = Sim::default();
    let mut without = Sim::default();
    for sim in [&mut with, &mut without] {
        sim.start_at(20.0, 6.0);
    }
    for _ in 0..60 {
        with.step(&FLIP);
        without.step(&ControlInput::default());
    }
    assert_eq!(with.bike_pose(), without.bike_pose());
}

#[test]
fn landung_kopfueber_stuerzt_und_meldet_die_wucht() {
    let mut sim = drop_from(3.0, 8.0, 0.0);
    while sim.state().crash.is_none() {
        sim.step(&FLIP);
        assert!(sim.tick() < 200, "kein Sturz");
    }
    let state = sim.state();
    assert!(matches!(
        state.crash,
        Some(CrashReason::PitchLanding | CrashReason::Impact | CrashReason::HardLanding)
    ));
    assert!(state.crash_impact > 2.0, "{}", state.crash_impact);
}

#[test]
fn ein_huepfer_zaehlt_nicht_als_backflip() {
    let mut hops = 0;
    for height in 10..40 {
        let mut sim = drop_from(height as f32 * 0.01, 8.0, 0.0);
        let mut turned = 0.0;
        for _ in 0..60 {
            sim.step(&FLIP);
            turned = sim.state().flip.unwrap_or(turned);
            if sim.state().landings > 0 {
                break;
            }
        }
        // Höher dreht es zu weit und stürzt, niedriger gilt es nicht als Landung.
        if sim.state().landings > 0 && sim.state().crash.is_none() && turned > 0.0 {
            hops += 1;
            assert_eq!(sim.state().flips, 0, "{height} cm, {turned} rad");
        }
    }
    assert!(hops > 0, "kein Hüpfer mit angefangener Drehung dabei");
}
