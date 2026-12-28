//! Traildaten: Dateiformat, Prüfung und Geometrie. Kein Bevy, kein Rapier.
//!
//! [`schema`] beschreibt die Dateien aus Blender, [`trail`] baut daraus eine [`course::Course`].
//! [`testhang`] ist die Teststrecke aus Phase 1.

pub mod course;
pub mod finish;
pub mod roots;
pub mod schema;
pub mod start;
pub mod terrain;
pub mod testhang;
pub mod trail;
