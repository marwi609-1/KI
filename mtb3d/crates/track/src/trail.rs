//! Baut aus einer Trail-Datei und dem Gelände die fahrbare Strecke.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

use crate::course::{
    Checkpoint, Column, Course, DS, Feature, Jump, Lcg, Plant, PlantKind, Profile, Rock, Row,
    Section, Tree, cross_section, forest_floor, smoothstep, split_rows, stations, trail_mesh,
};
use crate::finish::{self, RUN_OUT, with_run_out};
use crate::roots::RootField;
use crate::schema::{FeatureDesc, ForestDesc, SectionDesc, ShapeDesc, TrailDesc, TrailPoint};
use crate::start;
use crate::terrain::HeightGrid;

/// Kleinster erlaubter Kurvenradius in Metern.
const MIN_RADIUS: f32 = 8.0;
/// Erlaubtes Gefälle, negativ = bergauf.
const GRADES: std::ops::RangeInclusive<f32> = -0.18..=0.45;
/// Ungefährer Abstand der Checkpoints in Metern.
const CHECKPOINT_STEP: f32 = 100.0;
/// Anlauf, der zwischen Checkpoint und nächstem Hindernis frei bleibt.
const RUN_UP: f32 = 35.0;
/// Freier Streifen für die Zuschauer neben dem Auslauf in Metern.
const CROWD_SPACE: f32 = 4.0;
/// Gras und Farn wachsen bis zu dieser Entfernung vom Rand der Fahrspur, in Metern.
const PLANT_DEPTH: f32 = 20.0;
/// Reihen je Stück des Trailbands (50 m).
const CHUNK_ROWS: usize = 200;

/// Baut die Strecke. Liefert alle gefundenen Fehler statt halb fertiger Geometrie.
pub fn build(desc: &TrailDesc, terrain_png: &[u8]) -> Result<Course, Vec<String>> {
    let mut errors = desc.validate();
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut terrain =
        HeightGrid::from_png(&desc.terrain, terrain_png).map_err(|error| vec![error])?;
    let rows = rows(desc);
    check(desc, &rows, &terrain, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }
    terrain.fit_to_trail(&rows);

    // Außen läuft das Band flach ins Gelände aus, erst darunter fällt es steil ab.
    let mut columns = vec![Column::Skirt(-1.8, 1.5), Column::Skirt(-1.3, 0.3)];
    columns.extend((-10..=10).map(|i| Column::Band(i as f32 / 10.0)));
    columns.extend([Column::Skirt(1.3, 0.3), Column::Skirt(1.8, 1.5)]);
    let band = trail_mesh(&rows, &columns);

    let nearest = Nearest::new(&rows);
    let trees = plant(desc, &nearest, &terrain);
    let rocks = scatter_rocks(desc, &nearest, &terrain, &trees);
    let shade = terrain.tree_shade(&trees);
    let plants = grow(desc, &nearest, &terrain, &shade, &rocks);
    let start = start::build(&rows, &terrain);
    let mut stations = stations(&rows);
    for station in &mut stations {
        // Am Start rollt das Bike auf Holz.
        if let Some(y) = start.height(station.s) {
            station.pos[1] = y;
        }
    }
    let mut course = Course {
        name: desc.display_name.clone(),
        trail: split_rows(&band, columns.len(), CHUNK_ROWS),
        hill: terrain.meshes(&rows, &shade),
        trees,
        rocks,
        plants,
        roots: roots(desc, &rows),
        checkpoints: Vec::new(),
        sections: sections(desc, rows.last().map_or(0.0, |r| r.s) - RUN_OUT),
        jumps: desc
            .features
            .iter()
            .map(|f| Jump {
                name: f.name.clone(),
                s: snap(f.s),
                feature: f.shape.feature(),
            })
            .collect(),
        length: rows.last().map_or(0.0, |r| r.s),
        stations,
        start: Some(start),
        finish: Some(finish::build(&rows, &terrain)),
        terrain: Some(terrain),
    };
    course.checkpoints = checkpoints(desc, &course);
    Ok(course)
}

fn roots(desc: &TrailDesc, rows: &[Row]) -> Vec<RootField> {
    let grow = |f: &FeatureDesc| match f.shape {
        ShapeDesc::Roots {
            height,
            length,
            count,
        } => {
            let seed = desc.forest.seed;
            Some(RootField::grow(
                rows,
                snap(f.s),
                snap(length),
                height,
                count,
                seed,
            ))
        }
        _ => None,
    };
    desc.features.iter().filter_map(grow).collect()
}

/// Rundet auf das Raster der Stützstellen, damit Kanten genau auf einer Reihe liegen.
pub(crate) fn snap(s: f32) -> f32 {
    (s / DS).round() * DS
}

/// Kurve durch alle Punkte (Catmull-Rom), gleichmäßig nach waagerechtem Weg abgetastet.
fn resample(points: &[TrailPoint]) -> Vec<TrailPoint> {
    let mut fine: Vec<(f32, TrailPoint)> = vec![(0.0, points[0])];
    for i in 0..points.len() - 1 {
        let get = |k: isize| points[(i as isize + k).clamp(0, points.len() as isize - 1) as usize];
        let (a, b, c, d) = (get(-1), get(0), get(1), get(2));
        let span = (c.pos[0] - b.pos[0]).hypot(c.pos[2] - b.pos[2]);
        let steps = (span / 0.2).ceil().max(1.0) as usize;
        for k in 1..=steps {
            let t = k as f32 / steps as f32;
            let pos = std::array::from_fn(|j| {
                let (a, b, c, d) = (a.pos[j], b.pos[j], c.pos[j], d.pos[j]);
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t)
            });
            let (last_s, last) = fine[fine.len() - 1];
            let step = (pos[0] - last.pos[0]).hypot(pos[2] - last.pos[2]);
            fine.push((
                last_s + step,
                TrailPoint {
                    pos,
                    width: b.width + (c.width - b.width) * t,
                    bank_deg: b.bank_deg + (c.bank_deg - b.bank_deg) * t,
                },
            ));
        }
    }
    let length = fine[fine.len() - 1].0;
    let mut next = 1;
    (0..=(length / DS) as usize)
        .map(|i| {
            let s = i as f32 * DS;
            while next < fine.len() - 1 && fine[next].0 < s {
                next += 1;
            }
            let ((s0, a), (s1, b)) = (fine[next - 1], fine[next]);
            let t = ((s - s0) / (s1 - s0).max(1e-6)).clamp(0.0, 1.0);
            TrailPoint {
                pos: std::array::from_fn(|j| a.pos[j] + (b.pos[j] - a.pos[j]) * t),
                width: a.width + (b.width - a.width) * t,
                bank_deg: a.bank_deg + (b.bank_deg - a.bank_deg) * t,
            }
        })
        .collect()
}

/// Gleitendes Mittel über `meters`.
fn smooth(values: &[f32], meters: f32) -> Vec<f32> {
    let half = (meters / DS / 2.0) as usize;
    let mut sums = Vec::with_capacity(values.len() + 1);
    sums.push(0.0f64);
    for v in values {
        sums.push(sums[sums.len() - 1] + f64::from(*v));
    }
    (0..values.len())
        .map(|i| {
            let (a, b) = (i.saturating_sub(half), (i + half + 1).min(values.len()));
            ((sums[b] - sums[a]) / (b - a) as f64) as f32
        })
        .collect()
}

fn rows(desc: &TrailDesc) -> Vec<Row> {
    let line = resample(&with_run_out(&desc.points));
    let n = line.len();
    let base = smooth(&line.iter().map(|p| p.pos[1]).collect::<Vec<_>>(), 4.0);
    let mut headings: Vec<f32> = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b) = (line[i.saturating_sub(2)].pos, line[(i + 2).min(n - 1)].pos);
        // 0 = Norden (−Z), positiv = nach links.
        let mut h = (a[0] - b[0]).atan2(a[2] - b[2]);
        if let Some(last) = headings.last() {
            h += ((last - h) / TAU).round() * TAU;
        }
        headings.push(h);
    }
    let bend: Vec<f32> = (0..n)
        .map(|i| {
            let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
            -(headings[b] - headings[a]) / ((b - a) as f32 * DS)
        })
        .collect();
    let curvature = smooth(&bend, 4.0);
    let wide = smooth(&bend, 12.0);

    let meadow: Vec<f32> = (0..n)
        .map(|i| desc.section(i as f32 * DS).map_or(0.0, |p| p.meadow))
        .collect();
    let meadow = smooth(&meadow, 60.0);

    let mut rows = Vec::with_capacity(n + 16);
    for i in 0..n {
        let s = i as f32 * DS;
        let k = wide[i];
        // Enge Kurven bekommen von selbst eine Steilkurve. Eine Querneigung aus Blender hebt
        // sie an, wenn sie zur Kurve passt, und kippt sonst den ganzen Querschnitt.
        let auto = desc.auto_berm.clamp(0.0, 1.5) * smoothstep(1.0 / 60.0, 1.0 / 24.0, k.abs());
        let bank = line[i].bank_deg;
        let supports = if bank * k > 0.0 {
            smoothstep(1.0 / 120.0, 1.0 / 60.0, k.abs())
        } else {
            0.0
        };
        let tilted = bank.abs().to_radians().tan() / 0.85 * supports;
        let shape_at = |s: f32| -> f32 {
            desc.features
                .iter()
                .map(|f| {
                    let x = s - snap(f.s);
                    let length = f.shape.length();
                    if (0.0..=length).contains(&x) {
                        f.shape.feature().height(x, length)
                    } else {
                        0.0
                    }
                })
                .sum()
        };
        let row = Row {
            s,
            x: line[i].pos[0],
            z: line[i].pos[2],
            heading: headings[i],
            curvature: curvature[i],
            base: base[i],
            feature: shape_at(s),
            berm: auto.max(tilted) * k.signum(),
            side_slope: bank * (1.0 - supports),
            meadow: meadow[i],
            profile: Profile::for_width(line[i].width),
        };
        // An Kanten zwei Reihen an derselben Stelle: erst die Höhe davor, dann die danach.
        let is_edge = desc.features.iter().any(|f| {
            let edges = f.shape.feature().edges();
            edges.iter().any(|e| (snap(f.s) + e - s).abs() < DS * 0.5)
        });
        if is_edge {
            rows.push(Row {
                s: s - 0.005,
                feature: shape_at(s - 0.01),
                ..row
            });
            rows.push(Row {
                feature: shape_at(s + 0.01),
                ..row
            });
        } else {
            rows.push(row);
        }
    }
    rows
}

/// Prüft, ob der Trail im Gelände fahrbar ist. Nennt je Fehlerart nur die schlimmste Stelle.
fn check(desc: &TrailDesc, rows: &[Row], terrain: &HeightGrid, errors: &mut Vec<String>) {
    let length = rows[rows.len() - 1].s - RUN_OUT;
    if length < 80.0 {
        errors.push(format!(
            "Der Trail ist nur {length:.0} m lang, nötig sind 80 m"
        ));
        return;
    }
    let step = (2.0 / DS) as usize;
    let grades = rows.windows(step).map(|w| {
        (
            w[0].s,
            (w[0].base - w[step - 1].base) / (w[step - 1].s - w[0].s),
        )
    });
    let (mut steep, mut climb) = ((0.0, 0.0f32), (0.0, 0.0f32));
    for (s, grade) in grades {
        if grade > steep.1 {
            steep = (s, grade);
        }
        if grade < climb.1 {
            climb = (s, grade);
        }
    }
    if steep.1 > *GRADES.end() {
        errors.push(format!(
            "Zu steil bei {:.0} m: {:.0} % Gefälle, erlaubt sind {:.0} %",
            steep.0,
            steep.1 * 100.0,
            GRADES.end() * 100.0
        ));
    }
    if climb.1 < *GRADES.start() {
        errors.push(format!(
            "Zu steil bergauf bei {:.0} m: {:.0} %, erlaubt sind {:.0} %",
            climb.0,
            -climb.1 * 100.0,
            -GRADES.start() * 100.0
        ));
    }
    let tight = rows
        .iter()
        .max_by(|a, b| a.curvature.abs().total_cmp(&b.curvature.abs()))
        .unwrap_or(&rows[0]);
    if tight.curvature.abs() > 1.0 / MIN_RADIUS {
        errors.push(format!(
            "Kurve zu eng bei {:.0} m: Radius {:.1} m, nötig sind {MIN_RADIUS:.0} m",
            tight.s,
            1.0 / tight.curvature.abs()
        ));
    }
    if let Some(r) = rows.iter().find(|r| !terrain.contains(r.x, r.z, 20.0)) {
        errors.push(format!(
            "Der Trail verlässt bei {:.0} m das Gelände (20 m Abstand zum Rand nötig)",
            r.s
        ));
    }
    if let Some((a, b)) = crossing(rows) {
        errors.push(format!(
            "Der Trail kommt sich selbst zu nahe: {a:.0} m und {b:.0} m"
        ));
    }

    let mut features: Vec<_> = desc.features.iter().collect();
    features.sort_by(|a, b| a.s.total_cmp(&b.s));
    for f in &features {
        let end = f.s + f.shape.length();
        if f.s < 15.0 || end > length - 30.0 {
            errors.push(format!(
                "{}: zu nah an Start oder Ziel (15 m und 30 m Abstand nötig)",
                f.name
            ));
        }
        let bend = rows
            .iter()
            .filter(|r| (f.s - 5.0..=end).contains(&r.s))
            .map(|r| r.curvature.abs())
            .fold(0.0, f32::max);
        // Über Wurzeln geht es auch in der Kurve.
        let level = matches!(f.shape, ShapeDesc::Roots { .. });
        if bend > 1.0 / 30.0 && !level {
            errors.push(format!(
                "{}: liegt in einer Kurve mit {:.0} m Radius, nötig sind 30 m",
                f.name,
                1.0 / bend
            ));
        }
    }
    for pair in features.windows(2) {
        if pair[0].s + pair[0].shape.length() > pair[1].s {
            errors.push(format!("{} und {} überlappen", pair[0].name, pair[1].name));
        }
    }
}

/// Erste Stelle, an der sich zwei Teile des Bands berühren.
fn crossing(rows: &[Row]) -> Option<(f32, f32)> {
    let coarse: Vec<&Row> = rows.iter().step_by(8).collect();
    for (i, a) in coarse.iter().enumerate() {
        for b in &coarse[i + 1..] {
            let along = b.s - a.s;
            // Nachbarn auf demselben Stück sind immer nah.
            if along < 25.0 {
                continue;
            }
            let gap = a.profile.band + b.profile.band + 1.0;
            if (a.x - b.x).hypot(a.z - b.z) < gap {
                return Some((a.s, b.s));
            }
        }
    }
    None
}

/// Teile des Trails für Namen und Zwischenzeiten. Ohne Angabe sind es drei gleich lange.
fn sections(desc: &TrailDesc, length: f32) -> Vec<Section> {
    if desc.sections.is_empty() {
        return (0..3)
            .map(|i| Section {
                name: format!("Teil {}", i + 1),
                s: snap(length * i as f32 / 3.0),
            })
            .collect();
    }
    let parts = desc.sections.iter();
    parts
        .map(|p| Section {
            name: p.name.clone(),
            s: snap(p.s),
        })
        .collect()
}

/// Mittlerer Anteil über den ganzen Trail bis `end`, etwa für die Zahl der Bäume.
fn mean_share(desc: &TrailDesc, end: f32, share: fn(&SectionDesc) -> f32) -> f32 {
    if desc.sections.is_empty() {
        return 1.0;
    }
    let ends = desc.sections.iter().skip(1).map(|p| p.s).chain([end]);
    let parts = desc.sections.iter().zip(ends);
    parts
        .map(|(p, end)| share(p) * (end - p.s).max(0.0))
        .sum::<f32>()
        / end
}

/// Ob an der Stelle `s` etwas wächst. `luck` ist eine Zufallszahl von 0 bis 1.
fn grows(desc: &TrailDesc, s: f32, luck: f32, share: fn(&SectionDesc) -> f32) -> bool {
    desc.section(s).is_none_or(|p| luck < share(p))
}

/// Setzt etwa alle 100 m einen Checkpoint, nie auf ein Hindernis oder kurz davor.
fn checkpoints(desc: &TrailDesc, course: &Course) -> Vec<Checkpoint> {
    let blocked = |s: f32| {
        desc.features
            .iter()
            .any(|f| s > f.s - RUN_UP && s < f.s + f.shape.length() + 5.0)
    };
    let mut out: Vec<Checkpoint> = Vec::new();
    let mut add = |s: f32| {
        let here = course.at(s);
        let far_enough = out.last().is_none_or(|c| s - c.s > CHECKPOINT_STEP * 0.4);
        if far_enough {
            out.push(Checkpoint {
                name: format!("{s:.0} m"),
                s,
                pos: here.pos,
                heading: here.heading,
            });
        }
    };
    add(start::STAND);
    let mut target = CHECKPOINT_STEP;
    while target < course.length - RUN_OUT - 60.0 {
        // Die nächste freie Stelle vor oder hinter der gewünschten.
        let free = (0..50)
            .flat_map(|i| [target - i as f32, target + i as f32])
            .find(|s| !blocked(*s));
        if let Some(s) = free {
            add(s);
        }
        target += CHECKPOINT_STEP;
    }
    out
}

/// Suchraster: welche Punkte in welchem Feld liegen.
struct Buckets(HashMap<(i32, i32), Vec<usize>>);

impl Buckets {
    const CELL: f32 = 32.0;

    fn new(points: impl Iterator<Item = (usize, [f32; 2])>) -> Self {
        let mut map: HashMap<_, Vec<_>> = HashMap::new();
        for (i, [x, z]) in points {
            map.entry(Self::cell(x, z)).or_default().push(i);
        }
        Self(map)
    }

    fn cell(x: f32, z: f32) -> (i32, i32) {
        (
            (x / Self::CELL).floor() as i32,
            (z / Self::CELL).floor() as i32,
        )
    }

    /// Alle Punkte höchstens `ring` Felder entfernt, also mindestens im Umkreis von
    /// `ring` · [`Self::CELL`].
    fn around(&self, x: f32, z: f32, ring: i32) -> impl Iterator<Item = usize> {
        let (c, r) = Self::cell(x, z);
        let cells =
            (c - ring..=c + ring).flat_map(move |c| (r - ring..=r + ring).map(move |r| (c, r)));
        cells
            .filter_map(|cell| self.0.get(&cell))
            .flatten()
            .copied()
    }
}

/// Findet zu einem Punkt neben dem Trail die nächste Stelle.
struct Nearest<'a> {
    rows: &'a [Row],
    /// Jede 16. Reihe, also alle 4 m eine.
    coarse: Buckets,
}

impl<'a> Nearest<'a> {
    const STEP: usize = 16;

    fn new(rows: &'a [Row]) -> Self {
        let coarse = (0..rows.len()).step_by(Self::STEP);
        Self {
            rows,
            coarse: Buckets::new(coarse.map(|i| (i, [rows[i].x, rows[i].z]))),
        }
    }

    /// Abstand vom Rand des Bands, Reihe und Abstand nach rechts.
    fn find(&self, x: f32, z: f32) -> (f32, &'a Row, f32) {
        let rows = self.rows;
        let d2 = |i: usize| (rows[i].x - x).powi(2) + (rows[i].z - z).powi(2);
        let closest = |found: &mut dyn Iterator<Item = usize>| {
            found.min_by(|a, b| d2(*a).total_cmp(&d2(*b)).then(a.cmp(b)))
        };
        // Erst grob in der Umgebung, dann genau (jeden Meter) um die beste Stelle.
        let near = (1..=3)
            .find_map(|ring| {
                let reach = ring as f32 * Buckets::CELL;
                closest(&mut self.coarse.around(x, z, ring)).filter(|i| d2(*i) <= reach * reach)
            })
            .or_else(|| closest(&mut (0..rows.len()).step_by(Self::STEP)))
            .unwrap_or(0);
        let fine = near.saturating_sub(Self::STEP)..(near + Self::STEP + 1).min(rows.len());
        let row = &rows[closest(&mut fine.step_by(4)).unwrap_or(near)];
        let u = (x - row.x) * row.heading.cos() - (z - row.z) * row.heading.sin();
        ((row.x - x).hypot(row.z - z) - row.profile.band, row, u)
    }
}

/// Legt Felsen neben den Trail: einzelne große, darum herum kleine.
fn scatter_rocks(
    desc: &TrailDesc,
    nearest: &Nearest,
    terrain: &HeightGrid,
    trees: &[Tree],
) -> Vec<Rock> {
    let rows = nearest.rows;
    let forest = &desc.forest;
    // Eigene Zufallszahlen, damit sich der Wald nicht verschiebt.
    let mut rng = Lcg(forest.seed.wrapping_mul(31).wrapping_add(5));
    let end = rows[rows.len() - 1].s - RUN_OUT;
    let last = rows.partition_point(|r| r.s <= end).max(2) - 1;
    let wanted = (end / 100.0 * forest.rocks_per_100m) as usize;
    let mut rocks: Vec<Rock> = Vec::with_capacity(wanted);
    let mut group = ([0.0f32; 2], 0.0f32, 0u32);
    for _ in 0..wanted * 12 {
        if rocks.len() >= wanted {
            break;
        }
        let [along, out, side, yaw, big, look] = std::array::from_fn(|_| rng.next());
        let (x, z, size) = if group.2 > 0 {
            // Kleiner Fels am Fuß des letzten großen.
            group.2 -= 1;
            let (sin, cos) = (yaw * 2.0 * PI).sin_cos();
            let away = group.1 * (0.5 + 0.5 * out);
            (
                group.0[0] + cos * away,
                group.0[1] + sin * away,
                group.1 * (0.2 + 0.25 * big),
            )
        } else {
            let row = &rows[(along * last as f32) as usize];
            let u = row.profile.band + 0.5 + out.powi(3) * forest.depth * 0.6;
            let u = if side < 0.5 { -u } else { u };
            let (sin, cos) = row.heading.sin_cos();
            (row.x + cos * u, row.z - sin * u, 0.4 + big.powi(3) * 2.1)
        };
        let free = nearest.find(x, z).0 > 0.3 + size * 0.5
            && terrain.contains(x, z, 2.0)
            && trees
                .iter()
                .all(|t| (t.pos[0] - x).hypot(t.pos[2] - z) > 0.4 + size * 0.5);
        if !free {
            continue;
        }
        rocks.push(Rock {
            pos: [x, terrain.sample(x, z), z],
            size,
            yaw: yaw * 2.0 * PI,
            look,
        });
        if group.2 == 0 && size > 0.9 {
            group = ([x, z], size, 3);
        }
    }
    rocks
}

/// Lässt Gras und Farn in Gruppen wachsen, am Trail am dichtesten: Gras auf Moos, trockenes Gras
/// im Laub, Farn im Schatten. Fahrspur, Schanzen und die Wände der Steilkurven bleiben frei.
fn grow(
    desc: &TrailDesc,
    nearest: &Nearest,
    terrain: &HeightGrid,
    shade: &[f32],
    rocks: &[Rock],
) -> Vec<Plant> {
    let rows = nearest.rows;
    let places = rocks.iter().map(|r| [r.pos[0], r.pos[2]]);
    let rock_buckets = Buckets::new(places.enumerate());
    let mut rng = Lcg(desc.forest.seed.wrapping_mul(57).wrapping_add(11));
    let last = rows[rows.len() - 1].s;
    let share = mean_share(desc, last, |p| p.plants);
    let wanted = (last / 100.0 * desc.forest.plants_per_100m * share) as usize;
    let mut plants: Vec<Plant> = Vec::with_capacity(wanted);
    // Laufende Gruppe: Mitte, Pflanzenart und wie viele noch fehlen.
    let mut group = ([0.0f32; 2], PlantKind::Grass, 0u32);
    for _ in 0..wanted * 8 {
        if plants.len() >= wanted {
            break;
        }
        let [along, out, side, yaw, big, look, luck] = std::array::from_fn(|_| rng.next());
        let member = group.2 > 0;
        let [x, z] = if member {
            group.2 -= 1;
            let (sin, cos) = (side * TAU).sin_cos();
            let away = 0.25 + 1.1 * out;
            [group.0[0] + cos * away, group.0[1] + sin * away]
        } else {
            let row = &rows[(along * (rows.len() - 1) as f32) as usize];
            // `yaw` zählt sonst erst für fertige Pflanzen und ist hier noch unverbraucht.
            if !grows(desc, row.s, yaw, |p| p.plants) {
                continue;
            }
            let u = row.profile.feature.0 + 0.4 + out.powf(3.0) * PLANT_DEPTH;
            let u = if side < 0.5 { -u } else { u };
            let (sin, cos) = row.heading.sin_cos();
            [row.x + cos * u, row.z - sin * u]
        };
        if !terrain.contains(x, z, 2.0) {
            continue;
        }
        let (outside, row, u) = nearest.find(x, z);
        // Farne sind schon als Modell groß.
        let size = |kind| {
            if kind == PlantKind::Fern {
                0.75 + 0.5 * big
            } else {
                1.1 + 0.9 * big
            }
        };
        let (track, jump) = row.profile.feature;
        let on_jump = row.feature > 0.03 && u.abs() < jump + 0.4;
        let on_berm = row.berm.abs() > 0.12 && u * row.berm < 0.0 && outside < 0.3;
        let at_finish = row.s > last - RUN_OUT && outside < CROWD_SPACE;
        let in_rock = rock_buckets
            .around(x, z, 1)
            .map(|i| &rocks[i])
            .any(|r| (r.pos[0] - x).hypot(r.pos[2] - z) < r.size * 0.4);
        if u.abs() < track + 0.3 + 0.35 * big || on_jump || on_berm || at_finish || in_rock {
            continue;
        }

        const STEP: f32 = 0.6;
        let slope = |dx: f32, dz: f32| {
            (terrain.sample(x + dx, z + dz) - terrain.sample(x - dx, z - dz)) / (2.0 * STEP)
        };
        let (east, south) = (slope(STEP, 0.0), slope(0.0, STEP));
        let steep = (east * east + 1.0 + south * south).sqrt();
        let up = [-east / steep, 1.0 / steep, -south / steep];
        let dark = shade[terrain.nearest_index(x, z)];
        if !member {
            let [_, _, moss, _] = forest_floor(x, z, up[1], row.meadow);
            if luck > 0.2 + 0.8 * smoothstep(0.15, 0.6, moss) {
                continue;
            }
            let kind = if dark > 0.25 && look < 0.45 {
                PlantKind::Fern
            } else if look < 0.35 + moss {
                PlantKind::Grass
            } else {
                PlantKind::DryGrass
            };
            let count = if kind == PlantKind::Fern { 2.0 } else { 7.0 };
            group = ([x, z], kind, (count * (0.5 + big)) as u32);
        }
        let y = if outside < 0.0 {
            // `row` liegt bis zu einem halben Meter vor oder hinter der Pflanze.
            let (sin, cos) = row.heading.sin_cos();
            let ahead = -(x - row.x) * sin - (z - row.z) * cos;
            row.base + cross_section(row, u) - (east * sin + south * cos) * ahead
        } else {
            terrain.sample(x, z)
        };
        plants.push(Plant {
            kind: group.1,
            s: row.s,
            pos: [x, y, z],
            up,
            yaw: yaw * TAU,
            size: size(group.1),
            look,
            light: 1.0 - 0.45 * dark,
        });
    }
    plants
}

fn plant(desc: &TrailDesc, nearest: &Nearest, terrain: &HeightGrid) -> Vec<Tree> {
    let rows = nearest.rows;
    let mut trees: Vec<Tree> = desc
        .trees
        .iter()
        .map(|t| {
            let [x, z] = t.pos;
            let (outside, row, u) = nearest.find(x, z);
            let y = if outside < 0.0 {
                row.base + cross_section(row, u)
            } else {
                terrain.sample(x, z)
            };
            Tree {
                pos: [x, y - 0.1, z],
                radius: 0.2,
                height: t.height,
                yaw: x,
            }
        })
        .collect();

    let ForestDesc {
        seed,
        per_100m,
        clearance,
        depth,
        ..
    } = desc.forest;
    let mut rng = Lcg(seed);
    let length = rows[rows.len() - 1].s - RUN_OUT;
    // Am Auslauf entstehen die Bäume erst danach, so bleibt der Wald am Trail, wie er ist.
    let trail_rows = rows.partition_point(|r| r.s <= length);
    let share = mean_share(desc, length, |p| p.trees);
    let on_trail = trees.len() + (length / 100.0 * per_100m * share) as usize;
    let wanted = on_trail + (RUN_OUT / 100.0 * per_100m) as usize;
    for _ in 0..wanted * 12 {
        if trees.len() >= wanted {
            break;
        }
        let row = if trees.len() < on_trail {
            &rows[(rng.next() * (trail_rows - 1) as f32) as usize]
        } else {
            &rows[trail_rows + (rng.next() * (rows.len() - trail_rows) as f32) as usize]
        };
        // Am Trail dichter als weiter weg: Nahe Bäume machen das Tempo sichtbar.
        let out = clearance + rng.next().powi(2) * depth;
        let u = (row.profile.band + out) * if rng.next() < 0.5 { -1.0 } else { 1.0 };
        let (yaw, size) = (rng.next() * 2.0 * PI, rng.next());
        let (x, z) = (row.x + row.heading.cos() * u, row.z - row.heading.sin() * u);
        if !grows(desc, row.s, (yaw * 97.0).fract(), |p| p.trees) {
            continue;
        }
        let crowded = trees
            .iter()
            .any(|t| (t.pos[0] - x).powi(2) + (t.pos[2] - z).powi(2) < 9.0);
        if crowded || !terrain.contains(x, z, 2.0) {
            continue;
        }
        // Am Ziel stehen Zuschauer, dort bleibt mehr Platz.
        let (outside, near, _) = nearest.find(x, z);
        let needed = if near.s > length {
            CROWD_SPACE
        } else {
            clearance
        };
        if outside < needed {
            continue;
        }
        trees.push(Tree {
            pos: [x, terrain.sample(x, z) - 0.3, z],
            radius: 0.22,
            height: 7.0 + size * 5.0,
            yaw,
        });
    }
    trees
}

impl Jump {
    /// Ende der Absprungrampe. Wellen haben keine.
    pub fn lip(&self) -> Option<f32> {
        match self.feature {
            Feature::Table { ramp, .. }
            | Feature::Double { ramp, .. }
            | Feature::Step { ramp, .. } => Some(self.s + ramp),
            _ => None,
        }
    }

    /// Bereich, in dem eine gute Landung liegt. Der Drop hat keine eigene Landung.
    pub fn landing(&self) -> Option<std::ops::Range<f32>> {
        let (start, length) = match self.feature {
            Feature::Table {
                ramp, top, landing, ..
            } => (ramp + top, landing),
            Feature::Double {
                ramp, gap, landing, ..
            } => (ramp + gap, landing),
            _ => return None,
        };
        Some(self.s + start..self.s + start + length)
    }
}
