//! Dateiformat eines Trails: `content/tracks/<id>.json`, dazu ein 16-Bit-PNG für das Gelände.
//!
//! Beides schreibt das Blender-Add-on `tools/blender/mtb3d_trail.py`.

use serde::{Deserialize, Serialize};

use crate::course::Feature;
use crate::trail::snap;

/// Zulässige Trailbreite in Metern.
pub const WIDTH_RANGE: std::ops::RangeInclusive<f32> = 1.5..=8.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrailDesc {
    /// Stabile Kennung, gleich dem Dateinamen.
    pub id: String,
    pub display_name: String,
    /// Punkte vom Start bis zum Ziel (offene Kurve), aus Blender alle zwei Meter.
    pub points: Vec<TrailPoint>,
    pub terrain: TerrainDesc,
    #[serde(default)]
    pub features: Vec<FeatureDesc>,
    #[serde(default)]
    pub forest: ForestDesc,
    /// Einzeln gesetzte Bäume. Auch auf dem Trail erlaubt, als Slalom.
    #[serde(default)]
    pub trees: Vec<TreeDesc>,
    /// Steilkurven von selbst nach Kurvenradius, 0 = keine, 1 = volle Höhe.
    #[serde(default = "one")]
    pub auto_berm: f32,
    /// Trailteile mit eigenem Charakter, der Reihe nach. Leer: Der Trail ist ein Stück.
    #[serde(default)]
    pub sections: Vec<SectionDesc>,
}

/// Ein Teil des Trails, etwa „Gipfelwiese“. Er reicht bis zum Beginn des nächsten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SectionDesc {
    pub name: String,
    /// Anfang entlang des Trails in Metern.
    pub s: f32,
    /// Anteil der Bäume aus `forest.per_100m`, 0 = keine, 1 = alle.
    #[serde(default = "one")]
    pub trees: f32,
    /// Dasselbe für Gras und Farn.
    #[serde(default = "one")]
    pub plants: f32,
    /// Boden: 0 = Waldboden mit Laub, 1 = grüne Wiese.
    #[serde(default)]
    pub meadow: f32,
}

fn one() -> f32 {
    1.0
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

/// Höhenraster: Schwarz ist `min_height`, Weiß `max_height`. Erste Zeile = Norden.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainDesc {
    /// Dateiname neben der JSON-Datei.
    pub file: String,
    /// Abstand der Bildpunkte in Metern.
    pub cell: f32,
    /// Lage des ersten Bildpunkts (X, Z).
    pub origin: [f32; 2],
    pub min_height: f32,
    pub max_height: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureDesc {
    pub name: String,
    /// Anfang entlang des Trails in Metern (waagerecht gemessen).
    pub s: f32,
    pub shape: ShapeDesc,
}

/// Form eines Hindernisses, alle Maße in Metern.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum ShapeDesc {
    Table {
        height: f32,
        ramp: f32,
        top: f32,
        landing: f32,
    },
    Double {
        height: f32,
        ramp: f32,
        gap: f32,
        landing: f32,
    },
    Drop {
        height: f32,
        ramp: f32,
    },
    Waves {
        height: f32,
        length: f32,
        count: u32,
    },
    /// Wurzelfeld: Höhe über dem Boden, Länge des Felds und Zahl der Wurzeln.
    Roots {
        height: f32,
        length: f32,
        count: u32,
    },
}

impl ShapeDesc {
    /// Hindernis für die Geometrie, Längen auf das Raster des Bands gerundet.
    pub fn feature(self) -> Feature {
        match self {
            Self::Table {
                height,
                ramp,
                top,
                landing,
            } => Feature::Table {
                height,
                ramp: snap(ramp),
                top: snap(top),
                landing: snap(landing),
            },
            Self::Double {
                height,
                ramp,
                gap,
                landing,
            } => Feature::Double {
                height,
                ramp: snap(ramp),
                gap: snap(gap),
                landing: snap(landing),
            },
            Self::Drop { height, ramp } => Feature::Step {
                height,
                ramp: snap(ramp),
            },
            Self::Waves { height, length, .. } => Feature::Waves {
                length: snap(length),
                height,
            },
            Self::Roots { length, .. } => Feature::Roots {
                length: snap(length),
            },
        }
    }

    pub fn length(self) -> f32 {
        match self {
            Self::Waves { count, .. } => self.feature().length() * count as f32,
            _ => self.feature().length(),
        }
    }

    /// Fehlertext, wenn die Maße nicht fahrbar sind.
    pub(crate) fn problem(self) -> Option<&'static str> {
        let (height, run, sizes) = match self {
            Self::Table {
                height,
                ramp,
                top,
                landing,
            } => (height, ramp, vec![ramp, top, landing]),
            Self::Double {
                height,
                ramp,
                gap,
                landing,
            } => (height, ramp, vec![ramp, gap, landing]),
            Self::Drop { height, ramp } => (height, ramp, vec![ramp]),
            Self::Waves {
                height,
                length,
                count,
            } => (height, length * 0.5, vec![length, count as f32]),
            Self::Roots {
                height,
                length,
                count,
            } => {
                let fits = (0.02..=0.12).contains(&height)
                    && (3.0..=60.0).contains(&length)
                    && (1..=60).contains(&count);
                return (!fits)
                    .then_some("Wurzeln: 0,02 bis 0,12 m hoch, 3 bis 60 m lang, 1 bis 60 Stück");
            }
        };
        if !(0.1..=4.0).contains(&height) {
            Some("Höhe muss zwischen 0,1 und 4 m liegen")
        } else if sizes.iter().any(|v| !(0.5..=60.0).contains(v)) {
            Some("Längen müssen zwischen 0,5 und 60 m liegen")
        } else if height / run > 0.55 {
            Some("Rampe zu steil, sie braucht mehr Länge")
        } else {
            None
        }
    }
}

/// Automatisch verteilter Wald neben dem Trail.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct ForestDesc {
    /// Gleicher Startwert, gleicher Wald.
    pub seed: u32,
    /// Bäume je 100 m Trail.
    pub per_100m: f32,
    /// Freier Streifen neben dem Trailrand in Metern.
    pub clearance: f32,
    /// Breite des Waldstreifens je Seite in Metern.
    pub depth: f32,
    /// Felsen je 100 m Trail, kleine und große zusammen.
    #[serde(default = "rocks")]
    pub rocks_per_100m: f32,
    /// Grasbüschel und Farne je 100 m Trail.
    #[serde(default = "plants")]
    pub plants_per_100m: f32,
}

fn plants() -> f32 {
    1100.0
}

fn rocks() -> f32 {
    26.0
}

impl Default for ForestDesc {
    fn default() -> Self {
        Self {
            seed: 7,
            per_100m: 45.0,
            clearance: 1.5,
            depth: 55.0,
            rocks_per_100m: rocks(),
            plants_per_100m: plants(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TreeDesc {
    /// Lage in Metern (X, Z). Die Höhe kommt vom Gelände oder Trail.
    pub pos: [f32; 2],
    pub height: f32,
}

impl TrailDesc {
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("Trail-Datei nicht lesbar: {e}"))
    }

    /// Trailteil an der Stelle `s`.
    pub fn section(&self, s: f32) -> Option<&SectionDesc> {
        let next = self.sections.partition_point(|p| p.s <= s);
        self.sections.get(next.checked_sub(1)?)
    }

    /// Prüft die Angaben für sich, ohne Geometrie. Liefert alle gefundenen Fehler.
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.id.is_empty() {
            errors.push("id fehlt".into());
        }
        if self.points.len() < 4 {
            errors.push("Der Trail braucht mindestens 4 Punkte".into());
        }
        for (i, p) in self.points.iter().enumerate() {
            if !p.pos.iter().all(|v| v.is_finite()) || !p.bank_deg.is_finite() {
                errors.push(format!("Punkt {i}: ungültige Zahl"));
            }
            if !WIDTH_RANGE.contains(&p.width) {
                errors.push(format!(
                    "Punkt {i}: Breite {:.1} m, erlaubt sind 1,5 bis 8 m",
                    p.width
                ));
            }
            if p.bank_deg.abs() > 45.0 {
                errors.push(format!("Punkt {i}: Querneigung über 45°"));
            }
        }
        for (i, pair) in self.points.windows(2).enumerate() {
            let (dx, dz) = (
                pair[1].pos[0] - pair[0].pos[0],
                pair[1].pos[2] - pair[0].pos[2],
            );
            if dx.hypot(dz) < 0.2 {
                errors.push(format!("Punkte {i} und {} liegen aufeinander", i + 1));
            }
        }
        let t = &self.terrain;
        if !(0.5..=8.0).contains(&t.cell)
            || t.max_height.partial_cmp(&t.min_height) != Some(std::cmp::Ordering::Greater)
        {
            errors.push("Gelände: Zellgröße oder Höhenbereich unzulässig".into());
        }
        for f in &self.features {
            if let Some(problem) = f.shape.problem() {
                errors.push(format!("{}: {problem}", f.name));
            }
        }
        let f = &self.forest;
        if !(0.0..=200.0).contains(&f.per_100m)
            || !(0.0..=50.0).contains(&f.clearance)
            || !(1.0..=200.0).contains(&f.depth)
            || !(0.0..=200.0).contains(&f.rocks_per_100m)
            || !(0.0..=3000.0).contains(&f.plants_per_100m)
        {
            errors.push("Wald: Werte unzulässig".into());
        }
        if self.sections.first().is_some_and(|s| s.s != 0.0)
            || self.sections.windows(2).any(|p| p[1].s - p[0].s < 50.0)
        {
            errors
                .push("Trailteile: Der erste beginnt bei 0, jeder ist mindestens 50 m lang".into());
        }
        for s in &self.sections {
            if [s.trees, s.plants, s.meadow]
                .iter()
                .any(|v| !(0.0..=1.0).contains(v))
            {
                errors.push(format!(
                    "{}: Anteile müssen zwischen 0 und 1 liegen",
                    s.name
                ));
            }
        }
        if self.trees.iter().any(|t| !(2.0..=30.0).contains(&t.height)) {
            errors.push("Einzelbaum: Höhe muss zwischen 2 und 30 m liegen".into());
        }
        errors
    }
}
