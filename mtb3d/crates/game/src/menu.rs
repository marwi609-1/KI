//! Titelbild mit Trailauswahl, Pause und Ergebnis im Ziel.
//!
//! Bild, Knöpfe und Tabelle stehen in `web/index.html`, damit das Titelbild schon beim Laden zu
//! sehen ist. Hier liegt nur der Zustand. Die Seite meldet mit `mtb3d-command`, was jemand gewählt
//! hat, das Spiel mit `mtb3d-title`, `-riding`, `-pause` und `-result`, was zu sehen sein soll.

use bevy::prelude::*;

use crate::records::{self, Outcome, Records};
use crate::sim_bridge::{Jump, JumpTo, SimState};
use crate::tracks::{Playlist, TrackSwitch};

pub struct MenuPlugin;

impl Plugin for MenuPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Screen::Title)
            .add_systems(Startup, page::listen)
            .add_systems(
                Update,
                (
                    obey,
                    pause_key.run_if(is_riding).run_if(allows_keys),
                    show_result.run_if(is_riding).run_if(allows_keys),
                    hold_time.run_if(resource_changed::<Screen>),
                    show_best,
                )
                    .chain(),
            );
    }
}

/// Was gerade zu sehen ist.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Das Titelbild verdeckt das Spiel, die Simulation steht.
    Title,
    Riding,
    /// Alles steht, auch Kamera und Zuschauer.
    Paused,
    /// Im Ziel: Das Bike rollt aus, darüber liegt das Ergebnis.
    Result,
}

pub fn is_title(screen: Res<Screen>) -> bool {
    *screen == Screen::Title
}

fn is_riding(screen: Res<Screen>) -> bool {
    *screen == Screen::Riding
}

#[cfg(feature = "dev")]
fn allows_keys(running: Res<crate::bench::Bench>) -> bool {
    !running.is_active()
}

#[cfg(not(feature = "dev"))]
fn allows_keys() -> bool {
    true
}

/// Nach dem Drift bleibt der Blick noch so lange frei, in Sekunden. Nach einem Sturz zählt die
/// Zeit ab der Ziellinie.
const RESULT_DELAY: f32 = 1.1;
const CRASH_DELAY: f32 = 1.5;
/// Spätestens dann kommt das Ergebnis.
const LAST_RESULT: f32 = 9.0;

/// Führt aus, was auf der Seite gewählt wurde.
fn obey(
    mut screen: ResMut<Screen>,
    mut tracks: TrackSwitch,
    mut jump: ResMut<JumpTo>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    #[cfg(feature = "dev")] bench: Res<crate::bench::Bench>,
) {
    let Some(command) = page::take_command() else {
        return;
    };
    let (word, id) = command.split_once(' ').unwrap_or((&command, ""));
    let next = match word {
        "ride" => {
            tracks.ride(id);
            jump.0 = Some(Jump::Race);
            Screen::Riding
        }
        "restart" => {
            jump.0 = Some(Jump::Race);
            Screen::Riding
        }
        "resume" if *screen == Screen::Paused => Screen::Riding,
        // Das Fenster hat den Fokus verloren.
        #[cfg(feature = "dev")]
        "pause" if bench.is_active() => return,
        "pause" if *screen == Screen::Riding => Screen::Paused,
        "title" => Screen::Title,
        _ => return,
    };
    if next == Screen::Paused {
        // Das Loslassen einer Taste kommt ohne Fokus nicht mehr an.
        keys.release_all();
    }
    *screen = next;
    page::show(next);
}

/// Schickt der Seite ein Ereignis mit einem Text.
pub fn tell_page(event: &str, detail: &str) {
    page::send(event, detail);
}

/// Zurück zur Fahrt, ohne dass jemand auf der Seite etwas gewählt hat.
#[cfg(feature = "dev")]
pub fn ride_on(screen: &mut Screen) {
    *screen = Screen::Riding;
    page::show(*screen);
}

/// Esc, P oder Start am Gamepad halten die Fahrt an.
fn pause_key(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut screen: ResMut<Screen>,
) {
    let pad = gamepads
        .iter()
        .any(|pad| pad.any_just_pressed([GamepadButton::Start, GamepadButton::Select]));
    if pad || keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyP]) {
        *screen = Screen::Paused;
        page::show(*screen);
    }
}

/// Zeigt nach der Ziellinie Zeiten und Vergleich mit der Bestzeit.
fn show_result(
    sim: Res<SimState>,
    outcome: Res<Outcome>,
    jump: Res<JumpTo>,
    mut screen: ResMut<Screen>,
) {
    // Nach „Noch einmal“ steht das Bike bis zum nächsten Schritt noch im Ziel.
    let Some(time) = sim.0.finished().filter(|_| jump.0.is_none()) else {
        return;
    };
    let state = sim.0.state();
    let over = match state.drift {
        _ if state.crash.is_some() => time > CRASH_DELAY,
        Some(drift) => drift.stopped.is_some_and(|t| t > RESULT_DELAY),
        None => false,
    };
    if !over && time < LAST_RESULT {
        return;
    }
    *screen = Screen::Result;
    page::send("mtb3d-result", &outcome.table(sim.0.course()));
}

/// In der Pause steht die Spielzeit, damit bewegt sich nichts mehr.
fn hold_time(screen: Res<Screen>, mut time: ResMut<Time<Virtual>>) {
    if *screen == Screen::Paused {
        time.pause();
    } else {
        time.unpause();
    }
}

/// Schreibt die Bestzeiten in die Trailauswahl, einmal je Besuch des Titelbilds.
fn show_best(
    screen: Res<Screen>,
    list: Option<Res<Playlist>>,
    records: Res<Records>,
    sim: Res<SimState>,
    mut shown: Local<bool>,
) {
    let Some(list) = list.filter(|list| *screen == Screen::Title && list.is_prepared()) else {
        *shown = false;
        return;
    };
    if *shown {
        return;
    }
    *shown = true;
    let lines: Vec<String> = list
        .record_keys(sim.0.spec())
        .filter_map(|(id, key)| {
            let best = records.load(&key)?;
            Some(format!("{id}\t{}", records::clock(*best.last()?)))
        })
        .collect();
    page::send("mtb3d-best", &lines.join("\n"));
}

#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::RefCell;

    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;

    use super::Screen;

    thread_local! {
        static COMMAND: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    pub fn listen() {
        let Some(window) = web_sys::window() else {
            return;
        };
        let choose = Closure::<dyn Fn(web_sys::CustomEvent)>::new(|event: web_sys::CustomEvent| {
            COMMAND.set(event.detail().as_string());
        });
        let _ = window
            .add_event_listener_with_callback("mtb3d-command", choose.as_ref().unchecked_ref());
        choose.forget();
    }

    pub fn take_command() -> Option<String> {
        COMMAND.take()
    }

    pub fn show(screen: Screen) {
        match screen {
            Screen::Title => send("mtb3d-title", ""),
            Screen::Riding => send("mtb3d-riding", ""),
            Screen::Paused => send("mtb3d-pause", ""),
            // Kommt mit der Tabelle, siehe `show_result`.
            Screen::Result => {}
        }
    }

    pub fn send(name: &str, detail: &str) {
        let init = web_sys::CustomEventInit::new();
        init.set_detail(&detail.into());
        if let (Some(window), Ok(event)) = (
            web_sys::window(),
            web_sys::CustomEvent::new_with_event_init_dict(name, &init),
        ) {
            let _ = window.dispatch_event(&event);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod page {
    pub fn listen() {}
    pub fn take_command() -> Option<String> {
        None
    }
    pub fn show(_: super::Screen) {}
    pub fn send(_: &str, _: &str) {}
}
