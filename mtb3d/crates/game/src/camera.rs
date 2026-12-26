//! Ego-Kamera auf Kopfhöhe mit beruhigtem Horizont (PLAN.md, Abschnitt 3).

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

use crate::sim_bridge::{self, BikeView};

pub struct EgoCameraPlugin;

impl Plugin for EgoCameraPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(EgoCamera::default())
            .add_systems(Startup, spawn_camera)
            .add_systems(
                RunFixedMainLoop,
                follow
                    .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop)
                    .after(sim_bridge::interpolate),
            );
    }
}

/// Einstellungen der Kamera, im Entwicklermodus über F2 änderbar.
#[derive(Resource, Clone, Copy, Debug)]
pub struct EgoCamera {
    /// Augenhöhe über dem Boden in Metern.
    pub height: f32,
    /// Abstand der Augen hinter der Bikemitte in Metern.
    pub back: f32,
    /// Blickneigung in Grad, negativ = nach unten.
    pub pitch_deg: f32,
    /// Senkrechtes Sichtfeld in Grad (62° entsprechen bei 16:9 rund 94° waagerecht).
    pub fov_deg: f32,
    /// Zusätzliches Sichtfeld bei hohem Tempo in Grad.
    pub fov_speed_deg: f32,
    /// Anteil der Schräglage, den der Horizont übernimmt (0 = immer waagerecht).
    pub horizon_share: f32,
    /// Dämpfung senkrechter Stöße (höher = direkter).
    pub vertical_decay: f32,
}

impl Default for EgoCamera {
    fn default() -> Self {
        Self {
            height: 1.6,
            back: 0.2,
            pitch_deg: -17.0,
            fov_deg: 62.0,
            fov_speed_deg: 6.0,
            horizon_share: 0.4,
            vertical_decay: 18.0,
        }
    }
}

/// Tempo in m/s, ab dem das volle zusätzliche Sichtfeld gilt.
const FULL_SPEED: f32 = 14.0;

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        // Erst nach dem Laden aktiv (siehe `probe.rs`), sonst entstehen alle Shader doppelt:
        // einmal ohne und einmal mit Himmel, Umgebungslicht und Nebel.
        Camera {
            is_active: false,
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            near: 0.08,
            far: 1500.0,
            ..default()
        }),
        // Kommt ohne die großen Farbtabellen aus, die TonyMcMapface und AgX brauchen.
        Tonemapping::AcesFitted,
    ));
}

fn follow(
    time: Res<Time>,
    settings: Res<EgoCamera>,
    view: Res<BikeView>,
    mut smooth_y: Local<Option<f32>>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    let ground = &view.ground;
    let y = smooth_y.get_or_insert(ground.translation.y);
    if (*y - ground.translation.y).abs() > 3.0 {
        *y = ground.translation.y;
    }
    y.smooth_nudge(
        &ground.translation.y,
        settings.vertical_decay,
        time.delta_secs(),
    );

    // Der Kopf wandert mit der vollen Schräglage zur Seite, der Horizont kippt nur teilweise.
    let lean = Quat::from_rotation_z(-view.lean);
    let head = ground.rotation * (lean * Vec3::new(0.0, settings.height, settings.back));
    let rotation = ground.rotation
        * Quat::from_rotation_z(-view.lean * settings.horizon_share)
        * Quat::from_rotation_x(settings.pitch_deg.to_radians());
    let speed_part = (view.speed / FULL_SPEED).clamp(0.0, 1.0);

    for (mut transform, mut projection) in &mut cameras {
        transform.translation = Vec3::new(ground.translation.x, *y, ground.translation.z) + head;
        transform.rotation = rotation;
        if let Projection::Perspective(p) = &mut *projection {
            p.fov = (settings.fov_deg + settings.fov_speed_deg * speed_part).to_radians();
        }
    }
}
