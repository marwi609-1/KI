//! Testhang für die Bike-Physik (Phase 1): jede Aufgabe einmal, dazwischen Platz zum Anlaufen.
//!
//! Test-Fixture, daher stehen die Maße hier im Code (siehe `CLAUDE.md`, Regel 4).

use crate::course::{Course, Feature, Segment};

const fn seg(name: &'static str, length: f32, grade: f32) -> Segment {
    Segment::new(name, length, grade)
}

pub const SEGMENTS: &[Segment] = &[
    Segment {
        checkpoint: true,
        ..seg("Start", 14.0, 8.0)
    },
    seg("Gefälle", 50.0, 20.0),
    Segment {
        checkpoint: true,
        feature: Feature::Waves {
            length: 12.0,
            height: 0.8,
        },
        ..seg("Wellenbahn", 76.0, 9.0)
    },
    Segment {
        checkpoint: true,
        ..seg("Anlauf Steilkurve", 30.0, 18.0)
    },
    Segment {
        turn_deg: -120.0,
        berm: 1.0,
        ..seg("Steilkurve links", 50.0, 11.0)
    },
    Segment {
        checkpoint: true,
        ..seg("Anlauf Table", 40.0, 18.0)
    },
    Segment {
        feature: Feature::Table {
            height: 1.4,
            ramp: 7.0,
            top: 8.0,
            landing: 13.0,
        },
        ..seg("Table", 38.0, 14.0)
    },
    Segment {
        checkpoint: true,
        ..seg("Anlauf Double", 40.0, 18.0)
    },
    Segment {
        feature: Feature::Double {
            height: 1.4,
            ramp: 7.0,
            gap: 7.0,
            landing: 13.0,
        },
        ..seg("Double", 38.0, 14.0)
    },
    Segment {
        checkpoint: true,
        side_slope_deg: 13.0,
        ..seg("Querhang", 46.0, 13.0)
    },
    Segment {
        turn_deg: 120.0,
        berm: 1.0,
        ..seg("Steilkurve rechts", 50.0, 11.0)
    },
    Segment {
        checkpoint: true,
        feature: Feature::Drop { height: 1.2 },
        ..seg("Anlauf Drop", 34.0, 14.0)
    },
    seg("Steilhang", 46.0, 30.0),
    Segment {
        checkpoint: true,
        slalom: true,
        ..seg("Bäume", 80.0, 12.0)
    },
    seg("Auslauf", 60.0, 0.0),
];

/// Anfang eines Abschnitts in Metern entlang des Trails.
pub fn start_of(name: &str) -> f32 {
    let i = SEGMENTS
        .iter()
        .position(|s| s.name == name)
        .expect("Abschnitt gibt es");
    SEGMENTS[..i].iter().map(|s| s.length).sum()
}

pub fn build() -> Course {
    Course::build(SEGMENTS).expect("Testhang ist gültig")
}

/// Ebene, gerade Bahn für einzelne Fahrversuche.
pub fn flat(length: f32) -> Course {
    Course::build(&[Segment {
        checkpoint: true,
        ..seg("Ebene", length, 0.0)
    }])
    .expect("Ebene ist gültig")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::HALF_WIDTH;

    #[test]
    fn geometrie_ist_vollstaendig() {
        let c = build();
        for mesh in [&c.trail[0], &c.hill[0]] {
            assert_eq!(mesh.positions.len(), mesh.normals.len());
            assert_eq!(mesh.positions.len(), mesh.layers.len());
            assert!(mesh.positions.iter().flatten().all(|v| v.is_finite()));
            let max = *mesh.indices.iter().flatten().max().unwrap() as usize;
            assert!(max < mesh.positions.len());
        }
        // Oberseite zeigt nach oben.
        assert!(c.trail[0].normals.iter().all(|n| n[1] > -0.01));
        assert!(c.hill[0].normals.iter().all(|n| n[1] > 0.3));
        assert_eq!(c.checkpoints.len(), 8);
        assert!(
            c.trail[0].indices.len() < 200_000,
            "{}",
            c.trail[0].indices.len()
        );
    }

    #[test]
    fn hang_liegt_unter_dem_trail() {
        let c = build();
        let hill = |x: f32, z: f32| {
            c.hill[0]
                .positions
                .iter()
                .filter(|p| (p[0] - x).abs() < 5.0 && (p[2] - z).abs() < 5.0)
                .map(|p| p[1])
                .fold(f32::MIN, f32::max)
        };
        for st in c.stations.iter().step_by(20) {
            for u in [-HALF_WIDTH, 0.0, HALF_WIDTH] {
                let (x, z) = (
                    st.pos[0] + st.heading.cos() * u,
                    st.pos[2] - st.heading.sin() * u,
                );
                let y = hill(x, z);
                assert!(
                    y < st.pos[1] + 0.5,
                    "s {}: Hang {y}, Trail {}",
                    st.s,
                    st.pos[1]
                );
            }
        }
    }

    #[test]
    fn locate_findet_die_stelle() {
        let c = build();
        let st = c.at(150.0);
        let pos = [
            st.pos[0] + st.heading.cos() * 2.0,
            st.pos[1],
            st.pos[2] - st.heading.sin() * 2.0,
        ];
        let (s, u) = c.locate(pos, 145.0);
        assert!(
            (s - 150.0).abs() < 0.6 && (u - 2.0).abs() < 0.1,
            "s {s}, u {u}"
        );
    }

    #[test]
    fn zu_enge_kurve_wird_gemeldet() {
        let bad = [Segment {
            checkpoint: true,
            turn_deg: 90.0,
            ..seg("eng", 10.0, 0.0)
        }];
        assert_eq!(Course::build(&bad).unwrap_err().len(), 1);
    }
}
