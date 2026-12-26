//! Titelbild mit Musik und Trailauswahl.
//!
//! Bild und Knöpfe stehen in `web/index.html`, damit sie schon beim Laden zu sehen sind. Hier
//! liegt nur der Zustand. Die Seite meldet mit `mtb3d-start` den gewählten Trail, das Spiel mit
//! `mtb3d-riding`, dass er steht, und mit `mtb3d-title`, dass jemand zurück will.

use bevy::prelude::*;

use crate::sim_bridge::JumpTo;
use crate::tracks::TrackSwitch;

pub struct TitlePlugin;

impl Plugin for TitlePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Title { open: true })
            .add_systems(Startup, page::listen)
            .add_systems(
                Update,
                (
                    start_ride.run_if(is_open),
                    go_back.run_if(not(is_open)).run_if(allows_keys),
                ),
            );
    }
}

/// Solange das Titelbild zu sehen ist, steht die Simulation.
#[derive(Resource)]
pub struct Title {
    pub open: bool,
}

pub fn is_open(title: Res<Title>) -> bool {
    title.open
}

#[cfg(feature = "dev")]
fn allows_keys(running: Res<crate::bench::Bench>) -> bool {
    !running.is_active()
}

#[cfg(not(feature = "dev"))]
fn allows_keys() -> bool {
    true
}

fn start_ride(
    mut title: ResMut<Title>,
    mut chosen: Local<Option<String>>,
    mut tracks: TrackSwitch,
    mut jump: ResMut<JumpTo>,
) {
    if let Some(id) = page::take_choice() {
        *chosen = Some(id);
    }
    // Der Trail kann noch laden, dann geht es im nächsten Bild weiter.
    if let Some(id) = chosen.as_deref()
        && tracks.ride(id)
    {
        *chosen = None;
        jump.0 = Some((0, 0.0));
        title.open = false;
        page::send("mtb3d-riding");
    }
}

/// Esc oder die Select-Taste führen zurück zum Titelbild.
fn go_back(keys: Res<ButtonInput<KeyCode>>, gamepads: Query<&Gamepad>, mut title: ResMut<Title>) {
    let pad = gamepads
        .iter()
        .any(|pad| pad.just_pressed(GamepadButton::Select));
    if pad || keys.just_pressed(KeyCode::Escape) {
        title.open = true;
        page::send("mtb3d-title");
    }
}

#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::RefCell;

    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;

    thread_local! {
        static CHOICE: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    pub fn listen() {
        let Some(window) = web_sys::window() else {
            return;
        };
        let choose = Closure::<dyn Fn(web_sys::Event)>::new(|event: web_sys::Event| {
            // `detail` eines `CustomEvent`: die Kennung des Trails.
            let detail = js_sys::Reflect::get(&event, &"detail".into()).ok();
            CHOICE.set(detail.and_then(|d| d.as_string()));
        });
        let _ =
            window.add_event_listener_with_callback("mtb3d-start", choose.as_ref().unchecked_ref());
        choose.forget();
    }

    pub fn take_choice() -> Option<String> {
        CHOICE.take()
    }

    pub fn send(name: &str) {
        if let (Some(window), Ok(event)) = (web_sys::window(), web_sys::Event::new(name)) {
            let _ = window.dispatch_event(&event);
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod page {
    pub fn listen() {}
    pub fn take_choice() -> Option<String> {
        None
    }
    pub fn send(_: &str) {}
}
