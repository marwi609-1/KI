//! HUD: Tempo (unten rechts), Bildrate, Abschnitt und Steuerung (oben links), Meldungen (Mitte)
//! und die Abblendung nach einem Sturz.
//! Die Steuerung ist nur im Stand zu sehen, unten bleibt der Blick auf den Lenker frei.

use bevy::prelude::*;

use sim::CrashReason;

use crate::scene::LoadInfo;
use crate::sim_bridge::{self, BikeView, SimState};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud).add_systems(
            Update,
            (
                update_speed,
                update_status,
                update_help,
                update_message,
                fade,
            )
                .after(sim_bridge::interpolate),
        );
    }
}

#[derive(Component)]
struct SpeedText;

#[derive(Component)]
struct StatusText;

#[derive(Component)]
struct HelpText;

#[derive(Component)]
struct Message;

#[derive(Component)]
struct Fade;

const HELP: &str = "W Treten · S Bremsen · A/D Lenken, in der Luft drehen\n\
     Leertaste halten = tief gehen, loslassen = springen oder pumpen\n\
     Pfeil hoch/runter = Gewicht vor/zurück, in der Luft nicken\n\
     R letzter Checkpoint · Enter Neustart · M Ton aus/an · Esc Trailauswahl";
const HELP_DEV: &str = "\n1–8 zu einem Checkpoint springen · F4 zum nächsten · 0 vor das Ziel · 9 nächste Strecke\n\
     F2 Regler · F6 Messfahrt\n\
     Trail aus Blender: JSON und PNG zusammen ins Fenster ziehen";

/// Zeit bis zum schwarzen Bild nach dem Sturz und zurück in Sekunden.
const FADE_OUT: f32 = 0.45;
const FADE_IN: f32 = 0.35;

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
        .with_child((Message, text(30.0)));
    commands.spawn((
        StatusText,
        text(16.0),
        node(|n| {
            n.top = px(12);
            n.left = px(12);
        }),
    ));
    commands
        .spawn((
            HelpText,
            text(14.0),
            node(|n| {
                n.top = px(60);
                n.left = px(12);
            }),
        ))
        .insert(Text::new(if cfg!(feature = "dev") {
            format!("{HELP}{HELP_DEV}")
        } else {
            HELP.to_string()
        }));
}

fn update_speed(view: Res<BikeView>, mut text: Query<&mut Text, With<SpeedText>>) {
    for mut t in &mut text {
        t.0 = format!("{:.0} km/h", view.state.speed.max(0.0) * 3.6);
    }
}

fn update_help(view: Res<BikeView>, mut help: Query<&mut Visibility, With<HelpText>>) {
    for mut v in &mut help {
        v.set_if_neq(if view.state.speed < 1.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Meldet Stürze und gelungenes Pumpen.
fn update_message(
    time: Res<Time>,
    view: Res<BikeView>,
    sim: Res<SimState>,
    mut pump: Local<(f32, f32)>,
    mut text: Query<&mut Text, With<Message>>,
) {
    let (shown_until, last) = &mut *pump;
    let now = time.elapsed_secs();
    let state = &view.state;
    if state.last_pump != *last {
        *last = state.last_pump;
        if *last > 0.2 {
            *shown_until = now + 0.7;
        }
    }
    let message = if sim.0.finished().is_some() {
        "Im Ziel! · Enter = noch einmal · Esc = Trailauswahl".to_string()
    } else if let Some(reason) = state.crash {
        crash_text(reason).to_string()
    } else if now < *shown_until {
        format!("Pumpen +{:.1} km/h", *last * 3.6)
    } else {
        String::new()
    };
    for mut t in &mut text {
        if t.0 != message {
            t.0.clone_from(&message);
        }
    }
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
    let pad = if gamepads.is_empty() {
        ""
    } else {
        " · Gamepad erkannt"
    };
    for mut t in &mut text {
        t.0 = format!(
            "{:.0} FPS · {}{pad}\n{} · {along:.0} m · Checkpoint {}: {name}",
            frames.2,
            load.summary(),
            course.name,
            checkpoint + 1
        );
    }
}
