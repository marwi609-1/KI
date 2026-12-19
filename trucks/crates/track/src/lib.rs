//! Streckendaten: Schema (JSON), Mittellinie als Spline, Geometrie-Erzeugung und Validierung.
//!
//! Regeln (siehe `CLAUDE.md`): kein Bevy, kein Rapier. Die Crate liefert reine Daten
//! (Vertex-Listen, Höhenraster, Quader), aus denen `sim` Collider und `game` Meshes baut.
//!
//! Koordinaten wie im ganzen Projekt: Meter, Y nach oben, Norden = −Z, Osten = +X.
//! Ebene Punkte sind `[x, z]`. Querversatz `d` ist positiv nach rechts (in Fahrtrichtung).

mod geometry;
mod schema;
mod spline;
mod validate;

pub use geometry::{
    Gate, HeightGrid, MeshKind, Solid, SolidKind, Spot, SurfaceMesh, TrackGeometry, build,
};
pub use schema::{BlockStyle, ControlPoint, Edge, Surface, TerrainDesc, TrackDesc, TrackObject};
pub use spline::{Centerline, Nearest, Sample};
pub use validate::{MAX_WIDTH, MIN_WIDTH, validate};

/// Mitgelieferte Strecken: `(id, JSON)`, nach `id` sortiert. `build.rs` bindet jede Datei
/// aus `content/tracks/` ein, die `id` ist der Dateiname.
pub const BUILTIN: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/builtin_tracks.rs"));

/// Lädt eine mitgelieferte Strecke über ihre `id`.
pub fn builtin(id: &str) -> Option<TrackDesc> {
    BUILTIN
        .iter()
        .find(|(i, _)| *i == id)
        .and_then(|(_, json)| TrackDesc::from_json(json).ok())
}
