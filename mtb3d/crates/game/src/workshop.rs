//! Trailbau (nur Feature `dev`): Dateien aus Blender ins Fenster ziehen, prüfen, sofort fahren.
//!
//! Das Add-on schreibt `<id>.json` und `<id>.png`. Wer nur Schanzen ändert, kann auch nur die
//! JSON-Datei ziehen, dann gilt das letzte Gelände weiter. Nichts verlässt den Browser.

use std::sync::Mutex;

use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use sim::track::course::Course;
use sim::{RideReport, check_ride};

use crate::hud::crash_text;
use crate::menu::{self, Screen};
use crate::sim_bridge::{Jump, JumpTo, SimState};
use crate::tracks::{CourseRevision, Playlist, read};

pub struct WorkshopPlugin;

impl Plugin for WorkshopPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Workshop::default())
            .add_systems(Startup, listen)
            .add_systems(Update, take_files)
            .add_systems(EguiPrimaryContextPass, report_ui);
    }
}

/// Fertig gelesene Dateien aus dem Browser: Name und Inhalt.
static RECEIVED: Mutex<Vec<(String, Vec<u8>)>> = Mutex::new(Vec::new());

#[derive(Resource, Default)]
struct Workshop {
    json: Option<Vec<u8>>,
    png: Option<Vec<u8>>,
    /// Überschrift und Zeilen des Berichts.
    report: Option<(String, Vec<String>)>,
}

fn take_files(
    mut workshop: ResMut<Workshop>,
    mut playlist: ResMut<Playlist>,
    mut sim: ResMut<SimState>,
    mut revision: ResMut<CourseRevision>,
    mut jump: ResMut<JumpTo>,
    mut screen: ResMut<Screen>,
) {
    let files = match RECEIVED.lock() {
        Ok(mut list) if !list.is_empty() => std::mem::take(&mut *list),
        _ => return,
    };
    let mut unknown = Vec::new();
    for (name, bytes) in files {
        match name.to_lowercase().rsplit('.').next() {
            Some("json") => workshop.json = Some(bytes),
            Some("png") => workshop.png = Some(bytes),
            _ => unknown.push(format!("{name}: nur .json und .png")),
        }
    }
    let result = match (&workshop.json, &workshop.png) {
        _ if !unknown.is_empty() => Err(unknown),
        (Some(json), Some(png)) => read(json, png),
        (None, _) => Err(vec!["Es fehlt noch die JSON-Datei".into()]),
        (_, None) => Err(vec!["Es fehlt noch das Gelände (PNG-Datei)".into()]),
    };
    match result {
        Ok(course) => {
            let report = check_ride(&course, sim.0.spec());
            info!("mtb3d: Trail übernommen ({})", course.name);
            workshop.report = Some((course.name.clone(), describe(&course, &report)));
            playlist.drop_in(course, &mut sim, &mut revision);
            jump.0 = Some(Jump::Race);
            // Beim Ziehen aus einem anderen Fenster stand die Fahrt auf Pause.
            menu::ride_on(&mut screen);
        }
        Err(errors) => {
            info!("mtb3d: Trail abgelehnt ({})", errors.join(" | "));
            workshop.report = Some(("Trail nicht übernommen".into(), errors));
        }
    }
}

fn german(value: f32, digits: usize) -> String {
    format!("{value:.digits$}").replace('.', ",")
}

fn describe(course: &Course, report: &RideReport) -> Vec<String> {
    let drop = course.stations[0].pos[1] - course.at(course.length).pos[1];
    let mut lines = vec![format!(
        "{} m lang, {} m Höhe, {} % Gefälle",
        german(course.length, 0),
        german(drop, 0),
        german(100.0 * drop / course.length, 1)
    )];
    lines.push(match (&report.time, &report.crash) {
        (Some(time), _) => format!(
            "Autopilot kommt nach {} s an, Spitze {} km/h",
            german(*time, 0),
            german(report.top_speed * 3.6, 0)
        ),
        (_, Some((at, reason))) => format!(
            "ACHTUNG: Autopilot stürzt bei {} m ({})",
            german(*at, 0),
            crash_text(*reason)
        ),
        _ => "ACHTUNG: Autopilot kommt nicht an".into(),
    });
    for name in &report.stuck {
        lines.push(format!(
            "ACHTUNG: Vom Checkpoint {name} reicht der Anlauf nicht bis zum nächsten"
        ));
    }
    for (name, runs) in &report.jumps {
        lines.push(format!("{name}:"));
        for run in runs {
            let result = if run.miss < 0.0 {
                format!("{} m zu kurz", german(-run.miss, 1))
            } else if run.miss > 0.0 {
                format!("{} m zu weit", german(run.miss, 1))
            } else {
                "gut".into()
            };
            let crash = run
                .crash
                .map_or(String::new(), |c| format!(", Sturz ({})", crash_text(c)));
            lines.push(format!(
                "    mit {} km/h {} m weit, {result}{crash}",
                german(run.speed * 3.6, 0),
                german(run.distance, 1)
            ));
        }
    }
    lines
}

fn report_ui(mut contexts: EguiContexts, mut workshop: ResMut<Workshop>) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut open = workshop.report.is_some();
    if let Some((title, lines)) = &workshop.report {
        egui::Window::new(title)
            .id(egui::Id::new("trail-bericht"))
            .open(&mut open)
            .anchor(egui::Align2::RIGHT_TOP, [-12.0, 12.0])
            .default_width(380.0)
            .show(ctx, |ui| {
                for line in lines {
                    ui.label(line);
                }
            });
    }
    if !open {
        workshop.report = None;
    }
    Ok(())
}

/// Meldet sich beim Browser für abgelegte Dateien an.
#[cfg(target_arch = "wasm32")]
fn listen() {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::prelude::Closure;

    let Some(window) = web_sys::window() else {
        return;
    };
    // Ohne dieses Abfangen öffnet der Browser die Datei, statt sie dem Spiel zu geben.
    let over = Closure::<dyn Fn(web_sys::DragEvent)>::new(|e: web_sys::DragEvent| {
        e.prevent_default();
    });
    let drop = Closure::<dyn Fn(web_sys::DragEvent)>::new(|e: web_sys::DragEvent| {
        e.prevent_default();
        let files = e.data_transfer().and_then(|d| d.files());
        if let Some(files) = files {
            let all = (0..files.length()).filter_map(|i| files.get(i)).collect();
            wasm_bindgen_futures::spawn_local(read_files(all));
        }
    });
    let _ = window.add_event_listener_with_callback("dragover", over.as_ref().unchecked_ref());
    let _ = window.add_event_listener_with_callback("drop", drop.as_ref().unchecked_ref());
    // Gelten bis zum Schließen der Seite.
    over.forget();
    drop.forget();
}

#[cfg(target_arch = "wasm32")]
async fn read_files(files: Vec<web_sys::File>) {
    let mut done = Vec::new();
    for file in files {
        match wasm_bindgen_futures::JsFuture::from(file.array_buffer()).await {
            Ok(buffer) => done.push((file.name(), js_sys::Uint8Array::new(&buffer).to_vec())),
            Err(_) => warn!("{} nicht lesbar", file.name()),
        }
    }
    // Erst alle zusammen übergeben, sonst fehlt kurz die zweite Datei.
    if let Ok(mut list) = RECEIVED.lock() {
        list.extend(done);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn listen() {}
