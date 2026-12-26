//! Szene: Strecke mit Bodentextur, Bäume, Himmel, Sonne, Nebel und der Ladevorgang.
//!
//! Der Boden mischt vier Texturen nach den Anteilen aus `track`. Bäume bestehen noch aus
//! Grundkörpern, deshalb stehen hier noch Zahlen im Code (Phase 3).

use bevy::asset::{LoadState, RenderAssetUsages};
use bevy::camera::visibility::VisibilityRange;
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, EnvironmentMapLight, Skybox,
};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::time::Instant;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

use sim::track::course::SurfaceMesh;

use crate::look::{GroundMaterial, GroundShader, TrailMaterial, trail_material};
use crate::sim_bridge::SimState;
use crate::tracks::CourseRevision;
use crate::{gpu_wait, mips};

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DirectionalLightShadowMap { size: 2048 })
            .insert_resource(Variant::ALL[0])
            .insert_resource(LoadInfo {
                started_ms: since_page_start_ms(),
                ..default()
            })
            .insert_resource(LoadStage::Files)
            .add_systems(Startup, setup)
            .add_systems(
                Update,
                (
                    finish_loading.run_if(resource_equals(LoadStage::Files)),
                    warm_up.run_if(|s: Res<LoadStage>| {
                        matches!(*s, LoadStage::WarmUp { .. } | LoadStage::WaitForGpu { .. })
                    }),
                    apply_variant.run_if(resource_changed::<Variant>),
                    spawn_ground.run_if(resource_changed::<CourseRevision>),
                    spawn_trees.run_if(trees_outdated),
                ),
            );
    }
}

/// Umgebungslicht, etwas heller als der Himmel selbst, damit Schatten Zeichnung behalten.
const ENV_INTENSITY: f32 = 800.0;
const SKY_BRIGHTNESS: f32 = 1_500.0;
/// Belichtung der Bevy-Kamera (EV100 9,7): Der Nebel rechnet erst nach der Belichtung.
const EXPOSURE: f32 = 1.0 / 998.0;
/// Dunstfarbe am Horizont, linear (aus `env.json`).
const HAZE: Vec3 = Vec3::new(0.3153, 0.355, 0.4344);
/// Aufhellung des Dunstes zur Sonne hin, wie im Himmelsbild (aus `env.json`).
const HAZE_GLOW: Vec3 = Vec3::new(0.3, 0.2, 0.1);
const HAZE_GLOW_EXPONENT: f32 = 8.0;
/// Richtung zur Sonne: Himmelsrichtung wie im Bild, aber 20° statt 13° hoch. Bei 13° liegt der
/// halbe Trail im Schatten.
const SUN_DIRECTION: Vec3 = Vec3::new(0.5523, 0.342, -0.7602);
const SUN_COLOR: LinearRgba = LinearRgba::rgb(1.0, 0.74, 0.46);
const SUN_ILLUMINANCE: f32 = 10_500.0;
/// Ab hier lässt der Dunst noch 5 % durch, in Metern.
const FOG_DISTANCE: f32 = 260.0;
/// Bäume und Zuschauer hinter diesem Abstand entfallen, der Dunst verdeckt sie zu 98 %.
pub const DRAW_DISTANCE: f32 = 300.0;
/// Reichweite der Echtzeitschatten in Metern (nur eine Kaskade in WebGL2).
const SHADOW_DISTANCE: f32 = 45.0;
/// Schichten im Stapel der Bodentexturen: Erde, Steine, Laub, Moos.
const GROUND_LAYERS: u32 = 4;
/// Höhe des Baummodells in Metern, wird auf die Höhe aus den Traildaten skaliert.
const TREE_MODEL_HEIGHT: f32 = 9.5;

/// Eine Grafikeinstellung. Die Messfahrt vergleicht alle miteinander.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Variant {
    pub name: &'static str,
    /// Blattwerk aus Karten mit Alpha-Maske statt aus Kegeln.
    pub leaf_cards: bool,
    pub shadows: bool,
    pub bloom: bool,
}

const BASE: Variant = Variant {
    name: "Referenz: alles an",
    leaf_cards: true,
    shadows: true,
    bloom: true,
};

impl Variant {
    pub const ALL: [Self; 4] = [
        BASE,
        Self {
            name: "ohne Schatten",
            shadows: false,
            ..BASE
        },
        Self {
            name: "ohne Bloom",
            bloom: false,
            ..BASE
        },
        Self {
            name: "einfache Bäume",
            leaf_cards: false,
            ..BASE
        },
    ];
}

/// Ablauf beim Start: Dateien laden, dann alle Shader hinter dem Ladebildschirm übersetzen.
/// Unter Windows (Direct3D 11) dauert das viele Sekunden und hält das Bild an.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
enum LoadStage {
    Files,
    WarmUp {
        frames: u32,
        calm: u32,
    },
    /// Das Programm läuft flüssig, die Grafikkarte arbeitet noch (seit dieser Zeit in ms).
    WaitForGpu {
        since: f64,
    },
    Ready,
}

/// So viele flüssige Bilder in Folge beenden das Vorbereiten ...
const CALM_FRAMES: u32 = 8;
/// ... spätestens ist nach so vielen Bildern Schluss (sehr langsame Geräte).
const MAX_WARMUP_FRAMES: u32 = 90;

/// So lange wird höchstens auf die Grafikkarte gewartet, in Millisekunden.
const MAX_GPU_WAIT_MS: f64 = 60_000.0;

/// Probebaum mit Blattwerk, der nur während des Vorbereitens vor der Kamera steht.
#[derive(Component)]
struct WarmUpOnly;

/// Messwerte vom Laden, für HUD und Messfahrt.
#[derive(Resource, Default)]
pub struct LoadInfo {
    /// Zeit vom Seitenaufruf bis zum Programmstart (Download und Übersetzen) in Millisekunden.
    pub started_ms: f64,
    /// Zeit vom Seitenaufruf bis zum fertigen Bild in Millisekunden.
    pub ready_ms: Option<f64>,
    /// Rechenzeit für die Mipmaps der Bodentexturen in Millisekunden.
    pub mips_ms: f64,
    /// Dauer des Vorbereitens (vor allem Shader übersetzen) in Millisekunden.
    pub warmup_ms: f64,
    /// Zusätzliche Wartezeit, bis die Grafikkarte wirklich fertig war, in Millisekunden.
    pub gpu_ms: f64,
    pub failed: bool,
}

impl LoadInfo {
    pub fn summary(&self) -> String {
        match self.ready_ms {
            _ if self.failed => "Texturen konnten nicht geladen werden".into(),
            None => "lädt Texturen …".into(),
            Some(ms) => format!(
                "bereit nach {:.1} s, davon Download und Start {:.1} s, Shader {:.1} + {:.1} s, Mipmaps {:.0} ms",
                ms / 1000.0,
                self.started_ms / 1000.0,
                self.warmup_ms / 1000.0,
                self.gpu_ms / 1000.0,
                self.mips_ms
            ),
        }
    }
}

#[derive(Resource)]
pub struct SceneAssets {
    /// Bodentexturen: Farbe, Normalen mit Höhe.
    ground: [Handle<Image>; 2],
    ground_material: Handle<GroundMaterial>,
    sky: Handle<Image>,
    diffuse: Handle<Image>,
    specular: Handle<Image>,
    leaves: Handle<TrailMaterial>,
    solid: Handle<TrailMaterial>,
    signs: Handle<Image>,
    /// Alles am Ziel. Dieselbe Shaderfassung wie `leaves`, damit nichts nachgeladen werden muss.
    pub signs_material: Handle<TrailMaterial>,
}

#[derive(Component)]
struct SceneTree;

/// Trailband und Gelände der laufenden Strecke.
#[derive(Component)]
struct SceneGround;

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<TrailMaterial>>,
    grounds: Res<Assets<GroundMaterial>>,
) {
    let load = |file: &str, is_srgb: bool| -> Handle<Image> {
        assets
            .load_builder()
            .with_settings(move |s: &mut ImageLoaderSettings| {
                s.is_srgb = is_srgb;
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    anisotropy_clamp: 8,
                    ..default()
                });
            })
            .load(format!("textures/ground_{file}.jpg"))
    };
    let ground = [load("color", true), load("shape", false)];

    commands.spawn((
        DirectionalLight {
            color: SUN_COLOR.into(),
            illuminance: SUN_ILLUMINANCE,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: 0.1,
            maximum_distance: SHADOW_DISTANCE,
            ..default()
        }
        .build(),
        Transform::default().looking_to(-SUN_DIRECTION, Vec3::Y),
    ));

    let mut leaf_image = leaf_texture();
    mips::generate(&mut leaf_image);
    commands.insert_resource(SceneAssets {
        ground,
        // Entsteht erst, wenn die Texturen geladen und zu Stapeln umgebaut sind.
        ground_material: grounds.reserve_handle(),
        sky: assets.load("env/sky.jpg"),
        signs: assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| {
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    anisotropy_clamp: 8,
                    ..ImageSamplerDescriptor::linear()
                });
            })
            .load("textures/signs.jpg"),
        signs_material: materials.reserve_handle(),
        diffuse: assets.load("env/diffuse.ktx2"),
        specular: assets.load("env/specular.ktx2"),
        leaves: materials.add(trail_material(StandardMaterial {
            base_color_texture: Some(images.add(leaf_image)),
            alpha_mode: AlphaMode::Mask(0.4),
            double_sided: true,
            cull_mode: None,
            perceptual_roughness: 0.9,
            ..default()
        })),
        solid: materials.add(trail_material(StandardMaterial {
            perceptual_roughness: 0.95,
            ..default()
        })),
    });
}

/// Wartet auf alle Dateien, rechnet Mipmaps und schaltet Himmel, Umgebungslicht und Nebel ein.
#[allow(clippy::too_many_arguments)]
fn finish_loading(
    mut commands: Commands,
    server: Res<AssetServer>,
    scene: Res<SceneAssets>,
    mut images: ResMut<Assets<Image>>,
    mut info: ResMut<LoadInfo>,
    mut stage: ResMut<LoadStage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut grounds: ResMut<Assets<GroundMaterial>>,
    mut materials: ResMut<Assets<TrailMaterial>>,
    course: Res<CourseRevision>,
    mut cameras: Query<(Entity, &mut Camera), With<Camera3d>>,
) {
    let all =
        scene
            .ground
            .iter()
            .chain([&scene.sky, &scene.diffuse, &scene.specular, &scene.signs]);
    // Der Trail muss stehen, damit auch er hinter dem Ladebildschirm einmal gezeichnet wird.
    let mut waiting = course.0 == 0;
    for handle in all {
        match server.load_state(handle) {
            LoadState::Loaded => {}
            LoadState::Failed(err) => {
                if !info.failed {
                    error!("Datei fehlt: {err}");
                    info.failed = true;
                }
                return;
            }
            _ => waiting = true,
        }
    }
    if waiting {
        return;
    }

    let start = Instant::now();
    for handle in &scene.ground {
        let ready = images.get_mut(handle).is_some_and(|mut i| {
            i.reinterpret_stacked_2d_as_array(GROUND_LAYERS).is_ok() && mips::generate(&mut i)
        });
        if !ready {
            warn!("Bodentexturen konnten nicht vorbereitet werden");
        }
    }
    let [color, shape] = scene.ground.clone();
    let ground = GroundMaterial {
        base: StandardMaterial {
            perceptual_roughness: 0.95,
            // Trockener Waldboden: weniger Glanz, sonst glitzert er im Gegenlicht.
            reflectance: 0.2,
            ..default()
        },
        extension: GroundShader { color, shape },
    };
    let _ = grounds.insert(&scene.ground_material, ground);
    if let Some(mut signs) = images.get_mut(&scene.signs) {
        mips::generate(&mut signs);
    }
    let _ = materials.insert(
        &scene.signs_material,
        trail_material(StandardMaterial {
            base_color_texture: Some(scene.signs.clone()),
            alpha_mode: AlphaMode::Mask(0.4),
            double_sided: true,
            cull_mode: None,
            perceptual_roughness: 0.8,
            ..default()
        }),
    );
    info.mips_ms = start.elapsed().as_secs_f64() * 1000.0;

    if let Some(mut sky) = images.get_mut(&scene.sky) {
        // Die JPEG-Datei enthält die sechs Würfelseiten übereinander.
        if sky.reinterpret_stacked_2d_as_array(6).is_ok() {
            sky.texture_view_descriptor = Some(TextureViewDescriptor {
                dimension: Some(TextureViewDimension::Cube),
                ..default()
            });
        }
    }
    for (camera, mut settings) in &mut cameras {
        settings.is_active = true;
        commands.entity(camera).insert((
            Skybox {
                image: Some(scene.sky.clone()),
                brightness: SKY_BRIGHTNESS,
                ..default()
            },
            EnvironmentMapLight {
                diffuse_map: scene.diffuse.clone(),
                specular_map: scene.specular.clone(),
                intensity: ENV_INTENSITY,
                ..default()
            },
            DistanceFog {
                color: Color::LinearRgba(LinearRgba::from_vec3(HAZE * SKY_BRIGHTNESS * EXPOSURE)),
                // Der Shader multipliziert mit dem Sonnenlicht, das hier herausgerechnet wird.
                directional_light_color: Color::LinearRgba(LinearRgba::from_vec3(
                    HAZE_GLOW * SKY_BRIGHTNESS / (SUN_COLOR.to_vec3() * SUN_ILLUMINANCE),
                )),
                directional_light_exponent: HAZE_GLOW_EXPONENT,
                falloff: FogFalloff::from_visibility_squared(FOG_DISTANCE),
            },
        ));
    }
    commands.spawn((
        WarmUpOnly,
        Mesh3d(meshes.add(leaf_cards_mesh())),
        MeshMaterial3d(scene.leaves.clone()),
        Transform::from_xyz(0.0, -1.0, -14.0),
    ));
    info.warmup_ms = since_page_start_ms();
    *stage = LoadStage::WarmUp { frames: 0, calm: 0 };
}

/// Zeichnet hinter dem Ladebildschirm, bis das Bild flüssig läuft, und gibt dann das Spiel frei.
fn warm_up(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut stage: ResMut<LoadStage>,
    mut info: ResMut<LoadInfo>,
    helpers: Query<Entity, With<WarmUpOnly>>,
) {
    let now = since_page_start_ms();
    let since = match *stage {
        LoadStage::WarmUp { frames, calm } => {
            let frames = frames + 1;
            let calm = if time.delta_secs() < 0.1 { calm + 1 } else { 0 };
            *stage = if calm < CALM_FRAMES && frames < MAX_WARMUP_FRAMES {
                LoadStage::WarmUp { frames, calm }
            } else {
                info.warmup_ms = now - info.warmup_ms;
                LoadStage::WaitForGpu { since: now }
            };
            return;
        }
        LoadStage::WaitForGpu { since } => since,
        _ => return,
    };
    if !gpu_wait::finished() && now - since < MAX_GPU_WAIT_MS {
        return;
    }
    for helper in &helpers {
        commands.entity(helper).despawn();
    }
    info.gpu_ms = now - since;
    info.ready_ms = Some(now);
    *stage = LoadStage::Ready;
    hide_loading_screen();
    // Der Browser-Smoke-Test wartet auf diese Zeile.
    info!("mtb3d: bereit ({})", info.summary());
}

/// Meldet der Webseite, dass das Spiel spielbar ist (siehe `web/index.html`).
fn hide_loading_screen() {
    #[cfg(target_arch = "wasm32")]
    if let (Some(window), Ok(event)) = (web_sys::window(), web_sys::Event::new("mtb3d-ready")) {
        let _ = window.dispatch_event(&event);
    }
}

#[cfg(target_arch = "wasm32")]
fn since_page_start_ms() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.now())
}

#[cfg(not(target_arch = "wasm32"))]
fn since_page_start_ms() -> f64 {
    0.0
}

fn apply_variant(
    mut commands: Commands,
    variant: Res<Variant>,
    cameras: Query<Entity, With<Camera3d>>,
    mut suns: Query<&mut DirectionalLight>,
) {
    for mut sun in &mut suns {
        sun.shadow_maps_enabled = variant.shadows;
    }
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        camera.insert(Msaa::Sample4);
        // HDR bleibt in beiden Fällen an, damit nur der Bloom selbst verglichen wird.
        camera.insert(bevy::camera::Hdr);
        if variant.bloom {
            camera.insert(Bloom {
                intensity: 0.08,
                ..Bloom::NATURAL
            });
        } else {
            camera.remove::<Bloom>();
        }
    }
}

/// Zeichnet die Strecke neu, sobald eine andere läuft.
fn spawn_ground(
    mut commands: Commands,
    revision: Res<CourseRevision>,
    sim: Res<SimState>,
    scene: Res<SceneAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<SceneGround>>,
) {
    if revision.0 == 0 {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let course = sim.0.course();
    for surface in course.trail.iter().chain(&course.hill) {
        commands.spawn((
            SceneGround,
            Mesh3d(meshes.add(surface_mesh(surface))),
            MeshMaterial3d(scene.ground_material.clone()),
        ));
    }
}

fn trees_outdated(variant: Res<Variant>, revision: Res<CourseRevision>) -> bool {
    revision.0 > 0 && (variant.is_changed() || revision.is_changed())
}

fn spawn_trees(
    mut commands: Commands,
    variant: Res<Variant>,
    sim: Res<SimState>,
    scene: Res<SceneAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    trees: Query<Entity, With<SceneTree>>,
) {
    for tree in &trees {
        commands.entity(tree).despawn();
    }
    // Ein Baum besteht aus einem festen Teil (Stamm, Kegel) und den Blattkarten.
    let mut parts = vec![(trunk_mesh(variant.leaf_cards), scene.solid.clone())];
    if variant.leaf_cards {
        parts.push((leaf_cards_mesh(), scene.leaves.clone()));
    }
    for (mesh, material) in parts {
        let mesh = meshes.add(mesh);
        for tree in &sim.0.course().trees {
            commands.spawn((
                SceneTree,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(Vec3::from_array(tree.pos))
                    .with_rotation(Quat::from_rotation_y(tree.yaw))
                    .with_scale(Vec3::splat(tree.height / TREE_MODEL_HEIGHT)),
                VisibilityRange::abrupt(0.0, DRAW_DISTANCE),
            ));
        }
    }
}

/// Übernimmt ein Netz aus `track`. Die Vertexfarbe trägt die Anteile der Untergründe, die
/// Textur legt der Shader nach der Lage in der Welt darauf.
fn surface_mesh(surface: &SurfaceMesh) -> Mesh {
    let indices = surface.indices.iter().flatten().copied().collect();
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, surface.positions.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, surface.normals.clone())
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, surface.layers.clone())
    .with_inserted_indices(Indices::U32(indices))
}

/// Kleiner Zufallsgenerator mit festem Startwert für die Blatttextur.
struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

fn colored(mesh: impl Into<Mesh>, color: Color) -> Mesh {
    let mesh = mesh.into();
    let rgba = color.to_linear().to_f32_array();
    let n = mesh.count_vertices();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![rgba; n])
}

fn trunk_mesh(only_trunk: bool) -> Mesh {
    let mut tree = colored(
        Cylinder::new(0.16, 7.0).mesh().resolution(8),
        Color::srgb(0.27, 0.2, 0.15),
    )
    .translated_by(Vec3::Y * 3.5);
    if !only_trunk {
        for (radius, height, y) in [(1.9, 3.6, 3.4), (1.5, 3.2, 5.4), (1.0, 2.8, 7.3)] {
            let cone = colored(
                Cone::new(radius, height).mesh().resolution(12),
                Color::srgb(0.2, 0.32, 0.15),
            );
            tree.merge(&cone.translated_by(Vec3::Y * y))
                .expect("gleiche Vertex-Attribute");
        }
    }
    tree
}

/// 24 gekreuzte Karten in vier Etagen, zusammen 48 Dreiecke.
fn leaf_cards_mesh() -> Mesh {
    let mut out: Option<Mesh> = None;
    for level in 0..4 {
        let size = 3.6 - level as f32 * 0.7;
        for k in 0..6 {
            let yaw = std::f32::consts::TAU * (k as f32 / 6.0 + level as f32 * 0.07);
            let card = colored(Rectangle::new(size, size * 0.8), Color::WHITE).transformed_by(
                Transform::from_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_x(-0.5))
                    .with_translation(
                        Quat::from_rotation_y(yaw) * Vec3::Z * size * 0.28
                            + Vec3::Y * (2.8 + level as f32 * 1.6),
                    ),
            );
            match &mut out {
                Some(mesh) => mesh.merge(&card).expect("gleiche Vertex-Attribute"),
                None => out = Some(card),
            }
        }
    }
    out.expect("mindestens eine Karte")
}

/// Einfache Blatttextur mit Alpha-Maske: 700 zufällige Ellipsen auf 256 × 256 Punkten.
fn leaf_texture() -> Image {
    const N: usize = 256;
    let mut data: Vec<u8> = [45, 66, 28, 0].repeat(N * N);
    let mut rng = Lcg(99);
    for _ in 0..700 {
        let (cx, cy) = (rng.next() * N as f32, rng.next() * N as f32);
        let from_center = Vec2::new(cx, cy).distance(Vec2::splat(N as f32 / 2.0));
        if from_center > N as f32 * 0.46 {
            continue;
        }
        let (sin, cos) = (rng.next() * std::f32::consts::TAU).sin_cos();
        let shade = 0.6 + rng.next() * 0.8;
        let color = [48.0, 72.0, 30.0].map(|c: f32| (c * shade) as u8);
        for y in (cy as usize).saturating_sub(9)..(cy as usize + 10).min(N) {
            for x in (cx as usize).saturating_sub(9)..(cx as usize + 10).min(N) {
                let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                let (u, v) = ((dx * cos + dy * sin) / 8.5, (dy * cos - dx * sin) / 3.4);
                if u * u + v * v <= 1.0 {
                    data[(y * N + x) * 4..][..4]
                        .copy_from_slice(&[color[0], color[1], color[2], 255]);
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}
