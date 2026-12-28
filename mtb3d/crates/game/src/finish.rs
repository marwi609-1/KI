//! Zielbereich: Zielbogen, Banden, Ziellinie und Zuschauer mit Flaggen.
//!
//! Wo alles steht, bestimmt `track::finish`. Hier entstehen nur die Netze. Alle nutzen ein
//! Material mit der Schildertextur (`tools/signs/bake_signs.py`), Einfarbiges liegt auf deren
//! weißem Feld und bekommt seine Farbe je Vertex.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::mesh::{Capsule3dMeshBuilder, Indices, PrimitiveTopology};
use bevy::prelude::*;
use sim::track::finish::{ARCH_RADIUS, BOARD_DEPTH, BOARD_HEIGHT, Finish};

use crate::scene::{DRAW_DISTANCE, SceneAssets};
use crate::sim_bridge::SimState;
use crate::tracks::CourseRevision;

pub struct FinishPlugin;

impl Plugin for FinishPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                spawn_finish.run_if(resource_changed::<CourseRevision>),
                cheer,
            ),
        );
    }
}

/// Ausschnitt der Schildertextur: links, oben, rechts, unten (0..1).
pub type Area = [f32; 4];
pub const BOARDS: [Area; 2] = [[0.0, 0.002, 1.0, 0.248], [0.0, 0.252, 1.0, 0.498]];
const BANNER: Area = [0.0, 0.502, 1.0, 0.748];
const FLAGS: [Area; 2] = [[0.002, 0.752, 0.373, 0.998], [0.377, 0.752, 0.748, 0.998]];
const CHECKER: Area = [0.752, 0.752, 0.873, 0.998];
const WHITE: [f32; 2] = [0.94, 0.88];

const ARCH_COLOR: Color = Color::srgb(0.89, 0.31, 0.08);
const FRAME_COLOR: Color = Color::srgb(0.8, 0.8, 0.78);
/// Höhe der Bogenmitte über der Ziellinie.
const ARCH_HEIGHT: f32 = 5.2;
const BANNER_SIZE: Vec2 = Vec2::new(7.0, 1.75);

/// So viele verschiedene Zuschauer gibt es, jeweils ohne und mit Flagge.
const LOOKS: usize = 8;
const FLAG_LOOKS: usize = 4;
/// Ab diesem Abstand zum Ziel bewegen sich die Zuschauer.
const CHEER_DISTANCE: f32 = 170.0;

#[derive(Component)]
struct FinishPart;

#[derive(Component)]
struct Fan {
    base: Transform,
    phase: f32,
    flag: bool,
}

fn spawn_finish(
    mut commands: Commands,
    sim: Res<SimState>,
    scene: Res<SceneAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    old: Query<Entity, With<FinishPart>>,
) {
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let Some(finish) = &sim.0.course().finish else {
        return;
    };
    let material = MeshMaterial3d(scene.signs_material.clone());
    for mesh in [arch_mesh(finish), boards_mesh(finish)] {
        commands.spawn((FinishPart, Mesh3d(meshes.add(mesh)), material.clone()));
    }
    let looks: Vec<_> = (0..LOOKS).map(|i| meshes.add(fan_mesh(i, false))).collect();
    let flags: Vec<_> = (0..FLAG_LOOKS)
        .map(|i| meshes.add(fan_mesh(i, true)))
        .collect();
    for fan in &finish.crowd {
        let choice = if fan.flag { &flags } else { &looks };
        let index = (fan.look * choice.len() as f32) as usize % choice.len();
        // Große und Kleine: 1,35 bis 1,85 m.
        let size = 0.78 + 0.29 * (fan.look * 37.0).fract();
        let base = Transform::from_translation(Vec3::from_array(fan.pos))
            .with_rotation(Quat::from_rotation_y(fan.heading))
            .with_scale(Vec3::splat(size));
        commands.spawn((
            FinishPart,
            Fan {
                base,
                phase: fan.look * 91.0,
                flag: fan.flag,
            },
            Mesh3d(choice[index].clone()),
            material.clone(),
            base,
            VisibilityRange::abrupt(0.0, DRAW_DISTANCE),
        ));
    }
}

/// Hüpfen und Flaggen schwenken, sobald jemand in die Nähe kommt.
fn cheer(time: Res<Time>, sim: Res<SimState>, mut fans: Query<(&Fan, &mut Transform)>) {
    let Some(finish) = &sim.0.course().finish else {
        return;
    };
    if finish.s - sim.0.progress().0 > CHEER_DISTANCE {
        return;
    }
    let t = time.elapsed_secs();
    for (fan, mut transform) in &mut fans {
        let beat = t * (5.0 + fan.phase.fract()) + fan.phase;
        let (jump, sway) = if fan.flag {
            (0.03, 0.16 * (beat * 0.6).sin())
        } else {
            (0.12, 0.05 * (beat * 0.5).sin())
        };
        transform.translation = fan.base.translation + Vec3::Y * jump * beat.sin().max(0.0);
        transform.rotation = fan.base.rotation * Quat::from_rotation_z(sway);
    }
}

/// Sammelt Flächen für ein Netz.
#[derive(Default)]
pub struct Builder {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Builder {
    /// Viereck von vorn gesehen: unten links, unten rechts, oben rechts, oben links.
    pub fn quad(&mut self, corners: [Vec3; 4], uvs: [[f32; 2]; 4], color: Color) {
        let [a, b, _, d] = corners;
        let first = self.positions.len() as u32;
        self.normals
            .extend([(b - a).cross(d - a).normalize_or(Vec3::Y); 4]);
        self.positions.extend(corners);
        self.uvs.extend(uvs);
        self.colors.extend([color.to_linear().to_f32_array(); 4]);
        self.indices
            .extend([0, 1, 2, 0, 2, 3].map(|i: u32| first + i));
    }

    pub fn picture(&mut self, corners: [Vec3; 4], [x0, y0, x1, y1]: Area) {
        let uvs = [[x0, y1], [x1, y1], [x1, y0], [x0, y0]];
        self.quad(corners, uvs, Color::WHITE);
    }

    /// Kasten, vorn und hinten bedruckt. `from` und `to` sind die unteren Ecken der Mittelebene,
    /// von vorn gelesen links und rechts.
    pub fn printed_box(&mut self, from: Vec3, to: Vec3, height: f32, depth: f32, area: Area) {
        let up = Vec3::Y * height;
        let out = (to - from).cross(Vec3::Y).normalize_or(Vec3::Z) * depth * 0.5;
        let (a, b) = (from + out, to + out);
        let (c, d) = (to - out, from - out);
        self.picture([a, b, b + up, a + up], area);
        self.picture([c, d, d + up, c + up], area);
        for [l, r] in [[b, c], [d, a]] {
            self.quad([l, r, r + up, l + up], [WHITE; 4], FRAME_COLOR);
        }
        self.quad([a + up, b + up, c + up, d + up], [WHITE; 4], FRAME_COLOR);
        self.quad([d, c, b, a], [WHITE; 4], FRAME_COLOR);
    }

    /// Schlauch entlang eines Wegs, der in der Ebene mit der Normalen `side` liegt.
    fn tube(&mut self, path: &[Vec3], side: Vec3, radius: f32, color: Color) {
        const AROUND: u32 = 12;
        let first = self.positions.len() as u32;
        for (i, &center) in path.iter().enumerate() {
            let (before, after) = (path[i.saturating_sub(1)], path[(i + 1).min(path.len() - 1)]);
            let across = (after - before).normalize_or(Vec3::Y).cross(side);
            for k in 0..=AROUND {
                let (sin, cos) = (TAU * k as f32 / AROUND as f32).sin_cos();
                let normal = side * cos + across * sin;
                self.positions.push(center + normal * radius);
                self.normals.push(normal);
                self.uvs.push(WHITE);
                self.colors.push(color.to_linear().to_f32_array());
            }
        }
        for i in 0..path.len() as u32 - 1 {
            for k in 0..AROUND {
                let a = first + i * (AROUND + 1) + k;
                let next = a + AROUND + 1;
                self.indices.extend([a, a + 1, next, a + 1, next + 1, next]);
            }
        }
    }

    pub fn build(self) -> Mesh {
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

/// Aufblasbarer Zielbogen mit Banner, dazu die Karos am Boden.
fn arch_mesh(finish: &Finish) -> Mesh {
    let mut out = Builder::default();
    let [left, right] = finish.arch.map(Vec3::from_array);
    let across = (right - left).with_y(0.0).normalize();
    // Zeigt den Fahrern entgegen.
    let back = across.cross(Vec3::Y);
    let middle = (left + right) * 0.5;
    let ground = finish.line[0][finish.line[0].len() / 2][1];
    let top = ground + ARCH_HEIGHT;
    let half = (right - left).with_y(0.0).length() * 0.5;

    const CORNER: f32 = 1.3;
    let mut path = vec![left - Vec3::Y * 0.3];
    for (side, turn) in [(-1.0f32, 0.0f32), (1.0, 1.0)] {
        let center = middle.with_y(top - CORNER) + across * side * (half - CORNER);
        for k in 0..=6 {
            // Links von außen nach oben, rechts von oben nach außen.
            let angle = PI * 0.5 * (k as f32 / 6.0 + turn);
            path.push(center - across * angle.cos() * CORNER + Vec3::Y * angle.sin() * CORNER);
        }
    }
    path.push(right - Vec3::Y * 0.3);
    out.tube(&path, back, ARCH_RADIUS, ARCH_COLOR);

    let from = middle.with_y(top - BANNER_SIZE.y * 0.5) - across * BANNER_SIZE.x * 0.5;
    out.printed_box(
        from,
        from + across * BANNER_SIZE.x,
        BANNER_SIZE.y,
        ARCH_RADIUS * 2.0 + 0.1,
        BANNER,
    );

    let [x0, y0, x1, y1] = CHECKER;
    let [near, far] = &finish.line;
    for (k, (n, f)) in near.windows(2).zip(far.windows(2)).enumerate() {
        let lift = |p: [f32; 3]| Vec3::from_array(p) + Vec3::Y * 0.03;
        // Zwei Karos je Stück, das Bild hat vier übereinander.
        let half = (y1 - y0) * 0.5;
        let (v0, v1) = (y0 + half * (k % 2) as f32, y0 + half * (k % 2 + 1) as f32);
        out.quad(
            [lift(n[0]), lift(n[1]), lift(f[1]), lift(f[0])],
            [[x0, v0], [x0, v1], [x1, v1], [x1, v0]],
            Color::WHITE,
        );
    }
    out.build()
}

fn boards_mesh(finish: &Finish) -> Mesh {
    let mut out = Builder::default();
    for (i, board) in finish.boards.iter().enumerate() {
        // Links und rechts wechseln sich in der Liste ab, daher je zwei gleiche.
        out.printed_box(
            Vec3::from_array(board.from),
            Vec3::from_array(board.to),
            BOARD_HEIGHT,
            BOARD_DEPTH,
            BOARDS[i / 2 % 2],
        );
    }
    out.build()
}

/// Ein Zuschauer, 1,75 m groß, Blick nach −Z.
fn fan_mesh(look: usize, flag: bool) -> Mesh {
    const SHIRTS: [Color; 8] = [
        Color::srgb(0.75, 0.12, 0.1),
        Color::srgb(0.12, 0.3, 0.6),
        Color::srgb(0.85, 0.66, 0.12),
        Color::srgb(0.16, 0.42, 0.24),
        Color::srgb(0.82, 0.82, 0.8),
        Color::srgb(0.5, 0.2, 0.45),
        Color::srgb(0.87, 0.4, 0.12),
        Color::srgb(0.14, 0.15, 0.18),
    ];
    const PANTS: [Color; 3] = [
        Color::srgb(0.12, 0.16, 0.26),
        Color::srgb(0.16, 0.15, 0.14),
        Color::srgb(0.42, 0.36, 0.27),
    ];
    const SKIN: [Color; 3] = [
        Color::srgb(0.84, 0.62, 0.49),
        Color::srgb(0.7, 0.48, 0.36),
        Color::srgb(0.42, 0.27, 0.19),
    ];
    const HAIR: [Color; 4] = [
        Color::srgb(0.16, 0.1, 0.07),
        Color::srgb(0.55, 0.4, 0.2),
        Color::srgb(0.05, 0.045, 0.045),
        Color::srgb(0.75, 0.2, 0.12),
    ];
    let number = look + usize::from(flag) * 3;
    let (shirt, pants) = (SHIRTS[number % 8], PANTS[number % 3]);
    let (skin, hair) = (SKIN[(number * 2 + 1) % 5 % 3], HAIR[number % 4]);

    let mut parts = Vec::new();
    let mut limb = |from: Vec3, to: Vec3, radius: f32, color: Color| {
        let along = to - from;
        let mesh = Capsule3dMeshBuilder::new(radius, along.length(), 8, 4).build();
        let turn = Quat::from_rotation_arc(Vec3::Y, along.normalize());
        let place = Transform::from_translation((from + to) * 0.5).with_rotation(turn);
        parts.push(plain(mesh.transformed_by(place), color));
    };
    for side in [-1.0f32, 1.0] {
        let at = |x: f32, y: f32, z: f32| Vec3::new(x * side, y, z);
        limb(at(0.09, 0.86, 0.0), at(0.12, 0.12, 0.0), 0.075, pants);
        limb(at(0.12, 0.05, 0.05), at(0.13, 0.05, -0.12), 0.05, PANTS[1]);
        // Arme: jubeln, klatschen oder einen Arm hoch. Mit Flagge halten beide die Stange.
        let shoulder = at(0.2, 1.38, 0.0);
        let (elbow, hand) = if flag {
            (
                at(0.27, 1.13, -0.1),
                Vec3::new(POLE.x, 1.05 + 0.12 * side, POLE.y),
            )
        } else {
            match (look % 4, side > 0.0) {
                (0, _) | (2, true) => (at(0.33, 1.58, -0.05), at(0.27, 1.86, -0.08)),
                (1, _) => (at(0.28, 1.14, -0.1), at(0.05, 1.24, -0.33)),
                (2, false) => (at(0.27, 1.12, 0.02), at(0.24, 0.88, -0.08)),
                _ => (at(0.34, 1.5, -0.1), at(0.16, 1.74, -0.14)),
            }
        };
        limb(shoulder, elbow, 0.052, shirt);
        limb(elbow, hand, 0.042, skin);
    }
    limb(
        Vec3::new(0.0, 0.92, 0.0),
        Vec3::new(0.0, 1.33, 0.0),
        0.155,
        shirt,
    );
    limb(
        Vec3::new(0.0, 1.42, 0.0),
        Vec3::new(0.0, 1.54, -0.01),
        0.05,
        skin,
    );
    if flag {
        limb(
            Vec3::new(POLE.x, 0.85, POLE.y),
            Vec3::new(POLE.x, 3.1, POLE.y),
            0.017,
            FRAME_COLOR,
        );
    }
    let mut ball = |center: Vec3, radius: Vec3, color: Color| {
        let mesh = Sphere::new(1.0).mesh().uv(10, 7);
        let place = Transform::from_translation(center).with_scale(radius);
        parts.push(plain(mesh.transformed_by(place), color));
    };
    ball(
        Vec3::new(0.0, 1.635, -0.01),
        Vec3::new(0.095, 0.125, 0.11),
        skin,
    );
    ball(
        Vec3::new(0.0, 1.675, 0.02),
        Vec3::new(0.105, 0.105, 0.115),
        hair,
    );

    let mut parts = parts.into_iter();
    let mut out = parts.next().expect("mindestens ein Teil");
    for part in parts {
        out.merge(&part).expect("gleiche Vertex-Attribute");
    }
    if flag {
        out.merge(&cloth_mesh(FLAGS[look % 2]))
            .expect("gleiche Vertex-Attribute");
    }
    out
}

/// Lage der Fahnenstange vor dem Körper (X, Z).
const POLE: Vec2 = Vec2::new(0.12, -0.3);

/// Flaggentuch, von beiden Seiten lesbar und leicht gewellt.
fn cloth_mesh([x0, y0, x1, y1]: Area) -> Mesh {
    const PARTS: usize = 8;
    let size = Vec2::new(1.5, 1.0);
    let mut out = Builder::default();
    let point = |part: usize, y: f32, z: f32| {
        let along = part as f32 / PARTS as f32;
        // Von der Stange weg stärker gewellt, außen hängt das Tuch etwas durch.
        let wave = (part as f32 * 1.0).sin() * 0.09 * along;
        Vec3::new(
            POLE.x - along * size.x,
            y - 0.12 * along * along,
            POLE.y + wave + z,
        )
    };
    let (low, high) = (3.05 - size.y, 3.05);
    for i in 0..PARTS {
        let u = |part: usize| part as f32 / PARTS as f32 * (x1 - x0);
        // Vorn beginnt die Schrift an der Stange, hinten am freien Ende.
        let front = [(i, low), (i + 1, low), (i + 1, high), (i, high)];
        out.picture(
            front.map(|(p, y)| point(p, y, -0.006)),
            [x0 + u(i), y0, x0 + u(i + 1), y1],
        );
        let rear = [(i + 1, low), (i, low), (i, high), (i + 1, high)];
        out.picture(
            rear.map(|(p, y)| point(p, y, 0.006)),
            [x1 - u(i + 1), y0, x1 - u(i), y1],
        );
    }
    out.build()
}

/// Einfarbiges Teil: Farbe je Vertex, Texturlage auf dem weißen Feld.
fn plain(mesh: Mesh, color: Color) -> Mesh {
    let n = mesh.count_vertices();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![WHITE; n])
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_COLOR,
            vec![color.to_linear().to_f32_array(); n],
        )
}
