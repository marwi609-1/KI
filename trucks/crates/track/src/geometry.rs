//! Erzeugt aus einer [`TrackDesc`] reine Geometrie: Fahrbahn-Streifen, Gelände-Höhenraster,
//! Quader (Wände, Reifen, Felsen, Rampen), Kontroll-Tore, Respawn-Punkte und Startaufstellung.

use crate::schema::{BlockStyle, Edge, Surface, TrackDesc, TrackObject};
use crate::spline::{Centerline, Sample, dist, normalize};

/// Das Gelände liegt unter der Fahrbahn so viel tiefer (verhindert Durchstechen).
pub const ROAD_SINK: f32 = 0.15;
/// Flächen (Schlamm usw.) liegen so viel über der Fahrbahn.
pub const PATCH_LIFT: f32 = 0.03;
/// Abstand der Kontroll-Tore in Metern (Ziel).
pub const GATE_SPACING: f32 = 40.0;
/// Abstand der Respawn-Punkte in Metern (Ziel).
pub const RESPAWN_SPACING: f32 = 10.0;
/// Startaufstellung: Abstand der ersten Reihe zur Linie, Reihenabstand, Versatz der zweiten Spalte.
pub const GRID_FIRST: f32 = 8.0;
pub const GRID_ROW: f32 = 10.0;
pub const GRID_STAGGER: f32 = 5.0;
/// Rand-Quader: Abstand zur Fahrbahnkante, Dicke, Höhe je Typ.
const EDGE_GAP: f32 = 0.3;
const EDGE_THICKNESS: f32 = 1.0;
const WALL_HEIGHT: f32 = 2.5;
const TIRES_HEIGHT: f32 = 1.0;
/// Rand-Quader werden über bis zu so viele Abtastabschnitte zusammengefasst ...
const EDGE_MERGE_MAX: usize = 6;
/// ... solange die Richtung um weniger als diesen Winkel (rad) abweicht.
const EDGE_MERGE_ANGLE: f32 = 0.05;
/// Dicke einer Rampe.
const RAMP_THICKNESS: f32 = 0.6;
/// Blöcke stecken so tief im Boden.
const BLOCK_SINK: f32 = 0.2;

/// Was eine Fahrbahn-Fläche ist (für die Darstellung).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MeshKind {
    Road,
    Patch,
}

/// Dreiecksnetz einer Fahrbahn-Fläche mit einheitlichem Untergrund. Dreiecke zeigen nach oben
/// (gegen den Uhrzeigersinn von oben gesehen).
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceMesh {
    pub kind: MeshKind,
    pub surface: Surface,
    pub vertices: Vec<[f32; 3]>,
    pub indices: Vec<[u32; 3]>,
}

/// Art eines Quaders.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SolidKind {
    Wall,
    Tires,
    Rock,
    Ramp,
}

/// Quader in der Welt. Drehung: erst Nicken `pitch` um die lokale X-Achse (positiv hebt die
/// Vorderseite, lokale −Z), dann Gieren `yaw` um Y (wie `sim::Pose::at`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solid {
    pub kind: SolidKind,
    pub center: [f32; 3],
    pub half_extents: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
}

impl Solid {
    /// Drehung als Quaternion `[x, y, z, w]`.
    pub fn rotation(&self) -> [f32; 4] {
        let (sy, cy) = (self.yaw * 0.5).sin_cos();
        let (sp, cp) = (self.pitch * 0.5).sin_cos();
        // q_yaw (um Y) * q_pitch (um X).
        [cy * sp, sy * cp, -sy * sp, cy * cp]
    }
}

/// Gleichmäßiges Höhenraster. Zeile = Z-Richtung, Spalte = X-Richtung.
#[derive(Clone, Debug, PartialEq)]
pub struct HeightGrid {
    /// Lage `[x, z]` des Rasterpunkts (Spalte 0, Zeile 0).
    pub origin: [f32; 2],
    pub cell_size: f32,
    pub cols: usize,
    pub rows: usize,
    /// Höhen zeilenweise: `heights[row * cols + col]`.
    pub heights: Vec<f32>,
    pub surface: Surface,
}

impl HeightGrid {
    pub fn height(&self, col: usize, row: usize) -> f32 {
        self.heights[row * self.cols + col]
    }

    pub fn position(&self, col: usize, row: usize) -> [f32; 3] {
        [
            self.origin[0] + col as f32 * self.cell_size,
            self.height(col, row),
            self.origin[1] + row as f32 * self.cell_size,
        ]
    }

    /// Ausdehnung `[x, z]`.
    pub fn extent(&self) -> [f32; 2] {
        [
            (self.cols - 1) as f32 * self.cell_size,
            (self.rows - 1) as f32 * self.cell_size,
        ]
    }
}

/// Kontroll-Tor quer zur Strecke. Tor 0 ist die Start-Ziel-Linie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub s: f32,
    pub left: [f32; 3],
    pub right: [f32; 3],
}

/// Platz auf der Fahrbahnoberfläche mit Blickrichtung (Yaw wie `sim::Pose::at`, in rad).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub position: [f32; 3],
    pub yaw: f32,
    pub s: f32,
}

/// Alles, was `sim` und `game` aus einer Strecke brauchen.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackGeometry {
    pub centerline: Centerline,
    pub road: Vec<SurfaceMesh>,
    pub solids: Vec<Solid>,
    pub terrain: HeightGrid,
    pub gates: Vec<Gate>,
    pub respawns: Vec<Spot>,
}

impl TrackGeometry {
    /// Startplatz `k` (0 = vorne). Zwei Spalten, versetzt, hinter der Start-Ziel-Linie.
    pub fn grid_slot(&self, k: usize) -> Spot {
        let row = (k / 2) as f32;
        let col = k % 2;
        let back = GRID_FIRST + row * GRID_ROW + col as f32 * GRID_STAGGER;
        let smp = self.centerline.at(-back);
        let offset = smp.width * 0.25 * if col == 0 { -1.0 } else { 1.0 };
        Spot {
            position: smp.surface_point(offset),
            yaw: smp.yaw(),
            s: smp.s,
        }
    }
}

/// Baut die Geometrie. Erwartet eine gültige Strecke (siehe [`crate::validate`]).
pub fn build(desc: &TrackDesc) -> TrackGeometry {
    let centerline = Centerline::new(&desc.points);
    let ditches: Vec<(f32, f32, f32)> = desc
        .objects
        .iter()
        .filter_map(|o| match *o {
            TrackObject::Ditch { s, length, depth } => Some((s, s + length, depth)),
            _ => None,
        })
        .collect();
    let in_ditch = |s: f32, pad: f32| {
        ditches
            .iter()
            .any(|&(a, b, _)| s >= a - pad && s <= b + pad)
    };

    let mut road = road_meshes(desc, &centerline, &in_ditch);
    let mut solids = edge_solids(desc, &centerline);
    for obj in &desc.objects {
        match *obj {
            TrackObject::Patch {
                s,
                length,
                offset,
                width,
                surface,
            } => road.push(patch_mesh(&centerline, s, length, offset, width, surface)),
            TrackObject::Ramp {
                s,
                offset,
                length,
                width,
                height,
            } => solids.push(ramp_solid(&centerline, s, offset, length, width, height)),
            TrackObject::Block {
                s,
                offset,
                size,
                yaw_deg,
                style,
            } => {
                let smp = centerline.at(s);
                let base = smp.height_at(offset);
                let p = smp.surface_point(offset);
                solids.push(Solid {
                    kind: match style {
                        BlockStyle::Rock => SolidKind::Rock,
                        BlockStyle::Tires => SolidKind::Tires,
                    },
                    center: [p[0], base + size[1] * 0.5 - BLOCK_SINK, p[2]],
                    half_extents: [size[0] * 0.5, size[1] * 0.5, size[2] * 0.5],
                    yaw: smp.yaw() + yaw_deg.to_radians(),
                    pitch: 0.0,
                });
            }
            TrackObject::Ditch { .. } => {}
        }
    }

    let terrain = terrain_grid(desc, &centerline, &ditches);

    let gate_count = ((centerline.length / GATE_SPACING).round() as usize).max(4);
    let gates = (0..gate_count)
        .map(|k| {
            let smp = centerline.at(k as f32 * centerline.length / gate_count as f32);
            Gate {
                s: smp.s,
                left: smp.surface_point(-smp.width * 0.5),
                right: smp.surface_point(smp.width * 0.5),
            }
        })
        .collect();

    let respawn_count = ((centerline.length / RESPAWN_SPACING).round() as usize).max(4);
    let respawns = (0..respawn_count)
        .map(|k| centerline.at(k as f32 * centerline.length / respawn_count as f32))
        .filter(|smp| !in_ditch(smp.s, 15.0))
        .map(|smp| Spot {
            position: smp.surface_point(0.0),
            yaw: smp.yaw(),
            s: smp.s,
        })
        .collect();

    TrackGeometry {
        centerline,
        road,
        solids,
        terrain,
        gates,
        respawns,
    }
}

/// Fahrbahn als Streifen, je zusammenhängendem Untergrund ein Netz. Gräben bleiben frei.
fn road_meshes(
    desc: &TrackDesc,
    line: &Centerline,
    in_ditch: &dyn Fn(f32, f32) -> bool,
) -> Vec<SurfaceMesh> {
    let n = line.samples.len();
    let ds = line.spacing();
    // Untergrund des Abschnitts i → i+1, `None` = Lücke (Graben).
    let label = |i: usize| -> Option<Surface> {
        let smp = &line.samples[i];
        if in_ditch(smp.s + ds * 0.5, 0.0) {
            None
        } else {
            Some(desc.points[smp.segment].surface)
        }
    };
    let labels: Vec<_> = (0..n).map(label).collect();
    // Beginn bei einem Wechsel, damit kein Lauf über das Ende der Liste geteilt wird.
    let start = (0..n).find(|&i| labels[i] != labels[(i + n - 1) % n]);
    let mut meshes = Vec::new();
    let Some(start) = start else {
        if let Some(surface) = labels[0] {
            meshes.push(strip(line, (0..=n).map(|k| k % n), surface));
        }
        return meshes;
    };
    let mut k = 0;
    while k < n {
        let i = (start + k) % n;
        let current = labels[i];
        let mut len = 1;
        while k + len < n && labels[(start + k + len) % n] == current {
            len += 1;
        }
        if let Some(surface) = current {
            meshes.push(strip(line, (0..=len).map(|j| (i + j) % n), surface));
        }
        k += len;
    }
    meshes
}

fn strip(line: &Centerline, indices: impl Iterator<Item = usize>, surface: Surface) -> SurfaceMesh {
    let sections: Vec<_> = indices
        .map(|i| {
            let smp = &line.samples[i];
            let half = smp.width * 0.5;
            (smp.surface_point(-half), smp.surface_point(half))
        })
        .collect();
    strip_mesh(MeshKind::Road, surface, &sections)
}

/// Streifen aus Querschnitten (links, rechts).
fn strip_mesh(kind: MeshKind, surface: Surface, sections: &[([f32; 3], [f32; 3])]) -> SurfaceMesh {
    let mut vertices = Vec::with_capacity(sections.len() * 2);
    let mut indices = Vec::with_capacity(sections.len().saturating_sub(1) * 2);
    for (k, (l, r)) in sections.iter().enumerate() {
        vertices.push(*l);
        vertices.push(*r);
        if k > 0 {
            let (l0, r0, l1, r1) = (
                2 * k as u32 - 2,
                2 * k as u32 - 1,
                2 * k as u32,
                2 * k as u32 + 1,
            );
            indices.push([l0, r0, l1]);
            indices.push([r0, r1, l1]);
        }
    }
    SurfaceMesh {
        kind,
        surface,
        vertices,
        indices,
    }
}

fn patch_mesh(
    line: &Centerline,
    s: f32,
    length: f32,
    offset: f32,
    width: f32,
    surface: Surface,
) -> SurfaceMesh {
    let ds = line.spacing();
    let steps = ((length / ds).ceil() as usize).max(1);
    let sections: Vec<_> = (0..=steps)
        .map(|k| {
            let smp = line.at(s + length * k as f32 / steps as f32);
            let lift = |p: [f32; 3]| [p[0], p[1] + PATCH_LIFT, p[2]];
            (
                lift(smp.surface_point(offset - width * 0.5)),
                lift(smp.surface_point(offset + width * 0.5)),
            )
        })
        .collect();
    strip_mesh(MeshKind::Patch, surface, &sections)
}

/// Rampe als geneigter Quader. Die Oberseite beginnt bei `s` auf Fahrbahnhöhe und endet
/// bei `s + length` auf `height`.
fn ramp_solid(
    line: &Centerline,
    s: f32,
    offset: f32,
    length: f32,
    width: f32,
    height: f32,
) -> Solid {
    let start = line.at(s);
    let mid = line.at(s + length * 0.5);
    let pitch = (height / length.max(0.1)).atan();
    let slope = (length * length + height * height).sqrt();
    let p = mid.surface_point(offset);
    let base = start.height_at(offset);
    let top_mid = [p[0], base + height * 0.5, p[2]];
    // Normale der Oberseite zeigt nach oben und gegen die Fahrtrichtung.
    let (sp, cp) = pitch.sin_cos();
    let t = RAMP_THICKNESS * 0.5;
    Solid {
        kind: SolidKind::Ramp,
        center: [
            top_mid[0] + mid.dir[0] * sp * t,
            top_mid[1] - cp * t,
            top_mid[2] + mid.dir[1] * sp * t,
        ],
        half_extents: [width * 0.5, t, slope * 0.5],
        yaw: mid.yaw(),
        pitch,
    }
}

/// Wände und Reifenstapel entlang der Ränder, gerade Stücke zusammengefasst.
fn edge_solids(desc: &TrackDesc, line: &Centerline) -> Vec<Solid> {
    let n = line.samples.len();
    let mut solids = Vec::new();
    for side in [-1.0_f32, 1.0] {
        let edge_of = |i: usize| {
            let p = &desc.points[line.samples[i].segment];
            if side < 0.0 { p.left } else { p.right }
        };
        let mut i = 0;
        while i < n {
            let edge = edge_of(i);
            if edge == Edge::Open {
                i += 1;
                continue;
            }
            let mut j = i + 1;
            while j < n
                && j - i < EDGE_MERGE_MAX
                && edge_of(j) == edge
                && angle_between(line.samples[i].dir, line.samples[j].dir) < EDGE_MERGE_ANGLE
            {
                j += 1;
            }
            solids.push(edge_solid(
                &line.samples[i],
                &line.samples[j % n],
                side,
                edge,
            ));
            i = j;
        }
    }
    solids
}

fn edge_solid(a: &Sample, b: &Sample, side: f32, edge: Edge) -> Solid {
    let offset = |smp: &Sample| side * (smp.width * 0.5 + EDGE_GAP + EDGE_THICKNESS * 0.5);
    let pa = a.surface_point(offset(a));
    let pb = b.surface_point(offset(b));
    let (height, kind) = match edge {
        Edge::Tires => (TIRES_HEIGHT, SolidKind::Tires),
        _ => (WALL_HEIGHT, SolidKind::Wall),
    };
    // Unterkante steckt im Boden, damit auf Gefälle keine Lücke entsteht.
    let bottom = pa[1].min(pb[1]) - 0.5;
    let top = pa[1].max(pb[1]) + height;
    let dir = normalize([pb[0] - pa[0], pb[2] - pa[2]]);
    let len = dist([pa[0], pa[2]], [pb[0], pb[2]]) + EDGE_THICKNESS * 0.5;
    Solid {
        kind,
        center: [
            (pa[0] + pb[0]) * 0.5,
            (bottom + top) * 0.5,
            (pa[2] + pb[2]) * 0.5,
        ],
        half_extents: [EDGE_THICKNESS * 0.5, (top - bottom) * 0.5, len * 0.5],
        yaw: (-dir[0]).atan2(-dir[1]),
        pitch: 0.0,
    }
}

fn angle_between(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] * b[0] + a[1] * b[1]).clamp(-1.0, 1.0).acos()
}

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Höhenraster: Unter der Fahrbahn folgt es der Oberfläche (etwas tiefer), daneben geht es
/// über die Schulter in eine geglättete Grundhöhe über und steigt zum Kraterrand an.
fn terrain_grid(desc: &TrackDesc, line: &Centerline, ditches: &[(f32, f32, f32)]) -> HeightGrid {
    let t = &desc.terrain;
    let cell = t.cell_size;
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for smp in &line.samples {
        let r = smp.width * 0.5 + t.margin;
        min = [min[0].min(smp.pos[0] - r), min[1].min(smp.pos[1] - r)];
        max = [max[0].max(smp.pos[0] + r), max[1].max(smp.pos[1] + r)];
    }
    let cols = ((max[0] - min[0]) / cell).ceil() as usize + 1;
    let rows = ((max[1] - min[1]) / cell).ceil() as usize + 1;
    let origin = min;

    // 1. Nächster Mittellinienpunkt je Rasterpunkt.
    let mut nearest = Vec::with_capacity(cols * rows);
    for row in 0..rows {
        for col in 0..cols {
            let p = [origin[0] + col as f32 * cell, origin[1] + row as f32 * cell];
            nearest.push(line.nearest(p));
        }
    }

    // 2. Grundhöhe = Höhe des nächsten Mittellinienpunkts, geglättet (Box-Filter, 3 Durchgänge).
    let mut base: Vec<f32> = nearest
        .iter()
        .map(|n| line.samples[n.index].height)
        .collect();
    let radius = ((t.smoothing / cell / 2.0).round() as usize).max(1);
    for _ in 0..3 {
        base = box_blur(&base, cols, rows, radius);
    }

    // 3. Fahrbahnprofil, Schulter, Kraterrand, Gräben.
    let heights = nearest
        .iter()
        .zip(&base)
        .map(|(n, &ground)| {
            let smp = line.at(n.s);
            let half = smp.width * 0.5;
            let out = n.lateral.abs() - half;
            let mut h = if out <= 0.0 {
                smp.height_at(n.lateral) - ROAD_SINK
            } else {
                let edge = smp.height_at(half * n.lateral.signum()) - ROAD_SINK;
                let blend = smoothstep(0.0, t.shoulder, out);
                edge + (ground - edge) * blend
                    + t.rim_height * smoothstep(t.rim_start, t.rim_start + t.rim_width, out)
            };
            for &(a, b, depth) in ditches {
                let along = (a - n.s).max(n.s - b).max(0.0);
                let across = (out - 1.0).max(0.0);
                let carve = depth * (1.0 - smoothstep(0.0, 2.0, along.max(across)));
                h -= carve;
            }
            h
        })
        .collect();

    HeightGrid {
        origin,
        cell_size: cell,
        cols,
        rows,
        heights,
        surface: t.surface,
    }
}

/// Trennbarer Box-Filter mit Radius `r` (Ränder werden wiederholt).
fn box_blur(src: &[f32], cols: usize, rows: usize, r: usize) -> Vec<f32> {
    let mut tmp = vec![0.0; src.len()];
    let w = (2 * r + 1) as f32;
    for row in 0..rows {
        for col in 0..cols {
            let mut sum = 0.0;
            for k in 0..=(2 * r) {
                let c = (col + k).saturating_sub(r).min(cols - 1);
                sum += src[row * cols + c];
            }
            tmp[row * cols + col] = sum / w;
        }
    }
    let mut out = vec![0.0; src.len()];
    for row in 0..rows {
        for col in 0..cols {
            let mut sum = 0.0;
            for k in 0..=(2 * r) {
                let rr = (row + k).saturating_sub(r).min(rows - 1);
                sum += tmp[rr * cols + col];
            }
            out[row * cols + col] = sum / w;
        }
    }
    out
}
