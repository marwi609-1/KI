//! Grafikprobe aus Phase 0: Boden mit Mipmaps, Himmel, Schatten, Nebel, Bäume aus Grundkörpern.
//!
//! **Wegwerfcode.** Er beantwortet, was WebGL2 auf dem Zielgerät schafft, und wird in Phase 2
//! und 3 durch das echte Gelände ersetzt. Deshalb stehen hier ausnahmsweise Zahlen im Code.

use bevy::anti_alias::fxaa::Fxaa;
use bevy::asset::{LoadState, RenderAssetUsages};
use bevy::image::{
    ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor,
};
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, EnvironmentMapLight, Skybox,
};
use bevy::math::Affine2;
use bevy::platform::time::Instant;
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

use crate::look::{TrailMaterial, trail_material};
use crate::{gpu_wait, mips};

pub struct ProbePlugin;

impl Plugin for ProbePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(DirectionalLightShadowMap { size: 2048 })
            .insert_resource(Variant::ALL[0])
            .insert_resource(LoadInfo::default())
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
const ENV_INTENSITY: f32 = 1_100.0;
const SKY_BRIGHTNESS: f32 = 1_500.0;
/// Belichtung der Bevy-Kamera (EV100 9,7): Der Nebel rechnet erst nach der Belichtung.
const EXPOSURE: f32 = 1.0 / 998.0;
/// Dunstfarbe am Horizont, linear (aus `env.json`).
const HAZE: Vec3 = Vec3::new(0.2683, 0.3153, 0.4198);
const SUN_DIRECTION: Vec3 = Vec3::new(0.5526, 0.3594, -0.752);
/// Reichweite der Echtzeitschatten in Metern (nur eine Kaskade in WebGL2).
const SHADOW_DISTANCE: f32 = 45.0;
/// Kantenlänge der Bodentextur in der Natur (Angabe von Poly Haven).
const GROUND_TILE: f32 = 3.15;
const CHUNK: f32 = 32.0;

/// Eine Einstellung der Grafikprobe. Die Messfahrt vergleicht alle miteinander.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Variant {
    pub name: &'static str,
    pub trees: usize,
    /// Blattwerk aus Karten mit Alpha-Maske statt aus Kegeln (teurer, näher am späteren Wald).
    pub leaf_cards: bool,
    /// Bäume in 32-m-Blöcken zusammengefasst statt einzeln.
    pub merged: bool,
    pub shadows: bool,
    pub bloom: bool,
    pub msaa: bool,
}

const BASE: Variant = Variant {
    name: "Referenz: 500 Bäume, Schatten, Bloom, MSAA",
    trees: 500,
    leaf_cards: false,
    merged: false,
    shadows: true,
    bloom: true,
    msaa: true,
};

impl Variant {
    pub const ALL: [Self; 8] = [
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
            name: "FXAA statt MSAA",
            msaa: false,
            ..BASE
        },
        // Vor der Variante mit Schatten: So sind die Übersetzungszeiten der Shader für Bild und
        // Schattenkarte getrennt zu sehen.
        Self {
            name: "500 Blattwerk-Bäume ohne Schatten",
            leaf_cards: true,
            shadows: false,
            ..BASE
        },
        Self {
            name: "500 Blattwerk-Bäume mit Schatten",
            leaf_cards: true,
            ..BASE
        },
        Self {
            name: "2000 Blattwerk-Bäume, einzeln",
            trees: 2000,
            leaf_cards: true,
            ..BASE
        },
        Self {
            name: "2000 Blattwerk-Bäume, in Blöcken",
            trees: 2000,
            leaf_cards: true,
            merged: true,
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
                "bereit nach {:.1} s, davon Shader {:.1} + {:.1} s, Mipmaps {:.0} ms",
                ms / 1000.0,
                self.warmup_ms / 1000.0,
                self.gpu_ms / 1000.0,
                self.mips_ms
            ),
        }
    }
}

#[derive(Resource)]
struct ProbeAssets {
    /// Bodentexturen: Farbe, Normalen, AO/Rauheit/Metall.
    ground: [Handle<Image>; 3],
    sky: Handle<Image>,
    diffuse: Handle<Image>,
    specular: Handle<Image>,
    leaves: Handle<TrailMaterial>,
    solid: Handle<TrailMaterial>,
}

#[derive(Component)]
struct ProbeTree;

fn setup(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<TrailMaterial>>,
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
            .load(format!("textures/forest_ground_04_{file}.jpg"))
    };
    let ground = [
        load("diff", true),
        load("nor_gl", false),
        load("arm", false),
    ];

    let size = sim::PLATE_HALF * 2.0;
    let plane = Mesh::from(Plane3d::default().mesh().size(size, size))
        .with_generated_tangents()
        .expect("Ebene hat Normalen und UVs");
    commands.spawn((
        Mesh3d(meshes.add(plane)),
        MeshMaterial3d(materials.add(trail_material(StandardMaterial {
            base_color_texture: Some(ground[0].clone()),
            normal_map_texture: Some(ground[1].clone()),
            metallic_roughness_texture: Some(ground[2].clone()),
            occlusion_texture: Some(ground[2].clone()),
            perceptual_roughness: 1.0,
            metallic: 0.0,
            // Trockener Waldboden: weniger Glanz, sonst glitzert er im Gegenlicht.
            reflectance: 0.2,
            uv_transform: Affine2::from_scale(Vec2::splat(size / GROUND_TILE)),
            ..default()
        }))),
    ));

    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.86, 0.68),
            illuminance: 9_000.0,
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
    commands.insert_resource(ProbeAssets {
        ground,
        sky: assets.load("env/sky.jpg"),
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
    probe: Res<ProbeAssets>,
    mut images: ResMut<Assets<Image>>,
    mut info: ResMut<LoadInfo>,
    mut stage: ResMut<LoadStage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut cameras: Query<(Entity, &mut Camera), With<Camera3d>>,
) {
    let all = probe
        .ground
        .iter()
        .chain([&probe.sky, &probe.diffuse, &probe.specular]);
    let mut waiting = false;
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
    for handle in &probe.ground {
        if !images
            .get_mut(handle)
            .is_some_and(|mut i| mips::generate(&mut i))
        {
            warn!("Mipmaps konnten nicht erzeugt werden");
        }
    }
    info.mips_ms = start.elapsed().as_secs_f64() * 1000.0;

    if let Some(mut sky) = images.get_mut(&probe.sky) {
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
                image: Some(probe.sky.clone()),
                brightness: SKY_BRIGHTNESS,
                ..default()
            },
            EnvironmentMapLight {
                diffuse_map: probe.diffuse.clone(),
                specular_map: probe.specular.clone(),
                intensity: ENV_INTENSITY,
                ..default()
            },
            DistanceFog {
                color: Color::LinearRgba(LinearRgba::from_vec3(HAZE * SKY_BRIGHTNESS * EXPOSURE)),
                directional_light_color: Color::srgba(1.0, 0.8, 0.55, 0.12),
                directional_light_exponent: 12.0,
                falloff: FogFalloff::from_visibility_squared(230.0),
            },
        ));
    }
    commands.spawn((
        WarmUpOnly,
        Mesh3d(meshes.add(leaf_cards_mesh())),
        MeshMaterial3d(probe.leaves.clone()),
        Transform::from_xyz(0.0, 0.0, -14.0),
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
    probe: Res<ProbeAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    trees: Query<Entity, With<ProbeTree>>,
    cameras: Query<Entity, With<Camera3d>>,
    mut suns: Query<&mut DirectionalLight>,
) {
    for mut sun in &mut suns {
        sun.shadow_maps_enabled = variant.shadows;
    }
    for camera in &cameras {
        let mut camera = commands.entity(camera);
        if variant.msaa {
            camera.insert(Msaa::Sample4).remove::<Fxaa>();
        } else {
            camera.insert((Msaa::Off, Fxaa::default()));
        }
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

    for tree in &trees {
        commands.entity(tree).despawn();
    }
    // Ein Baum besteht aus einem festen Teil (Stamm, Kegel) und den Blattkarten.
    let mut parts = vec![(trunk_mesh(variant.leaf_cards), probe.solid.clone())];
    if variant.leaf_cards {
        parts.push((leaf_cards_mesh(), probe.leaves.clone()));
    }
    let places = tree_places(variant.trees);
    for (mesh, material) in parts {
        if variant.merged {
            for merged in merge_chunks(&mesh, &places) {
                commands.spawn((
                    ProbeTree,
                    Mesh3d(meshes.add(merged)),
                    MeshMaterial3d(material.clone()),
                ));
            }
        } else {
            let mesh = meshes.add(mesh);
            for place in &places {
                commands.spawn((
                    ProbeTree,
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    *place,
                ));
            }
        }
    }
}

/// Kleiner Zufallsgenerator mit festem Startwert: Jede Messung sieht denselben Wald.
struct Lcg(u32);

impl Lcg {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }
}

/// Verteilt Bäume beiderseits einer 5 m breiten Schneise nach Norden.
fn tree_places(count: usize) -> Vec<Transform> {
    let mut rng = Lcg(7);
    (0..count)
        .map(|_| {
            let side = if rng.next() < 0.5 { -1.0 } else { 1.0 };
            let x = side * (2.5 + rng.next() * 67.0);
            let z = 20.0 - rng.next() * 200.0;
            Transform::from_xyz(x, 0.0, z)
                .with_rotation(Quat::from_rotation_y(rng.next() * std::f32::consts::TAU))
                .with_scale(Vec3::splat(0.75 + rng.next() * 0.6))
        })
        .collect()
}

fn merge_chunks(mesh: &Mesh, places: &[Transform]) -> Vec<Mesh> {
    let mut chunks: Vec<((i32, i32), Mesh)> = Vec::new();
    for place in places {
        let key = (
            (place.translation.x / CHUNK).floor() as i32,
            (place.translation.z / CHUNK).floor() as i32,
        );
        let part = mesh.clone().transformed_by(*place);
        match chunks.iter_mut().find(|(k, _)| *k == key) {
            Some((_, chunk)) => chunk.merge(&part).expect("gleiche Vertex-Attribute"),
            None => chunks.push((key, part)),
        }
    }
    chunks.into_iter().map(|(_, m)| m).collect()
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
