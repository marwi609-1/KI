//! Starthütte: Das Bike steht oben still und kommt über die Rampe heil auf den Trail.

use sim::{Autopilot, BikeSpec, ControlInput, Sim, TICK_HZ, track};

fn sims() -> Vec<Sim> {
    macro_rules! trail {
        ($id:literal) => {{
            let json = include_str!(concat!("../../../content/tracks/", $id, ".json"));
            let png = include_bytes!(concat!("../../../content/tracks/", $id, ".png"));
            let desc = track::schema::TrailDesc::from_json(json).unwrap();
            Sim::new(
                track::trail::build(&desc, png).unwrap(),
                BikeSpec::default(),
            )
        }};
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

/// Höhe der Räder über dem Gelände.
fn above_ground(sim: &Sim) -> f32 {
    let [x, y, z] = sim.bike_pose().translation;
    let ground = sim.course().terrain.as_ref().unwrap().sample(x, z);
    y - sim.spec().body.com_height - ground
}

#[test]
fn start_steht_erhoeht_und_ruhig() {
    for mut sim in sims() {
        let name = sim.course().name.clone();
        sim.start_race();
        let from = sim.bike_pose().translation;
        while sim.race().unwrap().countdown().is_some() {
            sim.step(&ControlInput::default());
            assert!(
                sim.state().grounded && sim.state().crash.is_none(),
                "{name}"
            );
        }
        let to = sim.bike_pose().translation;
        let moved = (0..3).map(|i| (to[i] - from[i]).abs()).fold(0.0, f32::max);
        assert!(moved < 0.15, "{name}: rutscht {moved} m");
        let high = above_ground(&sim);
        println!("{name}: {high:.2} m über dem Boden");
        assert!((1.0..2.4).contains(&high), "{name}: {high} m");
    }
}

#[test]
fn rampe_fuehrt_auf_den_trail() {
    for mut sim in sims() {
        let name = sim.course().name.clone();
        let end = sim.course().start.as_ref().unwrap().end();
        sim.start_race();
        let pilot = Autopilot::default();
        let mut air = 0;
        while sim.progress().0 < end + 15.0 {
            let input = pilot.drive(&sim);
            sim.step(&input);
            air += u32::from(!sim.state().grounded);
            assert_eq!(sim.state().crash, None, "{name} bei {}", sim.progress().0);
            assert!(
                sim.tick() < 20 * u64::from(TICK_HZ),
                "{name}: bleibt hängen"
            );
        }
        println!(
            "{name}: {:.2} s bis {:.0} m, {:.1} m/s, {air} Takte in der Luft",
            sim.race().unwrap().time(),
            end + 15.0,
            sim.state().speed
        );
        let trail = sim.course().at(sim.progress().0).pos[1];
        let off = sim.bike_pose().translation[1] - sim.spec().body.com_height - trail;
        assert!(off.abs() < 0.3, "{name}: {off} m über dem Trail");
        assert!(air < 12, "{name}: hebt an der Kante ab");
    }
}

/// Wer auf der Rampe voll einlenkt, fällt nicht durch Wände oder Banden.
#[test]
fn banden_halten_das_bike_auf_der_rampe() {
    for mut sim in sims() {
        let name = sim.course().name.clone();
        let start = sim.course().start.clone().unwrap();
        let rails_end = start.deck[start.edge + start.rails.len() / 2 * 8].s;
        for steer in [-1.0, 1.0] {
            for before in [3.0, 5.0, 7.0, 9.0] {
                sim.go_to_checkpoint(0, 0.0);
                for _ in 0..5 * TICK_HZ {
                    let s = sim.progress().0;
                    sim.step(&ControlInput {
                        steer: if s >= before { steer } else { 0.0 },
                        pedal: 1.0,
                        ..Default::default()
                    });
                    let (s, u) = sim.progress();
                    if s > rails_end || sim.state().crash.is_some() {
                        break;
                    }
                    assert!(u.abs() < 1.6, "{name}, {steer} ab {before} m: {u} bei {s}");
                }
            }
        }
    }
}
