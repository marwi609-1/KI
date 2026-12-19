//! JSON-Schema einer Strecke. Felder mit Standardwert dürfen in der Datei fehlen.

use serde::{Deserialize, Serialize};

/// Eine Strecke, wie sie in `content/tracks/<id>.json` steht.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackDesc {
    /// Stabile Kennung (Kleinbuchstaben, Ziffern, `_`, `-`), auch Dateiname.
    pub id: String,
    /// Anzeigename im Spiel.
    pub display_name: String,
    /// Rundenzahl eines Rennens.
    #[serde(default = "default_laps")]
    pub laps: u32,
    /// Kontrollpunkte der Mittellinie eines Rundkurses. Punkt 0 liegt auf der Start-Ziel-Linie,
    /// die Fahrtrichtung geht von Punkt 0 zu Punkt 1.
    pub points: Vec<ControlPoint>,
    /// Objekte, in Streckenkoordinaten platziert (siehe [`TrackObject`]).
    #[serde(default)]
    pub objects: Vec<TrackObject>,
    /// Gelände um die Strecke.
    pub terrain: TerrainDesc,
}

fn default_laps() -> u32 {
    3
}

impl TrackDesc {
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("Streckendatei ungültig: {e}"))
    }

    pub fn to_json(&self) -> String {
        // Serialisierung reiner Daten kann nicht fehlschlagen.
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

/// Kontrollpunkt der Mittellinie. Untergrund und Ränder gelten ab diesem Punkt bis zum nächsten.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ControlPoint {
    /// Lage `[x, z]` in Metern.
    pub pos: [f32; 2],
    /// Höhe der Fahrbahnmitte in Metern.
    #[serde(default)]
    pub height: f32,
    /// Fahrbahnbreite in Metern.
    pub width: f32,
    /// Querneigung in Grad. Positiv: rechte Kante tiefer (passend für Rechtskurven).
    #[serde(default)]
    pub bank_deg: f32,
    #[serde(default)]
    pub surface: Surface,
    /// Begrenzung am linken Rand.
    #[serde(default)]
    pub left: Edge,
    /// Begrenzung am rechten Rand.
    #[serde(default)]
    pub right: Edge,
}

/// Untergrund laut GDD, Abschnitt 4. `sim` ordnet jedem Untergrund Grip und Tempo zu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    #[default]
    Gravel,
    Asphalt,
    Mud,
    Grass,
}

impl Surface {
    pub const ALL: [Self; 4] = [Self::Gravel, Self::Asphalt, Self::Mud, Self::Grass];

    pub fn label(self) -> &'static str {
        match self {
            Self::Gravel => "Schotter",
            Self::Asphalt => "Beton",
            Self::Mud => "Schlamm",
            Self::Grass => "Gras",
        }
    }
}

/// Begrenzung eines Fahrbahnrands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    /// Keine Begrenzung, das Gelände schließt an.
    #[default]
    Open,
    /// Fels- bzw. Betonwand.
    Wall,
    /// Reifenstapel (niedriger).
    Tires,
}

impl Edge {
    pub const ALL: [Self; 3] = [Self::Open, Self::Wall, Self::Tires];

    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "offen",
            Self::Wall => "Wand",
            Self::Tires => "Reifen",
        }
    }
}

/// Aussehen eines einzelnen Blocks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockStyle {
    #[default]
    Rock,
    Tires,
}

/// Objekt an der Strecke. Lage in Streckenkoordinaten: `s` = Meter entlang der Mittellinie ab
/// der Start-Ziel-Linie, `offset` = Querversatz von der Mitte (positiv = rechts). So wandern
/// Objekte mit, wenn sich die Mittellinie ändert.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TrackObject {
    /// Sprungrampe, steigt in Fahrtrichtung von der Fahrbahn auf `height` an.
    Ramp {
        s: f32,
        #[serde(default)]
        offset: f32,
        length: f32,
        width: f32,
        height: f32,
    },
    /// Quader (Felsblock, Reifenstapel). `size` = `[Breite, Höhe, Länge]`, Länge in Fahrtrichtung.
    Block {
        s: f32,
        #[serde(default)]
        offset: f32,
        size: [f32; 3],
        #[serde(default)]
        yaw_deg: f32,
        #[serde(default)]
        style: BlockStyle,
    },
    /// Fläche mit anderem Untergrund auf der Fahrbahn (z. B. Schlammfeld).
    Patch {
        s: f32,
        length: f32,
        #[serde(default)]
        offset: f32,
        width: f32,
        surface: Surface,
    },
    /// Graben quer zur Strecke: Die Fahrbahn fehlt auf `length` Metern, das Gelände ist
    /// um `depth` abgesenkt. Davor gehört eine Rampe.
    Ditch { s: f32, length: f32, depth: f32 },
}

impl TrackObject {
    /// Lage entlang der Strecke.
    pub fn s(&self) -> f32 {
        match self {
            Self::Ramp { s, .. }
            | Self::Block { s, .. }
            | Self::Patch { s, .. }
            | Self::Ditch { s, .. } => *s,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Ramp { .. } => "Rampe",
            Self::Block { .. } => "Block",
            Self::Patch { .. } => "Fläche",
            Self::Ditch { .. } => "Graben",
        }
    }
}

/// Gelände um die Strecke (Höhenraster). Abstände in Metern.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainDesc {
    /// Untergrund abseits der Fahrbahn.
    #[serde(default = "default_offroad")]
    pub surface: Surface,
    /// Rasterweite des Höhenrasters.
    pub cell_size: f32,
    /// Geländerand um die Strecke herum.
    pub margin: f32,
    /// Breite des Übergangs vom Fahrbahnrand zur Geländehöhe.
    pub shoulder: f32,
    /// Glättungsradius der Geländehöhe zwischen Streckenteilen.
    pub smoothing: f32,
    /// Höhe des Kraterrands (Steinbruchwände) über dem Gelände.
    pub rim_height: f32,
    /// Abstand vom Fahrbahnrand, ab dem der Kraterrand ansteigt.
    pub rim_start: f32,
    /// Breite des Anstiegs zum Kraterrand.
    pub rim_width: f32,
}

fn default_offroad() -> Surface {
    Surface::Grass
}
