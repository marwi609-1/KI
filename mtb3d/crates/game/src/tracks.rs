//! Lädt die Trails aus `content/tracks/` und tauscht die laufende Strecke aus.
//!
//! Strecke und Physikwelt eines Trails zu bauen dauert mehrere Zehntelsekunden. Das geschieht für
//! alle Trails hinter dem Ladebildschirm, die Auswahl tauscht dann nur noch fertige Welten.

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, LoadState};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use sim::track::course::Course;
use sim::track::{schema::TrailDesc, trail};
use sim::{BikeSpec, Sim};

use crate::records::{self, FNV_START, fnv};
use crate::sim_bridge::SimState;
#[cfg(feature = "dev")]
use crate::sim_bridge::{Jump, JumpTo};

/// Mitgelieferte Trails (`content/tracks/<id>.json` und `.png`). Der erste steht hinter dem
/// Titelbild. Die Auswahl mit denselben Kennungen steht in `web/index.html`.
const TRACKS: &[Bundled] = &[
    // Zum Aufwärmen das ruhigste Stück.
    Bundled::new("pumptrack", "abschnitt1"),
    Bundled::new("abschnitt1", "abschnitt1"),
    Bundled::new("flow", "flow"),
    Bundled::new("steilhang", "steilhang"),
    // Noch ohne eigenes Stück.
    Bundled::new("abfahrt", "flow"),
    Bundled::new("luftlinie", "steilhang"),
    Bundled::new("talschuss", "steilhang"),
];

/// Mitgelieferter Trail.
struct Bundled {
    id: &'static str,
    /// Musik: `content/music/<music>.mp3`.
    music: &'static str,
}

impl Bundled {
    const fn new(id: &'static str, music: &'static str) -> Self {
        Self { id, music }
    }
}

pub struct TracksPlugin;

impl Plugin for TracksPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<TrackFile>()
            .register_asset_loader(TrackFileLoader)
            .insert_resource(CourseRevision(0))
            .add_systems(Startup, request)
            .add_systems(
                Update,
                prepare.run_if(|list: Res<Playlist>| !list.is_prepared()),
            );
        #[cfg(feature = "dev")]
        app.add_systems(
            Update,
            next_track.run_if(not(bevy_egui::input::egui_wants_any_keyboard_input)),
        );
    }
}

/// Zählt jeden Streckenwechsel. 0 heißt: Der Trail wird noch geladen.
#[derive(Resource)]
pub struct CourseRevision(pub u32);

/// Rohe Bytes einer Datei: Trail oder Musik. Das PNG eines Trails ist kein Bild für die
/// Grafikkarte, sondern ein Raster.
#[derive(Asset, TypePath)]
pub struct TrackFile(pub Vec<u8>);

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

/// Alle fahrbaren Strecken: mitgelieferte Trails, Testhang, zuletzt hineingezogener Trail.
#[derive(Resource)]
pub struct Playlist {
    files: Vec<[Handle<TrackFile>; 2]>,
    /// Fertige Welten der mitgelieferten Trails. Leer für den laufenden und für fehlerhafte.
    parked: Vec<Option<Sim>>,
    /// So viele Trails sind schon gebaut, der Reihe nach.
    prepared: usize,
    /// Hash der Dateien jedes gebauten Trails, für die Bestzeiten.
    hashes: Vec<u64>,
    #[cfg(feature = "dev")]
    dropped: Option<Course>,
    current: usize,
}

impl Playlist {
    /// Musik des laufenden Trails. Testhang und hineingezogene Trails haben keine.
    pub fn music(&self) -> Option<&'static str> {
        TRACKS.get(self.current).map(|t| t.music)
    }

    /// Schlüssel für die Bestzeit des laufenden Trails. Andere Strecken zählen nicht.
    pub fn record_key(&self, spec: &BikeSpec) -> Option<String> {
        let track = TRACKS.get(self.current)?;
        Some(records::key(
            track.id,
            *self.hashes.get(self.current)?,
            spec,
        ))
    }

    /// Kennung und Schlüssel für die Bestzeit aller mitgelieferten Trails.
    pub fn record_keys(&self, spec: &BikeSpec) -> impl Iterator<Item = (&'static str, String)> {
        let tracks = TRACKS.iter().zip(&self.hashes);
        tracks.map(|(track, hash)| (track.id, records::key(track.id, *hash, spec)))
    }

    /// Alle mitgelieferten Trails sind gebaut oder als fehlerhaft gemeldet.
    pub fn is_prepared(&self) -> bool {
        self.prepared == TRACKS.len()
    }

    /// Fertig gebaute und alle mitgelieferten Trails.
    pub fn progress(&self) -> (usize, usize) {
        (self.prepared, TRACKS.len())
    }

    /// Lässt ab jetzt `next` laufen, vom Start an. Eingestellte Bikewerte bleiben erhalten, die
    /// bisherige Welt wird für später aufgehoben.
    fn switch(
        &mut self,
        index: usize,
        mut next: Sim,
        sim: &mut SimState,
        revision: &mut CourseRevision,
    ) {
        if let Err(error) = next.set_spec(sim.0.spec().clone()) {
            error!("Bikewerte nicht übernommen: {error}");
        }
        next.go_to_checkpoint(0, 0.0);
        info!("mtb3d: Strecke {}", next.course().name);
        let old = std::mem::replace(&mut sim.0, next);
        if let Some(place) = self.parked.get_mut(self.current) {
            *place = Some(old);
        }
        self.current = index;
        revision.0 += 1;
    }
}

#[cfg(feature = "dev")]
impl Playlist {
    /// Merkt sich einen hineingezogenen Trail und lässt ihn laufen.
    pub fn drop_in(&mut self, course: Course, sim: &mut SimState, revision: &mut CourseRevision) {
        self.dropped = Some(course.clone());
        let next = Sim::new(course, sim.0.spec().clone());
        self.switch(TRACKS.len() + 1, next, sim, revision);
    }
}

fn request(mut commands: Commands, assets: Res<AssetServer>) {
    let load = |id: &str, ending: &str| assets.load(format!("tracks/{id}.{ending}"));
    commands.insert_resource(Playlist {
        files: TRACKS
            .iter()
            .map(|t| [load(t.id, "json"), load(t.id, "png")])
            .collect(),
        parked: TRACKS.iter().map(|_| None).collect(),
        prepared: 0,
        hashes: Vec::new(),
        #[cfg(feature = "dev")]
        dropped: None,
        current: 0,
    });
}

/// Baut einen mitgelieferten Trail. `None`: Die Dateien sind noch nicht da.
fn bundled(
    index: usize,
    list: &Playlist,
    files: &Assets<TrackFile>,
    server: &AssetServer,
) -> Option<Result<Course, String>> {
    let handles = &list.files[index];
    if let [Some(json), Some(png)] = handles.each_ref().map(|h| files.get(h)) {
        return Some(read(&json.0, &png.0).map_err(|e| e.join(" | ")));
    }
    let failed = |h| matches!(server.load_state(h), LoadState::Failed(_));
    handles
        .iter()
        .any(failed)
        .then(|| Err("Datei fehlt".into()))
}

/// Liest beide Dateien eines Trails und baut die Strecke. Fehler sind für Menschen geschrieben.
pub fn read(json: &[u8], png: &[u8]) -> Result<Course, Vec<String>> {
    let text = std::str::from_utf8(json).map_err(|_| vec!["JSON ist kein Text".to_string()])?;
    let desc = TrailDesc::from_json(text).map_err(|e| vec![e])?;
    trail::build(&desc, png)
}

/// Baut den nächsten Trail, sobald seine Dateien da sind, höchstens einen je Bild. Der erste läuft
/// gleich, die anderen warten.
fn prepare(
    server: Res<AssetServer>,
    files: Res<Assets<TrackFile>>,
    mut list: ResMut<Playlist>,
    mut sim: ResMut<SimState>,
    mut revision: ResMut<CourseRevision>,
) {
    let index = list.prepared;
    let Some(result) = bundled(index, &list, &files, &server) else {
        return;
    };
    list.prepared += 1;
    let content = list.files[index].iter().filter_map(|h| files.get(h));
    let hash = content.fold(FNV_START, |hash, file| fnv(hash, &file.0));
    list.hashes.push(hash);
    match result {
        Ok(course) => {
            let next = Sim::new(course, sim.0.spec().clone());
            if index == 0 {
                sim.0 = next;
            } else {
                list.parked[index] = Some(next);
            }
        }
        Err(error) => error!("Trail {} nicht fahrbar: {error}", TRACKS[index].id),
    }
    if index == 0 {
        // Bei einem Fehler bleibt der eingebaute Testhang.
        revision.0 += 1;
    }
}

/// Alles, was ein Wechsel der Strecke braucht.
#[derive(SystemParam)]
pub struct TrackSwitch<'w> {
    list: ResMut<'w, Playlist>,
    sim: ResMut<'w, SimState>,
    revision: ResMut<'w, CourseRevision>,
}

impl TrackSwitch<'_> {
    /// Wechselt zum Trail mit dieser Kennung. Ist er nicht fahrbar, bleibt der laufende.
    pub fn ride(&mut self, id: &str) {
        let Some(index) = TRACKS.iter().position(|t| t.id == id) else {
            error!("Unbekannter Trail {id}");
            return;
        };
        if index != self.list.current && !self.open_bundled(index) {
            error!("Trail {id} ist nicht fahrbar");
        }
    }

    /// `false`: Der Trail ist fehlerhaft.
    fn open_bundled(&mut self, index: usize) -> bool {
        let Some(next) = self.list.parked[index].take() else {
            return false;
        };
        self.list
            .switch(index, next, &mut self.sim, &mut self.revision);
        true
    }
}

/// Taste 9 schaltet zur nächsten Strecke, auch zum Testhang und zum hineingezogenen Trail.
#[cfg(feature = "dev")]
fn next_track(keys: Res<ButtonInput<KeyCode>>, mut tracks: TrackSwitch, mut jump: ResMut<JumpTo>) {
    if !tracks.list.is_prepared() || !keys.just_pressed(KeyCode::Digit9) {
        return;
    }
    jump.0 = Some(Jump::Race);
    let count = TRACKS.len() + 1 + usize::from(tracks.list.dropped.is_some());
    let mut next = (tracks.list.current + 1) % count;
    // Fehlerhafte Trails überspringen.
    while next < TRACKS.len() {
        if tracks.open_bundled(next) {
            return;
        }
        next += 1;
    }
    let course = if next == TRACKS.len() {
        Some(sim::track::testhang::build())
    } else {
        tracks.list.dropped.clone()
    };
    if let Some(course) = course {
        let sim = Sim::new(course, tracks.sim.0.spec().clone());
        let TrackSwitch {
            list,
            sim: running,
            revision,
        } = &mut tracks;
        list.switch(next, sim, running, revision);
    }
}
