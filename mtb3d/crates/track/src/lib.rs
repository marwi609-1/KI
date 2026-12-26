//! Traildaten: Schema und Validierung.
//!
//! [`course`] baut fahrbare Geometrie aus Segmenten, [`testhang`] ist die Teststrecke aus Phase 1.
//! Das Dateischema unten ist erst ein Grundgerüst. Kurve aus Blender, Schanzen,
//! Gelände und Masken folgen in Phase 2 (siehe `PLAN.md`, Abschnitt 4).

pub mod course;
pub mod testhang;

use serde::{Deserialize, Serialize};

/// Zulässige Trailbreite in Metern.
pub const WIDTH_RANGE: std::ops::RangeInclusive<f32> = 0.8..=8.0;

/// Ein Trail als Datei aus `content/tracks/<id>.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailDesc {
    /// Stabile Kennung, gleich dem Dateinamen.
    pub id: String,
    pub display_name: String,
    /// Kontrollpunkte vom Start bis zum Ziel (offene Kurve).
    pub points: Vec<TrailPoint>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailPoint {
    /// Lage in Metern: X nach Osten, Y nach oben, Z nach Süden.
    pub pos: [f32; 3],
    pub width: f32,
    /// Querneigung in Grad, positiv = rechter Rand tiefer.
    #[serde(default)]
    pub bank_deg: f32,
}

impl TrailDesc {
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// Prüft den Trail und liefert alle gefundenen Fehler.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut errors = Vec::new();
        if self.id.is_empty() {
            errors.push("id fehlt".into());
        }
        if self.points.len() < 2 {
            errors.push("mindestens 2 Punkte nötig".into());
        }
        for (i, p) in self.points.iter().enumerate() {
            if !p.pos.iter().all(|v| v.is_finite()) || !p.bank_deg.is_finite() {
                errors.push(format!("Punkt {i}: ungültige Zahl"));
            }
            if !WIDTH_RANGE.contains(&p.width) {
                errors.push(format!("Punkt {i}: Breite {} m unzulässig", p.width));
            }
        }
        for (i, pair) in self.points.windows(2).enumerate() {
            let d2: f32 = (0..3)
                .map(|k| (pair[1].pos[k] - pair[0].pos[k]).powi(2))
                .sum();
            if d2 < 0.25 {
                errors.push(format!("Punkte {i} und {}: Abstand unter 0,5 m", i + 1));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{"id":"probe","display_name":"Probe","points":[
        {"pos":[0,10,0],"width":2},{"pos":[0,9,-10],"width":2.5,"bank_deg":10}]}"#;

    #[test]
    fn gueltiger_trail() {
        let t = TrailDesc::from_json(GOOD).unwrap();
        assert_eq!(t.validate(), Ok(()));
        assert_eq!(t.points[1].bank_deg, 10.0);
    }

    #[test]
    fn unbekanntes_feld_wird_abgelehnt() {
        assert!(TrailDesc::from_json(&GOOD.replace("\"id\"", "\"idd\"")).is_err());
    }

    #[test]
    fn fehler_werden_gesammelt() {
        let mut t = TrailDesc::from_json(GOOD).unwrap();
        t.points[1].pos = t.points[0].pos;
        t.points[1].width = 20.0;
        assert_eq!(t.validate().unwrap_err().len(), 2);
    }
}
