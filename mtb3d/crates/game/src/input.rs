//! Übersetzt Tastatur und Gamepad in `sim::ControlInput` (Belegung: PLAN.md, Abschnitt 3).

use bevy::prelude::*;

use crate::sim_bridge::PlayerInput;

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        let system = read_input.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop);
        // Während der Messfahrt lenkt der Autopilot, beim Tippen im Panel niemand.
        #[cfg(feature = "dev")]
        let system = system
            .run_if(not(bevy_egui::input::egui_wants_any_keyboard_input))
            .run_if(not(crate::bench::is_running));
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
    let on = |code: KeyCode| f32::from(u8::from(keys.pressed(code)));

    let mut pedal = on(KeyCode::KeyW);
    let mut brake = on(KeyCode::KeyS);
    let mut steer = on(KeyCode::KeyD) - on(KeyCode::KeyA);
    let mut weight = on(KeyCode::ArrowUp) - on(KeyCode::ArrowDown);
    let mut preload = keys.pressed(KeyCode::Space);
    let mut reset = keys.just_pressed(KeyCode::KeyR);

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
        reset |= pad.just_pressed(GamepadButton::North);
    }

    let c = &mut input.0;
    c.pedal = pedal;
    c.brake = brake;
    c.steer = steer;
    c.weight = weight;
    c.preload = preload;
    // Einmalige Befehle bleiben gesetzt, bis ein Simulationsschritt sie verbraucht hat.
    c.reset |= reset;
}
