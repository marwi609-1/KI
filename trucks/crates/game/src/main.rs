//! Bevy-App: Darstellung, Kamera, Eingabe und UI.
//!
//! Die Spiel-Logik liegt in der Crate `sim`. Diese Crate liest nur deren Zustand,
//! zeichnet ihn und reicht Eingaben weiter (siehe `CLAUDE.md`).

mod camera;
#[cfg(feature = "dev")]
mod debug;
#[cfg(feature = "dev")]
mod editor;
mod fonts;
mod hud;
mod input;
mod scene;
mod sim_bridge;
mod truck;
#[cfg(feature = "dev")]
mod tuning;

use bevy::prelude::*;

/// Anzeigename des Spiels. Der Arbeitstitel steht nur hier.
pub const GAME_TITLE: &str = "Schotter-Cup";

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: GAME_TITLE.into(),
            canvas: Some("#game".into()),
            fit_canvas_to_parent: true,
            prevent_default_event_handling: true,
            ..default()
        }),
        ..default()
    }))
    .insert_resource(Time::<Fixed>::from_hz(f64::from(sim::TICK_HZ)))
    .add_plugins((
        fonts::FontsPlugin,
        sim_bridge::SimBridgePlugin,
        input::InputPlugin,
        scene::ScenePlugin,
        truck::TruckPlugin,
        camera::TopDownCameraPlugin,
        hud::HudPlugin,
    ))
    .add_systems(Update, announce_ready.run_if(run_once));

    #[cfg(feature = "dev")]
    app.add_plugins((
        debug::DebugPlugin,
        tuning::TuningPlugin,
        editor::EditorPlugin,
    ));

    app.run();
}

/// Meldet in der Konsole, dass das erste Bild läuft. Der Browser-Smoke-Test wartet darauf.
fn announce_ready() {
    info!("trucks: bereit");
}
