//! Bestzeiten: vergleichen und im Browser ablegen (`localStorage`).
//!
//! Der Schlüssel enthält einen Hash von Strecke und Bike. Ändert sich eins davon, gilt eine neue
//! Bestzeit. Gibt der Browser keinen Speicher frei, gelten die Zeiten bis zum Schließen der Seite.

use std::collections::HashMap;

use bevy::prelude::*;
use sim::BikeSpec;
use sim::track::course::Course;

use crate::sim_bridge::{RaceCount, SimState};
use crate::tracks::Playlist;

pub struct RecordsPlugin;

impl Plugin for RecordsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Records::default())
            .insert_resource(Outcome::default())
            .add_systems(
                Update,
                (begin.run_if(resource_changed::<RaceCount>), finish).chain(),
            );
    }
}

/// Bestzeit der laufenden Strecke mit allen Zwischenzeiten in Sekunden.
#[derive(Resource, Default)]
pub struct Records {
    /// Stand beim Start der Fahrt. Bleibt bis zum nächsten Start, damit der Vergleich stimmt.
    pub best: Option<Vec<f32>>,
    /// Schlüssel der laufenden Fahrt. `None`: Die Strecke wird nicht gewertet.
    key: Option<String>,
    /// Ersatz, falls der Browser nichts speichert.
    session: HashMap<String, Vec<f32>>,
}

/// Ergebnis der letzten Fahrt.
#[derive(Resource, Default)]
pub struct Outcome {
    splits: Vec<f32>,
    previous: Option<Vec<f32>>,
    saved: bool,
}

impl Records {
    pub fn load(&self, key: &str) -> Option<Vec<f32>> {
        storage::read(key)
            .and_then(|text| parse(&text))
            .or_else(|| self.session.get(key).cloned())
    }
}

/// Schlüssel einer Strecke mit diesem Bike. `content` ist der Hash der Streckendateien.
pub fn key(track: &str, content: u64, spec: &BikeSpec) -> String {
    let hash = fnv(content, spec.to_json().as_bytes());
    format!("mtb3d.best.{track}.{hash:016x}")
}

/// Anfangswert für [`fnv`].
pub const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a: kurz und auf jedem Rechner gleich. Es geht nur um „hat sich etwas geändert“.
pub fn fnv(start: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(start, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Aufsteigende Sekunden, mit Komma getrennt. Alles andere gilt als „keine Bestzeit“.
fn parse(text: &str) -> Option<Vec<f32>> {
    let times: Vec<f32> = text
        .split(',')
        .map(|t| t.parse().ok().filter(|t: &f32| t.is_finite() && *t > 0.0))
        .collect::<Option<_>>()?;
    times.is_sorted().then_some(times)
}

/// Uhrzeit wie auf der Stoppuhr: 4:33,21.
pub fn clock(seconds: f32) -> String {
    let hundredths = (f64::from(seconds) * 100.0).round() as u32;
    format!(
        "{}:{:02},{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

/// Abstand zur Bestzeit mit Vorzeichen: −1,20.
pub fn gap(seconds: f32) -> String {
    let hundredths = (f64::from(seconds) * 100.0).round() as i32;
    let sign = match hundredths {
        ..0 => "−",
        0 => "±",
        _ => "+",
    };
    let value = hundredths.unsigned_abs();
    format!("{sign}{},{:02}", value / 100, value % 100)
}

fn begin(mut records: ResMut<Records>, list: Option<Res<Playlist>>, sim: Res<SimState>) {
    records.key = list.and_then(|list| list.record_key(sim.0.spec()));
    records.best = records.key.as_ref().and_then(|key| records.load(key));
}

/// Wertet die Fahrt aus, sobald das Bike im Ziel ist. Nicht erst mit der Tabelle, sonst ginge die
/// Zeit verloren, wenn jemand die Seite gleich schließt.
fn finish(
    list: Option<Res<Playlist>>,
    sim: Res<SimState>,
    count: Res<RaceCount>,
    mut records: ResMut<Records>,
    mut outcome: ResMut<Outcome>,
    mut done: Local<Option<u32>>,
) {
    if sim.0.finished().is_none() {
        return;
    }
    let Some(race) = sim.0.race().filter(|race| race.is_finished()) else {
        // Unterwegs versetzt: keine Wertung.
        outcome.splits.clear();
        return;
    };
    if *done == Some(count.0) {
        return;
    }
    *done = Some(count.0);
    // Wer unterwegs die Bikewerte ändert, fährt außer Wertung.
    let key = list.and_then(|list| list.record_key(sim.0.spec()));
    let key = key.filter(|key| Some(key) == records.key.as_ref());
    let splits = race.splits().to_vec();
    let previous = records.best.clone();
    let is_best = previous
        .as_ref()
        .and_then(|p| p.last())
        .is_none_or(|best| race.time() < *best);
    let mut saved = true;
    if is_best && let Some(key) = &key {
        let text: Vec<String> = splits.iter().map(f32::to_string).collect();
        saved = storage::write(key, &text.join(","));
        records.session.insert(key.clone(), splits.clone());
    }
    info!("mtb3d: Zeit {}", clock(race.time()));
    *outcome = Outcome {
        splits,
        previous,
        saved: saved && key.is_some(),
    };
}

impl Outcome {
    /// Text für die Seite. Erste Zeile: Art, Gesamtzeit, Vergleich, Hinweis. Danach je Trailteil
    /// Name, Zeit und Abstand. Spalten sind mit Tabulator getrennt.
    pub fn table(&self, course: &Course) -> String {
        let Some(total) = self.splits.last() else {
            return "untimed\t\t\t".into();
        };
        let best = self.previous.as_ref().and_then(|p| p.last());
        let (kind, compare) = match best {
            None => ("first", String::new()),
            Some(best) if total < best => ("best", format!("{} s", gap(total - best))),
            Some(best) => (
                "slower",
                format!("Bestzeit {} · {} s", clock(*best), gap(total - best)),
            ),
        };
        let note = if self.saved {
            ""
        } else {
            "Diese Zeit wird nicht gespeichert."
        };
        let mut lines = vec![format!("{kind}\t{}\t{compare}\t{note}", clock(*total))];
        for (i, (part, time)) in course.sections.iter().zip(&self.splits).enumerate() {
            let before = self.previous.as_ref().and_then(|p| p.get(i));
            let gap = before.map_or(String::new(), |b| gap(time - b));
            lines.push(format!("{}\t{}\t{gap}", part.name, clock(*time)));
        }
        lines.join("\n")
    }
}

/// Der Speicher kann fehlen oder gesperrt sein (privates Fenster), dann liefert jeder Zugriff
/// einen Fehler.
#[cfg(target_arch = "wasm32")]
mod storage {
    fn open() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    pub fn read(key: &str) -> Option<String> {
        open()?.get_item(key).ok()?
    }

    pub fn write(key: &str, value: &str) -> bool {
        open().is_some_and(|s| s.set_item(key, value).is_ok())
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod storage {
    pub fn read(_: &str) -> Option<String> {
        None
    }

    pub fn write(_: &str, _: &str) -> bool {
        false
    }
}
