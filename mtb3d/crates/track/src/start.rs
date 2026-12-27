//! Startbereich: Jeder Trail beginnt in einer Hütte auf einem Holzpodest, eine Rampe führt
//! hinunter auf den Trail.

use crate::course::{Row, cross_section, smoothstep};
use crate::finish::Board;
use crate::terrain::HeightGrid;

/// Höhe des Podests über dem Trail an der Vorderkante.
const HEIGHT: f32 = 1.6;
/// Vorderkante des Podests und Ende der Rampe entlang des Trails. Das erste Hindernis darf bei
/// 15 m beginnen.
const EDGE: f32 = 4.25;
const END: f32 = 14.5;
/// Hier steht das Bike beim Start, mit freiem Blick auf das Startschild.
pub(crate) const STAND: f32 = 2.0;
/// Leichtes Gefälle in der Hütte.
const TILT: f32 = 0.04;
/// Halbe Breite von Podest und Rampe.
pub const HALF_WIDTH: f32 = 1.5;
/// Seitenwände der Hütte und Banden an der Rampe.
pub const WALL_HEIGHT: f32 = 1.05;
pub const RAIL_HEIGHT: f32 = 0.5;
const RAIL_LENGTH: f32 = 2.0;
pub const WALL_DEPTH: f32 = 0.08;

/// Querlinie des Holzbodens.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plank {
    pub s: f32,
    /// Oberkante links und rechts.
    pub left: [f32; 3],
    pub right: [f32; 3],
    /// Höhe des Bodens darunter, links und rechts.
    pub ground: [f32; 2],
}

/// Aufbauten am Start.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    /// Boden von der Rückwand bis zum Ende der Rampe.
    pub deck: Vec<Plank>,
    /// Bis zu diesem Eintrag in `deck` reicht die Hütte.
    pub edge: usize,
    /// Seitenwände und Rückwand der Hütte: links, rechts, hinten.
    pub walls: [Board; 3],
    /// Banden an der Rampe, immer links und rechts im Wechsel.
    pub rails: Vec<Board>,
}

impl Start {
    /// Ende der Rampe entlang des Trails.
    pub fn end(&self) -> f32 {
        self.deck[self.deck.len() - 1].s
    }

    /// Höhe des Holzbodens bei `s`, hinter der Rampe `None`.
    pub(crate) fn height(&self, s: f32) -> Option<f32> {
        let i = self.deck.partition_point(|p| p.s < s - 1e-3);
        self.deck.get(i).map(|p| p.left[1])
    }
}

/// Stellt alles auf. `terrain` muss schon an den Trail angelegt sein.
pub(crate) fn build(rows: &[Row], terrain: &HeightGrid) -> Start {
    let rows = &rows[..rows.partition_point(|r| r.s <= END + 1e-3)];
    // Höchste Stelle des Trails unter den Brettern.
    let trail: Vec<f32> = rows
        .iter()
        .map(|r| {
            let across = (-6..=6).map(|k| cross_section(r, k as f32 / 6.0 * HALF_WIDTH));
            r.base + across.fold(f32::MIN, f32::max)
        })
        .collect();
    let edge = rows
        .partition_point(|r| r.s < EDGE - 1e-3)
        .min(rows.len() - 1);
    let top = trail[edge] + HEIGHT;
    let rough: Vec<f32> = rows
        .iter()
        .zip(&trail)
        .map(|(r, ground)| {
            if r.s <= EDGE {
                (top + TILT * (EDGE - r.s)).max(ground + 0.4)
            } else {
                let down = smoothstep(EDGE, END, r.s);
                ground + 0.03 + (HEIGHT - 0.03) * (1.0 - down)
            }
        })
        .collect();
    // Knicke abrunden, an den Enden bleibt die Höhe.
    let height = |i: usize| {
        let reach = i.min(rows.len() - 1 - i).min(3);
        let near = &rough[i - reach..=i + reach];
        near.iter().sum::<f32>() / near.len() as f32
    };
    let deck: Vec<Plank> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let (sin, cos) = r.heading.sin_cos();
            let y = height(i);
            let at = |u: f32| [r.x + cos * u, y, r.z - sin * u];
            let below = |u: f32| {
                let [x, _, z] = at(u);
                terrain.sample(x, z).min(r.base + cross_section(r, u))
            };
            Plank {
                s: r.s,
                left: at(-HALF_WIDTH),
                right: at(HALF_WIDTH),
                ground: [below(-HALF_WIDTH), below(HALF_WIDTH)],
            }
        })
        .collect();

    let board = |from, to| Board { from, to };
    let walls = [
        board(deck[0].left, deck[edge].left),
        board(deck[edge].right, deck[0].right),
        board(deck[0].right, deck[0].left),
    ];
    let mut rails = Vec::new();
    let per_rail = (RAIL_LENGTH / crate::course::DS) as usize;
    let mut i = edge;
    // Unten, wo die Rampe fast am Boden ist, bleibt sie offen.
    while i + per_rail < deck.len() - 4 {
        let (a, b) = (&deck[i], &deck[i + per_rail]);
        rails.push(board(a.left, b.left));
        rails.push(board(b.right, a.right));
        i += per_rail;
    }
    Start {
        deck,
        edge,
        walls,
        rails,
    }
}
