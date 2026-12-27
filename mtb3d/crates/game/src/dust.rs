//! Staub und Erdkrümel, die das Vorderrad hochwirft: beim Fahren, Rutschen und Landen.
//!
//! Nur Darstellung. Alle Teilchen liegen in einem einzigen Netz, das je Bild neu entsteht. Das
//! kostet einen Zeichenaufruf statt vieler Objekte.

use std::f32::consts::TAU;

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use sim::track::start::Start;

use crate::camera;
use crate::menu::{self, Screen};
use crate::scene::LoadInfo;
use crate::sim_bridge::{BikeView, SimState};

pub struct DustPlugin;

impl Plugin for DustPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "dust.wesl");
        app.add_plugins(MaterialPlugin::<DustMaterial>::default())
            .insert_resource(Dust::default())
            .add_systems(Startup, spawn)
            .add_systems(
                RunFixedMainLoop,
                (throw.run_if(not(menu::is_title)), draw)
                    .chain()
                    .in_set(RunFixedMainLoopSystems::AfterFixedMainLoop)
                    .after(camera::follow),
            );
    }
}

/// Mehr Teilchen gibt es nie gleichzeitig.
const MAX: usize = 192;
/// Aufstandspunkt des Vorderrads vor der Bikemitte, in Metern.
const FRONT: f32 = 0.62;
/// Ab diesem Tempo fliegt Erde, in m/s.
const MIN_SPEED: f32 = 4.0;
/// Farben im Licht der Szene, linear: heller Staub und dunkle Krümel.
const CLOUD: Vec3 = Vec3::new(0.36, 0.26, 0.17);
const CRUMB: Vec3 = Vec3::new(0.15, 0.098, 0.06);

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default)]
struct DustMaterial {}

impl Material for DustMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://game/dust.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }
}

struct Particle {
    pos: Vec3,
    velocity: Vec3,
    age: f32,
    life: f32,
    size: f32,
    /// Wachstum in Metern je Sekunde.
    grow: f32,
    color: Vec3,
    /// Deckkraft in der Mitte. Über 1: fester Krümel.
    alpha: f32,
    /// Anteil der Schwerkraft.
    weight: f32,
    /// Drehung im Bild in Radiant und je Sekunde, Höhe zu Breite.
    turn: f32,
    spin: f32,
    aspect: f32,
}

#[derive(Resource, Default)]
struct Dust {
    particles: Vec<Particle>,
    /// Angesparte Bruchteile von Krümeln und Wolken.
    crumbs: f32,
    clouds: f32,
    landings: u32,
    seed: u32,
}

impl Dust {
    /// Zufallszahl von `low` bis `high`.
    fn random(&mut self, low: f32, high: f32) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        low + (high - low) * (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Wirft ein Teilchen vom Rad nach vorn und zur Seite. `force`: 0 = sanft, 1 = kräftig.
    fn emit(&mut self, wheel: &Transform, speed: f32, force: f32, crumb: bool) {
        if self.particles.len() >= MAX {
            return;
        }
        let side = if self.random(-1.0, 1.0) < 0.0 {
            -1.0
        } else {
            1.0
        };
        let out = side * self.random(0.4, 1.2 + 1.6 * force);
        // Nur was mindestens so schnell fliegt wie das Bike, kommt ins Bild.
        let ahead = speed * self.random(1.0, 1.25) + self.random(0.2, 0.8 + force);
        let up = self.random(2.0, 3.8 + 1.6 * force);
        let velocity = wheel.right() * out + wheel.forward() * ahead + Vec3::Y * up;
        let pos = wheel.translation + wheel.right() * side * self.random(0.02, 0.12);
        let shade = self.random(0.75, 1.2);
        let particle = if crumb {
            Particle {
                pos,
                velocity,
                age: 0.0,
                life: self.random(0.5, 0.9),
                size: self.random(0.008, 0.024),
                grow: 0.0,
                color: CRUMB * shade,
                alpha: 6.0,
                weight: 1.0,
                turn: self.random(0.0, TAU),
                spin: self.random(-9.0, 9.0),
                aspect: self.random(0.5, 0.95),
            }
        } else {
            Particle {
                pos,
                velocity: velocity * Vec3::new(1.0, 0.6, 1.0),
                age: 0.0,
                life: self.random(0.5, 0.9),
                size: self.random(0.1, 0.2),
                grow: self.random(0.7, 1.2),
                color: CLOUD * shade,
                alpha: 0.2 + 0.3 * force,
                weight: 0.05,
                turn: self.random(0.0, TAU),
                spin: self.random(-0.6, 0.6),
                aspect: self.random(0.7, 1.0),
            }
        };
        self.particles.push(particle);
    }
}

impl Dust {
    /// Drift am Ziel: Beide Räder schieben Erde und Staub in Fahrtrichtung vor sich her.
    fn spray(&mut self, view: &BikeView, below: f32, travel: Vec3, dt: f32) {
        let speed = view.state.slide.hypot(view.state.speed);
        let slide = (view.state.slide.abs() / 5.0).min(1.0);
        self.crumbs = (self.crumbs + 150.0 * slide * dt).min(12.0);
        self.clouds = (self.clouds + 42.0 * slide * dt).min(6.0);
        while self.crumbs >= 1.0 || self.clouds >= 1.0 {
            let crumb = self.crumbs >= 1.0;
            let store = if crumb {
                &mut self.crumbs
            } else {
                &mut self.clouds
            };
            *store -= 1.0;
            // Das Hinterrad rutscht weiter und wirft mehr.
            let along = if self.random(0.0, 1.0) < 0.35 {
                -FRONT
            } else {
                FRONT
            };
            let place = Vec3::new(0.0, 0.03 - below, along + self.random(-0.12, 0.12));
            let wheel = Transform::from_translation(view.body.transform_point(place))
                .looking_to(travel, Vec3::Y);
            self.emit(&wheel, speed * 0.75, 0.2 + 0.6 * slide, crumb);
        }
    }
}

#[derive(Component)]
struct DustMesh;

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<DustMaterial>>,
) {
    commands.spawn((
        DustMesh,
        Mesh3d(meshes.add(mesh(&[], &Transform::default()))),
        MeshMaterial3d(materials.add(DustMaterial::default())),
        Transform::default(),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

/// Neue Teilchen und Bewegung der alten.
fn throw(
    time: Res<Time>,
    view: Res<BikeView>,
    sim: Res<SimState>,
    screen: Res<Screen>,
    mut dust: ResMut<Dust>,
) {
    let dt = time.delta_secs();
    if dt == 0.0 {
        return;
    }
    let dust = &mut *dust;
    for p in &mut dust.particles {
        p.age += dt;
        p.velocity.y -= sim::GRAVITY * p.weight * dt;
        // Staub bremst die Luft stark, Krümel kaum.
        p.velocity *= 1.0 - (if p.weight < 0.5 { 1.2 } else { 0.25 } * dt).min(1.0);
        p.pos += p.velocity * dt;
        p.size += p.grow * dt;
        p.turn += p.spin * dt;
    }
    dust.particles.retain(|p| p.age < p.life);

    let state = &view.state;
    let landed = state.landings > dust.landings;
    dust.landings = state.landings;
    // Auf dem Holz der Startrampe staubt nichts.
    let on_wood = |start: &Start| sim.0.progress().0 < start.end();
    if state.crash.is_some()
        || !state.grounded
        || *screen == Screen::Result
        || sim.0.course().start.as_ref().is_some_and(on_wood)
    {
        return;
    }
    let below = sim.0.spec().body.com_height - state.crouch;
    let wheel = Transform {
        translation: view
            .body
            .transform_point(Vec3::new(0.0, 0.03 - below, -FRONT)),
        ..view.body
    };
    if let Some(drift) = state.drift {
        if drift.stopped.is_none() {
            dust.spray(&view, below, Vec3::from_array(drift.travel), dt);
        }
        return;
    }
    let speed = state.speed;
    if landed {
        let force = ((state.last_landing_speed - 1.0) / 5.0).clamp(0.0, 1.0);
        for i in 0..(8.0 + 26.0 * force) as u32 {
            dust.emit(&wheel, speed, force, i % 3 != 0);
        }
    }
    if speed < MIN_SPEED {
        return;
    }
    let fast = (speed / 14.0).min(1.3);
    let slide = (state.slide.abs() / 3.0).min(1.0);
    // Am Ende des Bremsens steckt mehr Druck auf dem Vorderrad, das reißt Erde los.
    let load = (state.compression[0] / 0.1).clamp(0.3, 1.6);
    dust.crumbs = (dust.crumbs + dt * (48.0 * fast * fast * load + 40.0 * slide)).min(6.0);
    dust.clouds = (dust.clouds + dt * (14.0 * fast * load + 24.0 * slide)).min(4.0);
    while dust.crumbs >= 1.0 {
        dust.crumbs -= 1.0;
        dust.emit(&wheel, speed, 0.3 * fast + 0.5 * slide, true);
    }
    while dust.clouds >= 1.0 {
        dust.clouds -= 1.0;
        dust.emit(&wheel, speed, 0.6 * slide, false);
    }
}

/// Richtet alle Teilchen zur Kamera aus. Beim Laden bleibt das leere Netz sichtbar, damit der
/// Shader hinter dem Ladebildschirm fertig wird.
fn draw(
    load: Res<LoadInfo>,
    dust: Res<Dust>,
    camera: Single<&Transform, (With<Camera3d>, Without<DustMesh>)>,
    target: Single<(&Mesh3d, &mut Visibility), With<DustMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let (handle, mut visibility) = target.into_inner();
    let show = !dust.particles.is_empty() || load.ready_ms.is_none();
    visibility.set_if_neq(if show {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    if !dust.particles.is_empty() {
        let _ = meshes.insert(&handle.0, mesh(&dust.particles, &camera));
    }
}

/// Ein Netz mit fester Größe, damit die Grafikkarte den Platz wiederverwendet. Freie Plätze sind
/// Vierecke ohne Fläche.
fn mesh(particles: &[Particle], camera: &Transform) -> Mesh {
    let mut positions = vec![[0.0f32; 3]; MAX * 4];
    let mut colors = vec![[0.0f32; 4]; MAX * 4];
    let uvs: Vec<[f32; 2]> = (0..MAX)
        .flat_map(|_| [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])
        .collect();
    let indices = (0..MAX as u32)
        .flat_map(|i| [0, 2, 1, 0, 3, 2].map(|k| i * 4 + k))
        .collect();
    for (i, p) in particles.iter().enumerate() {
        let (sin, cos) = p.turn.sin_cos();
        let right = (camera.right() * cos + camera.up() * sin) * p.size;
        let up = (camera.up() * cos - camera.right() * sin) * p.size * p.aspect;
        let corners = [-right + up, right + up, right - up, -right - up];
        let left = 1.0 - p.age / p.life;
        // Direkt vor den Augen wäre ein Teilchen nur ein Fleck. Wolken bleiben auch vor den Armen
        // weg, dort sähe man ihre Schnittkante.
        let (from, over) = if p.alpha > 1.0 {
            (0.35, 0.5)
        } else {
            (0.9, 0.8)
        };
        let near = ((p.pos.distance(camera.translation) - from) / over).clamp(0.0, 1.0);
        let alpha = p.alpha * (left * 2.0).min(1.0) * near * (p.age * 14.0).min(1.0);
        for (k, corner) in corners.into_iter().enumerate() {
            positions[i * 4 + k] = (p.pos + corner).to_array();
            colors[i * 4 + k] = p.color.extend(alpha).to_array();
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}
