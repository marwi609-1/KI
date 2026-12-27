//! Bevy-App: Darstellung, Kamera, Eingabe, Ton und HUD.
//!
//! Die Spiel-Logik liegt in der Crate `sim`. Diese Crate liest nur deren Zustand,
//! zeichnet ihn und reicht Eingaben weiter (siehe `CLAUDE.md`).

#[cfg(feature = "dev")]
mod bench;
mod camera;
mod cockpit;
mod dust;
mod finish;
mod fonts;
mod gpu_wait;
mod hud;
mod input;
mod look;
mod menu;
mod mips;
mod nature;
mod records;
mod rider;
mod scene;
mod sim_bridge;
mod sound;
mod start;
mod surroundings;
mod tracks;
#[cfg(feature = "dev")]
mod tuning;
#[cfg(feature = "dev")]
mod workshop;

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;

/// Anzeigename des Spiels, sonst nur noch in `web/index.html`. Die interne Kennung bleibt `mtb3d`.
pub const GAME_TITLE: &str = "Peer's Bike Simulator";

fn main() {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: GAME_TITLE.into(),
                    canvas: Some("#game".into()),
                    fit_canvas_to_parent: true,
                    prevent_default_event_handling: true,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin {
                // Es gibt keine .meta-Dateien. Ohne diese Zeile fragt jeder Ladevorgang danach (404).
                meta_check: AssetMetaCheck::Never,
                ..default()
            }),
    )
    .insert_resource(Time::<Fixed>::from_hz(f64::from(sim::TICK_HZ)))
    .add_plugins((
        fonts::FontsPlugin,
        sim_bridge::SimBridgePlugin,
        input::InputPlugin,
        look::LookPlugin,
        tracks::TracksPlugin,
        scene::ScenePlugin,
        nature::NaturePlugin,
        surroundings::SurroundingsPlugin,
        (finish::FinishPlugin, start::StartPlugin),
        cockpit::CockpitPlugin,
        (
            camera::EgoCameraPlugin,
            dust::DustPlugin,
            rider::RiderPlugin,
        ),
        hud::HudPlugin,
        sound::SoundPlugin,
        records::RecordsPlugin,
        menu::MenuPlugin,
    ));

    #[cfg(feature = "dev")]
    app.add_plugins((
        tuning::TuningPlugin,
        bench::BenchPlugin,
        workshop::WorkshopPlugin,
    ));

    app.run();
}
