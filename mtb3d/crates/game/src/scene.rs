//! Szene: Strecke mit Bodentextur, Himmel, Sonne, Nebel und der Ladevorgang.
//!
//! Der Boden mischt vier Texturen nach den Anteilen aus `track`. Bäume, Felsen und Gras: `nature.rs`.

use bevy::asset::{LoadState, RenderAssetUsages};
use bevy::ecs::system::SystemParam;
use bevy::gltf::{Gltf, GltfMesh, GltfNode};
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
use bevy::render::render_resource::{TextureViewDescriptor, TextureViewDimension};

use sim::track::course::SurfaceMesh;

use crate::cockpit::{self, CockpitFiles};
use crate::look::{GroundMaterial, GroundShader, TrailMaterial, trail_material};
use crate::nature::{self, NatureFiles};
use crate::rider::{self, RiderFiles};
use crate::tracks::Playlist;
use crate::{gpu_wait, menu, mips};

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

/// Eine Grafikeinstellung. Die Messfahrt vergleicht alle miteinander.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Variant {
    pub name: &'static str,
    /// Nahe Bäume mit einzelnen Ästen statt überall mit gekreuzten Bildern.
    pub detailed_trees: bool,
    /// Gras und Farn.
    pub plants: bool,
    pub shadows: bool,
    pub bloom: bool,
}

const BASE: Variant = Variant {
    name: "Referenz: alles an",
    detailed_trees: true,
    plants: true,
    shadows: true,
    bloom: true,
};

impl Variant {
    pub const ALL: [Self; 5] = [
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
            detailed_trees: false,
            ..BASE
        },
        Self {
            name: "ohne Gras",
            plants: false,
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

/// Probebäume, die nur während des Vorbereitens vor der Kamera stehen.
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
    signs: Handle<Image>,
    /// Alles am Ziel. Dieselbe Shaderfassung wie die Bäume, damit nichts nachgeladen werden muss.
    pub signs_material: Handle<TrailMaterial>,
    /// Holz und Banner der Starthütte.
    start: Handle<Image>,
    pub start_material: Handle<TrailMaterial>,
}

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    materials: Res<Assets<TrailMaterial>>,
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

    let load_sign = |file: &str| {
        assets
            .load_builder()
            .with_settings(|s: &mut ImageLoaderSettings| {
                s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    anisotropy_clamp: 8,
                    ..ImageSamplerDescriptor::linear()
                });
            })
            .load(format!("textures/{file}.jpg"))
    };
    commands.insert_resource(SceneAssets {
        ground,
        // Entsteht erst, wenn die Texturen geladen und zu Stapeln umgebaut sind.
        ground_material: grounds.reserve_handle(),
        sky: assets.load("env/sky.jpg"),
        signs: load_sign("signs"),
        signs_material: materials.reserve_handle(),
        start: load_sign("start"),
        start_material: materials.reserve_handle(),
        diffuse: assets.load("env/diffuse.ktx2"),
        specular: assets.load("env/specular.ktx2"),
    });
}

/// Inhalt der geladenen glTF-Dateien.
#[derive(SystemParam)]
struct ModelAssets<'w> {
    files: Res<'w, Assets<Gltf>>,
    meshes: Res<'w, Assets<GltfMesh>>,
    nodes: Res<'w, Assets<GltfNode>>,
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
    files: (Res<NatureFiles>, Res<CockpitFiles>, Res<RiderFiles>),
    mut meshes: ResMut<Assets<Mesh>>,
    models: ModelAssets,
    mut grounds: ResMut<Assets<GroundMaterial>>,
    mut materials: ResMut<Assets<TrailMaterial>>,
    tracks: Res<Playlist>,
    mut cameras: Query<(Entity, &mut Camera), With<Camera3d>>,
    mut reported: Local<f32>,
) {
    let (nature_files, cockpit_files, rider_files) = files;
    let all = scene
        .ground
        .iter()
        .chain([
            &scene.sky,
            &scene.diffuse,
            &scene.specular,
            &scene.signs,
            &scene.start,
        ])
        .map(|h| h.clone().untyped())
        .chain(nature_files.handles())
        .chain(cockpit_files.handles())
        .chain(rider_files.handles());
    if info.failed {
        return;
    }
    // Die Trails müssen stehen: Der erste wird hinter dem Ladebildschirm einmal gezeichnet, und
    // die Auswahl geht danach sofort.
    let (mut done, mut total) = tracks.progress();
    for handle in all {
        match server.load_state(&handle) {
            LoadState::Loaded => done += 1,
            LoadState::Failed(err) => {
                if !info.failed {
                    error!("Datei fehlt: {err}");
                    info.failed = true;
                }
                return;
            }
            _ => {}
        }
        total += 1;
    }
    // Danach steht das Bild erst einmal. Ein Bild Abstand, damit der Ladebalken weiterläuft.
    let share = done as f32 / total as f32;
    if share > *reported {
        *reported = share;
        menu::tell_page("mtb3d-progress", &share.to_string());
        return;
    }
    if done < total {
        return;
    }

    let start = Instant::now();
    let nature = nature::prepare(
        &nature_files,
        &mut images,
        &meshes,
        &models.files,
        &models.meshes,
        &mut materials,
    );
    let cockpit = cockpit::prepare(
        &cockpit_files,
        &mut images,
        &mut meshes,
        &models.files,
        &models.nodes,
        &models.meshes,
        &mut materials,
    );
    let rider = rider::prepare(
        &rider_files,
        &mut images,
        &mut meshes,
        &models.files,
        &models.nodes,
        &models.meshes,
        &mut materials,
    );
    let (Some(nature), Some(cockpit), Some(rider)) = (nature, cockpit, rider) else {
        error!("Modelle konnten nicht vorbereitet werden");
        info.failed = true;
        return;
    };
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
    // Beide mit denselben Einstellungen, sonst käme eine weitere Shaderfassung dazu.
    for (image, material) in [
        (&scene.signs, &scene.signs_material),
        (&scene.start, &scene.start_material),
    ] {
        if let Some(mut image) = images.get_mut(image) {
            mips::generate(&mut image);
        }
        let _ = materials.insert(
            material,
            trail_material(StandardMaterial {
                base_color_texture: Some(image.clone()),
                alpha_mode: AlphaMode::Mask(0.4),
                double_sided: true,
                cull_mode: None,
                perceptual_roughness: 0.8,
                ..default()
            }),
        );
    }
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
    let (trees, material) = nature.sample();
    for mesh in trees {
        commands.spawn((
            WarmUpOnly,
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::from_xyz(0.0, -1.0, -14.0),
        ));
    }
    commands.insert_resource(nature);
    commands.insert_resource(rider);
    commands.insert_resource(cockpit);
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

/// Setzt ein Stück Trailband oder Gelände in die Welt.
pub fn spawn_ground(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    scene: &SceneAssets,
    surface: &SurfaceMesh,
) -> Entity {
    let ground = (
        Mesh3d(meshes.add(surface_mesh(surface))),
        MeshMaterial3d(scene.ground_material.clone()),
    );
    commands.spawn(ground).id()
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
