//! Tuning-Panel (nur Feature `dev`, Taste F2).
//!
//! Live-Regler für Fahrzeug- und Kameraparameter plus Telemetrie. Änderungen wirken sofort.
//! „JSON kopieren“ legt die Fahrzeugparameter in die Zwischenablage und schreibt sie in die
//! Konsole. Von dort werden sie nach `content/vehicles/<id>.json` übernommen und committet.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use sim::{SurfaceKind, VehicleParams};

use crate::camera::TopDownCamera;
use crate::sim_bridge::SimState;

pub struct TuningPlugin;

impl Plugin for TuningPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(EguiPlugin::default())
            .insert_resource(TuningPanel { open: false })
            .add_systems(Update, toggle_panel)
            .add_systems(EguiPrimaryContextPass, tuning_ui);
    }
}

#[derive(Resource)]
struct TuningPanel {
    open: bool,
}

fn toggle_panel(keys: Res<ButtonInput<KeyCode>>, mut panel: ResMut<TuningPanel>) {
    if keys.just_pressed(KeyCode::F2) {
        panel.open = !panel.open;
    }
}

/// Schieberegler mit Beschriftung und Einheit.
fn slider(
    ui: &mut egui::Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    label: &str,
) -> bool {
    ui.add(egui::Slider::new(value, range).text(label))
        .changed()
}

fn tuning_ui(
    mut contexts: EguiContexts,
    mut panel: ResMut<TuningPanel>,
    mut sim: ResMut<SimState>,
    mut cameras: Query<&mut TopDownCamera>,
) -> Result {
    if !panel.open {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let mut p: VehicleParams = sim.0.vehicle_params().clone();
    let mut changed = false;
    let mut reset = false;
    let mut reload = false;
    let mut open = panel.open;

    egui::Window::new("Tuning")
        .open(&mut open)
        .default_pos([12.0, 60.0])
        .default_width(330.0)
        .vscroll(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Truck zurücksetzen").clicked() {
                    reset = true;
                }
                if ui.button("Aus Datei laden").clicked() {
                    reload = true;
                }
                if ui.button("JSON kopieren").clicked() {
                    let json = p.to_json();
                    ui.ctx().copy_text(json.clone());
                    info!("Fahrzeugparameter ({}):\n{json}", p.id);
                }
            });

            telemetry(ui, &sim.0);

            ui.collapsing("Motor und Bremse", |ui| {
                let e = &mut p.engine;
                changed |= slider(ui, &mut e.top_speed, 10.0..=60.0, "Höchstgeschw. (m/s)");
                changed |= slider(ui, &mut e.accel, 2.0..=40.0, "Beschleunigung (m/s²)");
                changed |= slider(
                    ui,
                    &mut e.brake_decel,
                    2.0..=50.0,
                    "Bremsverzögerung (m/s²)",
                );
                changed |= slider(
                    ui,
                    &mut e.reverse_top_speed,
                    2.0..=20.0,
                    "Rückwärts max. (m/s)",
                );
                changed |= slider(
                    ui,
                    &mut e.reverse_accel,
                    1.0..=20.0,
                    "Rückwärts Beschl. (m/s²)",
                );
            });
            ui.collapsing("Reifen", |ui| {
                let t = &mut p.tires;
                changed |= slider(ui, &mut t.lateral_grip, 1.0..=30.0, "Seitengrip (1/s)");
                changed |= slider(
                    ui,
                    &mut t.lateral_friction,
                    0.2..=3.0,
                    "Seitenreibung (× Last)",
                );
                changed |= slider(
                    ui,
                    &mut t.longitudinal_friction,
                    0.2..=4.0,
                    "Längsreibung (× Last)",
                );
                changed |= slider(
                    ui,
                    &mut t.handbrake_rear_grip,
                    0.0..=1.0,
                    "Handbremse hinten (Faktor)",
                );
                changed |= slider(
                    ui,
                    &mut t.rolling_resistance,
                    0.0..=2.0,
                    "Rollwiderstand (1/s)",
                );
            });
            ui.collapsing("Lenkung", |ui| {
                let s = &mut p.steering;
                changed |= slider(
                    ui,
                    &mut s.max_angle_low_deg,
                    5.0..=50.0,
                    "Lenkwinkel Stand (°)",
                );
                changed |= slider(
                    ui,
                    &mut s.max_lateral_accel,
                    2.0..=25.0,
                    "Querbeschl. Grenze (m/s²)",
                );
                changed |= slider(ui, &mut s.rate_deg, 30.0..=720.0, "Einlenken (°/s)");
                changed |= slider(
                    ui,
                    &mut s.return_rate_deg,
                    30.0..=720.0,
                    "Zurückstellen (°/s)",
                );
            });
            ui.collapsing("Federung", |ui| {
                let s = &mut p.suspension;
                changed |= slider(ui, &mut s.stiffness, 5_000.0..=80_000.0, "Federrate (N/m)");
                changed |= slider(ui, &mut s.damping, 200.0..=8_000.0, "Dämpfung (N·s/m)");
                changed |= slider(ui, &mut s.rest_length, 0.2..=1.0, "Federlänge (m)");
                changed |= slider(
                    ui,
                    &mut s.max_force,
                    5_000.0..=100_000.0,
                    "Max. Federkraft (N)",
                );
                changed |= slider(ui, &mut s.attach_y, -0.8..=0.2, "Aufnahme Höhe (m)");
                changed |= slider(ui, &mut s.half_track, 0.6..=1.4, "Halbe Spurweite (m)");
                changed |= slider(ui, &mut s.front_z, -2.5..=-0.5, "Vorderachse z (m)");
                changed |= slider(ui, &mut s.rear_z, 0.5..=2.5, "Hinterachse z (m)");
            });
            ui.collapsing("Chassis", |ui| {
                let c = &mut p.chassis;
                changed |= slider(ui, &mut c.mass, 800.0..=3_000.0, "Masse (kg)");
                changed |= slider(
                    ui,
                    &mut c.center_of_mass[1],
                    -1.0..=0.3,
                    "Schwerpunkt Höhe (m)",
                );
                changed |= slider(ui, &mut c.inertia_scale, 0.5..=4.0, "Trägheit (Faktor)");
                changed |= slider(
                    ui,
                    &mut c.collider_friction,
                    0.0..=1.0,
                    "Reibung Karosserie",
                );
                changed |= slider(
                    ui,
                    &mut c.collider_restitution,
                    0.0..=0.8,
                    "Rückprall Karosserie",
                );
                ui.label("Abmessungen und Radradius nur in der JSON-Datei.");
            });
            ui.collapsing("Arcade-Hilfen", |ui| {
                let a = &mut p.assists;
                changed |= slider(ui, &mut a.downforce, 0.0..=20.0, "Anpresskraft (N/(m/s)²)");
                changed |= slider(ui, &mut a.anti_roll, 0.0..=60_000.0, "Stabilisator (N/m)");
                changed |= slider(
                    ui,
                    &mut a.yaw_stability,
                    0.0..=20.0,
                    "Gierstabilisierung (1/s)",
                );
                changed |= slider(ui, &mut a.air_yaw_accel, 0.0..=10.0, "Luft-Gieren (rad/s²)");
                changed |= slider(ui, &mut a.air_upright, 0.0..=20.0, "Luft-Aufrichten (1/s²)");
                changed |= slider(
                    ui,
                    &mut a.air_upright_damping,
                    0.0..=10.0,
                    "Luft-Dämpfung (1/s)",
                );
            });
            ui.collapsing("Nitro", |ui| {
                let n = &mut p.nitro;
                changed |= slider(ui, &mut n.accel_bonus, 0.0..=2.0, "Zusatzschub (Anteil)");
                changed |= slider(ui, &mut n.top_speed, 20.0..=70.0, "Höchstgeschw. (m/s)");
                changed |= slider(ui, &mut n.duration, 0.2..=5.0, "Dauer (s)");
                changed |= ui
                    .add(egui::Slider::new(&mut n.max_charges, 0..=10).text("Ladungen"))
                    .changed();
            });
            ui.collapsing("Kamera", |ui| {
                for mut cam in &mut cameras {
                    slider(ui, &mut cam.pitch_deg, 30.0..=90.0, "Neigung (°)");
                    slider(ui, &mut cam.fov_deg, 10.0..=70.0, "Sichtfeld (°)");
                    slider(
                        ui,
                        &mut cam.view_width_min,
                        30.0..=150.0,
                        "Sichtbreite Stand (m)",
                    );
                    slider(
                        ui,
                        &mut cam.view_width_max,
                        30.0..=200.0,
                        "Sichtbreite Vollgas (m)",
                    );
                    slider(ui, &mut cam.lookahead_seconds, 0.0..=2.0, "Vorausschau (s)");
                    slider(
                        ui,
                        &mut cam.lookahead_max,
                        0.0..=40.0,
                        "Vorausschau max. (m)",
                    );
                    slider(ui, &mut cam.follow_decay, 0.5..=20.0, "Folgen straff");
                    slider(ui, &mut cam.zoom_decay, 0.5..=20.0, "Zoom straff");
                }
            });
        });

    panel.open = open;
    if reload {
        sim.0.set_vehicle_params(VehicleParams::pickup());
    } else if changed {
        sim.0.set_vehicle_params(p);
    }
    if reset {
        sim.0.reset_vehicle();
    }
    Ok(())
}

fn telemetry(ui: &mut egui::Ui, sim: &sim::Sim) {
    let s = sim.vehicle_state();
    ui.separator();
    ui.label(format!(
        "{:.0} km/h · vorwärts {:.1} m/s · Räder am Boden {} · Flugzeit {:.2} s",
        s.speed * 3.6,
        s.forward_speed,
        s.grounded_wheels,
        s.airborne_time
    ));
    egui::Grid::new("wheels").striped(true).show(ui, |ui| {
        ui.label("Rad");
        ui.label("Last kN");
        ui.label("Einfed. cm");
        ui.label("Rutschen m/s");
        ui.label("Boden");
        ui.end_row();
        for (name, w) in ["VL", "VR", "HL", "HR"].iter().zip(&s.wheels) {
            ui.label(*name);
            ui.label(format!("{:.1}", w.load / 1000.0));
            ui.label(format!("{:.0}", w.compression * 100.0));
            ui.label(format!("{:+.1}", w.lateral_slip));
            ui.label(match w.surface {
                Some(SurfaceKind::Gravel) => "Schotter",
                Some(SurfaceKind::Asphalt) => "Asphalt",
                Some(SurfaceKind::Mud) => "Schlamm",
                Some(SurfaceKind::Grass) => "Gras",
                None => "–",
            });
            ui.end_row();
        }
    });
    ui.separator();
}
