//! Prüft das Gerüst: Takt, Eingaben, Determinismus. Fahrtests folgen in Phase 1.

use sim::{ControlInput, Sim, TICK_HZ};

fn run(sim: &mut Sim, seconds: f32, input: ControlInput) {
    for _ in 0..(seconds * TICK_HZ as f32) as u32 {
        sim.step(&input);
    }
}

const PEDAL: ControlInput = ControlInput {
    steer: 0.0,
    weight: 0.0,
    pedal: 1.0,
    brake: 0.0,
    preload: false,
    reset: false,
};

#[test]
fn faellt_auf_die_platte_und_bleibt_stehen() {
    let mut s = Sim::new();
    run(&mut s, 2.0, ControlInput::default());
    let y = s.bike_pose().translation[1];
    assert!(y.abs() < 0.02, "Höhe {y}");
    assert!(s.state().grounded);
}

#[test]
fn treten_faehrt_nach_norden_und_bremsen_haelt_an() {
    let mut s = Sim::new();
    run(&mut s, 6.0, PEDAL);
    let [x, _, z] = s.bike_pose().translation;
    assert!(z < -25.0 && x.abs() < 0.1, "x {x}, z {z}");
    run(
        &mut s,
        3.0,
        ControlInput {
            pedal: 0.0,
            brake: 1.0,
            ..PEDAL
        },
    );
    assert!(s.state().speed < 0.01);
}

#[test]
fn lenkung_rechts_faehrt_nach_osten() {
    let mut s = Sim::new();
    run(&mut s, 3.0, PEDAL);
    run(
        &mut s,
        1.0,
        ControlInput {
            steer: 1.0,
            ..PEDAL
        },
    );
    assert!(s.bike_pose().translation[0] > 0.5);
    assert!(s.state().lean > 0.1);
}

#[test]
fn loslassen_springt_und_landet() {
    let mut s = Sim::new();
    run(&mut s, 1.0, ControlInput::default());
    run(
        &mut s,
        0.3,
        ControlInput {
            preload: true,
            ..Default::default()
        },
    );
    run(&mut s, 0.2, ControlInput::default());
    assert!(s.bike_pose().translation[1] > 0.2);
    run(&mut s, 1.5, ControlInput::default());
    assert!(s.bike_pose().translation[1].abs() < 0.02);
}

#[test]
fn reset_und_gleiche_eingaben_gleiches_ergebnis() {
    let drive = |s: &mut Sim| {
        run(
            s,
            4.0,
            ControlInput {
                steer: 0.3,
                ..PEDAL
            },
        );
        s.bike_pose()
    };
    let (mut a, mut b) = (Sim::new(), Sim::new());
    assert_eq!(drive(&mut a), drive(&mut b));
    a.step(&ControlInput {
        reset: true,
        ..Default::default()
    });
    assert!(a.bike_pose().translation[2].abs() < 0.01);
}
