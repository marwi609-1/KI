//! Boden, Bäume, Felsen und Gras rund ums Bike.
//!
//! Jedes Objekt kostet Rechenzeit, auch wenn es nicht zu sehen ist. Deshalb ist die Umgebung in
//! Stücke geteilt, die erst entstehen, wenn das Bike in die Nähe kommt, und dahinter wieder
//! verschwinden. Ein langer Trail ist damit so schnell wie ein kurzer.

use std::collections::BTreeMap;

use bevy::prelude::*;
use sim::track::course::{Course, SurfaceMesh};

use crate::nature::{self, NatureModels};
use crate::scene::{self, DRAW_DISTANCE, SceneAssets, Variant};
use crate::sim_bridge::SimState;
use crate::tracks::CourseRevision;

pub struct SurroundingsPlugin;

impl Plugin for SurroundingsPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Surroundings::default()).add_systems(
            Update,
            (
                divide.run_if(is_outdated),
                follow_bike.run_if(resource_exists::<NatureModels>),
            )
                .chain(),
        );
    }
}

/// So weit vor der Sichtgrenze entsteht ein Stück, in Metern.
const MARGIN: f32 = 40.0;
/// Erst so viele Meter weiter weg verschwindet es wieder. Sonst flackert es an der Grenze.
const KEEP: f32 = 25.0;
/// Höchstens so viele Stücke entstehen in einem Bild, damit nichts ruckelt.
const PER_FRAME: usize = 2;
/// Springt das Bike in einem Bild weiter, entsteht die neue Umgebung auf einmal.
const TELEPORT: f32 = 20.0;
/// Kantenlänge der Felder, die Bäume und Felsen zusammenfassen, in Metern.
const FIELD: f32 = 64.0;

/// Inhalt eines Stücks, als Nummern in der Strecke.
enum Content {
    Trail(usize),
    Hill(usize),
    Plants(Vec<usize>),
    Roots(usize),
    Woods {
        trees: Vec<usize>,
        rocks: Vec<usize>,
    },
}

struct Piece {
    center: Vec2,
    /// So weit reicht der Inhalt um die Mitte.
    radius: f32,
    /// Bis hierhin ist der Inhalt zu sehen.
    range: f32,
    content: Content,
    entities: Vec<Entity>,
}

#[derive(Resource, Default)]
struct Surroundings {
    pieces: Vec<Piece>,
    /// Lage des Bikes im letzten Bild. `None`: Alles ist neu aufzubauen.
    last: Option<Vec2>,
}

fn is_outdated(
    models: Option<Res<NatureModels>>,
    variant: Res<Variant>,
    revision: Res<CourseRevision>,
) -> bool {
    revision.0 > 0
        && models.is_some_and(|models| {
            models.is_added() || variant.is_changed() || revision.is_changed()
        })
}

/// Teilt eine neue Strecke in Stücke und räumt die alte weg.
fn divide(
    mut commands: Commands,
    variant: Res<Variant>,
    sim: Res<SimState>,
    mut surroundings: ResMut<Surroundings>,
) {
    let old = std::mem::take(&mut *surroundings);
    for entity in old.pieces.iter().flat_map(|p| &p.entities) {
        commands.entity(*entity).despawn();
    }
    let course = sim.0.course();
    let pieces = &mut surroundings.pieces;
    let mut add = |(center, radius), range, content| {
        pieces.push(Piece {
            center,
            radius,
            range,
            content,
            entities: Vec::new(),
        });
    };
    for (i, mesh) in course.trail.iter().enumerate() {
        add(extent(mesh), DRAW_DISTANCE, Content::Trail(i));
    }
    for (i, mesh) in course.hill.iter().enumerate() {
        add(extent(mesh), DRAW_DISTANCE, Content::Hill(i));
    }
    for (i, field) in course.roots.iter().enumerate() {
        let (center, range) = nature::root_extent(field);
        add((center, 0.0), range, Content::Roots(i));
    }
    if variant.plants {
        for (center, radius, range, plants) in nature::plant_groups(course) {
            add((center, radius), range, Content::Plants(plants));
        }
    }
    for (field, (trees, rocks)) in fields(course) {
        let center = (Vec2::new(field.0 as f32, field.1 as f32) + 0.5) * FIELD;
        add(
            (center, FIELD * std::f32::consts::FRAC_1_SQRT_2),
            DRAW_DISTANCE,
            Content::Woods { trees, rocks },
        );
    }
}

/// Mitte und Radius eines Netzes, von oben gesehen.
fn extent(mesh: &SurfaceMesh) -> (Vec2, f32) {
    let points = mesh.positions.iter().map(|p| Vec2::new(p[0], p[2]));
    let (low, high) = points.fold((Vec2::MAX, Vec2::MIN), |(low, high), p| {
        (low.min(p), high.max(p))
    });
    ((low + high) * 0.5, low.distance(high) * 0.5)
}

/// Verteilt Bäume und Felsen auf quadratische Felder.
fn fields(course: &Course) -> BTreeMap<(i32, i32), (Vec<usize>, Vec<usize>)> {
    let field = |pos: [f32; 3]| {
        let at = |v: f32| (v / FIELD).floor() as i32;
        (at(pos[0]), at(pos[2]))
    };
    let mut out: BTreeMap<_, (Vec<_>, Vec<_>)> = BTreeMap::new();
    for (i, tree) in course.trees.iter().enumerate() {
        out.entry(field(tree.pos)).or_default().0.push(i);
    }
    for (i, rock) in course.rocks.iter().enumerate() {
        out.entry(field(rock.pos)).or_default().1.push(i);
    }
    out
}

/// Lässt Stücke vor dem Bike entstehen und dahinter verschwinden.
fn follow_bike(
    mut commands: Commands,
    variant: Res<Variant>,
    models: Res<NatureModels>,
    assets: Res<SceneAssets>,
    sim: Res<SimState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surroundings: ResMut<Surroundings>,
) {
    let [x, _, z] = sim.0.bike_pose().translation;
    let here = Vec2::new(x, z);
    let last = surroundings.last.replace(here);
    let jumped = last.is_none_or(|last| last.distance(here) > TELEPORT);
    let mut budget = if jumped { usize::MAX } else { PER_FRAME };
    let course = sim.0.course();
    for piece in &mut surroundings.pieces {
        let gap = piece.center.distance(here) - piece.radius - piece.range;
        if !piece.entities.is_empty() {
            if gap > MARGIN + KEEP {
                for entity in piece.entities.drain(..) {
                    commands.entity(entity).despawn();
                }
            }
            continue;
        }
        if gap > MARGIN || budget == 0 {
            continue;
        }
        budget -= 1;
        piece.entities = match &piece.content {
            Content::Trail(i) => vec![scene::spawn_ground(
                &mut commands,
                &mut meshes,
                &assets,
                &course.trail[*i],
            )],
            Content::Hill(i) => vec![scene::spawn_ground(
                &mut commands,
                &mut meshes,
                &assets,
                &course.hill[*i],
            )],
            Content::Plants(plants) => {
                vec![nature::spawn_plants(
                    &mut commands,
                    &mut meshes,
                    &models,
                    course,
                    plants,
                    piece.center,
                    piece.range,
                )]
            }
            Content::Roots(i) => {
                let field = &course.roots[*i];
                vec![nature::spawn_roots(
                    &mut commands,
                    &mut meshes,
                    &models,
                    field,
                )]
            }
            Content::Woods { trees, rocks } => {
                let mut out = Vec::with_capacity(trees.len() * 2 + rocks.len());
                for i in trees {
                    let detailed = variant.detailed_trees;
                    models.spawn_tree(&mut commands, &course.trees[*i], detailed, &mut out);
                }
                for i in rocks {
                    out.push(models.spawn_rock(&mut commands, &course.rocks[*i]));
                }
                out
            }
        };
    }
}
