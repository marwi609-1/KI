//! Fahrgeräusche: Wind und Rollen, vom Spiel selbst erzeugt, ohne Sounddateien.
//!
//! Der Browser spielt Rauschen in Schleife und filtert es. Hier werden je Bild nur Lautstärken
//! und Filter nachgeführt. Das Abspielen läuft in einem eigenen Thread des Browsers und knackt
//! deshalb auch bei Rucklern im Bild nicht.

use bevy::prelude::*;
use sim::BikeState;

use crate::sim_bridge::{self, BikeView, SimState};

pub struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(SoundSettings::default())
            .add_systems(Startup, engine::listen)
            .add_systems(
                Update,
                (mute, update).chain().after(sim_bridge::interpolate),
            );
    }
}

/// Lautstärken, 1 = normal. Im Dev-Build im Panel (F2) einstellbar.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct SoundSettings {
    pub master: f32,
    pub wind: f32,
    pub roll: f32,
    pub muted: bool,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            master: 1.0,
            wind: 1.0,
            roll: 1.0,
            muted: false,
        }
    }
}

/// Tempo in m/s, bei dem Wind und Rollen ihre normale Lautstärke haben (rund 50 km/h).
const REFERENCE_SPEED: f32 = 14.0;

/// Von Marco am 26.12.2026 im Panel eingestellt: insgesamt leise, Rollen im Vordergrund, Wind nur
/// als Hauch. Neue Sounds richten sich nach dieser Lautstärke.
const MASTER_LEVEL: f32 = 0.1;
const WIND_LEVEL: f32 = 0.045;
const RUMBLE_LEVEL: f32 = 0.99;
const GRAVEL_LEVEL: f32 = 0.66;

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
) {
    let (_, across) = sim.0.progress();
    let off_trail = ((across.abs() - 1.8) / 1.2).clamp(0.0, 1.0);
    engine::apply(&mix(&view.state, off_trail, time.elapsed_secs(), &settings));
}

#[cfg(target_arch = "wasm32")]
mod engine {
    use std::cell::RefCell;

    use bevy::prelude::warn;
    use wasm_bindgen::prelude::Closure;
    use wasm_bindgen::{JsCast, JsValue};
    use web_sys::{
        AudioBuffer, AudioBufferSourceNode, AudioContext, AudioParam, BiquadFilterNode,
        BiquadFilterType, GainNode,
    };

    use super::Mix;

    /// So schnell folgt der Klang den Zielwerten, in Sekunden: Abheben hört man sofort.
    const FAST: f64 = 0.025;
    const SLOW: f64 = 0.12;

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
    }

    thread_local! {
        static ENGINE: RefCell<Option<Engine>> = const { RefCell::new(None) };
    }

    /// Browser geben Ton erst nach einer Eingabe frei. Deshalb entsteht alles beim ersten
    /// Tastendruck oder Klick. In einem verdeckten Tab ruht der Ton, denn dort steht das Spiel.
    pub fn listen() {
        let Some(window) = web_sys::window() else {
            return;
        };
        let wake = Closure::<dyn Fn()>::new(wake);
        for event in ["keydown", "pointerdown"] {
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
            Ok(Self {
                context,
                master,
                wind,
                rumble,
                gravel,
            })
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
        }
    }

    /// Stereo-Klang, links und rechts verschieden, damit er breit klingt.
    fn buffer(
        context: &AudioContext,
        seconds: f32,
        fill: fn(&mut [f32], f32, u32),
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
}
