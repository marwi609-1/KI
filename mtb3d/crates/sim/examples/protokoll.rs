//! Fahrtprotokoll des Autopiloten auf dem Testhang, zum Nachsehen beim Abstimmen.
//! Aufruf: cargo run --release -p sim --example protokoll [Tempo] [Checkpoint]

use sim::{Autopilot, Sim};

fn main() {
    let args: Vec<f32> = std::env::args()
        .skip(1)
        .filter_map(|a| a.parse().ok())
        .collect();
    let pilot = Autopilot {
        max_speed: args.first().copied().unwrap_or(14.0),
        ..Default::default()
    };
    let mut sim = Sim::default();
    if let Some(cp) = args.get(1) {
        sim.go_to_checkpoint(*cp as usize, 5.0);
    }
    let mut crashes = 0;
    for tick in 0..60 * 90 {
        let was = sim.state().crash;
        let input = pilot.drive(&sim);
        sim.step(&input);
        let st = sim.state();
        let (s, u) = sim.progress();
        if was.is_none()
            && let Some(c) = st.crash
        {
            crashes += 1;
            println!(
                "STURZ {c:?} bei s {s:.1} u {u:.1} v {:.1} Aufprall {:.1}",
                st.speed, st.last_landing_speed
            );
        }
        if tick % 20 == 0 {
            println!(
                "t {:5.2} s {s:6.1} u {u:5.2} v {:5.2} lean {:5.1} steer {:5.2} slide {:5.2} cmp {:.2} {:.2} {} air {:.2} land {:.1}",
                tick as f32 / 60.0,
                st.speed,
                st.lean.to_degrees(),
                input.steer,
                st.slide,
                st.compression[0],
                st.compression[1],
                if st.grounded { "B" } else { "-" },
                st.air_time,
                st.last_landing_speed
            );
        }
        if s > sim.course().length - 25.0 || crashes > 4 {
            println!(
                "Ende bei s {s:.1} nach {:.1} s, Stürze {crashes}",
                tick as f32 / 60.0
            );
            break;
        }
    }
}
