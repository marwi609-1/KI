//! Lädt den Trail aus `content/tracks/` und tauscht die laufende Strecke aus.

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext, LoadState};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use sim::Sim;
use sim::track::course::Course;
use sim::track::{schema::TrailDesc, trail};

use crate::sim_bridge::SimState;

/// Mitgelieferte Trails (`content/tracks/<id>.json` und `.png`). Der erste steht hinter dem
/// Titelbild. Die Auswahl mit denselben Kennungen steht in `web/index.html`.
const TRACKS: &[&str] = &["abschnitt1", "flow", "steilhang"];

pub struct TracksPlugin;

impl Plugin for TracksPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<TrackFile>()
            .register_asset_loader(TrackFileLoader)
            .insert_resource(CourseRevision(0))
            .add_systems(Startup, request)
            .add_systems(
                Update,
                receive.run_if(|revision: Res<CourseRevision>| revision.0 == 0),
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
    #[cfg(feature = "dev")]
    dropped: Option<Course>,
    current: usize,
}

impl Playlist {
    /// Kennung des laufenden Trails. Testhang und hineingezogene Trails haben keine.
    pub fn track_id(&self) -> Option<&'static str> {
        TRACKS.get(self.current).copied()
    }
}

#[cfg(feature = "dev")]
impl Playlist {
    /// Merkt sich einen hineingezogenen Trail, der ab jetzt läuft.
    pub fn drop_in(&mut self, course: Course) {
        self.dropped = Some(course);
        self.current = TRACKS.len() + 1;
    }
}

fn request(mut commands: Commands, assets: Res<AssetServer>) {
    let load = |id: &str, ending: &str| assets.load(format!("tracks/{id}.{ending}"));
    commands.insert_resource(Playlist {
        files: TRACKS
            .iter()
            .map(|id| [load(id, "json"), load(id, "png")])
            .collect(),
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

/// Ersetzt die laufende Strecke. Eingestellte Bikewerte bleiben erhalten.
pub fn show(course: Course, sim: &mut SimState, revision: &mut CourseRevision) {
    let spec = sim.0.spec().clone();
    sim.0 = Sim::new(course, spec);
    revision.0 += 1;
}

fn receive(
    server: Res<AssetServer>,
    list: Res<Playlist>,
    files: Res<Assets<TrackFile>>,
    mut sim: ResMut<SimState>,
    mut revision: ResMut<CourseRevision>,
) {
    match bundled(0, &list, &files, &server) {
        None => {}
        Some(Ok(course)) => show(course, &mut sim, &mut revision),
        Some(Err(error)) => {
            error!("Trail {} nicht fahrbar: {error}", TRACKS[0]);
            // Ohne Trail bleibt der eingebaute Testhang.
            revision.0 += 1;
        }
    }
}

/// Alles, was ein Wechsel der Strecke braucht.
#[derive(SystemParam)]
pub struct TrackSwitch<'w> {
    server: Res<'w, AssetServer>,
    files: Res<'w, Assets<TrackFile>>,
    list: ResMut<'w, Playlist>,
    sim: ResMut<'w, SimState>,
    revision: ResMut<'w, CourseRevision>,
}

impl TrackSwitch<'_> {
    /// Wechselt zum Trail mit dieser Kennung. `false`: Er lädt noch, später erneut aufrufen.
    pub fn ride(&mut self, id: &str) -> bool {
        let Some(index) = TRACKS.iter().position(|t| *t == id) else {
            error!("Unbekannter Trail {id}");
            return true;
        };
        index == self.list.current || self.open_bundled(index)
    }

    fn open_bundled(&mut self, index: usize) -> bool {
        match bundled(index, &self.list, &self.files, &self.server) {
            None => return false,
            Some(Ok(course)) => self.open(index, course),
            Some(Err(error)) => {
                error!("Trail {} nicht fahrbar: {error}", TRACKS[index]);
                self.list.current = index;
            }
        }
        true
    }

    fn open(&mut self, index: usize, course: Course) {
        self.list.current = index;
        info!("mtb3d: Strecke {}", course.name);
        show(course, &mut self.sim, &mut self.revision);
    }
}

/// Taste 9 schaltet zur nächsten Strecke, auch zum Testhang und zum hineingezogenen Trail.
#[cfg(feature = "dev")]
fn next_track(keys: Res<ButtonInput<KeyCode>>, mut tracks: TrackSwitch) {
    if tracks.revision.0 == 0 || !keys.just_pressed(KeyCode::Digit9) {
        return;
    }
    let count = TRACKS.len() + 1 + usize::from(tracks.list.dropped.is_some());
    let next = (tracks.list.current + 1) % count;
    if next < TRACKS.len() {
        // Noch nicht geladen: Der nächste Tastendruck versucht es wieder.
        tracks.open_bundled(next);
    } else if next == TRACKS.len() {
        tracks.open(next, sim::track::testhang::build());
    } else if let Some(course) = tracks.list.dropped.clone() {
        tracks.open(next, course);
    }
}
