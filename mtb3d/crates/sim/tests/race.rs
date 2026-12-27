//! Zeitfahren: Countdown, Zwischenzeiten, Zeit nach einem Sturz.

use sim::{Autopilot, BikeSpec, ControlInput, Sim, TICK_HZ, track};

fn sim() -> Sim {
    let json = include_str!("../../../content/tracks/abschnitt1.json");
    let png = include_bytes!("../../../content/tracks/abschnitt1.png");
    let desc = track::schema::TrailDesc::from_json(json).unwrap();
    let mut sim = Sim::new(
        track::trail::build(&desc, png).unwrap(),
        BikeSpec::default(),
    );
    sim.start_race();
    sim
}

const PEDAL: ControlInput = ControlInput {
    steer: 0.0,
    weight: 0.0,
    pedal: 1.0,
    brake: 0.0,
    preload: false,
    flip: false,
    reset: false,
};

fn ride_to(sim: &mut Sim, s: f32) {
    let pilot = Autopilot::default();
    while sim.progress().0 < s {
        let input = pilot.drive(sim);
        sim.step(&input);
        assert_eq!(sim.state().crash, None);
    }
}

#[test]
fn countdown_haelt_das_bike_fest() {
    let mut sim = sim();
    let start = sim.progress().0;
    let mut seen = Vec::new();
    while let Some(number) = sim.race().unwrap().countdown() {
        if seen.last() != Some(&number) {
            seen.push(number);
        }
        sim.step(&PEDAL);
        assert_eq!(sim.race().unwrap().time(), 0.0);
        assert!(seen.len() < 10);
    }
    assert_eq!(seen, [3, 2, 1]);
    assert!((sim.progress().0 - start).abs() < 0.3, "rollt nicht los");
    for _ in 0..TICK_HZ {
        sim.step(&PEDAL);
    }
    assert_eq!(sim.race().unwrap().time(), 1.0);
    assert!(sim.progress().0 > start + 1.0, "fährt nach dem Start");
}

#[test]
fn zwischenzeiten_und_zielzeit() {
    let mut sim = sim();
    let parts = sim.course().sections.len();
    assert_eq!(parts, 3);
    let goal = sim.course().goal();
    ride_to(&mut sim, goal);
    let race = sim.race().unwrap().clone();
    assert!(race.is_finished());
    assert_eq!(race.splits().len(), parts);
    assert!(race.splits().windows(2).all(|p| p[1] > p[0] + 5.0));
    assert_eq!(race.splits()[parts - 1], race.time());
    // Im Ziel steht die Uhr, auch wenn jemand zurück zum Checkpoint will.
    for _ in 0..2 * TICK_HZ {
        sim.step(&ControlInput {
            reset: true,
            ..PEDAL
        });
    }
    assert_eq!(sim.race(), Some(&race));
    assert!(sim.finished().is_some());
}

#[test]
fn neustart_am_checkpoint_kostet_nur_die_verlorene_zeit() {
    let mut sim = sim();
    ride_to(&mut sim, 250.0);
    let before = sim.race().unwrap().clone();
    sim.step(&ControlInput {
        reset: true,
        ..PEDAL
    });
    assert!(sim.progress().0 < 249.0, "zurück am Checkpoint");
    let after = sim.race().unwrap();
    assert!((after.time() - before.time() - 1.0 / TICK_HZ as f32).abs() < 1e-4);
    assert_eq!(after.splits(), before.splits());
    assert_eq!(after.countdown(), None);
}

#[test]
fn versetzen_beendet_die_wertung() {
    let mut sim = sim();
    sim.go_to_checkpoint(3, 10.0);
    assert_eq!(sim.race(), None);
    sim.start_race();
    sim.start_at(400.0, 10.0);
    assert_eq!(sim.race(), None);
}
