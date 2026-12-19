//! Prüft eine Strecke auf Fehler, bevor sie gebaut wird. Meldungen sind für Menschen gedacht.

use crate::schema::{TrackDesc, TrackObject};
use crate::spline::{Centerline, dist};

/// Mindestbreite der Fahrbahn in Metern (GDD: 10 m an engen Stellen, etwas Spielraum).
pub const MIN_WIDTH: f32 = 8.0;
/// Höchstbreite der Fahrbahn in Metern.
pub const MAX_WIDTH: f32 = 30.0;
/// Größte Querneigung in Grad.
pub const MAX_BANK_DEG: f32 = 30.0;
/// Größte Längssteigung (Höhe je Meter).
pub const MAX_GRADE: f32 = 0.35;
/// Mindestabstand zwischen den Fahrbahnkanten zweier Streckenteile in Metern.
pub const MIN_GAP: f32 = 2.0;
/// Größte Zahl an Rasterpunkten im Gelände (Speicher und Ladezeit im Browser).
pub const MAX_TERRAIN_POINTS: usize = 400_000;

/// Prüft die Strecke. Leere Liste = in Ordnung.
pub fn validate(desc: &TrackDesc) -> Vec<String> {
    let mut errors = Vec::new();
    let mut err = |msg: String| {
        if errors.len() < 20 {
            errors.push(msg);
        }
    };

    if desc.id.is_empty()
        || !desc
            .id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
    {
        err(format!(
            "id „{}“: nur Kleinbuchstaben, Ziffern, _ und - erlaubt",
            desc.id
        ));
    }
    if desc.display_name.trim().is_empty() {
        err("display_name fehlt".into());
    }
    if desc.laps == 0 {
        err("laps muss mindestens 1 sein".into());
    }
    if desc.points.len() < 4 {
        err(format!(
            "Mindestens 4 Kontrollpunkte nötig, vorhanden: {}",
            desc.points.len()
        ));
        return errors;
    }
    for (i, p) in desc.points.iter().enumerate() {
        let numbers = [p.pos[0], p.pos[1], p.height, p.width, p.bank_deg];
        if numbers.iter().any(|v| !v.is_finite()) {
            err(format!("Punkt {i}: ungültige Zahl"));
            continue;
        }
        if !(MIN_WIDTH..=MAX_WIDTH).contains(&p.width) {
            err(format!(
                "Punkt {i}: Breite {:.1} m außerhalb {MIN_WIDTH}–{MAX_WIDTH} m",
                p.width
            ));
        }
        if p.bank_deg.abs() > MAX_BANK_DEG {
            err(format!(
                "Punkt {i}: Querneigung {:.0}° über {MAX_BANK_DEG}°",
                p.bank_deg
            ));
        }
        let next = &desc.points[(i + 1) % desc.points.len()];
        if dist(p.pos, next.pos) < 3.0 {
            err(format!(
                "Punkt {i} und {}: weniger als 3 m Abstand",
                (i + 1) % desc.points.len()
            ));
        }
    }
    let t = &desc.terrain;
    let terrain_numbers = [
        t.cell_size,
        t.margin,
        t.shoulder,
        t.smoothing,
        t.rim_height,
        t.rim_start,
        t.rim_width,
    ];
    if terrain_numbers.iter().any(|v| !v.is_finite() || *v < 0.0) {
        err("terrain: Werte müssen endlich und ≥ 0 sein".into());
        return errors;
    }
    if !(0.5..=8.0).contains(&t.cell_size) {
        err(format!(
            "terrain.cell_size {:.1} m außerhalb 0,5–8 m",
            t.cell_size
        ));
        return errors;
    }

    let line = Centerline::new(&desc.points);
    let n = line.samples.len();
    let ds = line.spacing();

    // Krümmung: Die Innenkante darf sich nicht falten.
    let mut reported = usize::MAX;
    for smp in &line.samples {
        let radius = 1.0 / smp.curvature.abs().max(1e-6);
        let need = smp.width * 0.5 + 1.0;
        if radius < need && reported != smp.segment {
            reported = smp.segment;
            err(format!(
                "Kurve zu eng bei s = {:.0} m (nach Punkt {}): Radius {:.1} m, nötig {:.1} m",
                smp.s, smp.segment, radius, need
            ));
        }
    }

    // Steigung.
    for i in 0..n {
        let a = &line.samples[i];
        let b = &line.samples[(i + 1) % n];
        let grade = (b.height - a.height).abs() / ds;
        if grade > MAX_GRADE {
            err(format!(
                "Zu steil bei s = {:.0} m: {:.0} % (höchstens {:.0} %)",
                a.s,
                grade * 100.0,
                MAX_GRADE * 100.0
            ));
            break;
        }
    }

    // Streckenteile dürfen sich nicht berühren oder kreuzen (keine Brücken im MVP).
    'outer: for i in 0..n {
        let a = &line.samples[i];
        for b in &line.samples[i + 1..] {
            let along = line.loop_distance(a.s, b.s);
            if along < (a.width + b.width) * 1.5 + 10.0 {
                continue;
            }
            let need = (a.width + b.width) * 0.5 + MIN_GAP;
            let d = dist(a.pos, b.pos);
            if d < need {
                err(format!(
                    "Strecke kommt sich zu nah bei s = {:.0} m und s = {:.0} m: {:.1} m Abstand der Mittellinien, nötig {:.1} m",
                    a.s, b.s, d, need
                ));
                break 'outer;
            }
        }
    }

    // Objekte.
    for (k, obj) in desc.objects.iter().enumerate() {
        let s = obj.s();
        if !(0.0..line.length).contains(&s) {
            err(format!(
                "Objekt {k} ({}): s = {s:.0} m außerhalb 0–{:.0} m",
                obj.label(),
                line.length
            ));
            continue;
        }
        let half = line.at(s).width * 0.5;
        match *obj {
            TrackObject::Ramp {
                offset,
                length,
                width,
                height,
                ..
            } => {
                if length <= 0.5 || width <= 0.5 || height <= 0.0 {
                    err(format!("Objekt {k} (Rampe): Maße müssen positiv sein"));
                } else if height / length > 0.6 {
                    err(format!("Objekt {k} (Rampe): steiler als 31°"));
                }
                if offset.abs() + width * 0.5 > half + 0.5 {
                    err(format!("Objekt {k} (Rampe): ragt über die Fahrbahn hinaus"));
                }
            }
            TrackObject::Patch {
                length,
                offset,
                width,
                ..
            } => {
                if length <= 0.0 || width <= 0.0 {
                    err(format!("Objekt {k} (Fläche): Maße müssen positiv sein"));
                }
                if offset.abs() + width * 0.5 > half + 0.01 {
                    err(format!(
                        "Objekt {k} (Fläche): ragt über die Fahrbahn hinaus"
                    ));
                }
            }
            TrackObject::Block { size, .. } => {
                if size.iter().any(|v| !v.is_finite() || *v <= 0.0) {
                    err(format!("Objekt {k} (Block): Maße müssen positiv sein"));
                }
            }
            TrackObject::Ditch { length, depth, .. } => {
                if length <= 0.0 || depth <= 0.0 {
                    err(format!("Objekt {k} (Graben): Maße müssen positiv sein"));
                }
                if s < 30.0 || s + length > line.length - 30.0 {
                    err(format!(
                        "Objekt {k} (Graben): muss mindestens 30 m Abstand zur Start-Ziel-Linie haben"
                    ));
                }
            }
        }
    }

    // Größe des Geländerasters.
    let mut min = [f32::INFINITY; 2];
    let mut max = [f32::NEG_INFINITY; 2];
    for smp in &line.samples {
        min = [min[0].min(smp.pos[0]), min[1].min(smp.pos[1])];
        max = [max[0].max(smp.pos[0]), max[1].max(smp.pos[1])];
    }
    let span = |a: f32, b: f32| ((b - a + 2.0 * (t.margin + MAX_WIDTH)) / t.cell_size) as usize + 1;
    let points = span(min[0], max[0]) * span(min[1], max[1]);
    if points > MAX_TERRAIN_POINTS {
        err(format!(
            "Gelände zu groß: {points} Rasterpunkte (höchstens {MAX_TERRAIN_POINTS}); cell_size oder margin erhöhen bzw. verkleinern"
        ));
    }

    errors
}
