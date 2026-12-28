//! Kennwerte des Bikes auf der Ebene und der Wellenbahn, zum Abstimmen.
//! Aufruf: cargo run --release -p sim --example messen

use sim::{Autopilot, BikeSpec, ControlInput, Pose, Sim, track::testhang::flat};

const NONE: ControlInput = ControlInput {
    steer: 0.0,
    weight: 0.0,
    pedal: 0.0,
    brake: 0.0,
    preload: false,
    flip: false,
    reset: false,
};

fn rolling(speed: f32, height: f32, yaw_deg: f32) -> Sim {
    let mut s = Sim::new(flat(250.0), BikeSpec::default());
    let (sin, cos) = (yaw_deg.to_radians() * 0.5).sin_cos();
    s.place(
        Pose {
            translation: [0.0, height, -20.0],
            rotation: [0.0, sin, 0.0, cos],
        },
        [0.0, 0.0, -speed],
    );
    s
}

fn main() {
    for speed in [5.0, 9.0, 13.0] {
        let mut s = rolling(speed, 0.96, 0.0);
        let mut line = format!("Lenken bei {speed:>4} m/s:");
        for i in 1..=72 {
            s.step(&ControlInput { steer: 1.0, ..NONE });
            if i % 12 == 0 {
                line += &format!(
                    "  {:.1}s x {:.2} {:.0}°",
                    i as f32 / 60.0,
                    s.bike_pose().translation[0],
                    s.state().lean.to_degrees()
                );
            }
        }
        println!("{line}");
    }
    let mut s = Sim::default();
    let pilot = Autopilot::default();
    let (mut step, mut drive) = (0.0, 0.0);
    for _ in 0..3000 {
        let t = std::time::Instant::now();
        let input = pilot.drive(&s);
        drive += t.elapsed().as_secs_f64();
        let t = std::time::Instant::now();
        s.step(&input);
        step += t.elapsed().as_secs_f64();
    }
    println!(
        "Rechenzeit je Takt: Schritt {:.3} ms, Autopilot {:.3} ms",
        step / 3.0,
        drive / 3.0
    );
    let hop = |every: u32, hold: u32| {
        let mut s = rolling(8.0, 0.96, 0.0);
        let mut pumps = Vec::new();
        for i in 0..360 {
            s.step(&ControlInput {
                preload: hold > 0 && i % every < hold,
                ..NONE
            });
            if hold > 0 && i % every == hold {
                pumps.push(s.state().last_pump);
            }
        }
        (s.state().speed, pumps)
    };
    println!("6 s rollen: {:.2} m/s", hop(40, 0).0);
    println!("6 s hüpfen: {:.2?}", hop(40, 24));
    let mut s = rolling(8.0, 2.6, 45.0);
    while !s.state().grounded || s.state().last_air_time == 0.0 {
        s.step(&ControlInput {
            steer: -1.0,
            ..NONE
        });
        if s.tick() > 120 {
            break;
        }
    }
    let [x, y, z, w] = s.bike_pose().rotation;
    let yaw = (2.0 * (x * z + w * y))
        .atan2(1.0 - 2.0 * (x * x + y * y))
        .to_degrees();
    println!(
        "Quer gelandet nach {:.2} s mit {yaw:.0}°, Sturz {:?}",
        s.state().last_air_time,
        s.state().crash
    );
}
