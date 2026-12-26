//! HUD: Tempo (unten rechts), Bildrate, Gamepad und Steuerung (oben links).
//! Die Steuerung ist nur im Stand zu sehen, unten bleibt der Blick auf den Lenker frei.

use bevy::prelude::*;

use crate::probe::LoadInfo;
use crate::sim_bridge::BikeView;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud)
            .add_systems(Update, (update_speed, update_status, update_help));
    }
}

#[derive(Component)]
struct SpeedText;

#[derive(Component)]
struct StatusText;

#[derive(Component)]
struct HelpText;

const HELP: &str = "W Treten · S Bremsen · A/D Lenken · Leertaste halten und loslassen: Springen\n\
     Pfeil hoch/runter Gewicht · R Zurücksetzen\n\
     Gamepad: rechter Trigger Treten, linker Trigger Bremsen, linker Stick Lenken, A Springen, Y Zurücksetzen";
const HELP_DEV: &str =
    "\nF6 Messfahrt (gut 1 Minute) · F7 Grafikvariante wechseln · F2 Kamera einstellen";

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
        t.0 = format!("{:.0} km/h", view.speed * 3.6);
    }
}

fn update_help(view: Res<BikeView>, mut help: Query<&mut Visibility, With<HelpText>>) {
    for mut v in &mut help {
        v.set_if_neq(if view.speed < 1.0 {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Bildrate als Mittel über eine halbe Sekunde, dazu die rohen Gamepad-Werte: So ist im
/// Test-Link sofort zu sehen, ob der Browser das Gamepad durchlässt.
fn update_status(
    time: Res<Time<Real>>,
    load: Res<LoadInfo>,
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
    let pads = gamepads.iter().count();
    let pad = match gamepads.iter().next() {
        None => "Gamepad: keins erkannt (einmal eine Taste darauf drücken)".to_string(),
        Some(p) => {
            let v = |x: Option<f32>| x.unwrap_or(0.0);
            format!(
                "Gamepad: {pads} verbunden · Stick {:+.2} {:+.2} · Trigger L {:.2} R {:.2} · A {} · Y {}",
                v(p.get(GamepadAxis::LeftStickX)),
                v(p.get(GamepadAxis::LeftStickY)),
                v(p.get(GamepadButton::LeftTrigger2)),
                v(p.get(GamepadButton::RightTrigger2)),
                if p.pressed(GamepadButton::South) {
                    "gedrückt"
                } else {
                    "–"
                },
                if p.pressed(GamepadButton::North) {
                    "gedrückt"
                } else {
                    "–"
                },
            )
        }
    };
    for mut t in &mut text {
        t.0 = format!("{:.0} FPS · {}\n{pad}", frames.2, load.summary());
    }
}
