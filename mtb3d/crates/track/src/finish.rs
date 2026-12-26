//! Zielbereich: hängt an jeden Trail einen Auslauf an und stellt Zielbogen, Banden und
//! Zuschauer auf.

use std::f32::consts::PI;

use crate::course::{DS, Lcg, Row, cross_section, smoothstep};
use crate::schema::TrailPoint;
use crate::terrain::HeightGrid;

/// So viele Meter kommen hinter dem letzten Punkt aus der Trail-Datei dazu.
pub(crate) const RUN_OUT: f32 = 75.0;
/// Die Ziellinie liegt so weit hinter dem letzten Punkt.
const LINE: f32 = 30.0;
/// Gefälle am Ende des Auslaufs und Weg bis dahin.
const FLAT_GRADE: std::ops::RangeInclusive<f32> = 0.02..=0.08;
const FLATTEN: f32 = 45.0;
const WIDTH: f32 = 8.0;

/// Abstand der Banden von der Mitte. Bogen und Zuschauer stehen dahinter.
const BOARD_SIDE: f32 = 5.0;
const BOARD_LENGTH: f32 = 3.6;
pub const BOARD_HEIGHT: f32 = 0.9;
pub const BOARD_DEPTH: f32 = 0.08;
const ARCH_SIDE: f32 = 5.8;
pub const ARCH_RADIUS: f32 = 0.42;

/// Aufbauten am Ziel.
#[derive(Clone, Debug, PartialEq)]
pub struct Finish {
    /// Ziellinie entlang des Trails.
    pub s: f32,
    /// Vorder- und Hinterkante der Ziellinie, von links nach rechts, alle halbe Meter.
    pub line: [Vec<[f32; 3]>; 2],
    /// Fußpunkte des Zielbogens, links und rechts.
    pub arch: [[f32; 3]; 2],
    pub boards: Vec<Board>,
    pub crowd: Vec<Spectator>,
}

/// Eine Bande. Vom Trail aus gelesen läuft die Schrift von `from` nach `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    /// Untere Ecken.
    pub from: [f32; 3],
    pub to: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spectator {
    pub pos: [f32; 3],
    /// Blickrichtung wie bei [`crate::course::Station::heading`].
    pub heading: f32,
    /// Zufallswert 0..1 für Aussehen und Takt.
    pub look: f32,
    pub flag: bool,
}

/// Verlängert den Trail geradeaus. Er wird breiter und läuft flach aus.
pub(crate) fn with_run_out(points: &[TrailPoint]) -> Vec<TrailPoint> {
    const STEP: f32 = 2.0;
    let mut out = points.to_vec();
    let last = points[points.len() - 1];
    let before = points[points.len().saturating_sub(4)];
    let (dx, dz) = (last.pos[0] - before.pos[0], last.pos[2] - before.pos[2]);
    let length = dx.hypot(dz).max(1e-3);
    let grade = (before.pos[1] - last.pos[1]) / length;
    let flat = grade.clamp(*FLAT_GRADE.start(), *FLAT_GRADE.end());
    let mut y = last.pos[1];
    for i in 1..=(RUN_OUT / STEP).ceil() as usize {
        let d = (i as f32 * STEP).min(RUN_OUT);
        let step = d - (i - 1) as f32 * STEP;
        y -= step * (grade + (flat - grade) * smoothstep(0.0, FLATTEN, d));
        out.push(TrailPoint {
            pos: [
                last.pos[0] + dx / length * d,
                y,
                last.pos[2] + dz / length * d,
            ],
            width: last.width + (WIDTH - last.width) * smoothstep(0.0, 25.0, d),
            bank_deg: last.bank_deg * (1.0 - smoothstep(0.0, 12.0, d)),
        });
    }
    out
}

/// Stellt alles auf. `terrain` muss schon an den Trail angelegt sein.
pub(crate) fn build(rows: &[Row], terrain: &HeightGrid) -> Finish {
    let last = rows[rows.len() - 1].s;
    // Ort am Boden, `u` Meter rechts der Mitte.
    let place = |s: f32, u: f32| -> [f32; 3] {
        let i = rows.partition_point(|r| r.s < s - DS * 0.5);
        let row = &rows[i.min(rows.len() - 1)];
        let (sin, cos) = row.heading.sin_cos();
        let (x, z) = (row.x + cos * u, row.z - sin * u);
        let y = if u.abs() < row.profile.band {
            row.base + cross_section(row, u)
        } else {
            terrain.sample(x, z)
        };
        [x, y, z]
    };
    let heading = rows[rows.len() - 1].heading;
    let s = ((last - RUN_OUT + LINE) / DS).round() * DS;

    let mut boards = Vec::new();
    let mut at = s - 27.0;
    while at + BOARD_LENGTH < last - 4.5 {
        let next = at + BOARD_LENGTH;
        boards.push(Board {
            from: place(at, -BOARD_SIDE),
            to: place(next, -BOARD_SIDE),
        });
        boards.push(Board {
            from: place(next, BOARD_SIDE),
            to: place(at, BOARD_SIDE),
        });
        at = next + 0.1;
    }
    // Quer am Ende, mit Blick zum Ziel.
    let part = 2.0 * BOARD_SIDE / 3.0;
    for k in 0..3 {
        let u = -BOARD_SIDE + part * k as f32;
        boards.push(Board {
            from: place(last - 4.0, u + 0.05),
            to: place(last - 4.0, u + part - 0.05),
        });
    }

    let mut rng = Lcg(4711);
    let mut crowd = Vec::new();
    let mut stand = |density: f32, s: f32, u: f32, heading: f32| {
        // Immer gleich viele Zufallszahlen, damit eine Änderung nicht alle anderen versetzt.
        let [here, ds, du, turn, look, flag] = std::array::from_fn(|_| rng.next());
        if here < density {
            crowd.push(Spectator {
                pos: place(s + (ds - 0.5) * 0.4, u + (du - 0.5) * 0.4),
                heading: heading + (turn - 0.5) * 0.6,
                look,
                flag: flag < 0.3,
            });
        }
    };
    let mut at = s - 25.0;
    while at < last - 5.0 {
        for side in [-1.0f32, 1.0] {
            for u in [6.2, 7.3] {
                // Am Bogen selbst ist kein Platz, drumherum stehen die meisten.
                if (at - s).abs() > 1.2 {
                    let density = 0.65 - 0.012 * (at - s).abs();
                    // Blick zum Trail und den Fahrern entgegen. Positiv = nach links, dorthin
                    // schaut, wer rechts steht.
                    stand(density, at, side * u, heading + side * PI * 0.72);
                }
            }
        }
        at += 1.1;
    }
    for back in [2.9, 1.8] {
        for k in -5..=5 {
            stand(0.75, last - back, k as f32, heading + PI);
        }
    }

    Finish {
        s,
        line: [s - DS, s + DS].map(|s| (-8..=8).map(|k| place(s, k as f32 * 0.5)).collect()),
        arch: [place(s, -ARCH_SIDE), place(s, ARCH_SIDE)],
        boards,
        crowd,
    }
}
