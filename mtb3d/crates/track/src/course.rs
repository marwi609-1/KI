//! Fahrbare Strecke als fertige Geometrie: Trailband, Hang, Bäume und Checkpoints.
//!
//! Der Testhang entsteht aus einer Folge von [`Segment`]en (Länge, Kurve, Gefälle, Form), echte
//! Trails aus Dateien (siehe [`crate::trail`]). Querschnitt, Band und Hindernisse sind dieselben.
//!
//! Lagen auf dem Trail: `s` = Weg entlang der Mitte in Metern, `u` = Abstand nach rechts.

use std::f32::consts::{PI, TAU};

use crate::finish::Finish;
use crate::roots::RootField;
use crate::start::Start;
use crate::terrain::HeightGrid;

/// Abstand der Stützstellen entlang der Mitte in Metern.
pub(crate) const DS: f32 = 0.25;
/// Kurven, Gefälle und Querneigung gehen über diese Länge ineinander über.
const BLEND: f32 = 6.0;
/// Bis zu diesem Abstand von der Mitte ist das Band des Testhangs fahrbar.
pub const HALF_WIDTH: f32 = 8.0;
/// Größte Steigung im Profil einer Steilkurve (gut 40 Grad).
const BERM_SLOPE: f32 = 0.85;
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
    /// Wurzelfeld, der Boden darunter bleibt glatt. Siehe `roots.rs`.
    Roots {
        length: f32,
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
    /// Senkrechte Stufe nach unten am Ende des Segments. Der Trail bleibt danach tiefer.
    Drop {
        height: f32,
    },
    /// Rampe auf eine Kante, danach zurück auf die Höhe der Kurve.
    Step {
        height: f32,
        ramp: f32,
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
    /// Untergrund: Anteile von Steinen, Laub und Moos (der Rest ist festgefahrene Erde), dazu die
    /// Helligkeit.
    pub layers: Vec<[f32; 4]>,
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

/// Felsen neben dem Trail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rock {
    /// Mitte am Boden.
    pub pos: [f32; 3],
    /// Größte Breite in Metern. Die Höhe über dem Boden ist etwa ein Drittel davon.
    pub size: f32,
    pub yaw: f32,
    /// Zufallswert 0..1 für die Form.
    pub look: f32,
}

/// Gras und Farn neben dem Trail, nur Darstellung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plant {
    pub kind: PlantKind,
    /// Nächste Stelle des Trails.
    pub s: f32,
    /// Fußpunkt.
    pub pos: [f32; 3],
    /// Normale des Bodens.
    pub up: [f32; 3],
    pub yaw: f32,
    /// Maßstab, 1 = Größe des Modells.
    pub size: f32,
    /// Zufallswert 0..1 für Form und Farbe.
    pub look: f32,
    /// Helligkeit des Bodens an dieser Stelle, unter Bäumen kleiner als 1.
    pub light: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlantKind {
    Grass,
    DryGrass,
    Fern,
}

/// Ein Hindernis auf dem Trail, für die Sprungprüfung.
#[derive(Clone, Debug, PartialEq)]
pub struct Jump {
    pub name: String,
    /// Anfang der Absprungrampe.
    pub s: f32,
    pub feature: Feature,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Checkpoint {
    pub name: String,
    pub s: f32,
    pub pos: [f32; 3],
    pub heading: f32,
}

/// Teil des Trails mit Namen, er reicht bis zum nächsten.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    pub name: String,
    pub s: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    /// Anzeigename.
    pub name: String,
    pub stations: Vec<Station>,
    /// Trailband, in Stücken, damit nur Sichtbares gezeichnet wird.
    pub trail: Vec<SurfaceMesh>,
    /// Umgebung, ebenfalls in Stücken. Bei Trails aus Dateien nur die Darstellung von `terrain`.
    pub hill: Vec<SurfaceMesh>,
    /// Höhenraster für die Kollision. Fehlt es, gelten die Netze in `hill`.
    pub terrain: Option<HeightGrid>,
    pub jumps: Vec<Jump>,
    pub trees: Vec<Tree>,
    pub rocks: Vec<Rock>,
    pub plants: Vec<Plant>,
    pub roots: Vec<RootField>,
    pub checkpoints: Vec<Checkpoint>,
    /// Teile des Trails, der erste beginnt am Start. An jedem weiteren gibt es eine Zwischenzeit.
    pub sections: Vec<Section>,
    pub length: f32,
    /// Zielbereich. Der Testhang hat keinen.
    pub finish: Option<Finish>,
    pub start: Option<Start>,
}

/// Maße des Querschnitts, alle Abstände von der Mitte in Metern.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Profile {
    /// Hindernisse haben bis zum ersten Wert volle Höhe und enden beim zweiten.
    pub feature: (f32, f32),
    /// Ab hier ist der Rand leicht hochgezogen.
    rise: f32,
    /// Ende des Bands.
    pub band: f32,
    /// Steilkurve: Beginn (nach außen gemessen) und Weg bis zur vollen Steigung.
    berm: (f32, f32),
    /// Bis hier wirkt die Querneigung.
    tilt: f32,
}

impl Profile {
    const TESTHANG: Self = Self {
        feature: (2.2, 3.8),
        rise: 4.0,
        band: HALF_WIDTH,
        berm: (-1.5, 5.0),
        tilt: 6.0,
    };

    /// Trail mit der fahrbaren Breite `width` und drei Metern Rand auf jeder Seite.
    pub fn for_width(width: f32) -> Self {
        let half = width * 0.5;
        Self {
            feature: (half, half + 1.2),
            rise: half + 0.3,
            band: half + 3.0,
            berm: (-half * 0.5, 3.5),
            tilt: half + 3.0,
        }
    }
}

/// Stützstelle mit allem, was den Querschnitt bestimmt.
#[derive(Clone, Copy)]
pub(crate) struct Row {
    pub s: f32,
    pub x: f32,
    pub z: f32,
    pub heading: f32,
    pub curvature: f32,
    /// Höhe ohne Hindernis.
    pub base: f32,
    /// Höhe des Hindernisses über `base`.
    pub feature: f32,
    /// Steilkurve mit Vorzeichen: positiv = Rechtskurve, also linker Rand hoch.
    pub berm: f32,
    /// Querneigung in Grad, positiv = rechts tiefer.
    pub side_slope: f32,
    /// Wiese statt Waldboden, 0..1.
    pub meadow: f32,
    pub profile: Profile,
}

pub(crate) fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Feature {
    /// Höhe über dem Trail an der Stelle `x` im Segment.
    pub(crate) fn height(self, x: f32, segment: f32) -> f32 {
        let landing = |x: f32, height: f32, length: f32| {
            if (0.0..length).contains(&x) {
                height * 0.5 * (1.0 + (PI * x / length).cos())
            } else {
                0.0
            }
        };
        match self {
            Self::Flat | Self::Roots { .. } => 0.0,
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
            Self::Step { height, ramp } => {
                if x < ramp {
                    height * smoothstep(0.0, ramp, x)
                } else {
                    0.0
                }
            }
        }
    }

    /// Länge vom Anfang bis zum Ende des Hindernisses. Beim Testhang-Drop zählt das Segment.
    pub fn length(self) -> f32 {
        match self {
            Self::Flat | Self::Drop { .. } => 0.0,
            Self::Waves { length, .. } | Self::Roots { length } => length,
            Self::Table {
                ramp, top, landing, ..
            } => ramp + top + landing,
            Self::Double {
                ramp, gap, landing, ..
            } => ramp + gap + landing,
            Self::Step { ramp, .. } => ramp,
        }
    }

    /// Stellen im Segment, an denen die Höhe springt.
    pub(crate) fn edges(self) -> Vec<f32> {
        match self {
            Self::Step { ramp, .. } => vec![ramp],
            Self::Double { ramp, gap, .. } => vec![ramp, ramp + gap],
            _ => Vec::new(),
        }
    }
}

/// Höhe des Querschnitts über der Grundhöhe.
pub(crate) fn cross_section(row: &Row, u: f32) -> f32 {
    let p = &row.profile;
    let mut h = row.feature * (1.0 - smoothstep(p.feature.0, p.feature.1, u.abs()));
    // Ränder leicht hochgezogen, damit man nicht ungewollt abkommt.
    h += 0.05 * (u.abs() - p.rise).max(0.0).powi(2);
    // Steilkurve: Parabel, außen gerade.
    let out = -u * row.berm.signum();
    let (start, reach) = p.berm;
    let v = (out - start).clamp(0.0, reach);
    let straight = (out - start - reach).max(0.0);
    h += row.berm.abs() * BERM_SLOPE * (v * v / (2.0 * reach) + straight);
    h - row.side_slope.to_radians().tan() * u.clamp(-p.tilt, p.tilt)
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
            meadow: 0.0,
            profile: Profile::TESTHANG,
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

/// Seitliche Stützstelle des Bands.
#[derive(Clone, Copy)]
pub(crate) enum Column {
    /// Anteil der Bandbreite, −1..=1.
    Band(f32),
    /// Abstand von der Mitte in Metern, auf der Höhe des Rands.
    Edge(f32),
    /// Böschung des Testhangs: Abstand von der Mitte, endet unter dem Hang.
    Slope(f32),
    /// Schürze: so weit außerhalb des Rands (mit Vorzeichen) und unter ihm in Metern.
    Skirt(f32, f32),
}

fn testhang_columns() -> Vec<Column> {
    let mut c = vec![Column::Slope(-14.0), Column::Edge(-10.0)];
    c.extend((-16..=16).map(|i| Column::Band(i as f32 / 16.0)));
    c.extend([Column::Edge(10.0), Column::Slope(14.0)]);
    c
}

pub(crate) fn trail_mesh(rows: &[Row], columns: &[Column]) -> SurfaceMesh {
    let mut mesh = SurfaceMesh::default();
    let mut offsets = Vec::with_capacity(rows.len() * columns.len());
    for row in rows {
        let (sin, cos) = row.heading.sin_cos();
        let band = row.profile.band;
        for column in columns {
            let edge_height = |side: f32| row.base + cross_section(row, band.copysign(side));
            let (u, y) = match *column {
                Column::Band(part) => (part * band, row.base + cross_section(row, part * band)),
                Column::Edge(u) => (u, edge_height(u)),
                Column::Slope(u) => (u, row.base - 4.0),
                Column::Skirt(out, down) => {
                    ((band + out.abs()).copysign(out), edge_height(out) - down)
                }
            };
            mesh.positions.push([row.x + cos * u, y, row.z - sin * u]);
            offsets.push(u);
        }
    }
    grid_indices(&mut mesh, rows.len(), columns.len());
    mesh.normals = smooth_normals(&mesh);
    // Die Schürze übernimmt das Licht vom Rand des Bands, sonst liegt dort eine dunkle Kante.
    let edges = columns
        .iter()
        .position(|c| !matches!(c, Column::Skirt(..)))
        .zip(
            columns
                .iter()
                .rposition(|c| !matches!(c, Column::Skirt(..))),
        );
    if let Some((left, right)) = edges {
        for normals in mesh.normals.chunks_exact_mut(columns.len()) {
            // Der Rand selbst grenzt an die Schürze, eine Spalte weiter innen stimmt das Licht.
            let (l, r) = (normals[left + 1], normals[right - 1]);
            if left > 0 {
                normals[..=left].fill(l);
                normals[right..].fill(r);
            }
        }
    }
    mesh.layers = offsets
        .iter()
        .enumerate()
        .map(|(i, &u)| {
            let row = &rows[i / columns.len()];
            let [x, _, z] = mesh.positions[i];
            band_layers(row, u, forest_floor(x, z, mesh.normals[i][1], row.meadow))
        })
        .collect();
    mesh
}

/// Waldboden neben dem Trail: Laub und Moos im Wechsel, an steilen Stellen Erde und Steine.
/// `up` ist der senkrechte Anteil der Normalen, `meadow` macht aus Waldboden eine Wiese (0..1).
pub(crate) fn forest_floor(x: f32, z: f32, up: f32, meadow: f32) -> [f32; 4] {
    let patches = (x * 0.083 + (z * 0.047).sin() * 1.7).sin() * (z * 0.071 + 0.8).cos()
        + 0.5 * (x * 0.21 - z * 0.17).sin();
    let moss = 0.45 + 0.35 * patches.clamp(-1.0, 1.0);
    let moss = moss + (0.95 - moss) * meadow;
    let steep = smoothstep(0.93, 0.82, up);
    let grown = 1.0 - 0.75 * steep;
    [0.3 * steep, (1.0 - moss) * grown, moss * grown, 1.0]
}

/// Untergrund auf dem Trailband: in der Mitte festgefahren, außen Laub, dann Waldboden.
fn band_layers(row: &Row, u: f32, floor: [f32; 4]) -> [f32; 4] {
    let p = &row.profile;
    let out = u.abs();
    let half = p.feature.0;
    let litter = smoothstep(half - 1.1, half + 0.5, out);
    let forest = smoothstep(half + 0.4, p.band - 0.4, out);
    // In engen Kurven fährt sich die Erde bis auf die Steine aus.
    let worn = smoothstep(1.0 / 45.0, 1.0 / 16.0, row.curvature.abs());
    let patches = ((row.s * 0.11).sin() + (row.s * 0.047 + 1.3).sin()) * 0.5;
    let stones = (0.26 + 0.3 * worn + 0.25 * patches) * (1.0 - litter);
    let on_trail = [stones.max(0.0), 0.75 * litter, 0.1 * litter, 1.0];
    let mut mix: [f32; 4] =
        std::array::from_fn(|k| on_trail[k] + (floor[k] - on_trail[k]) * forest);
    // Schanzen sind aus frischer, dunklerer Erde gebaut.
    if out < p.feature.1 {
        let built = (row.feature * 1.5).clamp(0.0, 1.0);
        for share in &mut mix[..3] {
            *share *= 1.0 - 0.8 * built;
        }
        mix[3] = 1.0 - 0.25 * built;
    }
    mix
}

/// Teilt ein Gitternetz in Stücke von `step` Reihen. Normalen bleiben, damit keine Naht entsteht.
pub(crate) fn split_rows(mesh: &SurfaceMesh, cols: usize, step: usize) -> Vec<SurfaceMesh> {
    let rows = mesh.positions.len() / cols;
    (0..rows - 1)
        .step_by(step)
        .map(|first| {
            let last = (first + step).min(rows - 1);
            let range = first * cols..(last + 1) * cols;
            let mut part = SurfaceMesh {
                positions: mesh.positions[range.clone()].to_vec(),
                normals: mesh.normals[range.clone()].to_vec(),
                layers: mesh.layers[range].to_vec(),
                indices: Vec::new(),
            };
            grid_indices(&mut part, last - first + 1, cols);
            part
        })
        .collect()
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
            mesh.layers.push(forest_floor(x, z, 1.0, 0.0));
        }
    }
    grid_indices(&mut mesh, lines, cols);
    mesh.normals = smooth_normals(&mesh);
    mesh
}

/// Kleiner Zufallsgenerator mit festem Startwert: Der Wald sieht immer gleich aus.
pub(crate) struct Lcg(pub u32);

impl Lcg {
    pub fn next(&mut self) -> f32 {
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

/// Mittellinie für Fortschritt, Autopilot und Checkpoints.
pub(crate) fn stations(rows: &[Row]) -> Vec<Station> {
    rows.iter()
        .map(|r| Station {
            s: r.s,
            pos: [r.x, r.base + cross_section(r, 0.0), r.z],
            heading: r.heading,
            curvature: r.curvature,
        })
        .collect()
}

impl Course {
    /// Baut die Strecke. Liefert alle gefundenen Fehler statt halb fertiger Geometrie.
    pub fn build(segments: &[Segment]) -> Result<Self, Vec<String>> {
        let errors = validate(segments);
        if !errors.is_empty() {
            return Err(errors);
        }
        let rows = rows(segments);
        let mut course = Self {
            name: "Testhang".into(),
            trail: vec![trail_mesh(&rows, &testhang_columns())],
            hill: vec![hill_mesh(&rows)],
            trees: plant_trees(&rows, segments),
            rocks: Vec::new(),
            plants: Vec::new(),
            roots: Vec::new(),
            sections: Vec::new(),
            checkpoints: Vec::new(),
            terrain: None,
            jumps: Vec::new(),
            finish: None,
            start: None,
            length: rows.last().map_or(0.0, |r| r.s),
            stations: stations(&rows),
        };
        let mut at = 0.0f32;
        for seg in segments {
            if seg.checkpoint {
                // Der Start liegt etwas vor der Kante, damit das Band schon unter dem Rad ist.
                let s = at.max(3.0);
                let here = course.at(s);
                course.checkpoints.push(Checkpoint {
                    name: seg.name.into(),
                    s,
                    pos: here.pos,
                    heading: here.heading,
                });
            }
            at += seg.length;
        }
        Ok(course)
    }

    /// Hier ist die Fahrt zu Ende: an der Ziellinie, ohne Zielbereich kurz vor dem Bandende.
    pub fn goal(&self) -> f32 {
        self.finish.as_ref().map_or(self.length - 20.0, |f| f.s)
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
        let needed = s.feature.length();
        if needed > s.length {
            errors.push(format!("{name}: Hindernis passt nicht in das Segment"));
        }
    }
    errors
}
