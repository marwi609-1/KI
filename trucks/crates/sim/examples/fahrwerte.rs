//! Gibt die wichtigsten Fahrwerte des Pickups aus (Messfahrten in der flachen Testwelt).
//! Aufruf: `cargo run -p sim --release --example fahrwerte`

use std::time::Instant;

use sim::{ControlInput, DT, Sim, VehicleParams, scenes};

fn main() {
    let started = Instant::now();
    let mut s = Sim::new(&scenes::flat(), VehicleParams::pickup());
    let idle = ControlInput::default();
    let gas = ControlInput {
        throttle: 1.0,
        ..Default::default()
    };
    for _ in 0..120 {
        s.step(&idle);
    }
    println!(
        "Ruhelage: Chassis-Höhe {:.2} m, Räder am Boden {}",
        s.vehicle_pose().translation[1],
        s.vehicle_state().grounded_wheels
    );

    let mut t = 0.0;
    let mut t90 = None;
    while t < 15.0 {
        s.step(&gas);
        t += DT;
        if t90.is_none() && s.vehicle_state().forward_speed >= 27.0 {
            t90 = Some(t);
        }
    }
    let top = s.vehicle_state().forward_speed;
    println!(
        "Höchstgeschwindigkeit: {:.1} m/s = {:.0} km/h",
        top,
        top * 3.6
    );
    println!("0 → 27 m/s (90 %): {:.2} s", t90.unwrap_or(f32::NAN));

    let start = s.vehicle_pose().translation;
    let brake = ControlInput {
        brake: 1.0,
        ..Default::default()
    };
    let mut tb = 0.0;
    while s.vehicle_state().forward_speed > 0.5 {
        s.step(&brake);
        tb += DT;
    }
    let end = s.vehicle_pose().translation;
    let d = ((end[0] - start[0]).powi(2) + (end[2] - start[2]).powi(2)).sqrt();
    println!(
        "Bremsweg aus {:.0} km/h: {:.1} m in {:.2} s",
        top * 3.6,
        d,
        tb
    );
    println!(
        "Simulierte Zeit {:.1} s, Rechenzeit {:.1} ms",
        s.time(),
        started.elapsed().as_secs_f64() * 1000.0
    );
}
