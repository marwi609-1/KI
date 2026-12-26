//! Lädt den Trail aus `content/tracks/` und tauscht die laufende Strecke aus.

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, LoadState};
use bevy::prelude::*;
use sim::Sim;
use sim::track::course::Course;
use sim::track::{schema::TrailDesc, trail};

use crate::sim_bridge::SimState;

/// Dieser Trail startet das Spiel (`content/tracks/<id>.json` und `.png`).
const START_TRACK: &str = "abschnitt1";

pub struct TracksPlugin;

impl Plugin for TracksPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<TrackFile>()
            .register_asset_loader(TrackFileLoader)
            .insert_resource(CourseRevision(0))
            .insert_resource(Trail::default())
            .add_systems(Startup, request)
            .add_systems(
                Update,
                receive.run_if(|revision: Res<CourseRevision>| revision.0 == 0),
            );
        #[cfg(feature = "dev")]
        app.add_systems(
            Update,
            toggle_testhang.run_if(not(bevy_egui::input::egui_wants_any_keyboard_input)),
        );
    }
}

/// Zählt jeden Streckenwechsel. 0 heißt: Der Trail wird noch geladen.
#[derive(Resource)]
pub struct CourseRevision(pub u32);

/// Der zuletzt geladene Trail, solange der Testhang zu sehen ist auch im Hintergrund.
#[derive(Resource, Default)]
pub struct Trail(pub Option<Course>);

/// Rohe Bytes einer Trail-Datei. Das PNG ist kein Bild für die Grafikkarte, sondern ein Raster.
#[derive(Asset, TypePath)]
struct TrackFile(Vec<u8>);

#[derive(TypePath)]
struct TrackFileLoader;

impl AssetLoader for TrackFileLoader {
    type Asset = TrackFile;
    type Settings = ();
    type Error = std::io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        (): &(),
        _: &mut LoadContext<'_>,
    ) -> Result<TrackFile, std::io::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(TrackFile(bytes))
    }
}

#[derive(Resource)]
struct Pending([Handle<TrackFile>; 2]);

fn request(mut commands: Commands, assets: Res<AssetServer>) {
    let load = |ending: &str| assets.load(format!("tracks/{START_TRACK}.{ending}"));
    commands.insert_resource(Pending([load("json"), load("png")]));
}

/// Liest beide Dateien eines Trails und baut die Strecke. Fehler sind für Menschen geschrieben.
pub fn read(json: &[u8], png: &[u8]) -> Result<Course, Vec<String>> {
    let text = std::str::from_utf8(json).map_err(|_| vec!["JSON ist kein Text".to_string()])?;
    let desc = TrailDesc::from_json(text).map_err(|e| vec![e])?;
    trail::build(&desc, png)
}

/// Ersetzt die laufende Strecke. Eingestellte Bikewerte bleiben erhalten.
pub fn show(course: Course, sim: &mut SimState, revision: &mut CourseRevision) {
    let spec = sim.0.spec().clone();
    sim.0 = Sim::new(course, spec);
    revision.0 += 1;
}

fn receive(
    server: Res<AssetServer>,
    pending: Res<Pending>,
    files: Res<Assets<TrackFile>>,
    mut trail: ResMut<Trail>,
    mut sim: ResMut<SimState>,
    mut revision: ResMut<CourseRevision>,
) {
    if let [Some(json), Some(png)] = pending.0.each_ref().map(|h| files.get(h)) {
        match read(&json.0, &png.0) {
            Ok(course) => {
                trail.0 = Some(course.clone());
                show(course, &mut sim, &mut revision);
                return;
            }
            Err(errors) => error!("Trail {START_TRACK} abgelehnt: {}", errors.join(" | ")),
        }
    } else if !pending
        .0
        .iter()
        .any(|h| matches!(server.load_state(h), LoadState::Failed(_)))
    {
        return;
    } else {
        error!("Trail {START_TRACK} fehlt");
    }
    // Ohne Trail bleibt der eingebaute Testhang.
    revision.0 += 1;
}

/// Taste 9 wechselt zwischen Trail und Testhang.
#[cfg(feature = "dev")]
fn toggle_testhang(
    keys: Res<ButtonInput<KeyCode>>,
    trail: Res<Trail>,
    mut on_testhang: Local<bool>,
    mut seen: Local<u32>,
    mut sim: ResMut<SimState>,
    mut revision: ResMut<CourseRevision>,
) {
    // Ein neu geladener Trail ist immer sofort zu sehen.
    if revision.0 != *seen {
        *seen = revision.0;
        *on_testhang = trail.0.is_none();
    }
    if !keys.just_pressed(KeyCode::Digit9) {
        return;
    }
    let course = match &trail.0 {
        Some(course) if *on_testhang => course.clone(),
        _ => sim::track::testhang::build(),
    };
    *on_testhang = trail.0.is_some() && !*on_testhang;
    show(course, &mut sim, &mut revision);
    *seen = revision.0;
}
