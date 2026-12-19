//! Minimales HUD: Tacho (unten rechts) und Steuerungshilfe (unten links).
//!
//! Oben links bleibt frei: dort steht später die Platzierung (GDD, Abschnitt 8),
//! im Entwicklermodus die FPS-Anzeige.

use bevy::prelude::*;

use crate::sim_bridge::{ActiveScene, SimState};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud)
            .add_systems(Update, (update_speed, update_help));
    }
}

#[derive(Component)]
struct SpeedText;

#[derive(Component)]
struct HelpText;

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        SpeedText,
        Text::new("0 km/h"),
        TextLayout::justify(Justify::Right),
        TextFont {
            font_size: FontSize::Px(32.0),
            ..default()
        },
        hud_shadow(),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(12),
            right: px(16),
            ..default()
        },
    ));
    commands.spawn((
        HelpText,
        Text::new(""),
        TextFont {
            font_size: FontSize::Px(16.0),
            ..default()
        },
        hud_shadow(),
        Node {
            position_type: PositionType::Absolute,
            bottom: px(12),
            left: px(12),
            ..default()
        },
    ));
}

fn update_help(active: Res<ActiveScene>, mut text: Query<&mut Text, With<HelpText>>) {
    if !active.is_changed() {
        return;
    }
    for mut t in &mut text {
        t.0 = format!(
            "{} · {}\nW/S Gas/Bremse · A/D Lenken · Shift Handbremse · Leertaste Nitro · R Zurücksetzen{}",
            crate::GAME_TITLE,
            active.name,
            if cfg!(feature = "dev") {
                "\nF1 Collider · F2 Tuning · F3 Strecken-Editor · F4 Strecke wechseln"
            } else {
                ""
            }
        );
    }
}

fn update_speed(sim: Res<SimState>, mut text: Query<(&mut Text, &mut TextColor), With<SpeedText>>) {
    let state = sim.0.vehicle_state();
    let kmh = state.speed * 3.6;
    let max = sim.0.vehicle_params().nitro.max_charges;
    let nitro = if state.nitro_remaining > 0.0 {
        "NITRO!".to_string()
    } else {
        format!("Nitro {}/{max}", state.nitro_charges)
    };
    let color = if state.nitro_remaining > 0.0 {
        crate::scene::palette::NITRO
    } else {
        Color::WHITE
    };
    for (mut t, mut c) in &mut text {
        t.0 = format!("{nitro}\n{kmh:.0} km/h");
        c.0 = color;
    }
}

/// Dezenter Schatten, damit heller Text auf hellem Schotter lesbar bleibt.
fn hud_shadow() -> TextShadow {
    TextShadow {
        offset: Vec2::splat(1.5),
        color: Color::linear_rgba(0.0, 0.0, 0.0, 0.55),
    }
}
