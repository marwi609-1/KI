//! Einfacher Fahrer für Tests und Messfahrten: folgt der Trailmitte, begrenzt das Tempo und
//! bremst rechtzeitig vor engen Kurven.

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

/// Schräglage, mit der der Autopilot Kurven plant (Tangens von rund 45°).
const CORNER_GRIP: f32 = 1.0;
/// Verzögerung in m/s², mit der er vor Kurven rechnet.
const CORNER_BRAKING: f32 = 4.0;
/// So weit schaut er voraus, in Metern.
const LOOK_AHEAD: f32 = 45.0;

impl Autopilot {
    /// Höchstes Tempo an der Stelle `s`, mit dem alle Kurven voraus noch zu schaffen sind.
    fn corner_speed(&self, course: &track::course::Course, s: f32) -> f32 {
        let from = course.stations.partition_point(|p| p.s < s);
        course.stations[from..]
            .iter()
            .step_by(4)
            .take_while(|p| p.s < s + LOOK_AHEAD)
            .map(|p| {
                let corner = CORNER_GRIP * GRAVITY / p.curvature.abs().max(1e-3);
                (corner + 2.0 * CORNER_BRAKING * (p.s - s)).sqrt()
            })
            .fold(self.max_speed, f32::min)
    }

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
            let close = |t: &&track::course::Tree| {
                (t.pos[0] - x).powi(2) + (t.pos[2] - z).powi(2) < 20.0 * 20.0
            };
            let ahead = course.trees.iter().filter(close).filter_map(|t| {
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
        let limit = self.corner_speed(course, s);
        let steer = lean / sim.spec().steering.max_lean_deg.to_radians();

        ControlInput {
            steer: steer.clamp(-1.0, 1.0),
            pedal: f32::from(u8::from(v < limit - 0.5)),
            brake: ((v - limit) * 0.5).clamp(0.0, 1.0),
            ..ControlInput::default()
        }
    }
}
