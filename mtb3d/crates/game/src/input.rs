//! Übersetzt Tastatur und Gamepad in `sim::ControlInput` (Belegung: PLAN.md, Abschnitt 3).

use bevy::prelude::*;

use crate::cockpit::NoHander;
use crate::menu;
use crate::sim_bridge::{BikeView, Jump, JumpTo, PlayerInput};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        let system = read_input.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop);
        // Während der Messfahrt lenkt der Autopilot, beim Tippen im Panel niemand.
        #[cfg(feature = "dev")]
        let system = system
            .run_if(not(bevy_egui::input::egui_wants_any_keyboard_input))
            .run_if(not(crate::bench::is_autopiloted));
        app.add_systems(RunFixedMainLoop, system)
            .add_systems(Update, (rumble, no_hander));
        #[cfg(feature = "dev")]
        app.add_systems(
            Update,
            jump_to_section.run_if(not(bevy_egui::input::egui_wants_any_keyboard_input)),
        );
    }
}

/// Totzone für Analogachsen.
const DEADZONE: f32 = 0.12;

fn axis(value: Option<f32>) -> f32 {
    let v = value.unwrap_or(0.0);
    if v.abs() < DEADZONE { 0.0 } else { v }
}

fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut input: ResMut<PlayerInput>,
    mut jump: ResMut<JumpTo>,
) {
    let on = |code: KeyCode| f32::from(u8::from(keys.pressed(code)));

    let mut pedal = on(KeyCode::KeyW);
    let mut brake = on(KeyCode::KeyS);
    let mut steer = on(KeyCode::KeyD) - on(KeyCode::KeyA);
    let mut weight = on(KeyCode::ArrowUp) - on(KeyCode::ArrowDown);
    let mut preload = keys.pressed(KeyCode::Space);
    let mut flip = keys.pressed(KeyCode::KeyE);
    let mut reset = keys.just_pressed(KeyCode::KeyR);
    if keys.just_pressed(KeyCode::Enter) {
        jump.0 = Some(Jump::Race);
    }

    for pad in &gamepads {
        pedal = pedal.max(axis(pad.get(GamepadButton::RightTrigger2)));
        brake = brake.max(axis(pad.get(GamepadButton::LeftTrigger2)));
        let (x, y) = (
            axis(pad.get(GamepadAxis::LeftStickX)),
            axis(pad.get(GamepadAxis::LeftStickY)),
        );
        if x != 0.0 {
            steer = x;
        }
        if y != 0.0 {
            weight = y;
        }
        preload |= pad.pressed(GamepadButton::South);
        flip |= pad.pressed(GamepadButton::East);
        reset |= pad.just_pressed(GamepadButton::North);
    }

    let c = &mut input.0;
    c.pedal = pedal;
    c.brake = brake;
    c.steer = steer;
    c.weight = weight;
    c.preload = preload;
    c.flip = flip;
    // Einmalige Befehle bleiben gesetzt, bis ein Simulationsschritt sie verbraucht hat.
    c.reset |= reset;
}

/// Taste Y (`KeyZ` meint die Position, auf deutschen Tastaturen steht dort Y) oder Knopf A, wirkt
/// nur im Backflip. Je nach Controller steht „A“ auf dem unteren (Xbox) oder dem rechten Knopf (Joy-Con). Der rechte startet schon den Backflip,
/// deshalb zählt dort erst der zweite Druck.
fn no_hander(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    view: Res<BikeView>,
    mut hands: ResMut<NoHander>,
    mut second: Local<bool>,
) {
    let flipping = view.state.flip.is_some();
    let east = |f: fn(&Gamepad, GamepadButton) -> bool| {
        gamepads.iter().any(|pad| f(pad, GamepadButton::East))
    };
    *second = east(Gamepad::pressed) && (*second || flipping && east(Gamepad::just_pressed));
    hands.wanted = *second
        || keys.pressed(KeyCode::KeyZ)
        || gamepads.iter().any(|pad| pad.pressed(GamepadButton::South));
}

/// Lässt den Controller beim Sturz vibrieren, stärker bei mehr Wucht. Bevys eigene Vibration tut
/// im Browser nichts, deshalb übernimmt das die Seite (`web/index.html`).
fn rumble(view: Res<BikeView>, mut crashed: Local<bool>) {
    let state = &view.state;
    if state.crash.is_some() && !*crashed {
        let strength = (state.crash_impact / 6.0).clamp(0.7, 1.0);
        menu::tell_page("mtb3d-crash", &strength.to_string());
    }
    *crashed = state.crash.is_some();
}

/// Tasten 1 bis 8 springen zu den Checkpoints, F4 zum nächsten, 0 kurz vor das Ziel, jeweils mit
/// etwas Anlauftempo.
#[cfg(feature = "dev")]
fn jump_to_section(
    keys: Res<ButtonInput<KeyCode>>,
    mut sim: ResMut<crate::sim_bridge::SimState>,
    mut jump: ResMut<JumpTo>,
) {
    if keys.just_pressed(KeyCode::Digit0) {
        let goal = sim.0.course().goal();
        sim.0.start_at((goal - 60.0).max(0.0), 10.0);
        return;
    }
    const KEYS: [KeyCode; 8] = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
    ];
    let next = (sim.0.checkpoint() + 1) % sim.0.course().checkpoints.len();
    let target = if keys.just_pressed(KeyCode::F4) {
        Some(next)
    } else {
        KEYS.iter().position(|k| keys.just_pressed(*k))
    };
    if let Some(i) = target {
        jump.0 = Some(if i == 0 {
            Jump::Race
        } else {
            Jump::Checkpoint(i, 10.0)
        });
    }
}
