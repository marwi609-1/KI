//! Übersetzt Tastatur und Gamepad in `sim::ControlInput` (Belegung laut GDD, Abschnitt 3).

use bevy::prelude::*;

use crate::sim_bridge::PlayerInput;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        let system = read_input.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop);
        // Tippen in Felder des Tuning-Panels steuert nicht den Truck.
        #[cfg(feature = "dev")]
        let system = system
            .run_if(not(bevy_egui::input::egui_wants_any_keyboard_input))
            .run_if(|editor: Res<crate::sim_bridge::EditorActive>| !editor.0);
        app.add_systems(RunFixedMainLoop, system);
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
) {
    let key = |codes: &[KeyCode]| codes.iter().any(|c| keys.pressed(*c));

    let mut throttle: f32 = if key(&[KeyCode::KeyW, KeyCode::ArrowUp]) {
        1.0
    } else {
        0.0
    };
    let mut brake: f32 = if key(&[KeyCode::KeyS, KeyCode::ArrowDown]) {
        1.0
    } else {
        0.0
    };
    let mut steer: f32 = 0.0;
    if key(&[KeyCode::KeyA, KeyCode::ArrowLeft]) {
        steer -= 1.0;
    }
    if key(&[KeyCode::KeyD, KeyCode::ArrowRight]) {
        steer += 1.0;
    }
    let mut nitro = keys.pressed(KeyCode::Space);
    let mut handbrake = key(&[KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let mut reset = keys.just_pressed(KeyCode::KeyR);

    for pad in &gamepads {
        throttle = throttle.max(axis(pad.get(GamepadButton::RightTrigger2)));
        brake = brake.max(axis(pad.get(GamepadButton::LeftTrigger2)));
        let stick = axis(pad.get(GamepadAxis::LeftStickX));
        if stick != 0.0 {
            steer = stick;
        }
        nitro |= pad.pressed(GamepadButton::South);
        handbrake |= pad.pressed(GamepadButton::East);
        reset |= pad.just_pressed(GamepadButton::North);
    }

    let c = &mut input.0;
    c.throttle = throttle;
    c.brake = brake;
    c.steer = steer;
    c.nitro = nitro;
    c.handbrake = handbrake;
    // Einmalige Befehle bleiben gesetzt, bis ein Simulationsschritt sie verbraucht hat.
    c.reset |= reset;
}
