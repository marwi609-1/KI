//! Startbereich: Hütte auf dem Podest, Rampe und Banden.
//!
//! Wo alles steht, bestimmt `track::start`. Hier entstehen nur die Netze. Holz und Startbanner
//! liegen in einer Textur (`tools/start/bake_start.py`), die Banden nutzen die Schildertextur.

use bevy::camera::visibility::VisibilityRange;
use bevy::prelude::*;
use sim::track::start::{HALF_WIDTH, RAIL_HEIGHT, Start, WALL_DEPTH, WALL_HEIGHT};

use crate::finish::{Area, BOARDS, Builder};
use crate::scene::{DRAW_DISTANCE, SceneAssets};
use crate::sim_bridge::SimState;
use crate::tracks::CourseRevision;

pub struct StartPlugin;

impl Plugin for StartPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            spawn_start.run_if(resource_changed::<CourseRevision>),
        );
    }
}

const BANNER: Area = [0.0, 0.002, 1.0, 0.248];
/// Bretter in der Textur: Oberkante des ersten, Höhe und Anzahl.
const WOOD: (f32, f32, usize) = (0.25, 109.0 / 1024.0, 7);
/// So lang ist ein Brett in der Textur, in Metern.
const WOOD_LENGTH: f32 = 3.4;

const PLAIN: Color = Color::WHITE;
const DARK: Color = Color::srgb(0.62, 0.55, 0.48);
/// Unter dem Podest und unter dem Dach kommt weniger Licht an.
const SHADED: Color = Color::srgb(0.42, 0.38, 0.35);
/// Dach, gestrichen in der Farbe des Zielbogens.
const ROOF: Color = Color::srgb(0.95, 0.36, 0.16);

/// Höhe der Dachkante und des Firsts über dem Podest.
const EAVES: f32 = 2.95;
const RIDGE: f32 = 3.7;
const OVERHANG: f32 = 0.45;
const BANNER_SIZE: Vec2 = Vec2::new(2.4, 0.6);
const POST: f32 = 0.12;

#[derive(Component)]
struct StartPart;

fn spawn_start(
    mut commands: Commands,
    sim: Res<SimState>,
    scene: Res<SceneAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<StartPart>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(start) = &sim.0.course().start else {
        return;
    };
    // Die Netze liegen um das Podest herum, damit die Sichtweite von dort aus zählt.
    let origin = Vec3::from_array(start.deck[start.edge].left);
    for (mesh, material) in [
        (hut_mesh(start, origin), &scene.start_material),
        (rails_mesh(start, origin), &scene.signs_material),
    ] {
        commands.spawn((
            StartPart,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(origin),
            VisibilityRange::abrupt(0.0, DRAW_DISTANCE),
        ));
    }
}

/// Zimmert Balken und Bretter und wechselt dabei die Bretter der Textur durch.
#[derive(Default)]
struct Carpenter {
    out: Builder,
    count: usize,
}

impl Carpenter {
    /// Kantholz oder Brett von `from` nach `to`. `up` zeigt zur Sichtseite, `width` liegt quer
    /// dazu, `thick` in Richtung `up`.
    fn beam(&mut self, from: Vec3, to: Vec3, up: Vec3, width: f32, thick: f32, color: Color) {
        let along = (to - from).normalize_or(Vec3::X);
        let side = along.cross(up).normalize_or(Vec3::Z) * width * 0.5;
        let up = side.cross(along).normalize_or(Vec3::Y) * thick * 0.5;
        self.count += 1;
        let row = (self.count * 5 % 7 + self.count / 7) % WOOD.2;
        let top = WOOD.0 + WOOD.1 * row as f32;
        let length = (from.distance(to) / WOOD_LENGTH).min(1.0);
        let shift = (self.count as f32 * 0.37).fract() * (1.0 - length);
        // Schmale Seiten bekommen nur einen Streifen des Bretts, sonst wirkt die Maserung eng.
        let mut face = |corners: [Vec3; 4], height: f32| {
            let share = (height / 0.24).clamp(0.12, 0.94);
            let (v0, v1) = (top + WOOD.1 * 0.03, top + WOOD.1 * (0.03 + share));
            let (u0, u1) = (shift, shift + length);
            self.out
                .quad(corners, [[u0, v1], [u1, v1], [u1, v0], [u0, v0]], color);
        };
        let at = |end: Vec3, s: f32, u: f32| end + side * s + up * u;
        // Oben, unten, dann die beiden Seiten. Gelesen wird immer entlang des Balkens.
        face(
            [
                at(from, 1.0, 1.0),
                at(to, 1.0, 1.0),
                at(to, -1.0, 1.0),
                at(from, -1.0, 1.0),
            ],
            width,
        );
        face(
            [
                at(from, -1.0, -1.0),
                at(to, -1.0, -1.0),
                at(to, 1.0, -1.0),
                at(from, 1.0, -1.0),
            ],
            width,
        );
        face(
            [
                at(from, 1.0, -1.0),
                at(to, 1.0, -1.0),
                at(to, 1.0, 1.0),
                at(from, 1.0, 1.0),
            ],
            thick,
        );
        face(
            [
                at(to, -1.0, -1.0),
                at(from, -1.0, -1.0),
                at(from, -1.0, 1.0),
                at(to, -1.0, 1.0),
            ],
            thick,
        );
        // Stirnholz.
        let end = [
            [shift, top + 0.01],
            [shift + 0.02, top + 0.01],
            [shift + 0.02, top + 0.03],
            [shift, top + 0.03],
        ];
        self.out.quad(
            [
                at(to, 1.0, -1.0),
                at(to, -1.0, -1.0),
                at(to, -1.0, 1.0),
                at(to, 1.0, 1.0),
            ],
            end,
            color,
        );
        self.out.quad(
            [
                at(from, -1.0, -1.0),
                at(from, 1.0, -1.0),
                at(from, 1.0, 1.0),
                at(from, -1.0, 1.0),
            ],
            end,
            color,
        );
    }
}

fn hut_mesh(start: &Start, origin: Vec3) -> Mesh {
    let mut wood = Carpenter::default();
    let local = |p: [f32; 3]| Vec3::from_array(p) - origin;
    let deck = &start.deck;

    // Bretter quer, je Stützstelle eins. Sie stehen etwas über und haben Fugen.
    for pair in deck.windows(2) {
        let left = (local(pair[0].left) + local(pair[1].left)) * 0.5;
        let right = (local(pair[0].right) + local(pair[1].right)) * 0.5;
        let across = (right - left).normalize();
        let ahead = local(pair[1].left) - local(pair[0].left);
        let up = across.cross(ahead).normalize();
        let thick = 0.05;
        wood.beam(
            left - across * 0.08 - up * thick * 0.5,
            right + across * 0.08 - up * thick * 0.5,
            up,
            ahead.length() - 0.012,
            thick,
            PLAIN,
        );
    }

    // Unterbau: Längsbalken, Stützen alle anderthalb Meter und Streben, wo es hoch ist.
    let step = 6;
    let last = deck.len() - 1;
    for side in 0..2 {
        let edge = |i: usize| {
            let p = &deck[i];
            local(if side == 0 { p.left } else { p.right })
        };
        let height = |i: usize| edge(i).y + origin.y - deck[i].ground[side];
        for i in (0..last).step_by(step) {
            let j = (i + step).min(last);
            let drop = Vec3::Y * 0.13;
            if height(j) > 0.2 {
                wood.beam(edge(i) - drop, edge(j) - drop, Vec3::Y, 0.09, 0.16, DARK);
            }
            if height(i) > 0.25 {
                let foot = edge(i) - Vec3::Y * (height(i) + 0.3);
                wood.beam(foot, edge(i) - Vec3::Y * 0.05, Vec3::X, POST, POST, DARK);
            }
            if height(i) > 0.9 && height(j) > 0.7 {
                let low = edge(i) - Vec3::Y * (height(i) - 0.1);
                wood.beam(low, edge(j) - Vec3::Y * 0.2, Vec3::Y, 0.05, 0.1, DARK);
            }
        }
    }
    // Querbalken unter dem Podest, vorn sichtbar.
    for i in [0, start.edge / 2, start.edge] {
        let drop = Vec3::Y * 0.28;
        wood.beam(
            local(deck[i].left) - drop,
            local(deck[i].right) - drop,
            Vec3::Y,
            0.1,
            0.14,
            SHADED,
        );
    }

    hut(&mut wood, start, origin);
    wood.out.build()
}

/// Wände, Pfosten, Dach und Startbanner.
fn hut(wood: &mut Carpenter, start: &Start, origin: Vec3) {
    let local = |p: [f32; 3]| Vec3::from_array(p) - origin;
    let (back, front) = (&start.deck[0], &start.deck[start.edge]);
    let floor = local(front.left).y.max(local(back.left).y);
    // Ecken: hinten links, hinten rechts, vorn links, vorn rechts.
    let corners = [back.left, back.right, front.left, front.right].map(local);
    let [bl, br, fl, fr] = corners;
    let ahead = (fl - bl).with_y(0.0).normalize();
    let right = (fr - fl).with_y(0.0).normalize();
    let eaves = floor + EAVES;

    for corner in corners {
        wood.beam(
            corner - Vec3::Y * 0.02,
            corner.with_y(eaves),
            ahead,
            POST,
            POST,
            DARK,
        );
    }
    // Seiten halbhoch, so bleibt der Blick auf den Hang frei. Hinten bis unter das Dach.
    let mut planks = |a: Vec3, b: Vec3, out: Vec3, height: f32| {
        let rows = (height / 0.21).round() as usize;
        for k in 0..rows {
            let y = Vec3::Y * (height / rows as f32 * (k as f32 + 0.5));
            let width = height / rows as f32 - 0.008;
            wood.beam(a + y, b + y, out, width, WALL_DEPTH * 0.5, PLAIN);
        }
    };
    planks(bl, fl, -right, WALL_HEIGHT);
    planks(br, fr, right, WALL_HEIGHT);
    planks(bl, br, -ahead, EAVES);
    for (a, b) in [(bl, fl), (br, fr)] {
        // Handlauf und Rähm.
        let rail = Vec3::Y * (WALL_HEIGHT + 0.03);
        wood.beam(a + rail, b + rail, Vec3::Y, 0.14, 0.05, DARK);
        let beam = eaves - 0.06;
        wood.beam(
            a.with_y(beam) - ahead * 0.2,
            b.with_y(beam) + ahead * 0.2,
            Vec3::Y,
            POST,
            POST,
            DARK,
        );
    }

    // Satteldach: Bretter längs, First in der Mitte.
    let middle = |p: Vec3| (p + right * HALF_WIDTH).with_y(floor + RIDGE);
    let (ridge_back, ridge_front) = (middle(bl) - ahead * 0.3, middle(fl) + ahead * OVERHANG);
    for (side, a, b) in [(-1.0f32, bl, fl), (1.0, br, fr)] {
        let slope = Vec3::new(0.0, -(RIDGE - EAVES), 0.0) + right * side * HALF_WIDTH;
        let down = slope.normalize();
        let up = if side < 0.0 {
            down.cross(ahead)
        } else {
            ahead.cross(down)
        };
        let up = if up.y < 0.0 { -up } else { up };
        let length = slope.length() + OVERHANG;
        let count = 9;
        for k in 0..count {
            let out = down * length * (k as f32 + 0.5) / count as f32 + up * 0.05;
            let width = length / count as f32 + 0.02;
            wood.beam(ridge_back + out, ridge_front + out, up, width, 0.03, ROOF);
        }
        // Sparren unter dem Dach.
        for t in [0.0, 0.33, 0.66, 1.0] {
            let top = ridge_back.lerp(ridge_front, 0.07 + 0.83 * t);
            wood.beam(top, top + down * length, up, 0.07, 0.09, DARK);
        }
        // Giebel hinten und vorn.
        for corner in [a, b] {
            for k in 0..3 {
                let y = (k as f32 + 0.5) / 3.0;
                let edge = corner.with_y(eaves + (RIDGE - EAVES) * y);
                let reach = right * -side * HALF_WIDTH;
                let from = edge + reach * y;
                wood.beam(from, edge + reach, ahead, 0.25, WALL_DEPTH * 0.5, PLAIN);
            }
        }
    }
    wood.beam(ridge_back, ridge_front, Vec3::Y, 0.08, 0.14, DARK);

    wood.beam(
        fl.with_y(eaves - 0.06) - right * 0.1,
        fr.with_y(eaves - 0.06) + right * 0.1,
        Vec3::Y,
        POST,
        POST,
        DARK,
    );
    // Das Banner hängt unter dem Querbalken und ist von beiden Seiten zu lesen. Von vorn, also dem
    // Bike entgegen, liest man von rechts nach links.
    let center = middle(fl).with_y(eaves - 0.12 - BANNER_SIZE.y);
    let half = right * BANNER_SIZE.x * 0.5;
    wood.out
        .printed_box(center + half, center - half, BANNER_SIZE.y, 0.05, BANNER);
}

/// Banden mit dem Spielnamen an der Rampe.
fn rails_mesh(start: &Start, origin: Vec3) -> Mesh {
    let mut out = Builder::default();
    for (i, rail) in start.rails.iter().enumerate() {
        let [from, to] = [rail.from, rail.to].map(|p| Vec3::from_array(p) - origin);
        let gap = (to - from).normalize() * 0.03;
        out.printed_box(
            from + gap,
            to - gap,
            RAIL_HEIGHT,
            WALL_DEPTH,
            BOARDS[i / 2 % 2],
        );
    }
    out.build()
}
