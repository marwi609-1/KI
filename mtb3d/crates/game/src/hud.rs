//! HUD: Zeit und Bestzeit (oben rechts), Fortschritt (oben Mitte), Tempo (unten rechts), Steuerung
//! (oben links), Countdown und Meldungen (Mitte) und die Abblendung nach einem Sturz. Im Dev-Build
//! steht oben links auch die Bildrate.
//! Die Steuerung ist nur im Stand zu sehen, unten bleibt der Blick auf den Lenker frei.

use bevy::prelude::*;

use sim::CrashReason;

use crate::cockpit::NoHander;
use crate::records::{Records, clock, gap};
#[cfg(feature = "dev")]
use crate::scene::LoadInfo;
use crate::sim_bridge::{self, BikeView, RaceCount, SimState};
use crate::tracks::CourseRevision;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud).add_systems(
            Update,
            (
                update_speed,
                update_clock,
                mark_sections.run_if(resource_changed::<CourseRevision>),
                update_progress,
                update_help,
                choose_help,
                update_countdown,
                update_message,
                fade,
            )
                .after(sim_bridge::interpolate),
        );
        #[cfg(feature = "dev")]
        app.add_systems(Update, update_status.after(sim_bridge::interpolate));
    }
}

#[derive(Component)]
struct SpeedText;

#[cfg(feature = "dev")]
#[derive(Component)]
struct StatusText;

/// Laufende Zeit und darunter die Bestzeit.
#[derive(Component)]
enum ClockText {
    Time,
    Best,
}

/// Balken für den Fortschritt, sein gefüllter Teil und die Grenzen der Trailteile.
#[derive(Component)]
struct ProgressBar;

#[derive(Component)]
struct ProgressFill;

#[derive(Component)]
struct SectionMark;

#[derive(Component)]
struct Countdown;

#[derive(Component)]
struct HelpText;

#[derive(Component)]
struct Message;

#[derive(Component)]
struct Fade;

const HELP: &str = "W Treten · S Bremsen · A/D Lenken, in der Luft drehen\n\
     Leertaste halten = tief gehen, loslassen = springen oder pumpen\n\
     Pfeil hoch/runter = Gewicht vor/zurück, in der Luft nicken\n\
     E in der Luft = Backflip, braucht einen großen Sprung · dabei Y = No-Hander\n\
     R letzter Checkpoint · Enter Neustart · Esc Pause · M Ton aus/an";
const HELP_PAD: &str = "Trigger rechts Treten · Trigger links Bremsen · linker Stick Lenken und Gewicht\n\
     Unterer Knopf halten = tief gehen, loslassen = springen oder pumpen\n\
     Rechter Knopf in der Luft = Backflip, braucht einen großen Sprung · noch einmal = No-Hander\n\
     Oberer Knopf letzter Checkpoint · Start Pause";
const HELP_DEV: &str = "\n1–8 zu einem Checkpoint springen · F4 zum nächsten · 0 vor das Ziel · 9 nächste Strecke\n\
     F2 Regler · F6 Messfahrt · F8 Autopilot\n\
     Trail aus Blender: JSON und PNG zusammen ins Fenster ziehen";

/// Zeit bis zum schwarzen Bild nach dem Sturz und zurück in Sekunden.
const FADE_OUT: f32 = 0.45;
const FADE_IN: f32 = 0.35;
/// So lange stehen Zwischenzeit und Name des nächsten Trailteils da, in Sekunden.
const SPLIT_TIME: f32 = 4.0;
/// Schriftgröße der Meldungen, die große ist für mehrfache Backflips.
const MESSAGE: f32 = 30.0;
const BIG_MESSAGE: f32 = 48.0;
/// So lange steht „Los!“ da.
const GO_TIME: f32 = 0.8;
/// Weiter neben der Mitte zählt der Fortschritt nicht mehr, dann hilft nur der Checkpoint.
const LOST_DISTANCE: f32 = 12.0;

pub fn crash_text(reason: CrashReason) -> &'static str {
    match reason {
        CrashReason::HardLanding => "Zu hart gelandet",
        CrashReason::LeanLanding => "Schief gelandet",
        CrashReason::PitchLanding => "Kopfüber gelandet",
        CrashReason::SidewaysLanding => "Quer gelandet",
        CrashReason::Impact => "Aufprall",
        CrashReason::Tipped => "Umgekippt",
        CrashReason::LeftTrail => "Abgestürzt",
    }
}

/// Orange wie im Menü.
const ACCENT: Color = Color::srgb(0.94, 0.53, 0.16);

fn text(size: f32) -> impl Bundle {
    (
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextShadow {
            offset: Vec2::splat(1.5),
            color: Color::linear_rgba(0.0, 0.0, 0.0, 0.7),
        },
    )
}

fn spawn_hud(mut commands: Commands) {
    let node = |f: fn(&mut Node)| {
        let mut n = Node {
            position_type: PositionType::Absolute,
            ..default()
        };
        f(&mut n);
        n
    };
    commands.spawn((
        SpeedText,
        text(32.0),
        node(|n| {
            n.bottom = px(12);
            n.right = px(16);
        }),
    ));
    // Liegt unter den Texten, damit die Meldung im Schwarz lesbar bleibt.
    commands.spawn((
        Fade,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::NONE),
        GlobalZIndex(-1),
    ));
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(14),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((Message, text(MESSAGE)));
    #[cfg(feature = "dev")]
    commands.spawn((
        StatusText,
        text(16.0),
        node(|n| {
            n.top = px(12);
            n.left = px(12);
        }),
    ));
    // Feste linke Kante, damit die Ziffern beim Zählen nicht wandern.
    commands
        .spawn(node(|n| {
            n.top = px(10);
            n.right = px(16);
            n.width = px(150);
            n.flex_direction = FlexDirection::Column;
        }))
        .with_children(|column| {
            column.spawn((ClockText::Time, text(34.0)));
            column.spawn((ClockText::Best, text(16.0)));
        });
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: px(24),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                ProgressBar,
                Node {
                    width: percent(36),
                    height: px(8),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45)),
            ))
            .with_child((
                ProgressFill,
                Node {
                    height: percent(100),
                    border_radius: BorderRadius::all(px(4)),
                    ..default()
                },
                BackgroundColor(ACCENT),
            ));
        });
    commands
        .spawn(Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            top: percent(24),
            justify_content: JustifyContent::Center,
            ..default()
        })
        .with_child((Countdown, text(120.0)));
    commands
        .spawn((
            HelpText,
            text(14.0),
            node(|n| {
                n.top = px(if cfg!(feature = "dev") { 82 } else { 12 });
                n.left = px(12);
            }),
        ))
        .insert(Text::new(help(false)));
}

fn help(pad: bool) -> String {
    let keys = if pad { HELP_PAD } else { HELP };
    if cfg!(feature = "dev") {
        format!("{keys}{HELP_DEV}")
    } else {
        keys.to_string()
    }
}

/// Mit Controller nennt die Hilfe dessen Knöpfe.
fn choose_help(
    gamepads: Query<(), With<Gamepad>>,
    mut shown: Local<bool>,
    mut text: Query<&mut Text, With<HelpText>>,
) {
    let pad = !gamepads.is_empty();
    if pad != *shown {
        *shown = pad;
        for mut t in &mut text {
            t.0 = help(pad);
        }
    }
}

fn update_speed(view: Res<BikeView>, mut text: Query<&mut Text, With<SpeedText>>) {
    let state = &view.state;
    // Im Drift am Ziel rutscht das Bike quer, das zählt auch als Tempo.
    let speed = match state.drift {
        Some(_) => state.speed.hypot(state.slide),
        None => state.speed.max(0.0),
    };
    for mut t in &mut text {
        t.0 = format!("{:.0} km/h", speed * 3.6);
    }
}

fn update_clock(
    sim: Res<SimState>,
    records: Res<Records>,
    mut texts: Query<(&mut Text, &ClockText)>,
) {
    for (mut text, kind) in &mut texts {
        let new = match (kind, sim.0.race()) {
            (ClockText::Time, Some(race)) if race.is_finished() => clock(race.time()),
            // Während der Fahrt genügen Zehntel, Hundertstel flimmern nur.
            (ClockText::Time, Some(race)) => {
                let mut time = clock((race.time() * 10.0).floor() / 10.0);
                time.pop();
                time
            }
            (ClockText::Time, None) => "ohne Zeit".into(),
            (ClockText::Best, Some(_)) => records
                .best
                .as_ref()
                .and_then(|best| best.last())
                .map_or(String::new(), |best| format!("Best {}", clock(*best))),
            (ClockText::Best, None) => String::new(),
        };
        if text.0 != new {
            text.0 = new;
        }
    }
}

/// Setzt je Zwischenzeit einen Strich auf den Balken.
fn mark_sections(
    mut commands: Commands,
    sim: Res<SimState>,
    bar: Single<Entity, With<ProgressBar>>,
    old: Query<Entity, With<SectionMark>>,
) {
    for mark in &old {
        commands.entity(mark).despawn();
    }
    let course = sim.0.course();
    for section in course.sections.iter().skip(1) {
        commands.entity(*bar).with_child((
            SectionMark,
            Node {
                position_type: PositionType::Absolute,
                left: percent(100.0 * section.s / course.goal()),
                top: px(-3),
                width: px(2),
                height: px(14),
                ..default()
            },
            BackgroundColor(Color::WHITE),
        ));
    }
}

fn update_progress(sim: Res<SimState>, mut fill: Single<&mut Node, With<ProgressFill>>) {
    let part = (sim.0.progress().0 / sim.0.course().goal()).clamp(0.0, 1.0);
    // In Schritten von einem halben Promille, sonst rechnet Bevy das Layout in jedem Bild neu.
    let width = percent((part * 2000.0).round() / 20.0);
    if fill.width != width {
        fill.width = width;
    }
}

fn update_countdown(sim: Res<SimState>, mut text: Single<&mut Text, With<Countdown>>) {
    let new = match sim.0.race() {
        Some(race) => match race.countdown() {
            Some(number) => number.to_string(),
            None if race.time() < GO_TIME => "Los!".into(),
            None => String::new(),
        },
        None => String::new(),
    };
    if text.0 != new {
        text.0 = new;
    }
}

fn update_help(view: Res<BikeView>, mut help: Query<&mut Visibility, With<HelpText>>) {
    for mut v in &mut help {
        v.set_if_neq(if view.state.speed < 1.0 && view.state.drift.is_none() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Was wann zuletzt gemeldet wurde.
#[derive(Default)]
struct Shown {
    pump: f32,
    pump_until: f32,
    flips: u32,
    /// Drehungen bei der letzten Landung.
    turns: u32,
    flip_until: f32,
    /// Laufende Fahrt und Zahl der schon gemeldeten Zwischenzeiten.
    race: u32,
    splits: usize,
    split_until: f32,
    /// Seit wann das Bike weit neben dem Trail ist.
    lost_since: Option<f32>,
}

/// Meldet Ziel, Stürze, Zwischenzeiten und gelungenes Pumpen, das Wichtigste zuerst.
#[allow(clippy::too_many_arguments)]
fn update_message(
    time: Res<Time>,
    view: Res<BikeView>,
    sim: Res<SimState>,
    records: Res<Records>,
    races: Res<RaceCount>,
    hands: Res<NoHander>,
    mut shown: Local<Shown>,
    text: Single<(&mut Text, &mut TextFont, &mut TextColor), With<Message>>,
) {
    let now = time.elapsed_secs();
    let state = &view.state;
    if state.last_pump != shown.pump {
        shown.pump = state.last_pump;
        if shown.pump > 0.2 {
            shown.pump_until = now + 0.7;
        }
    }
    if state.flips > shown.flips {
        shown.turns = state.flips - shown.flips;
        shown.flip_until = now + if shown.turns > 1 { 2.5 } else { 1.5 };
    }
    shown.flips = state.flips;
    let splits = sim.0.race().map_or(&[][..], |race| race.splits());
    if shown.race != races.0 {
        shown.race = races.0;
        shown.splits = 0;
        shown.split_until = 0.0;
    }
    if splits.len() > shown.splits {
        shown.splits = splits.len();
        shown.split_until = now + SPLIT_TIME;
    }
    let lost = sim.0.progress().1.abs() > LOST_DISTANCE && sim.0.finished().is_none();
    shown.lost_since = shown.lost_since.or(Some(now)).filter(|_| lost);

    let mut big = false;
    let message = if sim.0.finished().is_some() {
        "Im Ziel!".to_string()
    } else if let Some(reason) = state.crash {
        crash_text(reason).to_string()
    } else if shown.lost_since.is_some_and(|since| now - since > 1.5) {
        "Neben dem Trail · R = zurück zum Checkpoint".to_string()
    } else if now < shown.flip_until {
        big = shown.turns > 1;
        flip_text(shown.turns, hands.done)
    } else if now < shown.split_until
        && let Some(split) = splits.last()
    {
        let i = splits.len();
        let name = sim.0.course().sections.get(i).map_or("", |s| &s.name);
        let best = records.best.as_ref().and_then(|best| best.get(i - 1));
        let compare = best.map_or(String::new(), |best| format!("  {} s", gap(split - best)));
        format!("{name} · {}{compare}", clock(*split))
    } else if now < shown.pump_until {
        format!("Pumpen +{:.1} km/h", shown.pump * 3.6).replace('.', ",")
    } else {
        String::new()
    };
    let (mut text, mut font, mut color) = text.into_inner();
    if text.0 != message {
        text.0 = message;
        let (size, tint) = if big {
            (BIG_MESSAGE, ACCENT)
        } else {
            (MESSAGE, Color::WHITE)
        };
        font.font_size = FontSize::Px(size);
        color.0 = tint;
    }
}

fn flip_text(turns: u32, no_hander: bool) -> String {
    let times = match turns {
        0 | 1 => "",
        2 => "Doppel-",
        3 => "Dreifach-",
        _ => "Vielfach-",
    };
    let hands = if no_hander { " No-Hander" } else { "" };
    format!("{times}Backflip{hands}!")
}

/// Blendet nach einem Sturz ab und am Checkpoint wieder auf.
fn fade(
    time: Res<Time>,
    view: Res<BikeView>,
    mut black: Local<f32>,
    mut nodes: Query<&mut BackgroundColor, With<Fade>>,
) {
    let dt = time.delta_secs();
    *black = if view.state.crash.is_some() {
        (*black + dt / FADE_OUT).min(1.0)
    } else {
        (*black - dt / FADE_IN).max(0.0)
    };
    for mut color in &mut nodes {
        color.set_if_neq(BackgroundColor(Color::srgba(0.0, 0.0, 0.0, *black)));
    }
}

/// Bildrate als Mittel über eine halbe Sekunde und die Stelle auf dem Trail.
#[cfg(feature = "dev")]
fn update_status(
    time: Res<Time<Real>>,
    load: Res<LoadInfo>,
    sim: Res<SimState>,
    gamepads: Query<&Gamepad>,
    mut frames: Local<(u32, f32, f32)>,
    mut text: Query<&mut Text, With<StatusText>>,
) {
    frames.0 += 1;
    frames.1 += time.delta_secs();
    if frames.1 >= 0.5 {
        frames.2 = frames.0 as f32 / frames.1;
        (frames.0, frames.1) = (0, 0.0);
    }
    let course = sim.0.course();
    let checkpoint = sim.0.checkpoint();
    let name = &course.checkpoints[checkpoint].name;
    let along = sim.0.progress().0;
    // Die Namen der gedrückten Knöpfe zeigen, wie Browser und Gerät den Controller belegen.
    let mut pad = String::new();
    for gamepad in &gamepads {
        let pressed: Vec<_> = gamepad.get_pressed().map(|b| format!("{b:?}")).collect();
        pad += &format!(" · Gamepad {}", pressed.join(" "));
    }
    for mut t in &mut text {
        t.0 = format!(
            "{:.0} FPS{pad}\n{} · {along:.0} m · Checkpoint {}: {name}\n{}",
            frames.2,
            course.name,
            checkpoint + 1,
            if sim.0.state().speed < 1.0 {
                load.summary()
            } else {
                String::new()
            }
        );
    }
}
