//! Prüft einen Trail aus Blender: Regeln, jeder Sprung mit drei Tempi, ganze Fahrt.
//! Aufruf: cargo run --release -p sim --example pruefen content/tracks/abschnitt1.json [log]

use sim::{Autopilot, BikeSpec, Sim, check_ride, track};

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("Aufruf: pruefen <datei.json>");
    let path = std::path::Path::new(&path);
    let json = std::fs::read_to_string(path).expect("JSON lesbar");
    let desc = track::schema::TrailDesc::from_json(&json).unwrap_or_else(|e| fail(&[e]));
    let png = std::fs::read(path.with_file_name(&desc.terrain.file)).expect("PNG lesbar");
    let start = std::time::Instant::now();
    let course = track::trail::build(&desc, &png).unwrap_or_else(|e| fail(&e));
    let drop = course.stations[0].pos[1] - course.at(course.length).pos[1];
    println!(
        "{}: {:.0} m, {drop:.0} m Höhe ({:.1} %), {} Bäume, {} Geländestücke, gebaut in {:.0} ms",
        desc.display_name,
        course.length,
        100.0 * drop / course.length,
        course.trees.len(),
        course.hill.len(),
        start.elapsed().as_secs_f32() * 1000.0
    );
    for c in &course.checkpoints {
        println!("Checkpoint {}", c.name);
    }
    let start = std::time::Instant::now();
    let report = check_ride(&course, &BikeSpec::default());
    for (name, runs) in &report.jumps {
        for r in runs {
            println!(
                "{name} mit {:.0} km/h: {:.1} m weit, Aufprall {:.1} m/s, daneben {:+.1} m, Sturz {:?}",
                r.speed * 3.6,
                r.distance,
                r.impact,
                r.miss,
                r.crash
            );
        }
    }
    println!("Backflip mit 50 km/h gelingt: {}", report.flips.join(", "));
    println!(
        "Doppelter Backflip mit 50 km/h und Absprung gelingt: {}",
        report.double_flips.join(", ")
    );
    println!("Neustart reicht nicht ab: {:?}", report.stuck);
    println!(
        "Fahrt: {:?} s, Sturz {:?}, Spitze {:.0} km/h, gerechnet in {:.0} ms",
        report.time,
        report.crash,
        report.top_speed * 3.6,
        start.elapsed().as_secs_f32() * 1000.0
    );
    if std::env::args().nth(2).is_some() {
        ride_log(course);
    }
}

fn ride_log(course: track::course::Course) {
    let mut sim = Sim::new(course, BikeSpec::default());
    let pilot = Autopilot::default();
    for tick in 0..60 * 120 {
        let input = pilot.drive(&sim);
        sim.step(&input);
        let (s, u) = sim.progress();
        let st = sim.state();
        if tick % 30 == 0 || st.crash.is_some() {
            println!(
                "t {:5.1} s {s:6.1} u {u:5.2} v {:5.1} lean {:5.0} {} {:?}",
                tick as f32 / 60.0,
                st.speed,
                st.lean.to_degrees(),
                if st.grounded { "B" } else { "-" },
                st.crash
            );
        }
        if s > sim.course().length - 20.0 || st.crash.is_some() {
            break;
        }
    }
}

fn fail(errors: &[String]) -> ! {
    eprintln!("Trail nicht fahrbar:\n  {}", errors.join("\n  "));
    std::process::exit(1)
}
