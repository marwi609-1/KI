//! Einfacher Fahrer für Tests und Messfahrten: folgt der Trailmitte mit begrenztem Tempo.

use crate::{ControlInput, GRAVITY, Sim};

#[derive(Clone, Copy, Debug)]
pub struct Autopilot {
    /// Tempo, über dem gebremst wird, in m/s.
    pub max_speed: f32,
    /// Weicht Bäumen auf dem Trail aus.
    pub avoid_trees: bool,
}

impl Default for Autopilot {
    fn default() -> Self {
        Self {
            max_speed: 14.0,
            avoid_trees: true,
        }
    }
}

impl Autopilot {
    pub fn drive(&self, sim: &Sim) -> ControlInput {
        let state = sim.state();
        let course = sim.course();
        let (s, _) = sim.progress();
        let v = state.speed.max(1.0);
        let pose = sim.bike_pose();
        let [x, _, z] = pose.translation;

        let reach = 3.0 + 0.45 * v;
        let target = course.at(s + reach);
        let mut u = 0.0;
        if self.avoid_trees {
            // Der nächste Baum voraus bestimmt die Seite.
            let ahead = course.trees.iter().filter_map(|t| {
                let (ts, tu) = course.locate(t.pos, s + 8.0);
                (tu.abs() < 3.0 && ts > s - 0.5 && ts < s + 14.0).then_some((ts, tu))
            });
            if let Some((_, tu)) = ahead.min_by(|a, b| a.0.total_cmp(&b.0)) {
                u = -tu.signum() * 1.1;
            }
        }
        let (sin, cos) = target.heading.sin_cos();
        let (dx, dz) = (target.pos[0] + cos * u - x, target.pos[2] - sin * u - z);
        // Kurs aus dem Quaternion: Vorwärts ist lokales −Z.
        let [qx, qy, qz, qw] = pose.rotation;
        let (fx, fz) = (
            -2.0 * (qx * qz + qw * qy),
            -(1.0 - 2.0 * (qx * qx + qy * qy)),
        );
        let error = (fx * dz - fz * dx).atan2(fx * dx + fz * dz);
        let curvature = 2.0 * error.sin() / (dx * dx + dz * dz).sqrt().max(1.0);
        let lean = (v * v * curvature / GRAVITY).atan();
        let steer = lean / sim.spec().steering.max_lean_deg.to_radians();

        ControlInput {
            steer: steer.clamp(-1.0, 1.0),
            pedal: f32::from(u8::from(v < self.max_speed - 0.5)),
            brake: ((v - self.max_speed) * 0.5).clamp(0.0, 1.0),
            ..ControlInput::default()
        }
    }
}
