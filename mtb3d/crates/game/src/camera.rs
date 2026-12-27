//! Ego-Kamera auf Kopfhöhe mit beruhigtem Horizont (PLAN.md, Abschnitt 3).

use std::f32::consts::FRAC_PI_2;

use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use sim::BikeState;

use crate::sim_bridge::{self, BikeView, SimState};

pub struct EgoCameraPlugin;

impl Plugin for EgoCameraPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(EgoCamera::default())
            .init_resource::<SideView>()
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
    /// Stöße bei Landung und Sturz (0 = aus).
    pub shake: f32,
    /// Backflip: 1 = der Blick dreht ganz mit, darunter hebt und senkt er sich nur.
    pub flip_view: f32,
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
            shake: 1.0,
            flip_view: 1.0,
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

/// Landestoß: Der Kopf sackt durch und federt zurück. Stärkster Stoß in m/s, Eigenfrequenz in
/// rad/s, Dämpfungsgrad und Nicken je Meter Einsinken in Radiant.
const DIP_SPEED: f32 = 1.9;
const DIP_FREQUENCY: f32 = 22.0;
const DIP_DAMPING: f32 = 0.45;
const DIP_NOD: f32 = 0.7;
/// Aufprall in m/s, ab dem man den Stoß sieht, und Spanne bis zum stärksten.
const DIP_FROM: f32 = 1.5;
const DIP_RANGE: f32 = 5.0;
/// Sturz: So schnell klingt das Wackeln ab, in 1/s. Danach ist das Bild ohnehin schwarz.
const SHOCK_DECAY: f32 = 6.0;
/// Übergang zwischen Fahrt und Flip, in 1/s.
const FLIP_EASE: f32 = 12.0;

/// Seitenansicht am Ziel. Der Fahrer ist erst zu sehen, wenn die Kamera aus seinem Kopf heraus ist.
#[derive(Resource, Default)]
pub struct SideView {
    pub shows_rider: bool,
}

/// Abstand zum Bike und Höhe über dem Boden in Metern, Bildwinkel in Grad.
const SIDE_DISTANCE: f32 = 3.7;
const SIDE_HEIGHT: f32 = 1.25;
const SIDE_FOV: f32 = 46.0;
/// So weit darf die Kamera von der Bahnmitte weg, in Metern. Die Banden stehen bei 5 m.
const SIDE_LIMIT: f32 = 4.3;
/// Die Kamera weicht erst nach hinten aus und schwenkt dann um die Nase des Bikes nach vorn, bis
/// der Zielbogen dahinter steht. Zeiten in Sekunden, Winkel in Grad: 0 = hinter dem Bike.
const PULL_BACK: f32 = 0.7;
const SWING: std::ops::Range<f32> = 0.45..2.5;
const SWING_DEG: f32 = 163.0;
/// Dort ist die Kamera aus dem Helm heraus.
const CLEAR_OF_HEAD: f32 = 0.14;
/// Im Stand rückt das Bike nach rechts, links steht dann das Ergebnis. In Grad.
const MAKE_ROOM_DEG: f32 = 9.0;

/// Gedächtnis der Kamera.
#[derive(Default)]
pub struct Memory {
    /// Zeit seit Beginn der Seitenansicht und seit dem Stillstand.
    side_time: f32,
    still_time: f32,
    /// Seite, über die die Kamera schwenkt: 1 = rechts der Bahn, −1 = links.
    swing_side: f32,
    smooth: Option<Smooth>,
    /// Blick ohne Stöße und Lage des Kopfs zur Bikemitte.
    base: Transform,
    head: Vec3,
    /// Rest vom Übergang in den Flip oder heraus.
    flipping: bool,
    turn_left: Quat,
    head_left: Vec3,
    landings: u32,
    dip: f32,
    dip_speed: f32,
    crashed: bool,
    shock: f32,
    shock_time: f32,
}

impl Memory {
    /// Stöße von Landung und Sturz, als Versatz nach oben und Drehung.
    fn jolt(&mut self, state: &BikeState, dt: f32) -> (f32, Quat) {
        if state.landings > self.landings {
            let hard = ((state.last_landing_speed - DIP_FROM) / DIP_RANGE).clamp(0.0, 1.0);
            self.dip_speed -= hard * DIP_SPEED;
        }
        self.landings = state.landings;
        let crashed = state.crash.is_some();
        if crashed && !self.crashed {
            self.shock = (state.crash_impact / 8.0).clamp(0.35, 1.0);
            self.shock_time = 0.0;
        }
        self.crashed = crashed;

        // Bei langen Bildern würde die Feder sonst aufschaukeln.
        let step = dt.min(1.0 / 30.0);
        self.dip_speed -= (DIP_FREQUENCY * DIP_FREQUENCY * self.dip
            + 2.0 * DIP_DAMPING * DIP_FREQUENCY * self.dip_speed)
            * step;
        self.dip += self.dip_speed * step;
        self.shock *= (-SHOCK_DECAY * dt).exp();
        self.shock_time += dt;
        let wave = |hz: f32, phase: f32| self.shock * (self.shock_time * hz + phase).sin();
        (
            self.dip + 0.05 * wave(43.0, 0.0),
            Quat::from_rotation_x(self.dip * DIP_NOD + 0.05 * wave(31.0, 1.0))
                * Quat::from_rotation_z(0.07 * wave(37.0, 0.5)),
        )
    }
}

pub fn follow(
    time: Res<Time>,
    settings: Res<EgoCamera>,
    sim: Res<SimState>,
    mut view: ResMut<BikeView>,
    mut memory: Local<Memory>,
    mut side_view: ResMut<SideView>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<Camera3d>>,
) {
    let m = &mut *memory;
    let dt = time.delta_secs();
    if std::mem::take(&mut view.teleported) {
        *m = Memory {
            landings: view.state.landings,
            ..default()
        };
    }
    // Nach einem Sturz bleibt der Blick stehen, wackelt kurz und blendet ab (siehe `hud.rs`). Ein
    // taumelnder Blick wäre das sicherste Mittel gegen den Magen.
    if view.state.crash.is_none() {
        look(m, &settings, &sim, &view, dt);
    }
    let (lift, shake) = m.jolt(&view.state, dt);
    let speed_part = (view.state.speed / FULL_SPEED).clamp(0.0, 1.0);
    let side = side_look(m, &sim, &view, dt);
    side_view.shows_rider =
        side.is_some_and(|(at, _)| at.translation.distance(m.base.translation) > CLEAR_OF_HEAD);

    for (mut transform, mut projection) in &mut cameras {
        transform.translation = m.base.translation + Vec3::Y * lift * settings.shake;
        transform.rotation = m.base.rotation * Quat::IDENTITY.slerp(shake, settings.shake.min(1.0));
        if view.state.crash.is_none()
            && let Projection::Perspective(p) = &mut *projection
        {
            p.fov = (settings.fov_deg + settings.fov_speed_deg * speed_part).to_radians();
            if let Some((_, share)) = side {
                p.fov = p.fov.lerp(SIDE_FOV.to_radians(), share);
            }
        }
        if let Some((at, _)) = side {
            *transform = at;
        }
    }
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Blick von der Seite während des Drifts am Ziel und wie weit der Wechsel dorthin schon ist.
fn side_look(m: &mut Memory, sim: &SimState, view: &BikeView, dt: f32) -> Option<(Transform, f32)> {
    let drift = view.state.drift.filter(|_| view.state.crash.is_none())?;
    let right = Vec3::from_array(drift.right);
    if m.side_time == 0.0 {
        // Um die Nase herum, außer das Bike rutscht dort zu nah an der Bande.
        let across = sim.0.progress().1 + 0.4 * Vec3::from_array(sim.0.velocity()).dot(right);
        let crowded = across * drift.side > 1.5;
        m.swing_side = if crowded { -drift.side } else { drift.side };
    }
    m.side_time += dt;
    if drift.stopped.is_some() {
        m.still_time += dt;
    }
    let share = ease(m.side_time / PULL_BACK);
    let swing = ease((m.side_time - SWING.start) / (SWING.end - SWING.start));
    // Im Stand wandert die Kamera langsam weiter.
    let angle = (SWING_DEG * swing + 1.2 * m.still_time.min(12.0)).to_radians();
    let travel = Vec3::from_array(drift.travel);
    let beside = travel.cross(Vec3::Y) * m.swing_side;
    let ground = view.body.translation - Vec3::Y * sim.0.spec().body.com_height;
    let away = beside * angle.sin() - travel * angle.cos();
    let mut at = ground + away * SIDE_DISTANCE + Vec3::Y * SIDE_HEIGHT;
    // Vor den Banden bleiben, auch wenn das Bike weit außen rutscht.
    let across = drift.lane + (at - Vec3::from_array(drift.stop)).dot(right);
    at += right * (across.clamp(-SIDE_LIMIT, SIDE_LIMIT) - across);
    let room = MAKE_ROOM_DEG.to_radians() * ease(m.still_time / 1.2);
    let aim = Transform::from_translation(at).looking_at(ground + Vec3::Y * 0.88, Vec3::Y);
    let rotation = Quat::from_rotation_y(room) * aim.rotation;
    let ego = m.base;
    Some((
        Transform {
            translation: ego.translation.lerp(at, share),
            rotation: ego.rotation.slerp(rotation, share),
            ..default()
        },
        share,
    ))
}

/// Blick des Fahrers ohne Stöße.
fn look(m: &mut Memory, settings: &EgoCamera, sim: &SimState, view: &BikeView, dt: f32) {
    let forward = view.body.forward();
    let pitch = forward.y.clamp(-1.0, 1.0).asin();
    let lean = view.state.lean;
    let origin = view.body.translation;
    let s = m.smooth.get_or_insert(Smooth {
        y: origin.y,
        pitch,
        look: 0.0,
    });
    s.y.smooth_nudge(&origin.y, settings.vertical_decay, dt);
    s.pitch.smooth_nudge(&pitch, settings.pitch_decay, dt);
    s.look
        .smooth_nudge(&(lean * settings.look_into_turn), 5.0, dt);

    let above = settings.height - sim.0.spec().body.com_height;
    let gaze = Quat::from_rotation_x(settings.pitch_deg.to_radians());
    let (head, rotation) = if let Some(turned) = view.state.flip {
        // Kopfüber zeigt das Vorderrad nach hinten, nur die Querachse verrät noch den Kurs.
        let right = view.body.right();
        let heading = Quat::from_rotation_y((-right.z).atan2(right.x));
        let pitch = if settings.flip_view >= 1.0 {
            forward.y.atan2(view.body.up().y)
        } else {
            // Ruhiger: Der Blick hebt und senkt sich nur, das Bike dreht sich mit dem Kopf.
            settings.flip_view * FRAC_PI_2 * turned.sin()
        };
        (
            // Hier ohne beruhigte Höhe, sonst wandert der Kopf vom Lenker weg.
            view.body.rotation * Vec3::new(0.0, above, settings.back),
            heading * Quat::from_rotation_x(pitch) * gaze,
        )
    } else {
        let heading = Quat::from_rotation_y((-forward.x).atan2(-forward.z));
        // Der Kopf wandert mit der vollen Schräglage zur Seite, der Horizont kippt nur teilweise.
        (
            heading * Quat::from_rotation_z(-lean) * Vec3::new(0.0, above, settings.back)
                + Vec3::Y * (s.y - origin.y),
            heading
                * Quat::from_rotation_y(-s.look)
                * Quat::from_rotation_z(-lean * settings.horizon_share)
                * Quat::from_rotation_x(s.pitch * settings.pitch_share)
                * gaze,
        )
    };
    let flipping = view.state.flip.is_some();
    if flipping != m.flipping {
        m.flipping = flipping;
        m.turn_left = m.base.rotation * rotation.inverse();
        m.head_left = m.head - head;
    }
    let ease = 1.0 - (-FLIP_EASE * dt).exp();
    m.turn_left = m.turn_left.slerp(Quat::IDENTITY, ease);
    m.head_left *= 1.0 - ease;
    m.head = head + m.head_left;
    m.base = Transform {
        translation: origin + m.head,
        rotation: m.turn_left * rotation,
        ..default()
    };
}
