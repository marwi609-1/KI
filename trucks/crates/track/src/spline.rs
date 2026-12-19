//! Mittellinie als geschlossene Catmull-Rom-Spline, in gleichmäßigen Abständen abgetastet.
//!
//! Die Lage nutzt die zentripetale Variante (keine Schleifen oder Spitzen bei ungleichen
//! Punktabständen). Höhe nutzt die gleichförmige Variante, Breite und Querneigung werden
//! weich (Smoothstep) zwischen den Punkten übergeblendet, damit sie nicht überschwingen.

use crate::schema::ControlPoint;

/// Abstand der Abtastpunkte in Metern (Ziel, wird je Strecke leicht angepasst).
pub const SAMPLE_SPACING: f32 = 2.0;
/// Feine Unterteilung je Spline-Abschnitt für die Bogenlänge.
const FINE_STEPS: usize = 64;

/// Ein Punkt der abgetasteten Mittellinie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Bogenlänge ab der Start-Ziel-Linie in Metern.
    pub s: f32,
    /// Lage `[x, z]`.
    pub pos: [f32; 2],
    /// Fahrtrichtung als Einheitsvektor `[x, z]`.
    pub dir: [f32; 2],
    /// Höhe der Fahrbahnmitte.
    pub height: f32,
    /// Fahrbahnbreite.
    pub width: f32,
    /// Querneigung in rad, positiv: rechte Kante tiefer.
    pub bank: f32,
    /// Krümmung in 1/m, positiv = Rechtskurve.
    pub curvature: f32,
    /// Index des Kontrollpunkts, mit dem der Abschnitt beginnt.
    pub segment: usize,
}

impl Sample {
    /// Rechts-Vektor `[x, z]` (in Fahrtrichtung gesehen).
    pub fn right(&self) -> [f32; 2] {
        [-self.dir[1], self.dir[0]]
    }

    /// Höhe der Fahrbahnoberfläche bei Querversatz `d` (positiv = rechts).
    pub fn height_at(&self, d: f32) -> f32 {
        self.height - d * self.bank.tan()
    }

    /// Punkt auf der Fahrbahnoberfläche bei Querversatz `d`.
    pub fn surface_point(&self, d: f32) -> [f32; 3] {
        let r = self.right();
        [
            self.pos[0] + r[0] * d,
            self.height_at(d),
            self.pos[1] + r[1] * d,
        ]
    }

    /// Drehung um die Hochachse in rad, gleiche Konvention wie `sim::Pose::at`
    /// (gegen den Uhrzeigersinn von oben, lokale −Z-Achse zeigt in Fahrtrichtung).
    pub fn yaw(&self) -> f32 {
        (-self.dir[0]).atan2(-self.dir[1])
    }
}

/// Ergebnis von [`Centerline::nearest`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    /// Index des nächsten Abtastpunkts.
    pub index: usize,
    /// Bogenlänge des projizierten Punkts.
    pub s: f32,
    /// Querversatz zur Mittellinie (positiv = rechts).
    pub lateral: f32,
    /// Abstand zur Mittellinie in der Ebene.
    pub distance: f32,
}

/// Abgetastete, geschlossene Mittellinie.
#[derive(Clone, Debug, PartialEq)]
pub struct Centerline {
    pub samples: Vec<Sample>,
    /// Gesamtlänge einer Runde in Metern.
    pub length: f32,
    /// Bogenlänge jedes Kontrollpunkts.
    pub point_s: Vec<f32>,
}

impl Centerline {
    /// Tastet die Spline durch die Kontrollpunkte ab. Braucht mindestens 3 Punkte.
    pub fn new(points: &[ControlPoint]) -> Self {
        let n = points.len();
        if n < 3 {
            return Self {
                samples: Vec::new(),
                length: 0.0,
                point_s: vec![0.0; n],
            };
        }
        let spline = Spline { points };

        // Feine Polylinie für die Bogenlänge: (Parameter u, kumulierte Länge).
        let mut fine = Vec::with_capacity(n * FINE_STEPS + 1);
        let mut length = 0.0;
        let mut prev = spline.position(0.0);
        fine.push((0.0_f32, 0.0_f32));
        for k in 1..=(n * FINE_STEPS) {
            let u = k as f32 / FINE_STEPS as f32;
            let p = spline.position(u);
            length += dist(prev, p);
            fine.push((u, length));
            prev = p;
        }
        let point_s = (0..n).map(|i| fine[i * FINE_STEPS].1).collect();

        let count = ((length / SAMPLE_SPACING).round() as usize).max(8);
        let ds = length / count as f32;
        let mut samples = Vec::with_capacity(count);
        let mut j = 0;
        for k in 0..count {
            let s = k as f32 * ds;
            while j + 1 < fine.len() && fine[j + 1].1 < s {
                j += 1;
            }
            let (u0, s0) = fine[j];
            let (u1, s1) = fine[(j + 1).min(fine.len() - 1)];
            let t = if s1 > s0 { (s - s0) / (s1 - s0) } else { 0.0 };
            let u = u0 + (u1 - u0) * t;
            let a = spline.position(u - 1e-3);
            let b = spline.position(u + 1e-3);
            samples.push(Sample {
                s,
                pos: spline.position(u),
                dir: normalize([b[0] - a[0], b[1] - a[1]]),
                height: spline.height(u),
                width: spline.blend(u, |p| p.width),
                bank: spline.blend(u, |p| p.bank_deg).to_radians(),
                curvature: 0.0,
                segment: (u.floor() as usize).min(n - 1),
            });
        }
        // Krümmung aus der Richtungsänderung der Nachbarn.
        for i in 0..count {
            let a = samples[(i + count - 1) % count].dir;
            let b = samples[(i + 1) % count].dir;
            let angle = cross(a, b).atan2(dot(a, b));
            samples[i].curvature = angle / (2.0 * ds);
        }
        Self {
            samples,
            length,
            point_s,
        }
    }

    /// Abstand zweier Abtastpunkte.
    pub fn spacing(&self) -> f32 {
        self.length / self.samples.len().max(1) as f32
    }

    /// Bringt eine Bogenlänge in den Bereich `0..length`.
    pub fn wrap(&self, s: f32) -> f32 {
        if self.length <= 0.0 {
            0.0
        } else {
            s.rem_euclid(self.length)
        }
    }

    /// Zwischenwert bei Bogenlänge `s` (beliebig, wird umgebrochen).
    pub fn at(&self, s: f32) -> Sample {
        let n = self.samples.len();
        let s = self.wrap(s);
        let f = s / self.spacing();
        let i = (f.floor() as usize).min(n - 1);
        let t = f - i as f32;
        let a = &self.samples[i];
        let b = &self.samples[(i + 1) % n];
        let lerp = |x: f32, y: f32| x + (y - x) * t;
        Sample {
            s,
            pos: [lerp(a.pos[0], b.pos[0]), lerp(a.pos[1], b.pos[1])],
            dir: normalize([lerp(a.dir[0], b.dir[0]), lerp(a.dir[1], b.dir[1])]),
            height: lerp(a.height, b.height),
            width: lerp(a.width, b.width),
            bank: lerp(a.bank, b.bank),
            curvature: lerp(a.curvature, b.curvature),
            segment: a.segment,
        }
    }

    /// Nächster Punkt der Mittellinie zu `p = [x, z]` (alle Abtastpunkte, dann Projektion
    /// auf die Nachbarabschnitte).
    pub fn nearest(&self, p: [f32; 2]) -> Nearest {
        let n = self.samples.len();
        let mut best = 0;
        let mut best_d2 = f32::INFINITY;
        for (i, smp) in self.samples.iter().enumerate() {
            let d2 = dist2(smp.pos, p);
            if d2 < best_d2 {
                best_d2 = d2;
                best = i;
            }
        }
        self.refine(best, p, n)
    }

    /// Wie [`Self::nearest`], sucht aber nur ±`window` Abtastpunkte um `hint` (für den
    /// Rennfortschritt: schnell und ohne Sprünge auf benachbarte Streckenteile).
    pub fn nearest_near(&self, p: [f32; 2], hint: usize, window: usize) -> Nearest {
        let n = self.samples.len();
        let mut best = hint % n;
        let mut best_d2 = f32::INFINITY;
        for k in 0..=(2 * window) {
            let i = (hint + n * 2 + k - window) % n;
            let d2 = dist2(self.samples[i].pos, p);
            if d2 < best_d2 {
                best_d2 = d2;
                best = i;
            }
        }
        self.refine(best, p, n)
    }

    fn refine(&self, best: usize, p: [f32; 2], n: usize) -> Nearest {
        let ds = self.spacing();
        let mut result = Nearest {
            index: best,
            s: self.samples[best].s,
            lateral: 0.0,
            distance: f32::INFINITY,
        };
        for (a, b) in [((best + n - 1) % n, best), (best, (best + 1) % n)] {
            let pa = self.samples[a].pos;
            let pb = self.samples[b].pos;
            let ab = [pb[0] - pa[0], pb[1] - pa[1]];
            let ap = [p[0] - pa[0], p[1] - pa[1]];
            let t = (dot(ap, ab) / dot(ab, ab).max(1e-9)).clamp(0.0, 1.0);
            let q = [pa[0] + ab[0] * t, pa[1] + ab[1] * t];
            let d = dist(q, p);
            if d < result.distance {
                let dir = normalize(ab);
                let right = [-dir[1], dir[0]];
                result = Nearest {
                    index: if t < 0.5 { a } else { b },
                    s: self.wrap(self.samples[a].s + t * ds),
                    lateral: dot([p[0] - q[0], p[1] - q[1]], right),
                    distance: d,
                };
            }
        }
        result
    }

    /// Abstand zweier Bogenlängen entlang der Runde (kürzerer Weg).
    pub fn loop_distance(&self, a: f32, b: f32) -> f32 {
        let d = (a - b).abs() % self.length.max(1e-6);
        d.min(self.length - d)
    }
}

/// Spline-Auswertung über den globalen Parameter `u` (ganzzahliger Teil = Abschnitt).
struct Spline<'a> {
    points: &'a [ControlPoint],
}

impl Spline<'_> {
    /// Abschnitt und lokaler Parameter, `u` wird umgebrochen.
    fn locate(&self, u: f32) -> (usize, f32) {
        let n = self.points.len() as f32;
        let u = u.rem_euclid(n);
        let i = (u.floor() as usize).min(self.points.len() - 1);
        (i, u - i as f32)
    }

    fn point(&self, i: isize) -> &ControlPoint {
        let n = self.points.len() as isize;
        &self.points[i.rem_euclid(n) as usize]
    }

    fn position(&self, u: f32) -> [f32; 2] {
        let (i, t) = self.locate(u);
        let i = i as isize;
        centripetal(
            self.point(i - 1).pos,
            self.point(i).pos,
            self.point(i + 1).pos,
            self.point(i + 2).pos,
            t,
        )
    }

    fn height(&self, u: f32) -> f32 {
        let (i, t) = self.locate(u);
        let i = i as isize;
        let [v0, v1, v2, v3] = [i - 1, i, i + 1, i + 2].map(|k| self.point(k).height);
        0.5 * (2.0 * v1
            + (-v0 + v2) * t
            + (2.0 * v0 - 5.0 * v1 + 4.0 * v2 - v3) * t * t
            + (-v0 + 3.0 * v1 - 3.0 * v2 + v3) * t * t * t)
    }

    fn blend(&self, u: f32, value: impl Fn(&ControlPoint) -> f32) -> f32 {
        let (i, t) = self.locate(u);
        let i = i as isize;
        let a = value(self.point(i));
        let b = value(self.point(i + 1));
        let t = t * t * (3.0 - 2.0 * t);
        a + (b - a) * t
    }
}

/// Zentripetale Catmull-Rom-Kurve zwischen `p1` und `p2` (Barry-Goldman).
fn centripetal(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], t: f32) -> [f32; 2] {
    let knot = |a: [f32; 2], b: [f32; 2]| dist(a, b).max(1e-4).sqrt();
    let t0 = 0.0;
    let t1 = t0 + knot(p0, p1);
    let t2 = t1 + knot(p1, p2);
    let t3 = t2 + knot(p2, p3);
    let tt = t1 + (t2 - t1) * t;
    let mix = |a: [f32; 2], b: [f32; 2], ta: f32, tb: f32| {
        let wa = (tb - tt) / (tb - ta);
        let wb = (tt - ta) / (tb - ta);
        [a[0] * wa + b[0] * wb, a[1] * wa + b[1] * wb]
    };
    let a1 = mix(p0, p1, t0, t1);
    let a2 = mix(p1, p2, t1, t2);
    let a3 = mix(p2, p3, t2, t3);
    let b1 = mix(a1, a2, t0, t2);
    let b2 = mix(a2, a3, t1, t3);
    mix(b1, b2, t1, t2)
}

pub(crate) fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

pub(crate) fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    dist2(a, b).sqrt()
}

pub(crate) fn dot(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

/// 2D-Kreuzprodukt. Positiv, wenn `b` von `a` aus nach rechts (im Uhrzeigersinn von oben) dreht.
pub(crate) fn cross(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[1] - a[1] * b[0]
}

pub(crate) fn normalize(a: [f32; 2]) -> [f32; 2] {
    let l = (a[0] * a[0] + a[1] * a[1]).sqrt();
    if l > 1e-9 {
        [a[0] / l, a[1] / l]
    } else {
        [0.0, -1.0]
    }
}
