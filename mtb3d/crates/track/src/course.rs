//! Fahrbare Strecke als fertige Geometrie: Trailband, Hang, Bäume und Checkpoints.
//!
//! Eine Strecke entsteht aus einer Folge von [`Segment`]en (Länge, Kurve, Gefälle, Form).
//! Phase 2 ersetzt die Segmente durch die Kurve aus Blender, Band und Hang bleiben.
//!
//! Lagen auf dem Trail: `s` = Weg entlang der Mitte in Metern, `u` = Abstand nach rechts.

use std::f32::consts::{PI, TAU};

/// Abstand der Stützstellen entlang der Mitte in Metern.
const DS: f32 = 0.25;
/// Kurven, Gefälle und Querneigung gehen über diese Länge ineinander über.
const BLEND: f32 = 6.0;
/// Bis zu diesem Abstand von der Mitte ist das Band fahrbar.
pub const HALF_WIDTH: f32 = 8.0;
/// Seitliche Ausdehnung der Hindernisse. Daneben kann man vorbeifahren.
const FEATURE_FULL: f32 = 2.2;
const FEATURE_END: f32 = 3.8;
/// Kantenlänge einer Zelle des Hangs in Metern.
const HILL_CELL: f32 = 5.0;
/// Abstand der Slalombäume in Metern.
const SLALOM_GAP: f32 = 18.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Feature {
    Flat,
    /// Wellenbahn: Anzahl, Wellenlänge und Höhe.
    Waves {
        length: f32,
        height: f32,
    },
    /// Tisch: Absprung, Plateau, Landung.
    Table {
        height: f32,
        ramp: f32,
        top: f32,
        landing: f32,
    },
    /// Wie der Tisch, aber mit Lücke statt Plateau.
    Double {
        height: f32,
        ramp: f32,
        gap: f32,
        landing: f32,
    },
    /// Senkrechte Stufe nach unten am Ende des Segments.
    Drop {
        height: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub name: &'static str,
    pub length: f32,
    /// Richtungsänderung in Grad, positiv = nach rechts.
    pub turn_deg: f32,
    /// Gefälle in Prozent, positiv = bergab.
    pub grade: f32,
    /// Ausprägung der Steilkurve, 0..=1.
    pub berm: f32,
    /// Hang quer zum Trail in Grad, positiv = rechts tiefer.
    pub side_slope_deg: f32,
    pub feature: Feature,
    /// Setzt am Anfang einen Checkpoint.
    pub checkpoint: bool,
    /// Bäume auf dem Trail als Slalom.
    pub slalom: bool,
}

impl Segment {
    pub const fn new(name: &'static str, length: f32, grade: f32) -> Self {
        Self {
            name,
            length,
            turn_deg: 0.0,
            grade,
            berm: 0.0,
            side_slope_deg: 0.0,
            feature: Feature::Flat,
            checkpoint: false,
            slalom: false,
        }
    }
}

/// Dreiecksnetz für Darstellung und Kollision.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SurfaceMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Lineare Farbe, wird mit der Bodentextur multipliziert.
    pub colors: Vec<[f32; 4]>,
    pub indices: Vec<[u32; 3]>,
}

/// Punkt auf der Mittellinie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub s: f32,
    pub pos: [f32; 3],
    /// Richtung in Radiant um die Hochachse, 0 = Norden, positiv = nach links.
    pub heading: f32,
    /// Krümmung in 1/m, positiv = Rechtskurve.
    pub curvature: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tree {
    /// Fußpunkt.
    pub pos: [f32; 3],
    pub radius: f32,
    pub height: f32,
    pub yaw: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Checkpoint {
    pub name: &'static str,
    pub s: f32,
    pub pos: [f32; 3],
    pub heading: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    pub stations: Vec<Station>,
    pub trail: SurfaceMesh,
    pub hill: SurfaceMesh,
    pub trees: Vec<Tree>,
    pub checkpoints: Vec<Checkpoint>,
    pub length: f32,
}

/// Stützstelle mit allem, was den Querschnitt bestimmt.
#[derive(Clone, Copy)]
struct Row {
    s: f32,
    x: f32,
    z: f32,
    heading: f32,
    curvature: f32,
    /// Höhe ohne Hindernis.
    base: f32,
    /// Höhe des Hindernisses über `base`.
    feature: f32,
    /// Steilkurve mit Vorzeichen: positiv = Rechtskurve, also linker Rand hoch.
    berm: f32,
    side_slope: f32,
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Feature {
    /// Höhe über dem Trail an der Stelle `x` im Segment.
    fn height(self, x: f32, segment: f32) -> f32 {
        let landing = |x: f32, height: f32, length: f32| {
            if (0.0..length).contains(&x) {
                height * 0.5 * (1.0 + (PI * x / length).cos())
            } else {
                0.0
            }
        };
        match self {
            Self::Flat => 0.0,
            Self::Waves { length, height } => {
                let count = (segment / length).floor();
                if x < count * length {
                    height * 0.5 * (1.0 - (TAU * x / length).cos())
                } else {
                    0.0
                }
            }
            Self::Table {
                height,
                ramp,
                top,
                landing: down,
            } => {
                if x < ramp {
                    height * (x / ramp).powi(2)
                } else if x < ramp + top {
                    height
                } else {
                    landing(x - ramp - top, height, down)
                }
            }
            Self::Double {
                height,
                ramp,
                gap,
                landing: down,
            } => {
                if x < ramp {
                    height * (x / ramp).powi(2)
                } else if x < ramp + gap {
                    0.0
                } else {
                    landing(x - ramp - gap, height, down)
                }
            }
            // Die Stufe selbst steckt in der Grundhöhe, siehe `rows`.
            Self::Drop { .. } => 0.0,
        }
    }

    /// Stellen im Segment, an denen die Höhe springt.
    fn edges(self) -> Vec<f32> {
        match self {
            Self::Double { ramp, gap, .. } => vec![ramp, ramp + gap],
            _ => Vec::new(),
        }
    }
}

/// Höhe des Querschnitts über der Grundhöhe.
fn cross_section(row: &Row, u: f32) -> f32 {
    let mut h =
        row.feature * (1.0 - smoothstep(FEATURE_FULL, FEATURE_END, u.abs())).clamp(0.0, 1.0);
    // Ränder leicht hochgezogen, damit man nicht ungewollt abkommt.
    h += 0.05 * (u.abs() - 4.0).max(0.0).powi(2);
    // Steilkurve: Parabel, außen gerade mit gut 40 Grad.
    let out = -u * row.berm.signum();
    const K: f32 = 0.085;
    let v = (out + 1.5).clamp(0.0, 5.0);
    h += row.berm.abs() * (K * v * v + 2.0 * K * 5.0 * (out - 3.5).max(0.0));
    h - row.side_slope.to_radians().tan() * u.clamp(-6.0, 6.0)
}

fn rows(segments: &[Segment]) -> Vec<Row> {
    let total: f32 = segments.iter().map(|s| s.length).sum();
    let n = (total / DS).round() as usize;
    let mut starts = Vec::new();
    let mut at = 0.0;
    for seg in segments {
        starts.push(at);
        at += seg.length;
    }
    let find = |s: f32| {
        let i = starts
            .partition_point(|&start| start <= s + 1e-4)
            .saturating_sub(1);
        (&segments[i], s - starts[i])
    };
    // Werte je Segment, danach über `BLEND` geglättet.
    let raw: Vec<[f32; 4]> = (0..=n)
        .map(|i| {
            let (seg, _) = find((i as f32 * DS).min(total - 1e-3));
            [
                seg.turn_deg.to_radians() / seg.length,
                seg.grade / 100.0,
                seg.berm * seg.turn_deg.signum(),
                seg.side_slope_deg,
            ]
        })
        .collect();
    let half = (BLEND / DS / 2.0) as usize;
    let smooth = |i: usize| -> [f32; 4] {
        let (a, b) = (i.saturating_sub(half), (i + half).min(n));
        let mut sum = [0.0; 4];
        for row in &raw[a..=b] {
            for k in 0..4 {
                sum[k] += row[k];
            }
        }
        sum.map(|v| v / (b - a + 1) as f32)
    };

    let (mut x, mut z, mut heading, mut base) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut out = Vec::with_capacity(n + 8);
    for i in 0..=n {
        let s = i as f32 * DS;
        let [curvature, grade, berm, side_slope] = smooth(i);
        let (seg, local) = find(s.min(total - 1e-3));
        let mut row = Row {
            s,
            x,
            z,
            heading,
            curvature,
            base,
            feature: seg.feature.height(local, seg.length),
            berm,
            side_slope,
        };
        // An Kanten zwei Reihen an derselben Stelle: erst die Höhe davor, dann die danach.
        if seg.feature.edges().iter().any(|e| (e - local).abs() < 0.01) {
            let before = seg.feature.height(local - 0.01, seg.length);
            out.push(Row {
                s: s - 0.005,
                feature: before,
                ..row
            });
        }
        if local < DS * 0.5
            && i > 0
            && let (
                Segment {
                    feature: Feature::Drop { height },
                    ..
                },
                _,
            ) = find(s - DS)
        {
            out.push(Row {
                s: s - 0.005,
                ..row
            });
            base -= height;
            row.base = base;
        }
        out.push(row);
        heading -= curvature * DS;
        x -= heading.sin() * DS;
        z -= heading.cos() * DS;
        base -= grade * DS;
    }
    out
}

/// Seitliche Stützstellen: feines Band, dann eine Böschung unter den Hang.
fn columns() -> Vec<(f32, bool)> {
    let mut u: Vec<(f32, bool)> = (-16..=16).map(|i| (i as f32 * 0.5, true)).collect();
    u.insert(0, (-10.0, true));
    u.insert(0, (-14.0, false));
    u.push((10.0, true));
    u.push((14.0, false));
    u
}

fn trail_mesh(rows: &[Row]) -> SurfaceMesh {
    let columns = columns();
    let mut mesh = SurfaceMesh::default();
    for row in rows {
        let (sin, cos) = row.heading.sin_cos();
        for &(u, on_trail) in &columns {
            let y = if on_trail {
                row.base + cross_section(row, u.clamp(-HALF_WIDTH, HALF_WIDTH))
            } else {
                row.base - 4.0
            };
            mesh.positions.push([row.x + cos * u, y, row.z - sin * u]);
            // Mitte hell und festgefahren, Rand dunkler und grüner, Hindernisse rötlich.
            let edge = smoothstep(1.6, 4.5, u.abs());
            let raised = if u.abs() < FEATURE_END {
                (row.feature * 1.5).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let center = [
                0.95 + 0.2 * raised,
                0.82 - 0.1 * raised,
                0.68 - 0.2 * raised,
            ];
            let side = [0.42, 0.5, 0.3];
            let c = |k: usize| center[k] + (side[k] - center[k]) * edge;
            mesh.colors.push([c(0), c(1), c(2), 1.0]);
        }
    }
    grid_indices(&mut mesh, rows.len(), columns.len());
    mesh.normals = smooth_normals(&mesh);
    mesh
}

/// Dreiecke für ein Gitter aus `rows` Reihen (vorwärts) mit `cols` Punkten (nach rechts).
fn grid_indices(mesh: &mut SurfaceMesh, rows: usize, cols: usize) {
    for r in 0..rows - 1 {
        for c in 0..cols - 1 {
            let a = (r * cols + c) as u32;
            let (b, d) = (a + 1, a + cols as u32);
            mesh.indices.push([a, b, d]);
            mesh.indices.push([b, d + 1, d]);
        }
    }
}

fn smooth_normals(mesh: &SurfaceMesh) -> Vec<[f32; 3]> {
    let mut normals = vec![[0.0f32; 3]; mesh.positions.len()];
    for tri in &mesh.indices {
        let [a, b, c] = tri.map(|i| mesh.positions[i as usize]);
        let (e, f) = (sub(b, a), sub(c, a));
        let n = [
            e[1] * f[2] - e[2] * f[1],
            e[2] * f[0] - e[0] * f[2],
            e[0] * f[1] - e[1] * f[0],
        ];
        for &i in tri {
            for k in 0..3 {
                normals[i as usize][k] += n[k];
            }
        }
    }
    normals
        .into_iter()
        .map(|n| {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if len > 1e-9 {
                n.map(|v| v / len)
            } else {
                [0.0, 1.0, 0.0]
            }
        })
        .collect()
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

/// Hang um den Trail: Höhe aus den nächsten Trailpunkten, unter dem Band abgesenkt.
fn hill_height(rows: &[Row], x: f32, z: f32) -> (f32, f32) {
    let (mut sum, mut weight, mut nearest) = (0.0f32, 0.0f32, f32::MAX);
    for row in rows.iter().step_by(12) {
        let d2 = (row.x - x).powi(2) + (row.z - z).powi(2);
        let w = 1.0 / (d2 + 9.0).powi(2);
        sum += w * row.base;
        weight += w;
        nearest = nearest.min(d2);
    }
    let d = nearest.sqrt();
    let bumps = (x * 0.071).sin() * (z * 0.053).cos() * 2.5 * smoothstep(18.0, 50.0, d);
    let y = sum / weight - 3.0 + 3.4 * smoothstep(13.0, 22.0, d) + bumps;
    (y, d)
}

fn hill_mesh(rows: &[Row]) -> SurfaceMesh {
    const MARGIN: f32 = 90.0;
    let range = |f: fn(&Row) -> f32| {
        let (lo, hi) = rows
            .iter()
            .map(f)
            .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
        (lo - MARGIN, hi + MARGIN)
    };
    let (x0, x1) = range(|r| r.x);
    let (z0, z1) = range(|r| r.z);
    let cols = ((x1 - x0) / HILL_CELL).ceil() as usize + 1;
    let lines = ((z1 - z0) / HILL_CELL).ceil() as usize + 1;
    let mut mesh = SurfaceMesh::default();
    for r in 0..lines {
        for c in 0..cols {
            let (x, z) = (x0 + c as f32 * HILL_CELL, z1 - r as f32 * HILL_CELL);
            mesh.positions.push([x, hill_height(rows, x, z).0, z]);
            mesh.colors.push([0.4, 0.5, 0.28, 1.0]);
        }
    }
    grid_indices(&mut mesh, lines, cols);
    mesh.normals = smooth_normals(&mesh);
    mesh
}

/// Kleiner Zufallsgenerator mit festem Startwert: Der Wald sieht immer gleich aus.
struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

fn plant_trees(rows: &[Row], segments: &[Segment]) -> Vec<Tree> {
    let mut rng = Lcg(7);
    let mut trees = Vec::new();
    let mut at = 0.0;
    for seg in segments {
        if seg.slalom {
            let mut s = at + 8.0;
            let mut side = 1.0;
            while s < at + seg.length - 6.0 {
                let row = &rows[rows.partition_point(|r| r.s < s)];
                let u = side * 1.3;
                trees.push(Tree {
                    pos: [
                        row.x + row.heading.cos() * u,
                        row.base + cross_section(row, u) - 0.1,
                        row.z - row.heading.sin() * u,
                    ],
                    radius: 0.2,
                    height: 9.0,
                    yaw: s,
                });
                side = -side;
                s += SLALOM_GAP;
            }
        }
        at += seg.length;
    }
    // Wald neben dem Trail, nie näher als die Böschung.
    let mut tries = 0;
    let target = trees.len() + 260;
    while trees.len() < target && tries < 4000 {
        tries += 1;
        let row = &rows[(rng.next() * (rows.len() - 1) as f32) as usize];
        let u = (15.0 + rng.next().powi(2) * 45.0) * if rng.next() < 0.5 { -1.0 } else { 1.0 };
        let (x, z) = (row.x + row.heading.cos() * u, row.z - row.heading.sin() * u);
        let (y, d) = hill_height(rows, x, z);
        if d > 14.5 {
            trees.push(Tree {
                pos: [x, y - 0.4, z],
                radius: 0.22,
                height: 7.0 + rng.next() * 5.0,
                yaw: rng.next() * TAU,
            });
        }
    }
    trees
}

impl Course {
    /// Baut die Strecke. Liefert alle gefundenen Fehler statt halb fertiger Geometrie.
    pub fn build(segments: &[Segment]) -> Result<Self, Vec<String>> {
        let errors = validate(segments);
        if !errors.is_empty() {
            return Err(errors);
        }
        let rows = rows(segments);
        let stations: Vec<Station> = rows
            .iter()
            .map(|r| Station {
                s: r.s,
                pos: [r.x, r.base + cross_section(r, 0.0), r.z],
                heading: r.heading,
                curvature: r.curvature,
            })
            .collect();
        let mut course = Self {
            trail: trail_mesh(&rows),
            hill: hill_mesh(&rows),
            trees: plant_trees(&rows, segments),
            checkpoints: Vec::new(),
            length: rows.last().map_or(0.0, |r| r.s),
            stations,
        };
        let mut at = 0.0f32;
        for seg in segments {
            if seg.checkpoint {
                // Der Start liegt etwas vor der Kante, damit das Band schon unter dem Rad ist.
                let s = at.max(3.0);
                let here = course.at(s);
                course.checkpoints.push(Checkpoint {
                    name: seg.name,
                    s,
                    pos: here.pos,
                    heading: here.heading,
                });
            }
            at += seg.length;
        }
        Ok(course)
    }

    /// Punkt der Mittellinie bei `s`, außerhalb des Trails der erste oder letzte.
    pub fn at(&self, s: f32) -> Station {
        let i = self
            .stations
            .partition_point(|p| p.s < s)
            .min(self.stations.len() - 1);
        self.stations[i]
    }

    /// Lage auf dem Trail: Weg `s` und Abstand nach rechts `u`. Gesucht wird in der Nähe von
    /// `near`, damit eine benachbarte Kehre nicht fälschlich trifft.
    pub fn locate(&self, pos: [f32; 3], near: f32) -> (f32, f32) {
        let (a, b) = (
            self.stations.partition_point(|p| p.s < near - 15.0),
            self.stations.partition_point(|p| p.s < near + 30.0),
        );
        let mut best = (f32::MAX, near, 0.0);
        for p in &self.stations[a..b] {
            let (dx, dz) = (pos[0] - p.pos[0], pos[2] - p.pos[2]);
            let d2 = dx * dx + dz * dz;
            if d2 < best.0 {
                let u = dx * p.heading.cos() - dz * p.heading.sin();
                best = (d2, p.s, u);
            }
        }
        (best.1, best.2)
    }
}

fn validate(segments: &[Segment]) -> Vec<String> {
    let mut errors = Vec::new();
    if !segments.first().is_some_and(|s| s.checkpoint) {
        errors.push("Das erste Segment braucht einen Checkpoint".into());
    }
    for s in segments {
        let name = s.name;
        if s.length < BLEND {
            errors.push(format!("{name}: kürzer als {BLEND} m"));
        }
        if s.turn_deg != 0.0 && s.length / s.turn_deg.to_radians().abs() < 14.5 {
            errors.push(format!("{name}: Kurvenradius unter 14,5 m"));
        }
        if !(-10.0..=35.0).contains(&s.grade) {
            errors.push(format!("{name}: Gefälle {} % unzulässig", s.grade));
        }
        let needed = match s.feature {
            Feature::Flat | Feature::Drop { .. } => 0.0,
            Feature::Waves { length, .. } => length,
            Feature::Table {
                ramp, top, landing, ..
            } => ramp + top + landing,
            Feature::Double {
                ramp, gap, landing, ..
            } => ramp + gap + landing,
        };
        if needed > s.length {
            errors.push(format!("{name}: Hindernis passt nicht in das Segment"));
        }
    }
    errors
}
