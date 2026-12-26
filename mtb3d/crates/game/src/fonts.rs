//! Schrift des Spiels.
//!
//! Bevys eingebaute Schrift enthält keine Umlaute. Wir legen deshalb Fira Sans SemiBold
//! (SIL Open Font License, siehe `content/fonts/OFL.txt`), reduziert auf Latin-1 und
//! gängige Satzzeichen, in den Standard-Schrift-Slot. So nutzen alle Texte, auch die
//! Entwickler-Overlays, automatisch diese Schrift.
//!
//! Subset erzeugt mit:
//! `pyftsubset FiraSans-SemiBold.ttf --unicodes="U+0020-007E,U+00A0-00FF,U+2013,U+2014,U+2018-201E,U+2022,U+2026,U+2030,U+2039,U+203A,U+20AC,U+2190-2193,U+2212,U+2715" --layout-features='kern,liga,tnum,lnum'`

use bevy::asset::AssetId;
use bevy::prelude::*;

/// Reduzierte Schriftdatei, direkt ins Binary eingebettet (kein Nachladen im Browser).
const UI_FONT: &[u8] = include_bytes!("../../../content/fonts/FiraSans-SemiBold-subset.ttf");

pub struct FontsPlugin;

impl Plugin for FontsPlugin {
    fn build(&self, app: &mut App) {
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        fonts
            .insert(AssetId::default(), Font::from_bytes(UI_FONT.to_vec()))
            .expect("Standard-Schrift konnte nicht gesetzt werden");
    }
}
