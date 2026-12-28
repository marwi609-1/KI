//! Gelände als Höhenraster, gelesen aus einem 16-Bit-PNG.

use crate::course::{Row, SurfaceMesh, Tree, cross_section, forest_floor, smoothstep};
use crate::schema::TerrainDesc;

/// Kantenlänge eines gezeichneten Geländestücks in Zellen.
const CHUNK: usize = 32;
/// Weiter weg vom Trail wird kein Gelände gezeichnet, dort ist alles im Dunst.
const DRAW_DISTANCE: f32 = 280.0;
/// So tief liegt das Gelände unter dem Trailband.
const UNDER_BAND: f32 = 0.35;
/// Weiter als so viele Meter neben dem Band bleibt das Gelände unverändert.
const MAX_BLEND: f32 = 40.0;

/// Höhen auf einem regelmäßigen Gitter, zeilenweise von Norden (−Z) nach Süden.
#[derive(Clone, Debug, PartialEq)]
pub struct HeightGrid {
    /// Ecke mit dem kleinsten X und Z.
    pub origin: [f32; 2],
    pub cell: f32,
    pub cols: usize,
    pub rows: usize,
    pub heights: Vec<f32>,
}

/// Nächste Stelle des Trails zu einem Gitterpunkt.
#[derive(Clone, Copy)]
struct Near {
    d2: f32,
    row: u32,
}

const FAR: Near = Near {
    d2: f32::MAX,
    row: u32::MAX,
};

impl HeightGrid {
    pub fn from_png(desc: &TerrainDesc, png: &[u8]) -> Result<Self, String> {
        let bad = |e: png::DecodingError| format!("Gelände: PNG nicht lesbar ({e})");
        let mut reader = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .map_err(bad)?;
        let info = reader.info();
        if info.color_type != png::ColorType::Grayscale || info.bit_depth != png::BitDepth::Sixteen
        {
            return Err("Gelände: PNG muss Graustufen mit 16 Bit haben".into());
        }
        let (cols, rows) = (info.width as usize, info.height as usize);
        if cols < 2 || rows < 2 || cols * rows > 9_000_000 {
            return Err(format!("Gelände: Größe {cols} × {rows} unzulässig"));
        }
        let mut raw = vec![0; cols * rows * 2];
        reader.next_frame(&mut raw).map_err(bad)?;
        let range = desc.max_height - desc.min_height;
        let heights = raw
            .chunks_exact(2)
            .map(|b| {
                let v = f32::from(u16::from_be_bytes([b[0], b[1]])) / f32::from(u16::MAX);
                desc.min_height + v * range
            })
            .collect();
        Ok(Self {
            origin: desc.origin,
            cell: desc.cell,
            cols,
            rows,
            heights,
        })
    }

    pub fn position(&self, col: usize, row: usize) -> [f32; 2] {
        [
            self.origin[0] + col as f32 * self.cell,
            self.origin[1] + row as f32 * self.cell,
        ]
    }

    pub fn contains(&self, x: f32, z: f32, margin: f32) -> bool {
        let [x1, z1] = self.position(self.cols - 1, self.rows - 1);
        (self.origin[0] + margin..=x1 - margin).contains(&x)
            && (self.origin[1] + margin..=z1 - margin).contains(&z)
    }

    /// Höhe an einer Stelle, mit denselben Dreiecken wie Darstellung und Kollision.
    pub fn sample(&self, x: f32, z: f32) -> f32 {
        let fx = ((x - self.origin[0]) / self.cell).clamp(0.0, (self.cols - 1) as f32);
        let fz = ((z - self.origin[1]) / self.cell).clamp(0.0, (self.rows - 1) as f32);
        let (c, r) = (
            (fx as usize).min(self.cols - 2),
            (fz as usize).min(self.rows - 2),
        );
        let (u, v) = (fx - c as f32, fz - r as f32);
        let h = |c: usize, r: usize| self.heights[r * self.cols + c];
        let (east, south) = (h(c + 1, r), h(c, r + 1));
        if u + v <= 1.0 {
            let near = h(c, r);
            near + (east - near) * u + (south - near) * v
        } else {
            let far = h(c + 1, r + 1);
            far + (south - far) * (1.0 - u) + (east - far) * (1.0 - v)
        }
    }

    /// Legt das Gelände an den Trail an: unter dem Band abgesenkt, am Rand bündig, nach außen
    /// weich in die ursprüngliche Form übergehend.
    pub(crate) fn fit_to_trail(&mut self, trail: &[Row]) {
        // Je Gitterpunkt die nächste Stelle und die nächste eines anderen Astes, denn zwischen
        // zwei Kehren zählen beide.
        let mut near = vec![[FAR; 2]; self.heights.len()];
        let reach = MAX_BLEND + 8.0;
        for (i, row) in trail.iter().enumerate().step_by(2) {
            let cols = self.span(row.x, 0, reach, self.cols);
            for r in self.span(row.z, 1, reach, self.rows) {
                for c in cols.clone() {
                    let [x, z] = self.position(c, r);
                    let d2 = (x - row.x).powi(2) + (z - row.z).powi(2);
                    if d2 > reach * reach {
                        continue;
                    }
                    let new = Near { d2, row: i as u32 };
                    let [first, second] = &mut near[r * self.cols + c];
                    let same_branch = |n: &Near| {
                        n.row != u32::MAX && (row.s - trail[n.row as usize].s).abs() < 40.0
                    };
                    if same_branch(first) {
                        if d2 < first.d2 {
                            *first = new;
                        }
                    } else if d2 < first.d2 {
                        *second = *first;
                        *first = new;
                    } else if d2 < second.d2 {
                        *second = new;
                    }
                }
            }
        }
        for (i, near) in near.iter().enumerate() {
            let [x, z] = self.position(i % self.cols, i / self.cols);
            let before = self.heights[i];
            let (mut sum, mut weights, mut strength) = (0.0, 0.0, 0.0f32);
            for n in near.iter().filter(|n| n.row != u32::MAX) {
                let row = &trail[n.row as usize];
                let flat = Row {
                    feature: 0.0,
                    ..*row
                };
                let band = row.profile.band;
                let side = (x - row.x) * row.heading.cos() - (z - row.z) * row.heading.sin();
                let d = n.d2.sqrt();
                let surface = row.base + cross_section(&flat, d.min(band).copysign(side));
                let target = if d < band {
                    surface - UNDER_BAND
                } else {
                    surface - 0.03
                };
                let change = target - before;
                let blend = (6.0 + 2.5 * change.abs()).clamp(8.0, MAX_BLEND);
                let weight = 1.0 / (d - band).max(0.05);
                sum += weight * change;
                weights += weight;
                strength = strength.max(1.0 - smoothstep(0.0, blend, d - band - 0.5));
            }
            if weights > 0.0 {
                self.heights[i] = before + sum / weights * strength;
            }
        }
        self.clear_band(trail);
    }

    /// Zwischen zwei Gitterpunkten läuft das Gelände gerade. In steilen, engen Kurven kann es
    /// dadurch über das Band ragen, dort wird es genau um den Überstand abgesenkt.
    fn clear_band(&mut self, trail: &[Row]) {
        for row in trail {
            let (sin, cos) = row.heading.sin_cos();
            let flat = Row {
                feature: 0.0,
                ..*row
            };
            for k in -20..=20 {
                let u = row.profile.band * k as f32 / 20.0;
                let (x, z) = (row.x + cos * u, row.z - sin * u);
                let above = self.sample(x, z) - (row.base + cross_section(&flat, u) - 0.02);
                if above > 0.0 {
                    let c = ((x - self.origin[0]) / self.cell) as usize;
                    let r = ((z - self.origin[1]) / self.cell) as usize;
                    for i in [0, 1, self.cols, self.cols + 1] {
                        self.heights[r * self.cols + c + i] -= above;
                    }
                }
            }
        }
    }

    /// Gitterzeilen oder -spalten im Umkreis `reach` um `at`.
    fn span(&self, at: f32, axis: usize, reach: f32, count: usize) -> std::ops::Range<usize> {
        let index = |v: f32| ((v - self.origin[axis]) / self.cell).max(0.0) as usize;
        index(at - reach)..(index(at + reach) + 2).min(count)
    }

    fn normal(&self, col: usize, row: usize) -> [f32; 3] {
        let h = |c: usize, r: usize| self.heights[r * self.cols + c];
        let (c0, c1) = (col.saturating_sub(1), (col + 1).min(self.cols - 1));
        let (r0, r1) = (row.saturating_sub(1), (row + 1).min(self.rows - 1));
        let dx = (h(c1, row) - h(c0, row)) / ((c1 - c0) as f32 * self.cell);
        let dz = (h(col, r1) - h(col, r0)) / ((r1 - r0) as f32 * self.cell);
        let len = (dx * dx + 1.0 + dz * dz).sqrt();
        [-dx / len, 1.0 / len, -dz / len]
    }

    /// Netze für die Darstellung, nur in Sichtweite des Trails.
    pub(crate) fn meshes(&self, trail: &[Row], shade: &[f32]) -> Vec<SurfaceMesh> {
        let mut out = Vec::new();
        let meadow = Meadow::new(self, trail);
        for r0 in (0..self.rows - 1).step_by(CHUNK) {
            for c0 in (0..self.cols - 1).step_by(CHUNK) {
                let middle = self.position(c0 + CHUNK / 2, r0 + CHUNK / 2);
                let visible = trail.iter().step_by(40).any(|r| {
                    let d2 = (r.x - middle[0]).powi(2) + (r.z - middle[1]).powi(2);
                    d2 < DRAW_DISTANCE * DRAW_DISTANCE
                });
                if visible {
                    out.push(self.chunk(c0, r0, shade, &meadow));
                }
            }
        }
        out
    }

    /// Wie nah an einem Baum jeder Gitterpunkt liegt: 1 am Stamm, 0 außerhalb der Krone.
    pub(crate) fn tree_shade(&self, trees: &[Tree]) -> Vec<f32> {
        let mut shade = vec![0.0f32; self.heights.len()];
        for tree in trees {
            let reach = tree.height * 0.4;
            for r in self.span(tree.pos[2], 1, reach, self.rows) {
                for c in self.span(tree.pos[0], 0, reach, self.cols) {
                    let [x, z] = self.position(c, r);
                    let d = (x - tree.pos[0]).hypot(z - tree.pos[2]);
                    let here = &mut shade[r * self.cols + c];
                    *here = here.max(1.0 - smoothstep(0.3 * reach, reach, d));
                }
            }
        }
        shade
    }

    /// Index des nächsten Gitterpunkts, etwa für Werte aus [`Self::tree_shade`].
    pub(crate) fn nearest_index(&self, x: f32, z: f32) -> usize {
        let index = |v: f32, axis: usize, count: usize| {
            (((v - self.origin[axis]) / self.cell).round().max(0.0) as usize).min(count - 1)
        };
        index(z, 1, self.rows) * self.cols + index(x, 0, self.cols)
    }

    fn chunk(&self, c0: usize, r0: usize, shade: &[f32], meadow: &Meadow) -> SurfaceMesh {
        let c1 = (c0 + CHUNK).min(self.cols - 1);
        let r1 = (r0 + CHUNK).min(self.rows - 1);
        let mut mesh = SurfaceMesh::default();
        for r in r0..=r1 {
            for c in c0..=c1 {
                let [x, z] = self.position(c, r);
                let n = self.normal(c, r);
                mesh.positions.push([x, self.heights[r * self.cols + c], z]);
                mesh.normals.push(n);
                let mut layers = forest_floor(x, z, n[1], meadow.at(x, z));
                // Unter Bäumen liegen Nadeln, dort ist es dunkler.
                let shade = shade[r * self.cols + c];
                layers[1] += shade * 1.2;
                layers[2] *= 1.0 - 0.8 * shade;
                layers[3] = 1.0 - 0.45 * shade;
                mesh.layers.push(layers);
            }
        }
        let width = c1 - c0 + 1;
        for r in 0..r1 - r0 {
            for c in 0..c1 - c0 {
                let a = (r * width + c) as u32;
                let (east, south) = (a + 1, a + width as u32);
                mesh.indices.push([a, south, east]);
                mesh.indices.push([south, south + 1, east]);
            }
        }
        mesh
    }
}

/// Wo der Boden Wiese ist. Der Wert folgt dem nächsten Trailteil und wechselt weich. Er steht auf
/// einem groben Gitter, denn für jeden Geländepunkt den ganzen Trail abzusuchen dauert zu lange.
struct Meadow {
    origin: [f32; 2],
    cols: usize,
    /// Leer: nirgends Wiese.
    values: Vec<f32>,
}

impl Meadow {
    const CELL: f32 = 32.0;

    fn new(grid: &HeightGrid, trail: &[Row]) -> Self {
        let origin = grid.origin;
        let count = |n: usize| (n as f32 * grid.cell / Self::CELL) as usize + 2;
        let (cols, rows) = (count(grid.cols), count(grid.rows));
        // Alle 12 m genügt.
        let coarse: Vec<&Row> = trail.iter().step_by(48).collect();
        let values = if coarse.iter().all(|r| r.meadow == 0.0) {
            Vec::new()
        } else {
            let cells = (0..rows).flat_map(|r| (0..cols).map(move |c| (c, r)));
            cells
                .map(|(c, r)| {
                    let x = origin[0] + c as f32 * Self::CELL;
                    let z = origin[1] + r as f32 * Self::CELL;
                    let (mut sum, mut weights) = (0.0, 0.0);
                    for row in &coarse {
                        let d2 = (row.x - x).powi(2) + (row.z - z).powi(2);
                        let weight = 1.0 / (d2 + 200.0).powi(2);
                        sum += weight * row.meadow;
                        weights += weight;
                    }
                    sum / weights
                })
                .collect()
        };
        Self {
            origin,
            cols,
            values,
        }
    }

    fn at(&self, x: f32, z: f32) -> f32 {
        if self.values.is_empty() {
            return 0.0;
        }
        let (fx, fz) = (
            (x - self.origin[0]) / Self::CELL,
            (z - self.origin[1]) / Self::CELL,
        );
        let (c, r) = (fx as usize, fz as usize);
        let (u, v) = (fx - c as f32, fz - r as f32);
        let value = |c: usize, r: usize| self.values[r * self.cols + c];
        let north = value(c, r) * (1.0 - u) + value(c + 1, r) * u;
        let south = value(c, r + 1) * (1.0 - u) + value(c + 1, r + 1) * u;
        north * (1.0 - v) + south * v
    }
}
