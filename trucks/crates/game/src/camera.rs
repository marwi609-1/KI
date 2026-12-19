//! Draufsicht-Kamera laut GDD, Abschnitt 2.
//!
//! Feste Ausrichtung (Norden oben), ca. 65° Neigung, schmales Sichtfeld,
//! Vorausschau in Fahrtrichtung und Zoom nach Geschwindigkeit.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::sim_bridge::{EditorActive, PlayerVisual, SimState};

pub struct TopDownCameraPlugin;

impl Plugin for TopDownCameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_camera).add_systems(
            RunFixedMainLoop,
            follow_player
                .run_if(|editor: Res<EditorActive>| !editor.0)
                .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop)
                .after(crate::sim_bridge::interpolate_player),
        );
    }
}

/// Einstellungen der Kamera. Werte aus dem GDD, ab Phase 2 im Tuning-Panel änderbar.
#[derive(Component, Clone, Copy)]
pub struct TopDownCamera {
    /// Neigung gegenüber der Horizontalen in Grad (90 = senkrecht).
    pub pitch_deg: f32,
    /// Vertikales Sichtfeld in Grad.
    pub fov_deg: f32,
    /// Sichtbare Breite im Stand in Metern.
    pub view_width_min: f32,
    /// Sichtbare Breite bei Höchsttempo in Metern.
    pub view_width_max: f32,
    /// Geschwindigkeit, bei der die maximale Breite erreicht ist, in m/s.
    pub speed_for_max_zoom: f32,
    /// Minimale sichtbare Höhe im Verhältnis zur Breite (für sehr breite Fenster).
    pub min_height_ratio: f32,
    /// Vorausschau: Sekunden Fahrweg, um die der Fokus vorausläuft.
    pub lookahead_seconds: f32,
    /// Maximale Vorausschau in Metern.
    pub lookahead_max: f32,
    /// Dämpfung der Kamerabewegung (höher = straffer).
    pub follow_decay: f32,
    /// Dämpfung des Zooms.
    pub zoom_decay: f32,
}

impl Default for TopDownCamera {
    fn default() -> Self {
        Self {
            pitch_deg: 65.0,
            fov_deg: 30.0,
            view_width_min: 70.0,
            view_width_max: 90.0,
            speed_for_max_zoom: 38.0,
            min_height_ratio: 40.0 / 70.0,
            lookahead_seconds: 0.5,
            lookahead_max: 15.0,
            follow_decay: 4.0,
            zoom_decay: 2.0,
        }
    }
}

/// Laufender Zustand der Kamera (geglättet).
#[derive(Component, Default)]
struct CameraRig {
    focus: Vec3,
    view_width: f32,
}

fn spawn_camera(mut commands: Commands) {
    let settings = TopDownCamera::default();
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: settings.fov_deg.to_radians(),
            near: 1.0,
            far: 1000.0,
            ..default()
        }),
        settings,
        CameraRig {
            focus: Vec3::ZERO,
            view_width: settings.view_width_min,
        },
        Transform::from_xyz(0.0, 80.0, 40.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn follow_player(
    time: Res<Time>,
    sim: Res<SimState>,
    player: Query<&Transform, (With<PlayerVisual>, Without<CameraRig>)>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut cameras: Query<(&TopDownCamera, &mut CameraRig, &mut Transform)>,
) {
    let Ok(player) = player.single() else { return };
    let velocity = Vec3::from_array(sim.0.vehicle_velocity());
    let flat_velocity = Vec3::new(velocity.x, 0.0, velocity.z);
    let speed = flat_velocity.length();
    let aspect = window
        .single()
        .map(|w| w.width() / w.height().max(1.0))
        .unwrap_or(16.0 / 9.0)
        .max(0.1);
    let dt = time.delta_secs();

    for (settings, mut rig, mut transform) in &mut cameras {
        let lookahead =
            (flat_velocity * settings.lookahead_seconds).clamp_length_max(settings.lookahead_max);
        let desired_focus = player.translation + lookahead;
        if rig.focus.distance(desired_focus) > 80.0 {
            // Nach Szenenwechsel oder weitem Zurücksetzen nicht quer über die Karte gleiten.
            rig.focus = desired_focus;
        } else {
            rig.focus
                .smooth_nudge(&desired_focus, settings.follow_decay, dt);
        }

        let zoom = (speed / settings.speed_for_max_zoom).clamp(0.0, 1.0);
        let desired_width = settings.view_width_min.lerp(settings.view_width_max, zoom);
        rig.view_width
            .smooth_nudge(&desired_width, settings.zoom_decay, dt);

        let visible_height =
            (rig.view_width / aspect).max(rig.view_width * settings.min_height_ratio);
        let distance = visible_height / (2.0 * (settings.fov_deg.to_radians() * 0.5).tan());
        let pitch = settings.pitch_deg.to_radians();
        // Kamera steht südlich (+Z) des Fokus und blickt nach Norden hinunter.
        let offset = Vec3::new(0.0, pitch.sin(), pitch.cos()) * distance;
        *transform = Transform::from_translation(rig.focus + offset).looking_at(rig.focus, Vec3::Y);
    }
}
