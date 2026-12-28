//! Headless-Simulation des Spiels.
//!
//! Regeln (siehe `CLAUDE.md`):
//! - Kein Bevy. Die öffentliche API nutzt nur einfache Typen (`[f32; 3]`, `[f32; 4]`).
//! - Fester Takt: [`Sim::step`] rückt immer genau [`DT`] Sekunden vor.
//! - Koordinaten: Meter, Y nach oben, Norden = −Z, Bike-Vorwärts = lokales −Z.
//!
//! [`Sim`] hält Welt, Strecke, Checkpoints und Sturz. Die Kräfte am Bike stehen in [`bike`].

mod autopilot;
mod bike;
mod check;
mod race;
mod spec;

use rapier3d::math::{Pose as RPose, Rotation, Vector};
use rapier3d::prelude::*;

/// Traildaten (Crate `track`), damit `game` nur von `sim` abhängt.
pub use track;
use track::course::{Course, SurfaceMesh};
use track::terrain::HeightGrid;

pub use autopilot::Autopilot;
use bike::Rider;
pub use check::{JumpRun, RideReport, check_ride};
pub use race::Race;
pub use spec::{Air, BikeSpec, Body, Brake, CrashLimits, Drive, Pump, Steering, Suspension, Tires};

/// Physik-Takt in Hertz.
pub const TICK_HZ: u32 = 60;
/// Dauer eines Physik-Schritts in Sekunden.
pub const DT: f32 = 1.0 / TICK_HZ as f32;
pub const GRAVITY: f32 = 9.81;
/// Teilschritte je Takt. Harte Federn und 16 m/s brauchen kürzere Schritte als 1/60 s.
const SUBSTEPS: u32 = 4;
/// So nah an der Mitte des Checkpoints gilt er als erreicht, in Metern.
const CHECKPOINT_RANGE: f32 = 9.0;

/// Steuerbefehle für einen Takt.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ControlInput {
    /// Lenkung, −1 (links) ..= 1 (rechts). In der Luft: Drehung.
    pub steer: f32,
    /// Gewicht, −1 (nach hinten) ..= 1 (nach vorne). In der Luft: Nicken.
    pub weight: f32,
    /// Treten, 0..=1.
    pub pedal: f32,
    /// Bremse, 0..=1.
    pub brake: f32,
    /// Pumpen/Springen: gehalten = tief gehen, losgelassen = abdrücken.
    pub preload: bool,
    /// Backflip, wirkt nur in der Luft. Ein Druck ergibt eine Drehung.
    pub flip: bool,
    /// Zurück zum letzten Checkpoint (gilt für einen Takt).
    pub reset: bool,
}

impl ControlInput {
    /// Begrenzt alle Achsen auf ihren gültigen Bereich.
    pub fn clamped(self) -> Self {
        Self {
            steer: self.steer.clamp(-1.0, 1.0),
            weight: self.weight.clamp(-1.0, 1.0),
            pedal: self.pedal.clamp(0.0, 1.0),
            brake: self.brake.clamp(0.0, 1.0),
            ..self
        }
    }
}

/// Lage eines Körpers: Position und Rotation als Quaternion `[x, y, z, w]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrashReason {
    HardLanding,
    LeanLanding,
    PitchLanding,
    SidewaysLanding,
    Impact,
    Tipped,
    LeftTrail,
}

/// Zustand des Bikes für Darstellung, HUD und Telemetrie.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BikeState {
    /// Tempo in Fahrtrichtung in m/s.
    pub speed: f32,
    /// Schräglage gegenüber der Senkrechten in Radiant, positiv = nach rechts.
    pub lean: f32,
    /// Lenkeinschlag in Radiant, positiv = nach rechts.
    pub steer_angle: f32,
    pub grounded: bool,
    /// Einfederung vorne und hinten in Metern.
    pub compression: [f32; 2],
    /// Wie tief der Fahrer gerade geht, in Metern.
    pub crouch: f32,
    /// Ladung für Sprung oder Pumpen, 0..=1.
    pub charge: f32,
    /// Seitliches Rutschen in m/s, positiv = nach rechts.
    pub slide: f32,
    /// Dauer des laufenden Flugs in Sekunden.
    pub air_time: f32,
    /// Dauer des letzten Flugs und Aufpralltempo senkrecht zum Boden.
    pub last_air_time: f32,
    pub last_landing_speed: f32,
    /// Landungen nach einem Flug, auch missglückte.
    pub landings: u32,
    /// Bisherige Drehung im laufenden Backflip in Radiant. `None`: Es läuft keiner.
    pub flip: Option<f32>,
    /// Gestandene Backflips. Ein Doppel zählt bei der Landung zwei auf einmal.
    pub flips: u32,
    /// Tempoänderung durch das letzte Abdrücken in m/s.
    pub last_pump: f32,
    pub crash: Option<CrashReason>,
    /// Zeit seit dem Sturz in Sekunden.
    pub crash_time: f32,
    /// Wucht des Sturzes in m/s.
    pub crash_impact: f32,
    /// Drift hinter der Ziellinie. Beginnt mit dem ersten Bodenkontakt dort.
    pub drift: Option<Drift>,
}

/// Drift nach dem Zieleinlauf: Das Bike stellt sich quer und rutscht bis zum Stand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drift {
    /// Wohin die Nase zeigt: 1 = rechts, −1 = links.
    pub side: f32,
    /// Hier kommt das Bike etwa zum Stehen, am Boden.
    pub stop: [f32; 3],
    /// Richtung der Fahrt, waagerecht und normiert.
    pub travel: [f32; 3],
    /// Quer zur Bahn nach rechts und wie weit `stop` in dieser Richtung von der Mitte liegt.
    pub right: [f32; 3],
    pub lane: f32,
    /// Größter Winkel zur Fahrt in Radiant. Bei sehr wenig Tempo bleibt er klein.
    pub angle: f32,
    /// Zeit seit Beginn und seit dem Stillstand in Sekunden.
    pub time: f32,
    pub stopped: Option<f32>,
}

pub struct Sim {
    world: PhysicsWorld,
    bike: RigidBodyHandle,
    spec: BikeSpec,
    rider: Rider,
    state: BikeState,
    course: Course,
    /// Weg entlang des Trails und Abstand von der Mitte.
    along: f32,
    across: f32,
    checkpoint: usize,
    /// Zeit seit der Ziellinie in Sekunden.
    finished: Option<f32>,
    /// Fahrt auf Zeit. `None`, wenn das Bike unterwegs versetzt wurde.
    race: Option<Race>,
    tick: u64,
}

impl Default for Sim {
    fn default() -> Self {
        Self::new(track::testhang::build(), BikeSpec::default())
    }
}

impl Sim {
    pub fn new(course: Course, spec: BikeSpec) -> Self {
        let mut world = PhysicsWorld::new();
        world.gravity = Vector::new(0.0, -GRAVITY, 0.0);
        world.integration_parameters.dt = DT / SUBSTEPS as f32;
        for mesh in &course.trail {
            world.insert(RigidBodyBuilder::fixed(), mesh_collider(mesh));
        }
        if let Some(grid) = &course.terrain {
            let (body, collider) = grid_collider(grid);
            world.insert(body, collider);
        } else {
            for mesh in &course.hill {
                world.insert(RigidBodyBuilder::fixed(), mesh_collider(mesh));
            }
        }
        for tree in &course.trees {
            let half = tree.height * 0.5;
            let [x, y, z] = tree.pos;
            world.insert(
                RigidBodyBuilder::fixed().translation(Vector::new(x, y + half, z)),
                ColliderBuilder::cylinder(half, tree.radius).friction(0.2),
            );
        }
        for rock in course.rocks.iter().filter(|r| r.size > SOLID_ROCK) {
            let [x, y, z] = rock.pos;
            world.insert(
                RigidBodyBuilder::fixed().translation(Vector::new(x, y, z)),
                ColliderBuilder::cylinder(rock.size * 0.28, rock.size * 0.36).friction(0.4),
            );
        }
        for field in course.roots.iter().filter(|f| !f.indices.is_empty()) {
            let vertices = field.bumps.iter().copied().map(Vector::from_array);
            let bumps = ColliderBuilder::trimesh(vertices.collect(), field.indices.clone())
                .expect("Netz ist nicht leer");
            world.insert(RigidBodyBuilder::fixed(), bumps.friction(0.4));
        }
        if let Some(finish) = &course.finish {
            insert_finish(&mut world, finish);
        }
        if let Some(start) = &course.start {
            insert_start(&mut world, start);
        }
        let bike = insert_bike(&mut world, &spec);
        let mut sim = Self {
            world,
            bike,
            rider: Rider::default(),
            spec,
            state: BikeState::default(),
            course,
            along: 0.0,
            across: 0.0,
            checkpoint: 0,
            finished: None,
            race: None,
            tick: 0,
        };
        sim.go_to_checkpoint(0, 0.0);
        sim
    }

    /// Rückt die Simulation um genau einen Takt ([`DT`]) vor.
    pub fn step(&mut self, input: &ControlInput) {
        let mut input = input.clamped();
        self.tick += 1;
        if let Some(time) = &mut self.finished {
            // Hinter dem Ziel fährt das Bike von selbst. A oder D bestimmen nur, zu welcher Seite
            // es sich querstellt.
            *time += DT;
            if self.state.drift.is_none()
                && self.state.grounded
                && self.state.crash.is_none()
                && self.across.abs() < DRIFT_START
            {
                self.state.drift = Some(self.plan_drift(input.steer));
            }
            input = ControlInput {
                brake: FINISH_BRAKE,
                ..ControlInput::default()
            };
        }
        if self.race.as_mut().is_some_and(|race| !race.tick()) {
            input = ControlInput {
                brake: 1.0,
                ..ControlInput::default()
            };
        }
        if input.reset {
            self.reset();
        }
        if self.state.crash.is_some() {
            self.state.crash_time += DT;
            // Wer schon im Ziel ist, muss nach einem Sturz nicht noch einmal zurück.
            if self.finished.is_none() && self.state.crash_time >= self.spec.crash.duration {
                self.reset();
            }
        }
        self.rider.read_input(&input, &self.spec, DT);
        let mut impact = 0.0;
        for _ in 0..SUBSTEPS {
            let dt = DT / SUBSTEPS as f32;
            let expected = bike::apply_forces(
                &mut self.world,
                self.bike,
                &self.spec,
                &mut self.rider,
                &mut self.state,
                dt,
            );
            self.world.step();
            // Was über die eigenen Kräfte hinausgeht, kam von einem Zusammenstoß.
            impact += self.world.bodies[self.bike].linvel().distance(expected);
        }
        if impact > self.spec.crash.impact_speed {
            self.crash(CrashReason::Impact, impact);
        }
        self.update_progress();
    }

    fn update_progress(&mut self) {
        let pos = self.world.bodies[self.bike].translation().to_array();
        if !pos.iter().all(|v| v.is_finite()) {
            self.reset();
            return;
        }
        (self.along, self.across) = self.course.locate(pos, self.along);
        if let Some(next) = self.course.checkpoints.get(self.checkpoint + 1)
            && self.along >= next.s
            && self.across.abs() < CHECKPOINT_RANGE
        {
            self.checkpoint += 1;
        }
        if let Some(race) = &mut self.race
            && let Some(next) = self.course.sections.get(race.splits().len() + 1)
            && self.along >= next.s
        {
            race.split();
        }
        if self.finished.is_none()
            && self.state.crash.is_none()
            && let Some(finish) = &self.course.finish
            && self.along >= finish.s
        {
            self.finished = Some(0.0);
            if let Some(race) = &mut self.race {
                race.finish();
            }
        }
        let ground = self.course.at(self.along).pos[1];
        if pos[1] < ground - 25.0 {
            self.crash(CrashReason::LeftTrail, 0.0);
        }
    }

    /// Legt fest, wo der Drift endet: weit genug hinter dem Bogen, mit Abstand zu den Banden.
    fn plan_drift(&self, steer: f32) -> Drift {
        let v = self.world.bodies[self.bike].linvel();
        let speed = v.x.hypot(v.z);
        let last = self.course.length - DRIFT_MARGIN;
        let way = speed * speed / (2.0 * DRIFT_DECEL) + 0.35 * speed;
        let s = (self.along + way.max(DRIFT_MIN_WAY)).min(last);
        let station = self.course.at(s);
        let (sin, cos) = station.heading.sin_cos();
        let u = self.across.clamp(-DRIFT_LANE, DRIFT_LANE);
        let [x, y, z] = station.pos;
        let side = if steer.abs() > 0.2 {
            steer.signum()
        } else if self.across < 0.0 {
            // Die Nase zeigt zur Mitte, dort ist mehr Platz.
            1.0
        } else {
            -1.0
        };
        let ahead = Vector::new(-sin, 0.0, -cos);
        Drift {
            side,
            stop: [x + cos * u, y, z - sin * u],
            travel: Vector::new(v.x, 0.0, v.z)
                .try_normalize()
                .unwrap_or(ahead)
                .to_array(),
            right: [cos, 0.0, -sin],
            lane: u,
            angle: DRIFT_ANGLE_DEG.to_radians() * ((speed - 1.5) / 3.5).clamp(0.0, 1.0),
            time: 0.0,
            stopped: None,
        }
    }

    fn crash(&mut self, reason: CrashReason, impact: f32) {
        self.rider.crash(&mut self.state, reason, impact);
    }

    /// Stellt das Bike an den Start und beginnt eine Fahrt auf Zeit mit Countdown.
    pub fn start_race(&mut self) {
        self.go_to_checkpoint(0, 0.0);
        self.race = Some(Race::new());
    }

    /// Zurück zum letzten erreichten Checkpoint, mit etwas Schwung. Die Uhr läuft weiter.
    pub fn reset(&mut self) {
        let speed = if self.checkpoint == 0 {
            0.0
        } else {
            self.spec.crash.restart_speed
        };
        self.put_on_trail(self.course.checkpoints[self.checkpoint].s, speed);
    }

    /// Setzt das Bike an einen Checkpoint, ohne Uhr. Zu große Nummern führen zum letzten.
    pub fn go_to_checkpoint(&mut self, index: usize, speed: f32) {
        self.race = None;
        self.checkpoint = index.min(self.course.checkpoints.len() - 1);
        self.put_on_trail(self.course.checkpoints[self.checkpoint].s, speed);
    }

    /// Setzt das Bike an eine beliebige Stelle des Trails, für Prüfung und Entwicklerwerkzeuge.
    pub fn start_at(&mut self, s: f32, speed: f32) {
        let passed = self.course.checkpoints.partition_point(|c| c.s <= s);
        self.checkpoint = passed.saturating_sub(1);
        self.race = None;
        self.put_on_trail(s, speed);
    }

    fn put_on_trail(&mut self, s: f32, speed: f32) {
        let station = self.course.at(s);
        self.along = s;
        self.across = 0.0;
        self.finished = None;
        let here = self.course.at(s + 0.6).pos;
        let back = self.course.at(s - 0.6).pos;
        let slope = ((here[1] - back[1]) / 1.2).atan();
        let rotation =
            Rotation::from_rotation_y(station.heading) * Rotation::from_rotation_x(slope);
        let position = Vector::from_array(station.pos)
            + rotation * Vector::Y * (self.spec.body.com_height + 0.02);
        let body = &mut self.world.bodies[self.bike];
        body.set_position(RPose::from_parts(position, rotation), true);
        body.set_linvel(rotation * Vector::NEG_Z * speed, true);
        body.set_angvel(Vector::ZERO, true);
        self.rider = Rider::default();
        self.state = BikeState {
            speed,
            grounded: true,
            ..BikeState::default()
        };
    }

    /// Setzt das Bike frei in die Welt, für Tests und Entwicklerwerkzeuge.
    pub fn place(&mut self, pose: Pose, velocity: [f32; 3]) {
        let body = &mut self.world.bodies[self.bike];
        let [x, y, z, w] = pose.rotation;
        body.set_position(
            RPose::from_parts(
                Vector::from_array(pose.translation),
                Rotation::from_xyzw(x, y, z, w).normalize(),
            ),
            true,
        );
        body.set_linvel(Vector::from_array(velocity), true);
        body.set_angvel(Vector::ZERO, true);
        self.rider = Rider::default();
        self.state = BikeState::default();
        self.race = None;
    }

    /// Lage des Bikes: Schwerpunkt mit voller Drehung (Kurs, Nicken, Schräglage).
    pub fn bike_pose(&self) -> Pose {
        let p = self.world.bodies[self.bike].position();
        Pose {
            translation: p.translation.to_array(),
            rotation: p.rotation.to_array(),
        }
    }

    pub fn velocity(&self) -> [f32; 3] {
        self.world.bodies[self.bike].linvel().to_array()
    }

    pub fn state(&self) -> &BikeState {
        &self.state
    }

    pub fn course(&self) -> &Course {
        &self.course
    }

    pub fn spec(&self) -> &BikeSpec {
        &self.spec
    }

    /// Übernimmt neue Bikewerte sofort. Ungültige Werte werden abgelehnt.
    pub fn set_spec(&mut self, spec: BikeSpec) -> Result<(), String> {
        spec.validate()?;
        if spec.body != self.spec.body {
            let old = &self.world.bodies[self.bike];
            let (pose, linvel, angvel) = (*old.position(), old.linvel(), old.angvel());
            self.world.remove_body(self.bike);
            self.bike = insert_bike(&mut self.world, &spec);
            let body = &mut self.world.bodies[self.bike];
            body.set_position(pose, true);
            body.set_linvel(linvel, true);
            body.set_angvel(angvel, true);
        }
        self.spec = spec;
        Ok(())
    }

    /// Weg entlang des Trails in Metern und Abstand von der Mitte nach rechts.
    pub fn progress(&self) -> (f32, f32) {
        (self.along, self.across)
    }

    /// Nummer des letzten erreichten Checkpoints.
    pub fn checkpoint(&self) -> usize {
        self.checkpoint
    }

    /// Zeit in Sekunden, seit das Bike über die Ziellinie ist.
    pub fn finished(&self) -> Option<f32> {
        self.finished
    }

    /// Laufende oder beendete Fahrt auf Zeit.
    pub fn race(&self) -> Option<&Race> {
        self.race.as_ref()
    }

    /// Anzahl der bisher ausgeführten Takte.
    pub fn tick(&self) -> u64 {
        self.tick
    }
}

/// Ab dieser Breite in Metern hält ein Fels das Bike auf, kleinere sind nur zu sehen.
const SOLID_ROCK: f32 = 0.7;

/// Bremskraft hinter dem Ziel (0..1), bis der Drift beginnt.
const FINISH_BRAKE: f32 = 0.6;

/// Drift am Ziel: übliche Verzögerung in m/s², größter Winkel zur Fahrt, kürzester Weg, Abstand
/// zum Ende des Auslaufs und zur Mitte, jeweils in Metern.
const DRIFT_DECEL: f32 = 5.5;
const DRIFT_ANGLE_DEG: f32 = 82.0;
const DRIFT_MIN_WAY: f32 = 7.0;
const DRIFT_MARGIN: f32 = 11.0;
const DRIFT_LANE: f32 = 1.2;
/// Weiter außen fehlt der Platz zum Querstellen, dort rollt das Bike nur aus. In Metern.
const DRIFT_START: f32 = 4.6;

fn insert_board(world: &mut PhysicsWorld, board: &track::finish::Board, height: f32, depth: f32) {
    let (a, b) = (Vector::from_array(board.from), Vector::from_array(board.to));
    let along = b - a;
    let turn = Rotation::from_rotation_y((-along.z).atan2(along.x))
        * Rotation::from_rotation_z(along.y.atan2(along.x.hypot(along.z)));
    let middle = (a + b) * 0.5 + Vector::Y * height * 0.5;
    world.insert(
        RigidBodyBuilder::fixed().pose(RPose::from_parts(middle, turn)),
        ColliderBuilder::cuboid(along.length() * 0.5, height * 0.5, depth * 0.5).friction(0.2),
    );
}

/// Wände und Banden am Start halten bis zu dieser Höhe, auch wo sie niedriger aussehen: Der
/// Stoßkörper des Bikes sitzt am Schwerpunkt und käme sonst darüber hinweg.
const START_GUARD: f32 = 1.8;

/// Holzboden, Wände der Starthütte und die Banden an der Rampe.
fn insert_start(world: &mut PhysicsWorld, start: &track::start::Start) {
    use track::start::WALL_DEPTH;
    let vertices = start.deck.iter().flat_map(|p| [p.left, p.right]);
    let indices = (0..start.deck.len() as u32 - 1)
        .map(|i| i * 2)
        .flat_map(|i| [[i, i + 1, i + 3], [i, i + 3, i + 2]]);
    let floor = ColliderBuilder::trimesh_with_flags(
        vertices.map(Vector::from_array).collect(),
        indices.collect(),
        TriMeshFlags::FIX_INTERNAL_EDGES,
    )
    .expect("Netz ist nicht leer");
    world.insert(RigidBodyBuilder::fixed(), floor.friction(0.4));
    for board in start.walls.iter().chain(&start.rails) {
        insert_board(world, board, START_GUARD, WALL_DEPTH);
    }
}

/// Banden und die Füße des Zielbogens.
fn insert_finish(world: &mut PhysicsWorld, finish: &track::finish::Finish) {
    use track::finish::{ARCH_RADIUS, BOARD_DEPTH, BOARD_HEIGHT};
    for board in &finish.boards {
        insert_board(world, board, BOARD_HEIGHT, BOARD_DEPTH);
    }
    for [x, y, z] in finish.arch {
        world.insert(
            RigidBodyBuilder::fixed().translation(Vector::new(x, y + 2.0, z)),
            ColliderBuilder::cylinder(2.0, ARCH_RADIUS).friction(0.2),
        );
    }
}

/// Höhenraster als Kollision, mit denselben Dreiecken wie [`HeightGrid::sample`].
fn grid_collider(grid: &HeightGrid) -> (RigidBodyBuilder, ColliderBuilder) {
    // Rapier zählt Zeilen entlang Z und Spalten entlang X, mittig um den Ursprung.
    let heights = rapier3d::parry::utils::Array2::from_fn(grid.rows, grid.cols, |r, c| {
        grid.heights[r * grid.cols + c]
    });
    let size = [
        (grid.cols - 1) as f32 * grid.cell,
        (grid.rows - 1) as f32 * grid.cell,
    ];
    let center = Vector::new(
        grid.origin[0] + size[0] * 0.5,
        0.0,
        grid.origin[1] + size[1] * 0.5,
    );
    (
        RigidBodyBuilder::fixed().translation(center),
        ColliderBuilder::heightfield(heights, Vector::new(size[0], 1.0, size[1])).friction(0.4),
    )
}

fn mesh_collider(mesh: &SurfaceMesh) -> ColliderBuilder {
    let vertices = mesh.positions.iter().copied().map(Vector::from_array);
    ColliderBuilder::trimesh_with_flags(
        vertices.collect(),
        mesh.indices.clone(),
        TriMeshFlags::FIX_INTERNAL_EDGES,
    )
    .expect("Netz ist nicht leer")
    .friction(0.4)
}

fn insert_bike(world: &mut PhysicsWorld, spec: &BikeSpec) -> RigidBodyHandle {
    let body = &spec.body;
    let mass = MassProperties::new(Vector::ZERO, body.mass, Vector::splat(body.inertia));
    let (handle, _) = world.insert(
        RigidBodyBuilder::dynamic()
            .additional_mass_properties(mass)
            .ccd_enabled(true)
            .can_sleep(false),
        ColliderBuilder::ball(body.collider_radius)
            .density(0.0)
            .friction(0.2),
    );
    handle
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Buckliges Raster ohne Trail: Kollision und `sample` müssen dieselbe Fläche ergeben.
    #[test]
    fn hoehenraster_und_kollision_stimmen_ueberein() {
        let grid = HeightGrid {
            origin: [-30.0, 10.0],
            cell: 2.0,
            cols: 21,
            rows: 31,
            heights: (0..21 * 31)
                .map(|i| ((i * 7919) % 13) as f32 * 0.3 + (i / 21) as f32)
                .collect(),
        };
        let mut world = PhysicsWorld::new();
        let (body, collider) = grid_collider(&grid);
        world.insert(body, collider);
        world.step();
        for i in 0..200 {
            let (x, z) = (-29.5 + (i % 20) as f32 * 1.93, 10.7 + (i / 20) as f32 * 5.7);
            let ray = Ray::new(Vector::new(x, 100.0, z), Vector::NEG_Y);
            let (_, distance) = world
                .cast_ray(&ray, 200.0, true, QueryFilter::default())
                .expect("Gelände getroffen");
            let expected = grid.sample(x, z);
            assert!(
                (100.0 - distance - expected).abs() < 0.01,
                "({x}, {z}): Strahl {}, Raster {expected}",
                100.0 - distance
            );
        }
    }
}
