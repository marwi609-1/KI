//! Messfahrt (nur Feature `dev`, Taste F6): Der Autopilot fährt mit jeder Grafikvariante gleich
//! lange dieselbe Strecke und zeigt Bildrate und Bildzeiten zum Kopieren. F7 wechselt von Hand.
//! F8 übergibt dem Autopiloten eine normale Fahrt, zum Zuschauen und für den Browsertest.
//!
//! Browser begrenzen die Bildrate auf die Bildwiederholrate des Monitors. Liegen alle
//! Varianten dort, ist das Ergebnis „reicht“, sagt aber nichts über die Reserve.

use bevy::prelude::*;
use bevy::render::renderer::RenderAdapterInfo;
use bevy::window::PrimaryWindow;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use sim::track::course::{Checkpoint, Course, Tree};
use sim::{Autopilot, ControlInput};

use crate::scene::{LoadInfo, Variant};
use crate::sim_bridge::{Jump, JumpTo, PlayerInput, SimCost, SimState};

pub struct BenchPlugin;

impl Plugin for BenchPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Bench::default())
            .insert_resource(StartupStall::default())
            .insert_resource(AutoRide(false))
            .add_systems(
                Update,
                (
                    track_startup,
                    start,
                    hand_over,
                    cycle_variant.run_if(not(is_running)),
                    measure,
                )
                    .chain(),
            )
            .add_systems(
                RunFixedMainLoop,
                autopilot
                    .run_if(is_autopiloted)
                    .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
            )
            .add_systems(EguiPrimaryContextPass, result_ui);
    }
}

/// Einschwingzeit je Variante in Sekunden, gerechnet ab dem letzten Hänger.
const WARMUP: f32 = 1.5;
const MEASURE: f32 = 8.0;
/// Startpunkt jeder Variante. Auf den kurzen Trails geht es von dort durch die Steilkurve in den
/// Wald, auf langen beginnt sie dort, wo die meisten Bäume stehen.
fn start_point(course: &Course) -> Jump {
    const SPEED: f32 = 12.0;
    if course.length < 2000.0 {
        return Jump::Checkpoint(2, SPEED);
    }
    let around = |c: &Checkpoint| {
        let near = |t: &&Tree| (t.pos[0] - c.pos[0]).hypot(t.pos[2] - c.pos[2]) < 90.0;
        course.trees.iter().filter(near).count()
    };
    let places = course.checkpoints.iter().enumerate();
    let densest = places.max_by_key(|(_, c)| around(c)).map_or(0, |(i, _)| i);
    Jump::Checkpoint(densest, SPEED)
}
/// Ab dieser Bildzeit (ms) gilt ein Bild während des Einschwingens als Hänger. Unter Windows
/// übersetzt der Browser neue Shader für Direct3D 11, das kann das Bild sekundenlang anhalten.
const STALL_MS: f32 = 250.0;
/// Danach wird auf jeden Fall gemessen, auch wenn jedes Bild so lange dauert.
const MAX_WARMUP_FRAMES: u32 = 600;

#[derive(Resource, Default)]
pub struct Bench {
    /// Laufende Variante und verstrichene Zeit in Sekunden.
    running: Option<(usize, f32)>,
    samples: Vec<f32>,
    /// Bilder seit dem Umschalten und längstes davon in Millisekunden.
    warmup_frames: u32,
    stall_ms: f32,
    rows: Vec<String>,
    report: Option<String>,
}

impl Bench {
    pub fn is_active(&self) -> bool {
        self.running.is_some()
    }
}

/// Längstes Bild in den ersten 5 s nach dem Ladebildschirm, in Millisekunden.
#[derive(Resource, Default)]
struct StartupStall {
    max_ms: f32,
    since_ready: f32,
}

fn track_startup(time: Res<Time<Real>>, load: Res<LoadInfo>, mut stall: ResMut<StartupStall>) {
    if load.ready_ms.is_none() || stall.since_ready > 5.0 {
        return;
    }
    // Das erste Bild nach der Freigabe zählt noch zum Vorbereiten.
    if stall.since_ready > 0.0 {
        stall.max_ms = stall.max_ms.max(time.delta_secs() * 1000.0);
    }
    stall.since_ready += time.delta_secs().clamp(0.001, 0.1);
}

/// Der Autopilot lenkt eine normale Fahrt.
#[derive(Resource)]
pub struct AutoRide(bool);

/// F8 schaltet den Autopiloten ein, F8 oder W wieder aus.
fn hand_over(keys: Res<ButtonInput<KeyCode>>, mut auto: ResMut<AutoRide>) {
    if keys.just_pressed(KeyCode::F8) {
        auto.0 = !auto.0;
    } else if keys.just_pressed(KeyCode::KeyW) && auto.0 {
        auto.0 = false;
    }
}

pub fn is_autopiloted(bench: Res<Bench>, auto: Res<AutoRide>) -> bool {
    bench.is_active() || auto.0
}

pub fn is_running(bench: Res<Bench>) -> bool {
    bench.is_active()
}

fn start(
    keys: Res<ButtonInput<KeyCode>>,
    load: Res<LoadInfo>,
    mut bench: ResMut<Bench>,
    mut variant: ResMut<Variant>,
    mut jump: ResMut<JumpTo>,
    sim: Res<SimState>,
) {
    if keys.just_pressed(KeyCode::F6) && bench.running.is_none() && load.ready_ms.is_some() {
        *bench = Bench {
            running: Some((0, 0.0)),
            ..default()
        };
        *variant = Variant::ALL[0];
        jump.0 = Some(start_point(sim.0.course()));
    }
}

fn cycle_variant(keys: Res<ButtonInput<KeyCode>>, mut variant: ResMut<Variant>) {
    if keys.just_pressed(KeyCode::F7) {
        let i = Variant::ALL
            .iter()
            .position(|v| *v == *variant)
            .unwrap_or(0);
        *variant = Variant::ALL[(i + 1) % Variant::ALL.len()];
    }
}

/// Tricktaste und Absprung bleiben beim Menschen, so lassen sich Flips an jeder Schanze ansehen.
fn autopilot(sim: Res<SimState>, keys: Res<ButtonInput<KeyCode>>, mut input: ResMut<PlayerInput>) {
    input.0 = Autopilot::default().drive(&sim.0);
    input.0.flip = keys.pressed(KeyCode::KeyE);
    input.0.preload |= keys.pressed(KeyCode::Space);
}

#[allow(clippy::too_many_arguments)]
fn measure(
    time: Res<Time<Real>>,
    load: Res<LoadInfo>,
    startup: Res<StartupStall>,
    adapter: Res<RenderAdapterInfo>,
    window: Query<&Window, With<PrimaryWindow>>,
    meshes: Query<&ViewVisibility, With<Mesh3d>>,
    sim: Res<SimState>,
    mut bench: ResMut<Bench>,
    mut variant: ResMut<Variant>,
    mut input: ResMut<PlayerInput>,
    mut jump: ResMut<JumpTo>,
    cost: Res<SimCost>,
) {
    let bench = &mut *bench;
    let Some((index, elapsed)) = &mut bench.running else {
        return;
    };
    let dt = time.delta_secs();
    if *elapsed <= WARMUP && bench.samples.is_empty() {
        bench.warmup_frames += 1;
        bench.stall_ms = bench.stall_ms.max(dt * 1000.0);
        *elapsed = if dt * 1000.0 > STALL_MS && bench.warmup_frames < MAX_WARMUP_FRAMES {
            0.0
        } else {
            *elapsed + dt
        };
        return;
    }
    *elapsed += dt;
    bench.samples.push(dt * 1000.0);
    if *elapsed < WARMUP + MEASURE {
        return;
    }

    bench.samples.sort_by(f32::total_cmp);
    let n = bench.samples.len();
    let mean = bench.samples.iter().sum::<f32>() / n as f32;
    let at = |q: f32| bench.samples[((n as f32 * q) as usize).min(n - 1)];
    let row = format!(
        "{:<22} {:>5.1} FPS | 95 %: {:>5.1} ms | 99 %: {:>5.1} ms | Hänger {:>5.2} s | {} Obj. | Sim {:.1} ms",
        Variant::ALL[*index].name,
        1000.0 / mean,
        at(0.95),
        at(0.99),
        bench.stall_ms / 1000.0,
        meshes.iter().filter(|v| v.get()).count(),
        cost.0,
    );
    info!("Messung: {row}");
    bench.rows.push(row);
    bench.samples.clear();
    bench.warmup_frames = 0;
    bench.stall_ms = 0.0;

    let next = *index + 1;
    if next < Variant::ALL.len() {
        bench.running = Some((next, 0.0));
        *variant = Variant::ALL[next];
        jump.0 = Some(start_point(sim.0.course()));
        return;
    }
    bench.running = None;
    *variant = Variant::ALL[0];
    input.0 = ControlInput::default();
    let size = window
        .single()
        .map(|w| {
            format!(
                "{} × {} Bildpunkte (Skalierung {})",
                w.physical_width(),
                w.physical_height(),
                w.scale_factor()
            )
        })
        .unwrap_or_default();
    bench.report = Some(format!(
        "{} · Phase 4 · {}\nGPU: {} ({:?})\nBild: {size}\nLaden: {}, längster Hänger danach {:.2} s\n{}",
        crate::GAME_TITLE,
        sim.0.course().name,
        adapter.name,
        adapter.backend,
        load.summary(),
        startup.max_ms / 1000.0,
        bench.rows.join("\n")
    ));
    info!("Messung: fertig");
}

fn result_ui(mut contexts: EguiContexts, mut bench: ResMut<Bench>) -> Result {
    let ctx = contexts.ctx_mut()?;
    if let Some((index, _)) = bench.running {
        egui::Window::new("Messfahrt läuft")
            .anchor(egui::Align2::CENTER_TOP, [0.0, 12.0])
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!(
                    "{} von {}: {}\nBitte Fenster im Vordergrund lassen.",
                    index + 1,
                    Variant::ALL.len(),
                    Variant::ALL[index].name
                ));
            });
        return Ok(());
    }
    let mut open = bench.report.is_some();
    if let Some(report) = &mut bench.report {
        egui::Window::new("Messergebnis")
            .open(&mut open)
            .default_width(900.0)
            .show(ctx, |ui| {
                if ui.button("Alles kopieren").clicked() {
                    ui.ctx().copy_text(report.clone());
                }
                ui.add(
                    egui::TextEdit::multiline(&mut report.as_str())
                        .font(egui::TextStyle::Monospace)
                        .desired_width(f32::INFINITY),
                );
            });
    }
    if !open {
        bench.report = None;
    }
    Ok(())
}
