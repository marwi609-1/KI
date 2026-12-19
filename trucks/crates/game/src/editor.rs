//! Strecken-Editor (nur Feature `dev`, Taste F3).
//!
//! Draufsicht auf die ganze Strecke. Kontrollpunkte lassen sich ziehen, einfügen und löschen,
//! Breite, Höhe, Querneigung, Untergrund, Ränder und Objekte per Regler ändern. Nach jeder
//! Änderung wird die Strecke geprüft und, wenn sie gültig ist, nach kurzer Pause neu gebaut,
//! damit man sofort testfahren kann. Ergebnis: „JSON kopieren“ (bzw. nativ „Speichern“) nach
//! `content/tracks/<id>.json`.

// Bevy-Systeme bekommen ihre Ressourcen als Parameter, viele davon sind hier normal.
#![allow(clippy::too_many_arguments)]

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use bevy_egui::input::EguiWantsInput;
use bevy_egui::{EguiContexts, EguiPrimaryContextPass, egui};
use sim::track::{
    self, BlockStyle, Centerline, ControlPoint, Edge, Surface, TrackDesc, TrackObject,
};

use crate::camera::TopDownCamera;
use crate::sim_bridge::{
    ActiveScene, EditorActive, PlayerInput, PlayerPoses, START_TRACK, SceneSource, SimState,
    load_scene,
};

pub struct EditorPlugin;

impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Editor::default())
            .add_systems(Update, toggle_editor)
            .add_systems(
                Update,
                (editor_camera, pick_and_drag, rebuild_when_idle, draw_editor)
                    .chain()
                    .after(toggle_editor)
                    .run_if(|active: Res<EditorActive>| active.0),
            )
            .add_systems(EguiPrimaryContextPass, editor_ui);
    }
}

/// Pause nach der letzten Änderung, bevor neu gebaut wird (Sekunden).
const REBUILD_DELAY: f64 = 0.35;

#[derive(Resource)]
struct Editor {
    desc: TrackDesc,
    /// Stand beim Öffnen, für „Verwerfen“.
    original: TrackDesc,
    preview: Centerline,
    errors: Vec<String>,
    selected: Option<usize>,
    dragging: Option<usize>,
    /// Zeitpunkt der letzten noch nicht gebauten Änderung.
    pending_since: Option<f64>,
    /// Kamera: Mittelpunkt `[x, z]` und sichtbare Breite.
    center: Vec2,
    view_width: f32,
    paste: String,
    show_paste: bool,
    message: String,
}

impl Default for Editor {
    fn default() -> Self {
        let desc = track::builtin(START_TRACK).expect("Startstrecke vorhanden");
        Self {
            preview: Centerline::new(&desc.points),
            original: desc.clone(),
            desc,
            errors: Vec::new(),
            selected: None,
            dragging: None,
            pending_since: None,
            center: Vec2::ZERO,
            view_width: 300.0,
            paste: String::new(),
            show_paste: false,
            message: String::new(),
        }
    }
}

impl Editor {
    /// Nach jeder Änderung: Vorschau und Prüfung aktualisieren.
    fn changed(&mut self, now: f64) {
        self.preview = Centerline::new(&self.desc.points);
        self.errors = track::validate(&self.desc);
        self.pending_since = Some(now);
    }

    fn set_desc(&mut self, desc: TrackDesc, now: f64) {
        self.desc = desc;
        self.selected = None;
        self.dragging = None;
        self.changed(now);
        self.frame_track();
    }

    /// Kamera so setzen, dass die ganze Strecke sichtbar ist.
    fn frame_track(&mut self) {
        let mut min = Vec2::splat(f32::INFINITY);
        let mut max = Vec2::splat(f32::NEG_INFINITY);
        for p in &self.desc.points {
            let v = Vec2::from_array(p.pos);
            min = min.min(v);
            max = max.max(v);
        }
        if min.x.is_finite() {
            self.center = (min + max) * 0.5;
            self.view_width = ((max - min).max_element() * 1.4).clamp(60.0, 900.0);
        }
    }
}

fn toggle_editor(
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut editor: ResMut<Editor>,
    mut active: ResMut<EditorActive>,
    mut input: ResMut<PlayerInput>,
    mut sim: ResMut<SimState>,
    mut poses: ResMut<PlayerPoses>,
    mut scene: ResMut<ActiveScene>,
) {
    if !keys.just_pressed(KeyCode::F3) {
        return;
    }
    if active.0 {
        close_editor(&mut editor, &mut active, &mut sim, &mut poses, &mut scene);
        return;
    }
    let now = time.elapsed_secs_f64();
    let desc = match &scene.source {
        SceneSource::Track(desc) => desc.clone(),
        SceneSource::TestCourse => {
            let Some(desc) = track::builtin(START_TRACK) else {
                return;
            };
            load_scene(
                SceneSource::Track(desc.clone()),
                &mut sim,
                &mut poses,
                &mut scene,
            );
            desc
        }
    };
    editor.original = desc.clone();
    editor.set_desc(desc, now);
    editor.pending_since = None;
    editor.message.clear();
    active.0 = true;
    // Der Truck bleibt stehen, solange der Editor offen ist.
    input.0 = default();
}

/// Schließt den Editor. Noch nicht gebaute, gültige Änderungen werden übernommen.
fn close_editor(
    editor: &mut Editor,
    active: &mut EditorActive,
    sim: &mut SimState,
    poses: &mut PlayerPoses,
    scene: &mut ActiveScene,
) {
    if editor.pending_since.is_some() && editor.errors.is_empty() {
        load_scene(SceneSource::Track(editor.desc.clone()), sim, poses, scene);
        editor.pending_since = None;
    }
    editor.dragging = None;
    active.0 = false;
}

fn editor_camera(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    wants: Res<EguiWantsInput>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut editor: ResMut<Editor>,
    mut cameras: Query<(&TopDownCamera, &mut Transform)>,
) {
    let Ok(window) = window.single() else { return };
    let dt = time.delta_secs();
    let width_px = window.width().max(1.0);
    let aspect = width_px / window.height().max(1.0);

    if !wants.wants_keyboard_input() {
        let mut pan = Vec2::ZERO;
        let key = |codes: &[KeyCode]| codes.iter().any(|k| keys.pressed(*k));
        if key(&[KeyCode::KeyW, KeyCode::ArrowUp]) {
            pan.y -= 1.0;
        }
        if key(&[KeyCode::KeyS, KeyCode::ArrowDown]) {
            pan.y += 1.0;
        }
        if key(&[KeyCode::KeyA, KeyCode::ArrowLeft]) {
            pan.x -= 1.0;
        }
        if key(&[KeyCode::KeyD, KeyCode::ArrowRight]) {
            pan.x += 1.0;
        }
        let speed = editor.view_width * 0.8;
        editor.center += pan * speed * dt;
    }
    if !wants.is_pointer_over_area() {
        if mouse.pressed(MouseButton::Right) || mouse.pressed(MouseButton::Middle) {
            let meters_per_px = editor.view_width / width_px;
            editor.center -= motion.delta * meters_per_px;
        }
        let lines = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
        };
        if lines != 0.0 {
            editor.view_width = (editor.view_width * 0.88_f32.powf(lines)).clamp(30.0, 1200.0);
        }
    }

    for (settings, mut transform) in &mut cameras {
        let height =
            editor.view_width / aspect / (2.0 * (settings.fov_deg.to_radians() * 0.5).tan());
        let target = Vec3::new(editor.center.x, 0.0, editor.center.y);
        // Senkrecht von oben, Norden (−Z) oben.
        *transform =
            Transform::from_translation(target + Vec3::Y * height).looking_at(target, Vec3::NEG_Z);
    }
}

/// Lage des Mauszeigers auf der Ebene `y = 0` als `[x, z]`.
fn cursor_on_ground(window: &Window, camera: (&Camera, &GlobalTransform)) -> Option<Vec2> {
    let cursor = window.cursor_position()?;
    let ray = camera.0.viewport_to_world(camera.1, cursor).ok()?;
    let t = ray.intersect_plane(Vec3::ZERO, InfinitePlane3d::new(Vec3::Y))?;
    let p = ray.get_point(t);
    Some(Vec2::new(p.x, p.z))
}

fn pick_and_drag(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    wants: Res<EguiWantsInput>,
    window: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<TopDownCamera>>,
    mut editor: ResMut<Editor>,
) {
    let now = time.elapsed_secs_f64();
    let (Ok(window), Ok(camera)) = (window.single(), cameras.single()) else {
        return;
    };
    let cursor = cursor_on_ground(window, camera);

    if mouse.just_released(MouseButton::Left) && editor.dragging.take().is_some() {
        editor.pending_since = Some(now);
    }
    if let (Some(i), Some(p)) = (editor.dragging, cursor) {
        let p = p.to_array();
        if editor.desc.points[i].pos != p {
            editor.desc.points[i].pos = [round1(p[0]), round1(p[1])];
            editor.changed(now);
            // Erst nach dem Loslassen bauen.
            editor.pending_since = None;
        }
    }

    if !wants.wants_keyboard_input()
        && keys.just_pressed(KeyCode::Delete)
        && let Some(i) = editor.selected
        && editor.desc.points.len() > 4
    {
        editor.desc.points.remove(i);
        editor.selected = None;
        editor.changed(now);
    }

    if wants.is_pointer_over_area() || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(p) = cursor else { return };
    let pick_radius = (editor.view_width * 0.015).max(2.0);
    let hit = editor
        .desc
        .points
        .iter()
        .enumerate()
        .map(|(i, cp)| (i, Vec2::from_array(cp.pos).distance(p)))
        .filter(|(_, d)| *d < pick_radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i);
    if let Some(i) = hit {
        editor.selected = Some(i);
        editor.dragging = Some(i);
    } else if keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight) {
        // Neuen Punkt in den nächsten Abschnitt einfügen.
        let near = editor.preview.nearest(p.to_array());
        let seg = editor.preview.samples[near.index].segment;
        let n = editor.desc.points.len();
        let (a, b) = (&editor.desc.points[seg], &editor.desc.points[(seg + 1) % n]);
        let point = ControlPoint {
            pos: [round1(p.x), round1(p.y)],
            height: (a.height + b.height) * 0.5,
            width: (a.width + b.width) * 0.5,
            bank_deg: (a.bank_deg + b.bank_deg) * 0.5,
            ..a.clone()
        };
        editor.desc.points.insert(seg + 1, point);
        editor.selected = Some(seg + 1);
        editor.changed(now);
    } else {
        editor.selected = None;
    }
}

fn round1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

fn rebuild_when_idle(
    time: Res<Time>,
    mut editor: ResMut<Editor>,
    mut sim: ResMut<SimState>,
    mut poses: ResMut<PlayerPoses>,
    mut scene: ResMut<ActiveScene>,
) {
    let Some(since) = editor.pending_since else {
        return;
    };
    if editor.dragging.is_some() || time.elapsed_secs_f64() - since < REBUILD_DELAY {
        return;
    }
    editor.pending_since = None;
    if editor.errors.is_empty() {
        load_scene(
            SceneSource::Track(editor.desc.clone()),
            &mut sim,
            &mut poses,
            &mut scene,
        );
        editor.message = "Neu gebaut.".into();
    } else {
        editor.message = "Nicht gebaut: Strecke hat Fehler.".into();
    }
}

fn draw_editor(editor: Res<Editor>, mut gizmos: Gizmos) {
    let line = &editor.preview;
    let n = line.samples.len();
    if n == 0 {
        return;
    }
    let ok = editor.errors.is_empty();
    let edge_color = if ok {
        Color::srgb(1.0, 1.0, 1.0)
    } else {
        Color::srgb(1.0, 0.3, 0.2)
    };
    let lift = 0.4;
    let at = |smp: &track::Sample, d: f32| {
        let p = smp.surface_point(d);
        Vec3::new(p[0], p[1] + lift, p[2])
    };
    for i in 0..n {
        let a = &line.samples[i];
        let b = &line.samples[(i + 1) % n];
        gizmos.line(at(a, 0.0), at(b, 0.0), Color::srgb(0.9, 0.9, 0.3));
        for side in [-0.5, 0.5] {
            gizmos.line(at(a, a.width * side), at(b, b.width * side), edge_color);
        }
    }
    // Start-Ziel-Linie.
    let s0 = &line.samples[0];
    gizmos.line(
        at(s0, -s0.width * 0.5),
        at(s0, s0.width * 0.5),
        Color::srgb(1.0, 0.2, 0.2),
    );
    for (i, cp) in editor.desc.points.iter().enumerate() {
        let selected = editor.selected == Some(i);
        let radius = (editor.view_width * 0.01).max(1.2) * if selected { 1.5 } else { 1.0 };
        let center = Vec3::new(cp.pos[0], cp.height + lift, cp.pos[1]);
        gizmos.circle(
            Isometry3d::new(center, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
            radius,
            if selected {
                Color::srgb(1.0, 0.85, 0.1)
            } else {
                Color::srgb(1.0, 0.3, 0.2)
            },
        );
    }
    for obj in &editor.desc.objects {
        let smp = line.at(obj.s());
        let p = at(&smp, 0.0);
        let color = Color::srgb(0.2, 0.9, 1.0);
        gizmos.line(p - Vec3::X * 2.0, p + Vec3::X * 2.0, color);
        gizmos.line(p - Vec3::Z * 2.0, p + Vec3::Z * 2.0, color);
    }
}

fn surface_combo(ui: &mut egui::Ui, id: &str, value: &mut Surface) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.label())
        .show_ui(ui, |ui| {
            for s in Surface::ALL {
                ui.selectable_value(value, s, s.label());
            }
        });
}

fn edge_combo(ui: &mut egui::Ui, id: &str, value: &mut Edge) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(value.label())
        .show_ui(ui, |ui| {
            for e in Edge::ALL {
                ui.selectable_value(value, e, e.label());
            }
        });
}

fn editor_ui(
    mut contexts: EguiContexts,
    time: Res<Time>,
    mut editor: ResMut<Editor>,
    mut active: ResMut<EditorActive>,
    mut sim: ResMut<SimState>,
    mut poses: ResMut<PlayerPoses>,
    mut scene: ResMut<ActiveScene>,
    cameras: Query<(&Camera, &GlobalTransform), With<TopDownCamera>>,
) -> Result {
    if !active.0 {
        return Ok(());
    }
    let ctx = contexts.ctx_mut()?;
    let now = time.elapsed_secs_f64();

    // Nummern der Kontrollpunkte neben die Punkte schreiben.
    if let Ok((camera, transform)) = cameras.single() {
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("editor_labels"),
        ));
        for (i, cp) in editor.desc.points.iter().enumerate() {
            let world = Vec3::new(cp.pos[0], cp.height, cp.pos[1]);
            if let Ok(screen) = camera.world_to_viewport(transform, world) {
                painter.text(
                    egui::pos2(screen.x + 10.0, screen.y - 10.0),
                    egui::Align2::LEFT_BOTTOM,
                    i.to_string(),
                    egui::FontId::proportional(14.0),
                    egui::Color32::WHITE,
                );
            }
        }
    }

    let mut desc = editor.desc.clone();
    let mut selected = editor.selected;
    let mut close = false;
    let mut discard = false;
    let mut load_json: Option<String> = None;
    let length = editor.preview.length;
    let mut paste = std::mem::take(&mut editor.paste);
    let mut show_paste = editor.show_paste;
    let mut message = std::mem::take(&mut editor.message);

    egui::Window::new("Strecken-Editor")
        .default_pos([ctx.content_rect().width() - 380.0, 12.0])
        .default_width(360.0)
        .vscroll(true)
        .show(ctx, |ui| {
            ui.label(
                "Linksklick: Punkt wählen und ziehen · Shift+Klick: Punkt einfügen · Entf: Punkt löschen\n\
                 Rechte Maustaste oder WASD: verschieben · Mausrad: Zoom · F3: schließen",
            );
            ui.separator();
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.text_edit_singleline(&mut desc.display_name);
            });
            ui.horizontal(|ui| {
                ui.label("id");
                ui.text_edit_singleline(&mut desc.id);
                ui.label("Runden");
                ui.add(egui::DragValue::new(&mut desc.laps).range(1..=20));
            });
            ui.label(format!(
                "Länge {length:.0} m · {} Punkte · {} Objekte",
                desc.points.len(),
                desc.objects.len()
            ));
            if editor.errors.is_empty() {
                ui.colored_label(egui::Color32::LIGHT_GREEN, "Prüfung: in Ordnung");
            } else {
                for e in &editor.errors {
                    ui.colored_label(egui::Color32::from_rgb(255, 120, 100), e);
                }
            }
            if !message.is_empty() {
                ui.label(&message);
            }
            ui.separator();

            point_ui(ui, &mut desc, &mut selected);
            ui.separator();
            objects_ui(ui, &mut desc, selected.map(|i| editor.preview.point_s[i.min(editor.preview.point_s.len() - 1)]));
            terrain_ui(ui, &mut desc);
            ui.separator();

            ui.horizontal_wrapped(|ui| {
                if ui.button("Testfahren (F3)").clicked() {
                    close = true;
                }
                if ui.button("JSON kopieren").clicked() {
                    let json = desc.to_json();
                    ui.ctx().copy_text(json.clone());
                    info!("Strecke {}:\n{json}", desc.id);
                    message = format!("JSON kopiert (auch in der Konsole), Ziel: content/tracks/{}.json", desc.id);
                }
                if ui.button("JSON einfügen").clicked() {
                    show_paste = !show_paste;
                }
                if ui.button("Verwerfen").clicked() {
                    discard = true;
                }
                #[cfg(not(target_arch = "wasm32"))]
                if ui.button("Speichern").clicked() {
                    message = save_track(&desc);
                }
            });
            if show_paste {
                ui.add(
                    egui::TextEdit::multiline(&mut paste)
                        .desired_rows(6)
                        .hint_text("Strecken-JSON hier einfügen"),
                );
                if ui.button("Laden").clicked() {
                    load_json = Some(paste.clone());
                }
            }
        });

    editor.paste = paste;
    editor.show_paste = show_paste;
    editor.message = message;
    if selected != editor.selected {
        editor.selected = selected;
    }
    if desc != editor.desc {
        editor.desc = desc;
        editor.changed(now);
    }
    if let Some(json) = load_json {
        match TrackDesc::from_json(&json) {
            Ok(desc) => {
                editor.set_desc(desc, now);
                editor.show_paste = false;
                editor.message = "JSON geladen.".into();
            }
            Err(e) => editor.message = e,
        }
    }
    if discard {
        let original = editor.original.clone();
        editor.set_desc(original, now);
        editor.message = "Änderungen verworfen.".into();
    }
    if close {
        close_editor(&mut editor, &mut active, &mut sim, &mut poses, &mut scene);
    }
    Ok(())
}

fn point_ui(ui: &mut egui::Ui, desc: &mut TrackDesc, selected: &mut Option<usize>) {
    let n = desc.points.len();
    let Some(i) = selected.filter(|i| *i < n) else {
        ui.label("Kein Punkt gewählt.");
        return;
    };
    ui.horizontal(|ui| {
        if ui.button("◀").clicked() {
            *selected = Some((i + n - 1) % n);
        }
        ui.strong(format!("Punkt {i}"));
        if ui.button("▶").clicked() {
            *selected = Some((i + 1) % n);
        }
    });
    let p = &mut desc.points[i];
    ui.horizontal(|ui| {
        ui.label("x");
        ui.add(egui::DragValue::new(&mut p.pos[0]).speed(0.5));
        ui.label("z");
        ui.add(egui::DragValue::new(&mut p.pos[1]).speed(0.5));
    });
    ui.add(egui::Slider::new(&mut p.width, track::MIN_WIDTH..=track::MAX_WIDTH).text("Breite (m)"));
    ui.add(egui::Slider::new(&mut p.height, -15.0..=20.0).text("Höhe (m)"));
    ui.add(
        egui::Slider::new(&mut p.bank_deg, -30.0..=30.0).text("Querneigung (°, + = rechts tiefer)"),
    );
    ui.horizontal(|ui| {
        ui.label("Untergrund");
        surface_combo(ui, "surface", &mut p.surface);
    });
    ui.horizontal(|ui| {
        ui.label("Rand links");
        edge_combo(ui, "left", &mut p.left);
        ui.label("rechts");
        edge_combo(ui, "right", &mut p.right);
    });
    ui.horizontal(|ui| {
        if ui.button("Punkt danach einfügen").clicked() {
            let a = desc.points[i].clone();
            let b = &desc.points[(i + 1) % n];
            let point = ControlPoint {
                pos: [
                    round1((a.pos[0] + b.pos[0]) * 0.5),
                    round1((a.pos[1] + b.pos[1]) * 0.5),
                ],
                height: (a.height + b.height) * 0.5,
                width: (a.width + b.width) * 0.5,
                bank_deg: (a.bank_deg + b.bank_deg) * 0.5,
                ..a
            };
            desc.points.insert(i + 1, point);
            *selected = Some(i + 1);
        }
        if ui
            .add_enabled(n > 4, egui::Button::new("Punkt löschen"))
            .clicked()
        {
            desc.points.remove(i);
            *selected = None;
        }
    });
}

fn objects_ui(ui: &mut egui::Ui, desc: &mut TrackDesc, s_here: Option<f32>) {
    let s_new = s_here.unwrap_or(50.0);
    ui.collapsing(format!("Objekte ({})", desc.objects.len()), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Neu am gewählten Punkt:");
            if ui.button("Rampe").clicked() {
                desc.objects.push(TrackObject::Ramp {
                    s: s_new,
                    offset: 0.0,
                    length: 8.0,
                    width: 8.0,
                    height: 1.4,
                });
            }
            if ui.button("Block").clicked() {
                desc.objects.push(TrackObject::Block {
                    s: s_new,
                    offset: 0.0,
                    size: [2.0, 1.0, 2.0],
                    yaw_deg: 0.0,
                    style: BlockStyle::Tires,
                });
            }
            if ui.button("Fläche").clicked() {
                desc.objects.push(TrackObject::Patch {
                    s: s_new,
                    length: 20.0,
                    offset: 0.0,
                    width: 6.0,
                    surface: Surface::Mud,
                });
            }
            if ui.button("Graben").clicked() {
                desc.objects.push(TrackObject::Ditch {
                    s: s_new,
                    length: 7.0,
                    depth: 2.5,
                });
            }
        });
        let mut remove = None;
        for (k, obj) in desc.objects.iter_mut().enumerate() {
            ui.push_id(k, |ui| {
                ui.separator();
                ui.horizontal(|ui| {
                    ui.strong(format!("{k}: {}", obj.label()));
                    if ui.small_button("Entfernen").clicked() {
                        remove = Some(k);
                    }
                });
                let s_slider = |ui: &mut egui::Ui, s: &mut f32| {
                    ui.add(
                        egui::DragValue::new(s)
                            .speed(0.5)
                            .prefix("s = ")
                            .suffix(" m"),
                    );
                };
                match obj {
                    TrackObject::Ramp {
                        s,
                        offset,
                        length,
                        width,
                        height,
                    } => {
                        ui.horizontal(|ui| {
                            s_slider(ui, s);
                            ui.add(egui::DragValue::new(offset).speed(0.1).prefix("Versatz "));
                        });
                        ui.add(egui::Slider::new(length, 2.0..=30.0).text("Länge"));
                        ui.add(egui::Slider::new(width, 2.0..=20.0).text("Breite"));
                        ui.add(egui::Slider::new(height, 0.2..=5.0).text("Höhe"));
                    }
                    TrackObject::Block {
                        s,
                        offset,
                        size,
                        yaw_deg,
                        style,
                    } => {
                        ui.horizontal(|ui| {
                            s_slider(ui, s);
                            ui.add(egui::DragValue::new(offset).speed(0.1).prefix("Versatz "));
                        });
                        ui.horizontal(|ui| {
                            ui.label("Größe B/H/L");
                            for v in size.iter_mut() {
                                ui.add(egui::DragValue::new(v).speed(0.1).range(0.2..=30.0));
                            }
                        });
                        ui.add(egui::Slider::new(yaw_deg, -90.0..=90.0).text("Drehung (°)"));
                        ui.horizontal(|ui| {
                            ui.selectable_value(style, BlockStyle::Rock, "Fels");
                            ui.selectable_value(style, BlockStyle::Tires, "Reifen");
                        });
                    }
                    TrackObject::Patch {
                        s,
                        length,
                        offset,
                        width,
                        surface,
                    } => {
                        ui.horizontal(|ui| {
                            s_slider(ui, s);
                            ui.add(egui::DragValue::new(offset).speed(0.1).prefix("Versatz "));
                        });
                        ui.add(egui::Slider::new(length, 2.0..=150.0).text("Länge"));
                        ui.add(egui::Slider::new(width, 1.0..=30.0).text("Breite"));
                        surface_combo(ui, "patch_surface", surface);
                    }
                    TrackObject::Ditch { s, length, depth } => {
                        s_slider(ui, s);
                        ui.add(egui::Slider::new(length, 2.0..=20.0).text("Länge"));
                        ui.add(egui::Slider::new(depth, 0.5..=6.0).text("Tiefe"));
                    }
                }
            });
        }
        if let Some(k) = remove {
            desc.objects.remove(k);
        }
    });
}

fn terrain_ui(ui: &mut egui::Ui, desc: &mut TrackDesc) {
    ui.collapsing("Gelände", |ui| {
        let t = &mut desc.terrain;
        ui.horizontal(|ui| {
            ui.label("Untergrund abseits");
            surface_combo(ui, "terrain_surface", &mut t.surface);
        });
        ui.add(egui::Slider::new(&mut t.cell_size, 1.0..=8.0).text("Rasterweite (m)"));
        ui.add(egui::Slider::new(&mut t.margin, 10.0..=150.0).text("Rand (m)"));
        ui.add(egui::Slider::new(&mut t.shoulder, 1.0..=30.0).text("Schulter (m)"));
        ui.add(egui::Slider::new(&mut t.smoothing, 2.0..=80.0).text("Glättung (m)"));
        ui.add(egui::Slider::new(&mut t.rim_height, 0.0..=40.0).text("Kraterrand Höhe (m)"));
        ui.add(egui::Slider::new(&mut t.rim_start, 0.0..=80.0).text("Kraterrand Abstand (m)"));
        ui.add(egui::Slider::new(&mut t.rim_width, 1.0..=100.0).text("Kraterrand Breite (m)"));
    });
}

/// Nativ: schreibt die Strecke nach `content/tracks/<id>.json`.
#[cfg(not(target_arch = "wasm32"))]
fn save_track(desc: &TrackDesc) -> String {
    let errors = track::validate(desc);
    if !errors.is_empty() {
        return format!("Nicht gespeichert: {}", errors[0]);
    }
    let path = format!(
        "{}/../../content/tracks/{}.json",
        env!("CARGO_MANIFEST_DIR"),
        desc.id
    );
    match std::fs::write(&path, desc.to_json() + "\n") {
        Ok(()) => format!("Gespeichert: content/tracks/{}.json", desc.id),
        Err(e) => format!("Speichern fehlgeschlagen: {e}"),
    }
}
