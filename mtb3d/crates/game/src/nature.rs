//! Bäume, Felsen, Gras und Farn: Modelle laden und an die Stellen aus `track` setzen. Wann was
//! entsteht, entscheidet `surroundings.rs`.
//!
//! Alle Modelle kommen aus einer Datei (`tools/nature/bake_nature.py`). Bäume und Felsen teilen
//! sich ein Material mit einer Textur. Nahe Bäume haben einzelne Äste, ferne sind ein Bild auf
//! drei gekreuzten Flächen. Gras und Farn haben eine eigene Textur, aber dieselbe Shaderfassung.
//! Tausende Büschel einzeln zu zeichnen wäre zu langsam, deshalb verschmelzen sie stückweise.

use std::collections::BTreeMap;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::gltf::{Gltf, GltfMesh};
use bevy::image::{ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use sim::track::course::{Course, Plant, PlantKind, Rock, Tree};
use sim::track::roots::{Root, RootField};

use crate::look::{TrailMaterial, trail_material};
use crate::mips;
use crate::scene::DRAW_DISTANCE;

pub struct NaturePlugin;

impl Plugin for NaturePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load);
    }
}

/// Höhe der Baummodelle in Metern, wird auf die Höhe aus den Traildaten skaliert.
const TREE_MODEL_HEIGHT: f32 = 9.5;
/// Ab hier genügt das einfache Baummodell, in Metern. Liegt hinter der Reichweite der Schatten.
const NEAR_TREES: f32 = 75.0;
/// Bis zu dieser Breite ist ein Fels nur auf die zugehörige Entfernung zu sehen, in Metern.
const ROCK_RANGES: [(f32, f32); 3] = [(0.45, 60.0), (1.0, 130.0), (f32::MAX, DRAW_DISTANCE)];
/// So tief steckt ein Fels im Boden, als Anteil seiner Breite.
const ROCK_SINK: f32 = 0.07;
/// Unter diesem Alphawert zeichnet das Material nichts.
const ALPHA_CUTOFF: f32 = 0.4;
/// Anteil des Sonnenlichts, der durch die Nadeln scheint.
const TRANSLUCENCY: f32 = 0.6;
/// Die Bilder der Äste enthalten schon Schatten, das gleicht der Faktor aus.
const BRIGHTNESS: f32 = 1.35;
/// Dasselbe für Gras und Farn.
const PLANT_BRIGHTNESS: f32 = 1.9;
/// Farn wächst im Schatten und ist dunkler als Gras.
const FERN_BRIGHTNESS: f32 = 0.5;
/// Alle Pflanzen auf so vielen Metern Trail bilden ein Netz. Jedes Netz kostet Zeit, auch wenn es
/// nicht zu sehen ist: 1000 Netze sind auf dem Homeserver 8 ms je Bild.
const PLANT_PIECE: f32 = 30.0;
/// Je eine Hälfte der Pflanzen ist bis zu dieser Entfernung zu sehen, in Metern bis zur Mitte des
/// Stücks. So wird das Gras nach hinten dünner, statt an einer Linie aufzuhören.
const PLANT_RANGES: [f32; 2] = [50.0, 80.0];

/// Wurzeln sind bis zu dieser Entfernung vom Rand ihres Felds zu sehen, in Metern.
const ROOT_RANGE: f32 = 60.0;
/// Ecken im Querschnitt einer Wurzel. Den Teil unter der Erde zeichnet niemand.
const ROOT_SIDES: usize = 6;
/// Lage der Rinde in der Textur: links, oben, Breite, Höhe (`BARK` in `bake_nature.py`).
const BARK: [f32; 4] = [0.005, 0.76, 0.24, 0.23];

/// Dateien, auf die der Ladebildschirm wartet.
#[derive(Resource)]
pub struct NatureFiles {
    /// Farbe und Alpha für Bäume und Felsen, dann für Gras und Farn.
    textures: [[Handle<Image>; 2]; 2],
    models: Handle<Gltf>,
}

impl NatureFiles {
    pub fn handles(&self) -> impl Iterator<Item = UntypedHandle> {
        let images = self.textures.iter().flatten();
        images
            .map(|h| h.clone().untyped())
            .chain([self.models.clone().untyped()])
    }
}

/// Fertig vorbereitete Modelle.
#[derive(Resource)]
pub struct NatureModels {
    /// Je Baumart das Netz für die Nähe und das für die Ferne.
    trees: Vec<[Handle<Mesh>; 2]>,
    rocks: Vec<Handle<Mesh>>,
    material: Handle<TrailMaterial>,
    grass: Vec<Shape>,
    ferns: Vec<Shape>,
    plant_material: Handle<TrailMaterial>,
}

/// Netz einer Pflanze zum Verschmelzen.
#[derive(Clone, Default)]
struct Shape {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

fn load(mut commands: Commands, assets: Res<AssetServer>) {
    let textures = ["nature", "grass"].map(|name| {
        [
            assets
                .load_builder()
                .with_settings(|s: &mut ImageLoaderSettings| {
                    s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                        anisotropy_clamp: 4,
                        ..ImageSamplerDescriptor::linear()
                    });
                })
                .load(format!("textures/{name}_color.jpg")),
            assets
                .load_builder()
                .with_settings(|s: &mut ImageLoaderSettings| s.is_srgb = false)
                .load(format!("textures/{name}_alpha.jpg")),
        ]
    });
    commands.insert_resource(NatureFiles {
        textures,
        models: assets.load("models/nature.glb"),
    });
}

/// Setzt Farbe und Alpha zusammen und sucht die Netze heraus. Erst aufrufen, wenn alle Dateien
/// da sind.
pub fn prepare(
    files: &NatureFiles,
    images: &mut Assets<Image>,
    meshes: &Assets<Mesh>,
    gltfs: &Assets<Gltf>,
    gltf_meshes: &Assets<GltfMesh>,
    materials: &mut Assets<TrailMaterial>,
) -> Option<NatureModels> {
    let gltf = gltfs.get(&files.models)?;
    let mesh = |name: String| {
        let mesh = gltf_meshes.get(gltf.named_meshes.get(name.as_str())?)?;
        Some(mesh.primitives.first()?.mesh.clone())
    };
    let trees: Vec<_> = (0..)
        .map_while(|i| Some([mesh(format!("tree_{i}"))?, mesh(format!("far_{i}"))?]))
        .collect();
    let rocks: Vec<_> = (0..).map_while(|i| mesh(format!("rock_{i}"))).collect();
    let shapes = |kind: &str| -> Vec<Shape> {
        (0..)
            .map_while(|i| Shape::read(meshes.get(&mesh(format!("{kind}_{i}"))?)?))
            .collect()
    };
    let (grass, ferns) = (shapes("grass"), shapes("fern"));
    if trees.is_empty() || rocks.is_empty() || grass.len() < 2 || ferns.is_empty() {
        return None;
    }

    for [color, alpha] in &files.textures {
        let alpha = images.remove(alpha)?;
        let mut color = images.get_mut(color)?;
        if !add_alpha(&mut color, &alpha) || !mips::generate_masked(&mut color, ALPHA_CUTOFF) {
            return None;
        }
    }
    let [nature, plants] = &files.textures;
    Some(NatureModels {
        trees,
        rocks,
        material: materials.add(leaf_material(&nature[0], BRIGHTNESS)),
        grass,
        ferns,
        plant_material: materials.add(leaf_material(&plants[0], PLANT_BRIGHTNESS)),
    })
}

fn leaf_material(texture: &Handle<Image>, brightness: f32) -> TrailMaterial {
    trail_material(StandardMaterial {
        base_color: Color::linear_rgb(brightness, brightness, brightness),
        base_color_texture: Some(texture.clone()),
        alpha_mode: AlphaMode::Mask(ALPHA_CUTOFF),
        double_sided: true,
        cull_mode: None,
        perceptual_roughness: 0.9,
        // Nadeln glänzen kaum, sonst werden sie im Gegenlicht weiß.
        reflectance: 0.05,
        // Der Shader liest hier das Durchscheinen, siehe `trail.wesl`.
        thickness: TRANSLUCENCY,
        ..default()
    })
}

impl Shape {
    fn read(mesh: &Mesh) -> Option<Self> {
        use VertexAttributeValues::{Float32x2, Float32x3, Float32x4};
        let vectors = |attribute| match mesh.attribute(attribute) {
            Some(Float32x3(v)) => Some(v.iter().map(|v| Vec3::from_array(*v)).collect()),
            _ => None,
        };
        Some(Self {
            positions: vectors(Mesh::ATTRIBUTE_POSITION)?,
            normals: vectors(Mesh::ATTRIBUTE_NORMAL)?,
            uvs: match mesh.attribute(Mesh::ATTRIBUTE_UV_0) {
                Some(Float32x2(v)) => v.clone(),
                _ => return None,
            },
            colors: match mesh.attribute(Mesh::ATTRIBUTE_COLOR) {
                Some(Float32x4(v)) => v.clone(),
                _ => return None,
            },
            indices: mesh.indices()?.iter().map(|i| i as u32).collect(),
        })
    }

    /// Hängt eine Pflanze an. `origin` ist die Mitte des Stücks.
    fn append(&mut self, model: &Self, plant: &Plant, origin: Vec3) {
        // Am Hang neigt sich die Pflanze nur halb mit, sie wächst nach oben.
        let up = (Vec3::from_array(plant.up) + Vec3::Y).normalize();
        let turn = Quat::from_rotation_arc(Vec3::Y, up) * Quat::from_rotation_y(plant.yaw);
        let foot = Vec3::from_array(plant.pos) - origin;
        // Von frischem Grün bis leicht vergilbt.
        let warm = (plant.look * 7.3).fract();
        let light = plant.light * (0.85 + 0.3 * (plant.look * 3.1).fract());
        let light = if plant.kind == PlantKind::Fern {
            light * FERN_BRIGHTNESS
        } else {
            light
        };
        let tint = Vec3::new(0.85 + 0.35 * warm, 1.0, 0.9 - 0.2 * warm) * light;
        let first = self.positions.len() as u32;
        let positions = model.positions.iter();
        self.positions
            .extend(positions.map(|p| foot + turn * (p * plant.size)));
        self.normals.extend(model.normals.iter().map(|n| turn * n));
        self.uvs.extend_from_slice(&model.uvs);
        self.colors.extend(
            model
                .colors
                .iter()
                .map(|[r, g, b, a]| [r * tint.x, g * tint.y, b * tint.z, *a]),
        );
        self.indices.extend(model.indices.iter().map(|i| first + i));
    }

    /// Hängt eine Wurzel an: ein Strang, der unten offen ist.
    fn append_root(&mut self, root: &Root, origin: Vec3) {
        let first = self.positions.len() as u32;
        let at = |k: usize| Vec3::from_array(root.points[k].pos);
        let last = root.points.len() - 1;
        let mut along = root.look * 7.0;
        for (k, point) in root.points.iter().enumerate() {
            let (before, after) = (at(k.saturating_sub(1)), at((k + 1).min(last)));
            along += before.distance(at(k));
            let up = Vec3::from_array(point.up);
            let side = (after - before).cross(up).normalize_or(Vec3::X);
            let center = at(k) - origin + up * (point.height - point.radius);
            // Die Rinde läuft in der Textur hin und her, damit keine Naht entsteht.
            let v = 1.0 - (along * 0.7 % 2.0 - 1.0).abs();
            for j in 0..ROOT_SIDES {
                let part = j as f32 / (ROOT_SIDES - 1) as f32;
                let angle = (part - 0.5) * 3.9;
                // Breiter als hoch, wie von vielen Reifen plattgefahren.
                let normal = side * angle.sin() + up * angle.cos();
                let bulge = side * angle.sin() * 1.35 + up * angle.cos();
                self.positions.push(center + bulge * point.radius);
                self.normals.push(normal);
                self.uvs.push([
                    BARK[0] + BARK[2] * (0.35 * part + 0.6 * root.look),
                    BARK[1] + BARK[3] * v,
                ]);
                // Oben blank gefahren, am Boden dunkel. Alpha 0,5 heißt Holz, siehe `trail.wesl`.
                let light = 0.45 + (0.95 + 0.4 * root.look) * angle.cos().max(0.0);
                self.colors
                    .push([light * 1.1, light * 0.98, light * 0.86, 0.5]);
            }
        }
        let sides = ROOT_SIDES as u32;
        for k in 0..last as u32 {
            for j in 0..sides - 1 {
                let a = first + k * sides + j;
                self.indices
                    .extend([a, a + 1, a + sides + 1, a, a + sides + 1, a + sides]);
            }
        }
    }

    fn into_mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// Schreibt die Helligkeit von `alpha` in den Alphakanal. Das Bild deckt nur den linken Teil ab.
fn add_alpha(color: &mut Image, alpha: &Image) -> bool {
    let (width, alpha_width) = (color.width() as usize, alpha.width() as usize);
    let texels = alpha_width * alpha.height() as usize;
    let (Some(color), Some(alpha)) = (color.data.as_mut(), alpha.data.as_ref()) else {
        return false;
    };
    if texels == 0 || alpha.len() % texels != 0 || alpha_width > width {
        return false;
    }
    let step = alpha.len() / texels;
    for (to, from) in color
        .chunks_exact_mut(width * 4)
        .zip(alpha.chunks_exact(alpha_width * step))
    {
        for (to, from) in to.chunks_exact_mut(4).zip(from.chunks_exact(step)) {
            to[3] = from[0];
        }
    }
    true
}

impl NatureModels {
    /// Naher und ferner Baum für das Vorbereiten der Shader.
    pub fn sample(&self) -> ([Handle<Mesh>; 2], Handle<TrailMaterial>) {
        (self.trees[0].clone(), self.material.clone())
    }

    fn spawn(
        &self,
        commands: &mut Commands,
        mesh: &Handle<Mesh>,
        place: Transform,
        from: f32,
        to: f32,
    ) -> Entity {
        let object = (
            Mesh3d(mesh.clone()),
            MeshMaterial3d(self.material.clone()),
            place,
            VisibilityRange::abrupt(from, to),
        );
        commands.spawn(object).id()
    }

    /// Ein Baum besteht aus zwei Objekten, eins für die Nähe und eins für die Ferne.
    pub fn spawn_tree(
        &self,
        commands: &mut Commands,
        tree: &Tree,
        detailed: bool,
        out: &mut Vec<Entity>,
    ) {
        // Die Drehung ist zufällig verteilt und bestimmt hier auch die Baumart.
        let kind = (tree.yaw * 100.0).abs() as usize % self.trees.len();
        let [near, far] = &self.trees[kind];
        let place = Transform::from_translation(Vec3::from_array(tree.pos))
            .with_rotation(Quat::from_rotation_y(tree.yaw))
            .with_scale(Vec3::splat(tree.height / TREE_MODEL_HEIGHT));
        let change = if detailed { NEAR_TREES } else { 0.0 };
        if detailed {
            out.push(self.spawn(commands, near, place, 0.0, change));
        }
        out.push(self.spawn(commands, far, place, change, DRAW_DISTANCE));
    }

    pub fn spawn_rock(&self, commands: &mut Commands, rock: &Rock) -> Entity {
        let kind = (rock.look * self.rocks.len() as f32) as usize % self.rocks.len();
        let (_, range) = ROCK_RANGES
            .into_iter()
            .find(|(size, _)| rock.size <= *size)
            .unwrap_or(ROCK_RANGES[2]);
        let place = Transform::from_translation(
            Vec3::from_array(rock.pos) - Vec3::Y * rock.size * ROCK_SINK,
        )
        .with_rotation(Quat::from_rotation_y(rock.yaw))
        .with_scale(Vec3::splat(rock.size));
        self.spawn(commands, &self.rocks[kind], place, 0.0, range)
    }
}

/// Teilt die Pflanzen in Gruppen, die je ein Netz bilden: ein Stück Trail und eine Sichtweite.
/// Liefert Mitte, Radius, Sichtweite und die Nummern der Pflanzen.
pub fn plant_groups(course: &Course) -> impl Iterator<Item = (Vec2, f32, f32, Vec<usize>)> {
    let mut groups: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (i, plant) in course.plants.iter().enumerate() {
        let piece = (plant.s / PLANT_PIECE) as usize;
        // Farne sind groß und fallen auf, sie bleiben am längsten.
        let layer = if plant.kind == PlantKind::Fern {
            1
        } else {
            i % 2
        };
        groups.entry((piece, layer)).or_default().push(i);
    }
    groups.into_iter().map(|((piece, layer), plants)| {
        let [x, _, z] = course.at((piece as f32 + 0.5) * PLANT_PIECE).pos;
        // Die Sichtweite zählt bis zur Mitte, deshalb hat die Gruppe keinen Radius.
        (Vec2::new(x, z), 0.0, PLANT_RANGES[layer], plants)
    })
}

/// Verschmilzt eine Gruppe von Pflanzen zu einem Netz und setzt es in die Welt.
pub fn spawn_plants(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    models: &NatureModels,
    course: &Course,
    plants: &[usize],
    center: Vec2,
    range: f32,
) -> Entity {
    let ground = plants.first().map_or(0.0, |i| course.plants[*i].pos[1]);
    let center = Vec3::new(center.x, ground, center.y);
    let mut shape = Shape::default();
    for plant in plants.iter().map(|i| &course.plants[*i]) {
        let pick = |models: &[Shape]| ((plant.look * 97.0) as usize) % models.len();
        let model = match plant.kind {
            PlantKind::Fern => &models.ferns[pick(&models.ferns)],
            PlantKind::DryGrass => &models.grass[1],
            // Bild 1 ist das trockene Gras.
            PlantKind::Grass if pick(&models.grass) == 1 => &models.grass[0],
            PlantKind::Grass => &models.grass[pick(&models.grass)],
        };
        shape.append(model, plant, center);
    }
    let object = (
        Mesh3d(meshes.add(shape.into_mesh())),
        MeshMaterial3d(models.plant_material.clone()),
        Transform::from_translation(center),
        VisibilityRange::abrupt(0.0, range),
        NotShadowCaster,
    );
    commands.spawn(object).id()
}

/// Mitte und Sichtweite eines Wurzelfelds. Die Sichtweite zählt bis zur Mitte.
pub fn root_extent(field: &RootField) -> (Vec2, f32) {
    let [x, _, z] = field.center;
    (Vec2::new(x, z), field.length * 0.5 + ROOT_RANGE)
}

/// Setzt ein Wurzelfeld als ein Netz in die Welt.
pub fn spawn_roots(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    models: &NatureModels,
    field: &RootField,
) -> Entity {
    let center = Vec3::from_array(field.center);
    let mut shape = Shape::default();
    for root in &field.roots {
        shape.append_root(root, center);
    }
    let object = (
        Mesh3d(meshes.add(shape.into_mesh())),
        MeshMaterial3d(models.material.clone()),
        Transform::from_translation(center),
        VisibilityRange::abrupt(0.0, root_extent(field).1),
        NotShadowCaster,
    );
    commands.spawn(object).id()
}
