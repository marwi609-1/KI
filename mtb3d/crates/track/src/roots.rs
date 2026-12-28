//! Wurzelfelder: Wurzeln laufen vom Rand quer über den Weg und ragen ein paar Zentimeter heraus.
//!
//! Zu sehen sind runde Stränge, gezeichnet in `game/src/nature.rs`. Für die Räder liegt darüber
//! ein flacherer Buckel ohne senkrechte Kanten, sonst bliebe das Bike hängen.

use std::f32::consts::TAU;

use crate::course::{Lcg, Row, cross_section, smoothstep};

/// Abstand der Punkte einer Wurzel quer zum Weg in Metern.
const STEP: f32 = 0.18;
/// Halbe Länge des Buckels für die Räder in Fahrtrichtung, in Metern.
const BUMP: f32 = 0.28;

/// Ein Stück Trail voller Wurzeln.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RootField {
    /// Mitte des Felds am Boden.
    pub center: [f32; 3],
    pub length: f32,
    pub roots: Vec<Root>,
    /// Buckel für die Räder, nur zur Kollision.
    pub bumps: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
}

/// Strang vom dicken zum dünnen Ende.
#[derive(Clone, Debug, PartialEq)]
pub struct Root {
    pub points: Vec<RootPoint>,
    /// Zufallswert 0..1 für die Farbe.
    pub look: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RootPoint {
    /// Punkt am Boden.
    pub pos: [f32; 3],
    /// Normale des Bodens.
    pub up: [f32; 3],
    pub radius: f32,
    /// So hoch ragt die Wurzel aus dem Boden, unter 0 liegt sie darin.
    pub height: f32,
}

/// Punkt auf dem Trailband, `u` nach rechts.
fn place(rows: &[Row], s: f32, u: f32) -> [f32; 3] {
    let i = rows.partition_point(|r| r.s < s).clamp(1, rows.len() - 1);
    let (a, b) = (&rows[i - 1], &rows[i]);
    let t = ((s - a.s) / (b.s - a.s).max(1e-6)).clamp(0.0, 1.0);
    let [p, q] = [a, b].map(|row| {
        let (sin, cos) = row.heading.sin_cos();
        [
            row.x + cos * u,
            row.base + cross_section(row, u),
            row.z - sin * u,
        ]
    });
    std::array::from_fn(|k| p[k] + (q[k] - p[k]) * t)
}

/// Normale des Trailbands.
fn normal(rows: &[Row], s: f32, u: f32) -> [f32; 3] {
    let diff = |a: [f32; 3], b: [f32; 3]| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let ahead = diff(place(rows, s + 0.2, u), place(rows, s - 0.2, u));
    let right = diff(place(rows, s, u + 0.2), place(rows, s, u - 0.2));
    let n = [
        right[1] * ahead[2] - right[2] * ahead[1],
        right[2] * ahead[0] - right[0] * ahead[2],
        right[0] * ahead[1] - right[1] * ahead[0],
    ];
    let long = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    n.map(|v| v / long)
}

/// Verlauf einer Wurzel in Trailkoordinaten.
struct Path {
    from: [f32; 2],
    /// Ziel quer zum Weg.
    to: f32,
    /// Versatz entlang des Trails je Meter quer.
    slant: f32,
    radius: f32,
    height: f32,
    phase: f32,
    look: f32,
}

impl Path {
    fn at(&self, u: f32) -> f32 {
        let across = (u - self.from[1]).abs();
        let bend = |x: f32| {
            0.15 * (x * 1.7 + self.phase).sin()
                + 0.07 * (x * 4.3 + 2.0 * self.phase).sin()
                + 0.03 * (x * 9.1 + 3.0 * self.phase).sin()
        };
        self.from[0] + self.slant * across + bend(across) - bend(0.0)
    }
}

impl RootField {
    /// Lässt `count` Wurzeln auf `length` Metern ab `s` wachsen, höchstens `height` Meter hoch.
    pub(crate) fn grow(
        rows: &[Row],
        s: f32,
        length: f32,
        height: f32,
        count: u32,
        seed: u32,
    ) -> Self {
        let mut rng = Lcg(seed.wrapping_mul(131).wrapping_add((s * 4.0) as u32));
        let mut field = Self {
            center: place(rows, s + length * 0.5, 0.0),
            length,
            ..Self::default()
        };
        for i in 0..count {
            let [at, side, reach, slant, thick, high, phase, look] =
                std::array::from_fn(|_| rng.next());
            let at = s + (i as f32 + at) * length / count as f32;
            let row = &rows[rows.partition_point(|r| r.s < at).min(rows.len() - 1)];
            let (half, band) = (row.profile.feature.0, row.profile.band);
            let side = if side < 0.5 { -1.0 } else { 1.0 };
            let path = Path {
                from: [at, side * band * 0.9],
                // Die meisten reichen über die ganze Fahrspur, manche enden vorher.
                to: -side * half * (1.4 * reach.sqrt() - 0.1),
                slant: 1.2 * (slant - 0.5),
                radius: 0.06 + 0.07 * thick * thick,
                height: height * (0.6 + 0.4 * high),
                phase: phase * TAU,
                look,
            };
            field.add(rows, &path, [s, s + length]);
            // Dünnere Seitenwurzeln, erst zur einen, dann zur anderen Seite.
            let first = if path.slant > 0.0 { -1.0 } else { 1.0 };
            for turn in [first, -first] {
                if rng.next() < 0.35 {
                    continue;
                }
                let u = path.from[1] * (0.7 - 0.7 * rng.next());
                let branch = Path {
                    from: [path.at(u), u],
                    slant: turn * (0.3 + 0.5 * rng.next()),
                    radius: path.radius * (0.4 + 0.3 * rng.next()),
                    height: path.height * 0.65,
                    phase: path.phase + 2.0 * turn,
                    ..path
                };
                field.add(rows, &branch, [s, s + length]);
            }
        }
        field
    }

    fn add(&mut self, rows: &[Row], path: &Path, [start, end]: [f32; 2]) {
        let long = (path.to - path.from[1]).abs();
        if long < 0.8 {
            return;
        }
        let steps = (long / STEP).ceil() as usize;
        let first = self.bumps.len() as u32;
        let mut points = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let t = k as f32 / steps as f32;
            let u = path.from[1] + (path.to - path.from[1]) * t;
            let s = path.at(u).clamp(start, end);
            // Zur Spitze hin dünner, dazwischen Knoten.
            let knots = 1.0 + 0.16 * (t * long * 6.1 + path.phase).sin();
            let radius = path.radius * (1.0 - 0.65 * t) * knots;
            // Beide Enden tauchen in den Boden, dazwischen liegt sie mal höher, mal tiefer.
            let out = smoothstep(0.0, 0.5, t * long) * smoothstep(0.0, 0.7, (1.0 - t) * long);
            let wave = 0.65 + 0.35 * (t * long * 2.6 + path.phase).sin();
            let height = (path.height * wave * (1.0 - 0.3 * t) + 0.02) * out - 0.02;
            points.push(RootPoint {
                pos: place(rows, s, u),
                up: normal(rows, s, u),
                radius: radius.max(height * 0.7),
                height,
            });
            for (ds, part) in [(-1.0, 0.0), (-0.5, 0.5), (0.0, 1.0), (0.5, 0.5), (1.0, 0.0)] {
                let mut pos = place(rows, s + ds * BUMP, u);
                pos[1] += (height + 0.01) * part - 0.01;
                self.bumps.push(pos);
            }
        }
        for k in 0..steps as u32 {
            for j in 0..4 {
                let a = first + k * 5 + j;
                self.indices.extend([[a, a + 1, a + 6], [a, a + 6, a + 5]]);
            }
        }
        self.roots.push(Root {
            points,
            look: path.look,
        });
    }
}
