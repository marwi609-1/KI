//! Kamera-Panel (nur Feature `dev`, Taste F2). In Phase 1 wächst es zum Tuning-Panel.

use bevy::prelude::*;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};

use crate::camera::EgoCamera;

pub struct PanelPlugin;

impl Plugin for PanelPlugin {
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

fn panel_ui(
    mut contexts: EguiContexts,
    mut open: ResMut<PanelOpen>,
    mut camera: ResMut<EgoCamera>,
) -> Result {
    if !open.0 {
        return Ok(());
    }
    egui::Window::new("Kamera")
        .open(&mut open.0)
        .default_pos([12.0, 70.0])
        .show(contexts.ctx_mut()?, |ui| {
            let mut c = *camera;
            let mut row = |value: &mut f32, range, label: &str| {
                ui.add(egui::Slider::new(value, range).text(label));
            };
            row(
                &mut c.horizon_share,
                0.0..=1.0,
                "Horizont kippt mit (0 = ruhig)",
            );
            row(&mut c.vertical_decay, 3.0..=40.0, "Stöße (niedrig = weich)");
            row(&mut c.height, 1.2..=2.0, "Augenhöhe (m)");
            row(&mut c.back, -0.2..=0.8, "Augen hinter Bikemitte (m)");
            row(&mut c.pitch_deg, -35.0..=10.0, "Blickneigung (°)");
            row(&mut c.fov_deg, 45.0..=85.0, "Sichtfeld senkrecht (°)");
            row(&mut c.fov_speed_deg, 0.0..=20.0, "Sichtfeld bei Tempo (+°)");
            if ui.button("Standardwerte").clicked() {
                c = EgoCamera::default();
            }
            if ui.button("Werte kopieren").clicked() {
                ui.ctx().copy_text(format!("{c:?}"));
            }
            *camera = c;
        });
    Ok(())
}
