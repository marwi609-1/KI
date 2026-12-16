//! Minimales HUD für Phase 1: Tacho (unten rechts) und Steuerungshilfe (unten links).
//!
//! Oben links bleibt frei: dort steht später die Platzierung (GDD, Abschnitt 8),
//! im Entwicklermodus die FPS-Anzeige.

use bevy::prelude::*;

use crate::sim_bridge::SimState;

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud)
            .add_systems(Update, update_speed);
    }
}

#[derive(Component)]
struct SpeedText;

fn spawn_hud(mut commands: Commands) {
    commands.spawn((
        SpeedText,
        Text::new("0 km/h"),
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
        Text::new(format!(
            "{} · Testszene (Phase 1)\nW/S Gas/Bremse · A/D Lenken · R Zurücksetzen{}",
            crate::GAME_TITLE,
            if cfg!(feature = "dev") {
                " · F1 Collider"
            } else {
                ""
            }
        )),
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

fn update_speed(sim: Res<SimState>, mut text: Query<&mut Text, With<SpeedText>>) {
    let v = sim.0.velocity(sim.0.player());
    let kmh = (v[0] * v[0] + v[2] * v[2]).sqrt() * 3.6;
    for mut t in &mut text {
        t.0 = format!("{kmh:.0} km/h");
    }
}

/// Dezenter Schatten, damit heller Text auf hellem Schotter lesbar bleibt.
fn hud_shadow() -> TextShadow {
    TextShadow {
        offset: Vec2::splat(1.5),
        color: Color::linear_rgba(0.0, 0.0, 0.0, 0.55),
    }
}
