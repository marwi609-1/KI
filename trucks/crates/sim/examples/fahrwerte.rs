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
    lenkung();
    println!(
        "Simulierte Zeit {:.1} s, Rechenzeit {:.1} ms",
        s.time(),
        started.elapsed().as_secs_f64() * 1000.0
    );
}

/// Hält die Geschwindigkeit ungefähr bei `v` (einfacher P-Regler über Gas und Bremse).
fn cruise(s: &Sim, v: f32, steer: f32) -> ControlInput {
    let dv = v - s.vehicle_state().forward_speed;
    ControlInput {
        throttle: (dv * 0.5 + 0.3).clamp(0.0, 1.0),
        brake: (-dv * 0.3).clamp(0.0, 1.0),
        steer,
        ..Default::default()
    }
}

/// Gierrate in Grad/s (positiv = im Uhrzeigersinn von oben = rechts).
fn yaw_rate(s: &Sim) -> f32 {
    -s.vehicle_angular_velocity()[1].to_degrees()
}

/// Lenkantwort bei mehreren Geschwindigkeiten: kurzer Tipp und volles Einlenken.
fn lenkung() {
    println!("Lenkantwort (Tastatur, Lenkung voll rechts):");
    println!(
        "  v km/h | Tipp 0,1 s: Kurswechsel | voll: Gierrate nach 0,25 s | stationär | Querbeschl. | Heck-Rutschen"
    );
    for v in [10.0_f32, 20.0, 28.0] {
        // Tipp: 0,1 s volle Lenkung, dann 1,5 s geradeaus. Kurswechsel = Drehung der Fahrtrichtung.
        let mut s = Sim::new(&scenes::flat(), VehicleParams::pickup());
        for _ in 0..(8.0 / DT) as usize {
            let c = cruise(&s, v, 0.0);
            s.step(&c);
        }
        let heading = |s: &Sim| {
            let vel = s.vehicle_velocity();
            vel[0].atan2(-vel[2]).to_degrees()
        };
        let h0 = heading(&s);
        for i in 0..(1.6 / DT) as usize {
            let steer = if (i as f32) * DT < 0.1 { 1.0 } else { 0.0 };
            let c = cruise(&s, v, steer);
            s.step(&c);
        }
        let tap = heading(&s) - h0;

        // Voll einlenken für 3 s.
        let mut s = Sim::new(&scenes::flat(), VehicleParams::pickup());
        for _ in 0..(8.0 / DT) as usize {
            let c = cruise(&s, v, 0.0);
            s.step(&c);
        }
        let mut early = 0.0;
        let mut rates = Vec::new();
        let mut slip = Vec::new();
        for i in 0..(3.0 / DT) as usize {
            let c = cruise(&s, v, 1.0);
            s.step(&c);
            let t = i as f32 * DT;
            if (t - 0.25).abs() < DT / 2.0 {
                early = yaw_rate(&s);
            }
            if t > 2.0 {
                rates.push(yaw_rate(&s));
                let w = s.vehicle_state().wheels;
                slip.push((w[2].lateral_slip.abs() + w[3].lateral_slip.abs()) / 2.0);
            }
        }
        let steady = rates.iter().sum::<f32>() / rates.len() as f32;
        let speed = s.vehicle_state().speed;
        let lat = speed * steady.to_radians() / 9.81;
        let rear_slip = slip.iter().sum::<f32>() / slip.len() as f32;
        println!(
            "  {:6.0} | {:6.1}°                | {:6.0} °/s                | {:5.0} °/s | {:4.2} g      | {:4.1} m/s",
            v * 3.6,
            tap,
            early,
            steady,
            lat,
            rear_slip
        );
    }
}
