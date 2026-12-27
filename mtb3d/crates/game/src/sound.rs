//! Fahrgeräusche, einzelne Töne und Musik. Wind, Rollen und Countdown erzeugt das Spiel selbst,
//! Landung, Sturz, Jubel und Wald sind Dateien.
//!
//! Der Browser spielt Rauschen in Schleife und filtert es. Hier werden je Bild nur Lautstärken
//! und Filter nachgeführt. Das Abspielen läuft in einem eigenen Thread des Browsers und knackt
//! deshalb auch bei Rucklern im Bild nicht.
//!
//! Jeder Trail hat ein eigenes Stück, `content/music/<trail>.mp3`, das Titelbild `title.mp3`. Ein
//! Stück lädt erst, wenn das Spiel bereit und es an der Reihe ist. Die Töne in `content/sounds/`
//! laden einmal, sobald das Spiel bereit ist.

use bevy::prelude::*;
use sim::{BikeState, CrashReason};

use crate::menu::Screen;
use crate::scene::LoadInfo;
use crate::sim_bridge::{self, BikeView, RaceCount, SimState};
use crate::tracks::{Playlist, TrackFile};

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SoundSettings::default())
            .add_systems(Startup, engine::listen)
            .add_systems(
                Update,
                (
                    mute,
                    update,
                    countdown,
                    bumps,
                    cheer,
                    load_sounds,
                    play_music,
                )
                    .chain()
                    .after(sim_bridge::interpolate),
            );
    }
}

/// Lautstärken, 1 = normal. Im Dev-Build im Panel (F2) einstellbar.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct SoundSettings {
    pub master: f32,
    pub wind: f32,
    pub roll: f32,
    /// Countdown, Landung, Sturz und Jubel.
    pub effects: f32,
    pub forest: f32,
    pub music: f32,
    pub muted: bool,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            master: 1.0,
            wind: 1.0,
            roll: 1.0,
            effects: 1.0,
            forest: 1.0,
            music: 1.0,
            muted: false,
        }
    }
}

/// Tempo in m/s, bei dem Wind und Rollen ihre normale Lautstärke haben (rund 50 km/h).
const REFERENCE_SPEED: f32 = 14.0;

/// Von Marco am 26.12.2026 im Panel eingestellt: Musik im Vordergrund, dann das Rollen, Wind nur
/// als Hauch. Neue Sounds richten sich nach dieser Lautstärke.
const MASTER_LEVEL: f32 = 0.25;
const WIND_LEVEL: f32 = 0.045;
const RUMBLE_LEVEL: f32 = 0.99;
const GRAVEL_LEVEL: f32 = 0.66;
/// So laut wie die Musik, damit der Start auch über sie hinweg zu hören ist.
const COUNTDOWN_LEVEL: f32 = 0.6;
const CRASH_LEVEL: f32 = 1.4;
/// Aufpralltempo in m/s: Leisere Landungen bleiben stumm, ab `MEDIUM` und `HARD` klingt es
/// kräftiger. Auf den Trails liegen die meisten unter 2,5, nur die großen Sprünge über 4,5.
const LANDING_FROM: f32 = 0.5;
const LANDING_MEDIUM: f32 = 2.5;
const LANDING_HARD: f32 = 4.5;
/// Jubel beim Heranfahren und ab der Ziellinie.
const CHEER_LEVEL: [f32; 2] = [0.7, 1.4];
/// So weit vor der Ziellinie fängt er an, in Metern.
const CHEER_FROM: f32 = 40.0;
/// Leise hinter der Musik, zu hören vor allem im Stand.
const FOREST_LEVEL: f32 = 1.5;
/// Die Stücke sind auf −16 LUFS gebracht.
const MUSIC_LEVEL: f32 = 1.6;
/// Stücke in `content/music/` beim Bauen, siehe `build.rs`. Im öffentlichen Repo fehlen sie.
const PIECES: &str = env!("MTB3D_MUSIC");
/// Dasselbe für `content/sounds/`.
const SOUNDS: &str = env!("MTB3D_SOUNDS");
/// In der Pause läuft die Musik leise weiter.
const PAUSE_MUSIC: f32 = 0.35;

/// Einzelne Töne. Die ersten beiden erzeugt das Spiel, die übrigen sind Dateien.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sound {
    Beat,
    Go,
    LandingSoft,
    LandingMedium,
    LandingHard,
    CrashTumble,
    CrashSlide,
    CheerNear,
    CheerFinish,
    /// Läuft als Schleife, sobald er geladen ist.
    Forest,
}

/// Dateien unter `content/sounds/`, erzeugt mit `tools/sounds/bake_sounds.py`.
const FILES: [(Sound, &str); 8] = [
    (Sound::LandingSoft, "landing_soft"),
    (Sound::LandingMedium, "landing_medium"),
    (Sound::LandingHard, "landing_hard"),
    (Sound::CrashTumble, "crash_tumble"),
    (Sound::CrashSlide, "crash_slide"),
    (Sound::CheerNear, "cheer_near"),
    (Sound::CheerFinish, "cheer_finish"),
    (Sound::Forest, "forest"),
];

/// Zielwerte für den Klang eines Augenblicks. Frequenzen in Hertz.
#[derive(Clone, Copy, Debug, Default)]
struct Mix {
    master: f32,
    wind: f32,
    wind_hz: f32,
    /// Dumpfes Grollen des Reifens.
    rumble: f32,
    rumble_hz: f32,
    /// Einzelne Steinchen: Lautstärke, Klangfarbe und wie schnell sie aufeinander folgen.
    gravel: f32,
    gravel_hz: f32,
    gravel_rate: f32,
    /// Blendet den Jubel aus, sobald das Bike nicht mehr im Ziel ist.
    crowd: f32,
    forest: f32,
    music: f32,
}

fn mix(state: &BikeState, off_trail: f32, time: f32, set: &SoundSettings) -> Mix {
    let v = state.speed.abs() / REFERENCE_SPEED;
    let crashed = state.crash.is_some();

    // Wind wächst schneller als das Tempo. Langsame Böen halten ihn lebendig. In der Luft tritt
    // er hervor, weil das Rollen fehlt.
    let gust = 1.0 + 0.18 * (time * 1.3).sin() * (time * 0.47 + 1.0).sin();
    let air = if state.grounded { 1.0 } else { 1.4 };
    let wind = v.powf(1.6).min(2.2) * gust * air * if crashed { 0.3 } else { 1.0 };

    // Je tiefer die Federung gerade steht, desto mehr Druck auf dem Reifen.
    let load = 0.7 + 6.0 * (state.compression[0] + state.compression[1]) * 0.5;
    let rolling = if state.grounded && !crashed {
        v.min(1.6).powf(0.8) * load.min(1.8)
    } else {
        0.0
    };
    // Rutschen reißt zusätzlich Steine los.
    let slide = if rolling > 0.0 {
        (state.slide.abs() / 4.0).min(1.0)
    } else {
        0.0
    };
    Mix {
        master: if set.muted {
            0.0
        } else {
            MASTER_LEVEL * set.master
        },
        wind: WIND_LEVEL * wind * set.wind,
        wind_hz: 260.0 + 420.0 * v.min(2.0),
        rumble: RUMBLE_LEVEL * rolling * (1.0 + 0.3 * off_trail) * set.roll,
        rumble_hz: 110.0 + 130.0 * v.min(1.6),
        // Neben dem Trail ist der Boden weich: weniger Steine, dumpfer.
        gravel: GRAVEL_LEVEL * (rolling * (1.0 - 0.6 * off_trail) + slide) * set.roll,
        gravel_hz: (1500.0 + 900.0 * v.min(1.6)) * (1.0 - 0.4 * off_trail),
        gravel_rate: 0.45 + 0.6 * v.min(1.8),
        crowd: 0.0,
        forest: FOREST_LEVEL * set.forest,
        music: MUSIC_LEVEL * set.music,
    }
}

/// Taste M schaltet den Ton aus und wieder an.
fn mute(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<SoundSettings>) {
    if keys.just_pressed(KeyCode::KeyM) {
        settings.muted = !settings.muted;
    }
}

fn update(
    time: Res<Time<Real>>,
    view: Res<BikeView>,
    sim: Res<SimState>,
    settings: Res<SoundSettings>,
    screen: Res<Screen>,
) {
    let (_, across) = sim.0.progress();
    let off_trail = ((across.abs() - 1.8) / 1.2).clamp(0.0, 1.0);
    // Hinter dem Titelbild und in der Pause steht das Bike, egal wie schnell es war.
    let state = match *screen {
        Screen::Title | Screen::Paused => BikeState::default(),
        Screen::Riding | Screen::Result => view.state,
    };
    let mut mix = mix(&state, off_trail, time.elapsed_secs(), &settings);
    if *screen != Screen::Title && cheering(&sim) > 0 {
        mix.crowd = 1.0;
    }
    match *screen {
        Screen::Title => mix.forest = 0.0,
        Screen::Paused => mix.music *= PAUSE_MUSIC,
        Screen::Riding | Screen::Result => {}
    }
    engine::apply(&mix);
}

/// Ein Ton zu jeder Zahl des Countdowns, zum Start ein hoher, langer.
fn countdown(
    sim: Res<SimState>,
    races: Res<RaceCount>,
    screen: Res<Screen>,
    settings: Res<SoundSettings>,
    mut last: Local<(u32, Option<u32>)>,
) {
    let Some(race) = sim.0.race().filter(|_| *screen == Screen::Riding) else {
        return;
    };
    let now = (races.0, race.countdown());
    if now == *last {
        return;
    }
    let sound = match now.1 {
        Some(_) => Some(Sound::Beat),
        // Nur am Ende eines gehörten Countdowns, nicht mitten in einer Fahrt.
        None => (last.0 == now.0).then_some(Sound::Go),
    };
    *last = now;
    if let Some(sound) = sound {
        engine::play(sound, COUNTDOWN_LEVEL * settings.effects, 1.0);
    }
}

/// Landung und Sturz, je nach Wucht.
fn bumps(
    view: Res<BikeView>,
    settings: Res<SoundSettings>,
    mut landings: Local<u32>,
    mut crashed: Local<bool>,
) {
    let state = &view.state;
    let landed = state.landings > *landings;
    let fell = state.crash.filter(|_| !*crashed);
    *landings = state.landings;
    *crashed = state.crash.is_some();
    if let Some(reason) = fell {
        let force = (state.crash_impact / 6.0).clamp(0.7, 1.0);
        engine::play(
            crash_sound(reason),
            CRASH_LEVEL * force * settings.effects,
            1.0,
        );
    } else if landed && let Some((sound, level)) = landing(state.last_landing_speed) {
        // Etwas höher oder tiefer, damit nicht jede Landung gleich klingt.
        let pitch = [1.0, 0.93, 1.05, 0.97][state.landings as usize % 4];
        engine::play(sound, level * settings.effects, pitch);
    }
}

/// Ton und Lautstärke einer Landung nach dem Aufpralltempo in m/s.
fn landing(hit: f32) -> Option<(Sound, f32)> {
    let sound = match hit {
        h if h >= LANDING_HARD => Sound::LandingHard,
        h if h >= LANDING_MEDIUM => Sound::LandingMedium,
        h if h >= LANDING_FROM => Sound::LandingSoft,
        _ => return None,
    };
    Some((sound, (0.35 + 0.13 * hit).min(1.2)))
}

/// Wer kopfüber oder gegen etwas fliegt, überschlägt sich, wer seitlich umfällt, rutscht.
fn crash_sound(reason: CrashReason) -> Sound {
    match reason {
        CrashReason::HardLanding | CrashReason::PitchLanding | CrashReason::Impact => {
            Sound::CrashTumble
        }
        CrashReason::LeanLanding
        | CrashReason::SidewaysLanding
        | CrashReason::Tipped
        | CrashReason::LeftTrail => Sound::CrashSlide,
    }
}

/// 1 kurz vor dem Ziel, 2 dahinter, sonst 0.
fn cheering(sim: &SimState) -> usize {
    let course = sim.0.course();
    let close = course.finish.is_some() && sim.0.progress().0 > course.goal() - CHEER_FROM;
    match sim.0.finished() {
        Some(_) => 2,
        None => usize::from(close),
    }
}

/// Die Zuschauer jubeln, wenn das Bike auf das Ziel zufährt, und noch einmal an der Ziellinie.
fn cheer(sim: Res<SimState>, settings: Res<SoundSettings>, mut last: Local<usize>) {
    let stage = cheering(&sim);
    if stage > *last {
        let sound = [Sound::CheerNear, Sound::CheerFinish][stage - 1];
        engine::play(sound, CHEER_LEVEL[stage - 1] * settings.effects, 1.0);
    }
    *last = stage;
}

/// Töne, die noch laden.
type Waiting = Vec<(Sound, Handle<TrackFile>)>;

/// Holt die Töne einmal und übergibt sie an den Browser, sobald er Ton freigibt.
fn load_sounds(
    load: Res<LoadInfo>,
    server: Res<AssetServer>,
    files: Res<Assets<TrackFile>>,
    mut waiting: Local<Option<Waiting>>,
) {
    if load.ready_ms.is_none() {
        return;
    }
    let waiting = waiting.get_or_insert_with(|| {
        FILES
            .iter()
            .filter(|(_, name)| SOUNDS.split(',').any(|there| there == *name))
            .map(|(sound, name)| (*sound, server.load(format!("sounds/{name}.mp3"))))
            .collect()
    });
    if engine::is_awake() {
        waiting.retain(|(sound, handle)| {
            let Some(file) = files.get(handle) else {
                return true;
            };
            engine::add_sound(*sound, &file.0);
            false
        });
    }
}

/// Holt das Stück des laufenden Trails oder des Titelbilds und übergibt es an den Browser.
fn play_music(
    load: Res<LoadInfo>,
    server: Res<AssetServer>,
    files: Res<Assets<TrackFile>>,
    list: Res<Playlist>,
    screen: Res<Screen>,
    mut playing: Local<Option<&'static str>>,
    mut waiting: Local<Option<Handle<TrackFile>>>,
) {
    if load.ready_ms.is_none() {
        return;
    }
    let track = if *screen == Screen::Title {
        Some("title")
    } else {
        list.music()
    };
    let track = track.filter(|id| PIECES.split(',').any(|piece| piece == *id));
    if *playing != track {
        *playing = track;
        engine::stop_music();
        *waiting = track.map(|id| server.load(format!("music/{id}.mp3")));
    }
    // Vor der ersten Eingabe gibt es noch keinen Ton, dann wartet das Stück.
    if engine::is_awake()
        && let Some(file) = waiting.as_ref().and_then(|handle| files.get(handle))
    {
        engine::start_music(&file.0);
        // Die Rohdaten werden nicht mehr gebraucht.
        *waiting = None;
    }
}

#[cfg(target_arch = "wasm32")]
mod engine {
    use std::cell::RefCell;

    use bevy::prelude::warn;
    use wasm_bindgen::prelude::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::{JsFuture, spawn_local};
    use web_sys::{
        AudioBuffer, AudioBufferSourceNode, AudioContext, AudioParam, AudioScheduledSourceNode,
        BiquadFilterNode, BiquadFilterType, GainNode,
    };

    use super::{Mix, Sound};

    /// So schnell folgt der Klang den Zielwerten, in Sekunden: Abheben hört man sofort.
    const FAST: f64 = 0.025;
    const SLOW: f64 = 0.12;
    /// Ein- und Ausblenden der Musik.
    const MUSIC_FADE: f64 = 0.6;
    /// Überblendung am Anfang und Reserve am Ende jeder Schleife, siehe `tools/music/bake_music.py`
    /// und `tools/sounds/bake_sounds.py`.
    const LOOP_START: f64 = 2.0;
    const LOOP_TAIL: f64 = 0.5;

    struct Voice {
        source: AudioBufferSourceNode,
        filter: BiquadFilterNode,
        gain: GainNode,
    }

    struct Engine {
        context: AudioContext,
        master: GainNode,
        wind: Voice,
        rumble: Voice,
        gravel: Voice,
        /// Einzelne Töne in der Reihenfolge von `Sound`, `None`: nicht geladen.
        sounds: [Option<AudioBuffer>; Sound::Forest as usize],
        crowd: GainNode,
        forest: GainNode,
        /// Lautstärke aller Stücke.
        music: GainNode,
        /// Das laufende Stück mit seiner eigenen Blende.
        song: Option<(AudioBufferSourceNode, GainNode)>,
        /// Zählt Trailwechsel, damit ein spät fertiges Stück nicht zum falschen Trail läuft.
        request: u32,
    }

    thread_local! {
        static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
    }

    /// Browser geben Ton erst nach einer Eingabe frei. Deshalb entsteht alles beim ersten
    /// Tastendruck oder Klick. Kam der vor dem Spielstart, meldet ihn die Seite mit `mtb3d-wake`
    /// nach. In einem verdeckten Tab ruht der Ton, denn dort steht das Spiel.
    pub fn listen() {
        let Some(window) = web_sys::window() else {
            return;
        };
        let wake = Closure::<dyn Fn()>::new(wake);
        for event in ["keydown", "pointerdown", "mtb3d-wake"] {
            // `true`: vor dem Spiel, das Tastendrücke sonst für sich behält.
            let _ = window.add_event_listener_with_callback_and_bool(
                event,
                wake.as_ref().unchecked_ref(),
                true,
            );
        }
        wake.forget();
        if let Some(document) = window.document() {
            let visibility = Closure::<dyn Fn()>::new(follow_visibility);
            let _ = document.add_event_listener_with_callback(
                "visibilitychange",
                visibility.as_ref().unchecked_ref(),
            );
            visibility.forget();
        }
    }

    fn wake() {
        ENGINE.with_borrow_mut(|slot| {
            if slot.is_none() {
                match Engine::new() {
                    Ok(engine) => *slot = Some(engine),
                    Err(error) => warn!("Kein Ton: {error:?}"),
                }
            }
            if let Some(engine) = slot {
                let _ = engine.context.resume();
            }
        });
    }

    fn follow_visibility() {
        let hidden = web_sys::window()
            .and_then(|w| w.document())
            .is_some_and(|d| d.hidden());
        ENGINE.with_borrow(|slot| {
            if let Some(engine) = slot {
                let _ = if hidden {
                    engine.context.suspend()
                } else {
                    engine.context.resume()
                };
            }
        });
    }

    pub fn apply(mix: &Mix) {
        ENGINE.with_borrow(|slot| {
            if let Some(engine) = slot {
                engine.apply(mix);
            }
        });
    }

    /// Spielt einen Ton einmal ab. `pitch` 1 = wie aufgenommen. Fehlt er, bleibt es still.
    pub fn play(sound: Sound, level: f32, pitch: f32) {
        ENGINE.with_borrow(|slot| {
            if let Some(engine) = slot
                && let Some(Some(buffer)) = engine.sounds.get(sound as usize)
                && let Err(error) = engine.play(buffer, engine.output(sound), level, pitch)
            {
                warn!("Kein Ton {sound:?}: {error:?}");
            }
        });
    }

    pub fn is_awake() -> bool {
        ENGINE.with_borrow(Option::is_some)
    }

    pub fn stop_music() {
        ENGINE.with_borrow_mut(|slot| {
            if let Some(engine) = slot {
                engine.stop_music();
            }
        });
    }

    pub fn start_music(bytes: &[u8]) {
        let Some(request) = ENGINE.with_borrow(|slot| slot.as_ref().map(|e| e.request)) else {
            return;
        };
        decode(bytes, move |engine, buffer| {
            if engine.request == request {
                engine.start_music(&buffer)?;
            }
            Ok(())
        });
    }

    pub fn add_sound(sound: Sound, bytes: &[u8]) {
        decode(bytes, move |engine, buffer| {
            if let Some(slot) = engine.sounds.get_mut(sound as usize) {
                *slot = Some(buffer);
                return Ok(());
            }
            engine.start_loop(&buffer, &engine.forest).map(drop)
        });
    }

    /// Der Browser entpackt die Datei nebenher, ohne das Bild anzuhalten.
    fn decode(
        bytes: &[u8],
        then: impl FnOnce(&mut Engine, AudioBuffer) -> Result<(), JsValue> + 'static,
    ) {
        let data = js_sys::Uint8Array::from(bytes).buffer();
        let Some(decoding) = ENGINE.with_borrow(|slot| {
            let engine = slot.as_ref()?;
            Some(engine.context.decode_audio_data(&data))
        }) else {
            return;
        };
        spawn_local(async move {
            let decoded = async { JsFuture::from(decoding?).await?.dyn_into::<AudioBuffer>() };
            let result = decoded.await.and_then(|buffer| {
                ENGINE.with_borrow_mut(|slot| match slot {
                    Some(engine) => then(engine, buffer),
                    None => Ok(()),
                })
            });
            if let Err(error) = result {
                warn!("Ton nicht lesbar: {error:?}");
            }
        });
    }

    impl Engine {
        fn new() -> Result<Self, JsValue> {
            let context = AudioContext::new()?;
            let master = context.create_gain()?;
            master.gain().set_value(0.0);
            master.connect_with_audio_node(&context.destination())?;

            let noise = buffer(&context, 4.0, white)?;
            let stones = buffer(&context, 3.0, crackle)?;
            let voice = |buffer: &AudioBuffer, kind, q| -> Result<Voice, JsValue> {
                let source = context.create_buffer_source()?;
                source.set_buffer(Some(buffer));
                source.set_loop(true);
                let filter = context.create_biquad_filter()?;
                filter.set_type(kind);
                filter.q().set_value(q);
                let gain = context.create_gain()?;
                gain.gain().set_value(0.0);
                source.connect_with_audio_node(&filter)?;
                filter.connect_with_audio_node(&gain)?;
                gain.connect_with_audio_node(&master)?;
                source.start()?;
                Ok(Voice {
                    source,
                    filter,
                    gain,
                })
            };
            let wind = voice(&noise, BiquadFilterType::Bandpass, 0.5)?;
            let rumble = voice(&noise, BiquadFilterType::Lowpass, 0.7)?;
            // Langsamer abgespielt, damit Wind und Grollen nicht im Gleichtakt rauschen.
            rumble.source.playback_rate().set_value(0.73);
            let gravel = voice(&stones, BiquadFilterType::Bandpass, 0.6)?;
            let mut sounds = [const { None }; Sound::Forest as usize];
            sounds[Sound::Beat as usize] =
                Some(buffer(&context, 0.22, |s, rate, _| tone(s, rate, 660.0))?);
            sounds[Sound::Go as usize] =
                Some(buffer(&context, 0.75, |s, rate, _| tone(s, rate, 1320.0))?);
            let silent = || -> Result<GainNode, JsValue> {
                let gain = context.create_gain()?;
                gain.gain().set_value(0.0);
                gain.connect_with_audio_node(&master)?;
                Ok(gain)
            };
            let crowd = silent()?;
            let forest = silent()?;
            let music = silent()?;
            Ok(Self {
                context,
                master,
                wind,
                rumble,
                gravel,
                sounds,
                crowd,
                forest,
                music,
                song: None,
                request: 0,
            })
        }

        fn output(&self, sound: Sound) -> &GainNode {
            match sound {
                Sound::CheerNear | Sound::CheerFinish => &self.crowd,
                _ => &self.master,
            }
        }

        /// Spielt einen Klang einmal ab, der Browser räumt danach selbst auf.
        fn play(
            &self,
            buffer: &AudioBuffer,
            target: &GainNode,
            level: f32,
            pitch: f32,
        ) -> Result<(), JsValue> {
            let source = self.context.create_buffer_source()?;
            source.set_buffer(Some(buffer));
            source.playback_rate().set_value(pitch);
            let gain = self.context.create_gain()?;
            gain.gain().set_value(level);
            source.connect_with_audio_node(&gain)?;
            gain.connect_with_audio_node(target)?;
            source.start()
        }

        fn stop_music(&mut self) {
            self.request += 1;
            if let Some((source, gain)) = self.song.take() {
                let now = self.context.current_time();
                let _ = gain.gain().set_target_at_time(0.0, now, MUSIC_FADE / 3.0);
                let source: &AudioScheduledSourceNode = &source;
                let _ = source.stop_with_when(now + MUSIC_FADE * 2.0);
            }
        }

        fn start_music(&mut self, buffer: &AudioBuffer) -> Result<(), JsValue> {
            self.song = Some(self.start_loop(buffer, &self.music)?);
            Ok(())
        }

        /// Blendet eine Schleife ein.
        fn start_loop(
            &self,
            buffer: &AudioBuffer,
            target: &GainNode,
        ) -> Result<(AudioBufferSourceNode, GainNode), JsValue> {
            let source = self.context.create_buffer_source()?;
            source.set_buffer(Some(buffer));
            source.set_loop(true);
            source.set_loop_start(LOOP_START);
            source.set_loop_end(buffer.duration() - LOOP_TAIL);
            let gain = self.context.create_gain()?;
            gain.gain().set_value(0.0);
            source.connect_with_audio_node(&gain)?;
            gain.connect_with_audio_node(target)?;
            let now = self.context.current_time();
            gain.gain().set_target_at_time(1.0, now, MUSIC_FADE / 3.0)?;
            source.start()?;
            Ok((source, gain))
        }

        fn apply(&self, m: &Mix) {
            let now = self.context.current_time();
            let to = |param: AudioParam, value: f32, seconds: f64| {
                let _ = param.set_target_at_time(value, now, seconds);
            };
            to(self.master.gain(), m.master, FAST);
            to(self.wind.gain.gain(), m.wind, SLOW);
            to(self.wind.filter.frequency(), m.wind_hz, SLOW);
            to(self.rumble.gain.gain(), m.rumble, FAST);
            to(self.rumble.filter.frequency(), m.rumble_hz, SLOW);
            to(self.gravel.gain.gain(), m.gravel, FAST);
            to(self.gravel.filter.frequency(), m.gravel_hz, SLOW);
            to(self.gravel.source.playback_rate(), m.gravel_rate, SLOW);
            to(self.crowd.gain(), m.crowd, SLOW);
            to(self.forest.gain(), m.forest, SLOW);
            to(self.music.gain(), m.music, SLOW);
        }
    }

    /// Stereo-Klang, links und rechts verschieden, damit er breit klingt.
    fn buffer(
        context: &AudioContext,
        seconds: f32,
        fill: impl Fn(&mut [f32], f32, u32),
    ) -> Result<AudioBuffer, JsValue> {
        let rate = context.sample_rate();
        let mut samples = vec![0.0; (seconds * rate) as usize];
        let buffer = context.create_buffer(2, samples.len() as u32, rate)?;
        for channel in 0..2 {
            fill(&mut samples, rate, 7 + channel);
            buffer.copy_to_channel(&samples, channel as i32)?;
        }
        Ok(buffer)
    }

    /// Zufallszahlen von −1 bis 1.
    fn random(seed: &mut u32) -> f32 {
        // xorshift32
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// Klarer Ton mit einem leisen Oberton, der über die Länge des Klangs verklingt.
    fn tone(samples: &mut [f32], rate: f32, hertz: f32) {
        const ATTACK: f32 = 0.004;
        let length = samples.len() as f32 / rate;
        for (i, s) in samples.iter_mut().enumerate() {
            let t = i as f32 / rate;
            let phase = std::f32::consts::TAU * hertz * t;
            let fade = (t / ATTACK).min(1.0) * (1.0 - t / length).powf(1.5);
            *s = fade * (0.8 * phase.sin() + 0.2 * (2.0 * phase).sin());
        }
    }

    fn white(samples: &mut [f32], _rate: f32, seed: u32) {
        let mut seed = seed * 7919;
        for s in samples {
            *s = random(&mut seed);
        }
    }

    /// Viele kleine Steinchen: kurze Rauschstöße, wenige laute zwischen vielen leisen.
    fn crackle(samples: &mut [f32], rate: f32, seed: u32) {
        const PER_SECOND: f32 = 260.0;
        let mut seed = seed * 104_729;
        samples.fill(0.0);
        let length = samples.len();
        for _ in 0..(length as f32 / rate * PER_SECOND) as usize {
            let start = (random(&mut seed).abs() * length as f32) as usize;
            let loud = random(&mut seed).abs().powi(3);
            let decay = rate * (0.001 + 0.003 * random(&mut seed).abs());
            for i in 0..(decay * 5.0) as usize {
                // Über das Ende hinaus geht es am Anfang weiter, so bleibt die Schleife nahtlos.
                samples[(start + i) % length] +=
                    loud * random(&mut seed) * (-(i as f32) / decay).exp();
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod engine {
    pub fn listen() {}
    pub fn apply(_: &super::Mix) {}
    pub fn play(_: super::Sound, _: f32, _: f32) {}
    pub fn add_sound(_: super::Sound, _: &[u8]) {}
    pub fn is_awake() -> bool {
        false
    }
    pub fn stop_music() {}
    pub fn start_music(_: &[u8]) {}
}
