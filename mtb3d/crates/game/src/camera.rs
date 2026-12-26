//! Ego-Kamera auf Kopfhöhe mit beruhigtem Horizont (PLAN.md, Abschnitt 3).

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;

use crate::sim_bridge::{self, BikeView, SimState};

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
    /// Augenhöhe über dem Boden im Stand in Metern.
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
    /// Anteil von Gefälle und Nicken, den der Blick übernimmt.
    pub pitch_share: f32,
    /// Dämpfung des Nickens (höher = direkter).
    pub pitch_decay: f32,
    /// Dämpfung senkrechter Stöße (höher = direkter).
    pub vertical_decay: f32,
    /// Wie weit der Blick in die Kurve vorausgeht (Anteil der Schräglage).
    pub look_into_turn: f32,
}

impl Default for EgoCamera {
    fn default() -> Self {
        Self {
            height: 1.6,
            back: 0.2,
            pitch_deg: -15.0,
            fov_deg: 62.0,
            fov_speed_deg: 6.0,
            horizon_share: 0.4,
            pitch_share: 0.75,
            pitch_decay: 7.0,
            vertical_decay: 18.0,
            look_into_turn: 0.2,
        }
    }
}

/// Tempo in m/s, ab dem das volle zusätzliche Sichtfeld gilt.
const FULL_SPEED: f32 = 14.0;

fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        // Erst nach dem Laden aktiv (siehe `scene.rs`), sonst entstehen alle Shader doppelt:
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

/// Geglättete Werte zwischen den Bildern.
#[derive(Clone, Copy)]
struct Smooth {
    y: f32,
    pitch: f32,
    look: f32,
}

fn follow(
    time: Res<Time>,
    settings: Res<EgoCamera>,
    sim: Res<SimState>,
    mut view: ResMut<BikeView>,
    mut smooth: Local<Option<Smooth>>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    if view.state.crash.is_some() {
        // Nach einem Sturz bleibt das Bild stehen und blendet ab (siehe `hud.rs`). Ein
        // taumelnder Blick wäre das sicherste Mittel gegen den Magen.
        return;
    }
    let forward = view.body.forward();
    let heading = Quat::from_rotation_y((-forward.x).atan2(-forward.z));
    let pitch = forward.y.clamp(-1.0, 1.0).asin();
    let lean = view.state.lean;
    let origin = view.body.translation;
    if std::mem::take(&mut view.teleported) {
        *smooth = None;
    }
    let s = smooth.get_or_insert(Smooth {
        y: origin.y,
        pitch,
        look: 0.0,
    });
    let dt = time.delta_secs();
    s.y.smooth_nudge(&origin.y, settings.vertical_decay, dt);
    s.pitch.smooth_nudge(&pitch, settings.pitch_decay, dt);
    s.look
        .smooth_nudge(&(lean * settings.look_into_turn), 5.0, dt);

    // Der Kopf wandert mit der vollen Schräglage zur Seite, der Horizont kippt nur teilweise.
    let above = settings.height - sim.0.spec().body.com_height;
    let head = heading * Quat::from_rotation_z(-lean) * Vec3::new(0.0, above, settings.back);
    let rotation = heading
        * Quat::from_rotation_y(-s.look)
        * Quat::from_rotation_z(-lean * settings.horizon_share)
        * Quat::from_rotation_x(s.pitch * settings.pitch_share + settings.pitch_deg.to_radians());
    let speed_part = (view.state.speed / FULL_SPEED).clamp(0.0, 1.0);

    for (mut transform, mut projection) in &mut cameras {
        transform.translation = Vec3::new(origin.x, s.y, origin.z) + head;
        transform.rotation = rotation;
        if let Projection::Perspective(p) = &mut *projection {
            p.fov = (settings.fov_deg + settings.fov_speed_deg * speed_part).to_radians();
        }
    }
}
