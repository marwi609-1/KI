//! Tuning-Panel (nur Feature `dev`, Taste F2): Regler für Bike, Kamera und Ton plus Messwerte.
//!
//! Änderungen wirken sofort, gelten aber nur bis zum Neuladen. „Alles kopieren“ legt die Werte
//! in die Zwischenablage, von dort kommen sie nach `content/bikes/<id>.json` und `camera.rs`.

use std::ops::RangeInclusive;

use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use sim::{BikeSpec, BikeState};

use crate::camera::EgoCamera;
use crate::sim_bridge::{BikeView, SimState};
use crate::sound::SoundSettings;

pub struct TuningPlugin;

impl Plugin for TuningPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin::default())
            .insert_resource(PanelOpen(false))
            .add_systems(Update, toggle)
            .add_systems(EguiPrimaryContextPass, panel_ui);
    }
}

#[derive(Resource)]
struct PanelOpen(bool);

fn toggle(keys: Res<ButtonInput<KeyCode>>, mut open: ResMut<PanelOpen>) {
    if keys.just_pressed(KeyCode::F2) {
        open.0 = !open.0;
    }
}

type Row<'a> = (&'a mut f32, RangeInclusive<f32>, &'static str);

fn group(ui: &mut egui::Ui, title: &str, open: bool, rows: Vec<Row>) {
    egui::CollapsingHeader::new(title)
        .default_open(open)
        .show(ui, |ui| {
            for (value, range, label) in rows {
                ui.add(egui::Slider::new(value, range).text(label));
            }
        });
}

fn panel_ui(
    mut contexts: EguiContexts,
    mut open: ResMut<PanelOpen>,
    mut camera: ResMut<EgoCamera>,
    mut sim: ResMut<SimState>,
    mut sound: ResMut<SoundSettings>,
    view: Res<BikeView>,
) -> Result {
    if !open.0 {
        return Ok(());
    }
    let mut spec = sim.0.spec().clone();
    let mut cam = *camera;
    let mut volume = *sound;
    egui::Window::new("Fahrgefühl einstellen")
        .open(&mut open.0)
        .default_pos([12.0, 150.0])
        .default_width(400.0)
        .default_height(620.0)
        .vscroll(true)
        .show(contexts.ctx_mut()?, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Alles kopieren").clicked() {
                    ui.ctx()
                        .copy_text(format!("{}\n\n{cam:?}\n\n{volume:?}", spec.to_json()));
                }
                if ui.button("Standardwerte").clicked() {
                    spec = BikeSpec::default();
                    cam = EgoCamera::default();
                    volume = SoundSettings::default();
                }
            });
            telemetry(ui, &view.state);
            group(
                ui,
                "Ton (M = aus)",
                true,
                vec![
                    (&mut volume.master, 0.0..=5.0, "Gesamt"),
                    (&mut volume.wind, 0.0..=20.0, "Wind"),
                    (&mut volume.roll, 0.0..=3.0, "Rollen"),
                    (&mut volume.freewheel, 0.0..=5.0, "Freilauf"),
                    (&mut volume.effects, 0.0..=5.0, "Effekte"),
                    (&mut volume.forest, 0.0..=5.0, "Wald"),
                    (&mut volume.music, 0.0..=5.0, "Musik"),
                ],
            );
            bike_groups(ui, &mut spec);
            camera_group(ui, &mut cam);
        });
    if spec != *sim.0.spec()
        && let Err(e) = sim.0.set_spec(spec)
    {
        warn!("Wert abgelehnt: {e}");
    }
    *camera = cam;
    sound.set_if_neq(volume);
    Ok(())
}

fn telemetry(ui: &mut egui::Ui, s: &BikeState) {
    let contact = if s.grounded { "Boden" } else { "Luft" };
    ui.monospace(format!(
        "{contact} · Schräglage {:>4.0}° · Rutschen {:>5.2} m/s\n\
         Federweg vorne {:>3.0} mm · hinten {:>3.0} mm\n\
         Letzter Flug {:.2} s · Aufprall {:.1} m/s · Pumpen {:+.1} m/s",
        s.lean.to_degrees(),
        s.slide,
        s.compression[0] * 1000.0,
        s.compression[1] * 1000.0,
        s.last_air_time,
        s.last_landing_speed,
        s.last_pump,
    ));
}

fn bike_groups(ui: &mut egui::Ui, spec: &mut BikeSpec) {
    let s = &mut spec.steering;
    group(
        ui,
        "Lenken",
        true,
        vec![
            (&mut s.rise_time, 0.03..=0.6, "Einlenkzeit (s)"),
            (&mut s.return_time, 0.03..=0.6, "Rückstellzeit (s)"),
            (&mut s.lean_speed, 4.0..=16.0, "Kipptempo in die Kurve"),
            (&mut s.directness, 0.0..=1.0, "Direktheit (0 = träge)"),
            (&mut s.max_lean_deg, 25.0..=60.0, "Größte Schräglage (°)"),
            (&mut s.lean_damping, 0.5..=1.6, "Dämpfung der Schräglage"),
            (&mut s.min_radius, 1.0..=5.0, "Engster Radius (m)"),
        ],
    );
    let (d, b) = (&mut spec.drive, &mut spec.brake);
    group(
        ui,
        "Treten und Bremsen",
        false,
        vec![
            (&mut d.pedal_accel, 1.0..=6.0, "Antritt (m/s²)"),
            (&mut d.pedal_top_speed, 5.0..=14.0, "Treten wirkt bis (m/s)"),
            (&mut d.rolling_resistance, 0.0..=0.06, "Rollwiderstand"),
            (&mut d.air_drag, 0.001..=0.012, "Luftwiderstand"),
            (&mut b.decel, 3.0..=12.0, "Bremskraft (m/s²)"),
            (&mut b.pitch, 0.0..=1.0, "Nicken beim Bremsen"),
        ],
    );
    let p = &mut spec.pump;
    group(
        ui,
        "Springen und Pumpen",
        true,
        vec![
            (&mut p.jump_speed, 1.0..=6.0, "Sprungkraft (m/s)"),
            (&mut p.pump_gain, 0.0..=2.5, "Pumpen: Gewinn (m/s)"),
            (&mut p.pump_loss, 0.0..=1.5, "Falsch gepumpt: Verlust (m/s)"),
            (&mut p.charge_time, 0.1..=0.8, "Ladezeit (s)"),
            (&mut p.crouch_depth, 0.05..=0.35, "Tief gehen (m)"),
        ],
    );
    let s = &mut spec.suspension;
    group(
        ui,
        "Federung",
        false,
        vec![
            (&mut s.travel, 0.1..=0.3, "Federweg (m)"),
            (
                &mut s.sag,
                0.02..=0.09,
                "Einfederung im Stand (m), klein = hart",
            ),
            (&mut s.progression, 0.0..=8.0, "Wird zum Ende hin härter"),
            (
                &mut s.compression_damping,
                0.1..=1.5,
                "Dämpfung beim Einfedern",
            ),
            (&mut s.rebound_damping, 0.1..=2.0, "Dämpfung beim Ausfedern"),
        ],
    );
    let t = &mut spec.tires;
    group(
        ui,
        "Reifen",
        false,
        vec![
            (&mut t.grip, 0.4..=2.0, "Grip"),
            (&mut t.slide_time, 0.02..=0.4, "Rutschen klingt ab (s)"),
        ],
    );
    let a = &mut spec.air;
    group(
        ui,
        "In der Luft",
        false,
        vec![
            (&mut a.landing_assist, 0.0..=1.0, "Landehilfe (0 = aus)"),
            (&mut a.pitch_rate_deg, 0.0..=250.0, "Nicken (°/s)"),
            (&mut a.yaw_rate_deg, 0.0..=200.0, "Drehen (°/s)"),
            (&mut a.response, 0.05..=0.5, "Ansprechzeit (s)"),
            (&mut a.flip_rate_deg, 250.0..=800.0, "Backflip (°/s)"),
        ],
    );
    let c = &mut spec.crash;
    group(
        ui,
        "Sturz",
        false,
        vec![
            (&mut c.landing_speed, 4.0..=20.0, "Härteste Landung (m/s)"),
            (&mut c.lean_deg, 20.0..=90.0, "Schief gelandet ab (°)"),
            (&mut c.pitch_deg, 20.0..=90.0, "Kopfüber ab (°)"),
            (&mut c.yaw_deg, 20.0..=120.0, "Quer gelandet ab (°)"),
            (&mut c.impact_speed, 1.0..=12.0, "Aufprall ab (m/s)"),
        ],
    );
}

fn camera_group(ui: &mut egui::Ui, c: &mut EgoCamera) {
    group(
        ui,
        "Kamera",
        false,
        vec![
            (
                &mut c.horizon_share,
                0.0..=1.0,
                "Horizont kippt mit (0 = ruhig)",
            ),
            (&mut c.look_into_turn, 0.0..=0.8, "Blick in die Kurve"),
            (&mut c.shake, 0.0..=2.0, "Stöße bei Landung und Sturz"),
            (&mut c.flip_view, 0.0..=1.0, "Backflip: 1 = Blick dreht mit"),
            (&mut c.pitch_share, 0.0..=1.0, "Blick folgt dem Gefälle"),
            (&mut c.pitch_decay, 1.0..=25.0, "Nicken (niedrig = weich)"),
            (&mut c.vertical_decay, 3.0..=40.0, "Stöße (niedrig = weich)"),
            (&mut c.height, 1.2..=2.0, "Augenhöhe (m)"),
            (&mut c.back, -0.2..=0.8, "Augen hinter Bikemitte (m)"),
            (&mut c.pitch_deg, -35.0..=10.0, "Blickneigung (°)"),
            (&mut c.fov_deg, 45.0..=85.0, "Sichtfeld senkrecht (°)"),
            (&mut c.fov_speed_deg, 0.0..=20.0, "Sichtfeld bei Tempo (+°)"),
        ],
    );
}
