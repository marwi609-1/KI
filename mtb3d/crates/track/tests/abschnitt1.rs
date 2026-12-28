//! Prüft die Trails aus Blender und die Fehlermeldungen für nicht fahrbare Änderungen.

use track::course::{Course, PlantKind};
use track::schema::{FeatureDesc, ShapeDesc, TrailDesc};
use track::trail::build;

const JSON: &str = include_str!("../../../content/tracks/abschnitt1.json");
const PNG: &[u8] = include_bytes!("../../../content/tracks/abschnitt1.png");

fn desc() -> TrailDesc {
    TrailDesc::from_json(JSON).unwrap()
}

/// Baut mit einer Änderung und liefert alle Fehler in einer Zeile.
fn errors(change: impl FnOnce(&mut TrailDesc)) -> String {
    let mut d = desc();
    change(&mut d);
    build(&d, PNG).map_or_else(|e| e.join(" | "), |_| String::new())
}

fn course() -> Course {
    build(&desc(), PNG).unwrap()
}

/// Alle mitgelieferten Trails.
fn all() -> Vec<(TrailDesc, Course)> {
    let files: [(&str, &[u8]); 3] = [
        (JSON, PNG),
        (
            include_str!("../../../content/tracks/flow.json"),
            include_bytes!("../../../content/tracks/flow.png"),
        ),
        (
            include_str!("../../../content/tracks/steilhang.json"),
            include_bytes!("../../../content/tracks/steilhang.png"),
        ),
    ];
    files
        .into_iter()
        .map(|(json, png)| {
            let desc = TrailDesc::from_json(json).unwrap();
            let course = build(&desc, png).unwrap();
            (desc, course)
        })
        .collect()
}

#[test]
fn abschnitt_ist_vollstaendig() {
    let c = course();
    assert!((550.0..750.0).contains(&c.length), "{}", c.length);
    assert!(c.checkpoints.len() >= 5);
    assert_eq!(c.jumps.len(), 4);
    for mesh in c.trail.iter().chain(&c.hill) {
        assert_eq!(mesh.positions.len(), mesh.normals.len());
        assert_eq!(mesh.positions.len(), mesh.layers.len());
        assert!(mesh.positions.iter().flatten().all(|v| v.is_finite()));
        let max = *mesh.indices.iter().flatten().max().unwrap() as usize;
        assert!(max < mesh.positions.len());
    }
    assert!(c.hill.iter().flat_map(|m| &m.normals).all(|n| n[1] > 0.0));
    // Kein Checkpoint kurz vor oder auf einer Schanze.
    for cp in &c.checkpoints {
        for j in &c.jumps {
            assert!(!(j.s - 30.0..j.s + 5.0).contains(&cp.s), "{}", cp.name);
        }
    }
}

#[test]
fn gelaende_sticht_nicht_durch_das_band_und_schliesst_am_rand_an() {
    for (_, c) in all() {
        let grid = c.terrain.as_ref().unwrap();
        // Je Seite zwei Spalten Schürze, dazwischen 21 Spalten Band.
        let (cols, skirt) = (25, 2);
        let mut widest = 0.0f32;
        for mesh in &c.trail {
            for row in mesh.positions.chunks_exact(cols) {
                for p in &row[skirt..cols - skirt] {
                    let ground = grid.sample(p[0], p[2]);
                    assert!(ground < p[1] + 0.02, "Gelände {ground} über Band {p:?}");
                }
                for p in [row[skirt], row[cols - skirt - 1]] {
                    widest = widest.max(p[1] - grid.sample(p[0], p[2]));
                }
            }
        }
        // Die Schürze reicht 1,5 m unter den Rand, so bleibt nirgends ein Spalt offen.
        assert!(widest < 1.3, "Spalt am Rand {widest} m");
    }
}

#[test]
fn jeder_trail_hat_einen_zielbereich() {
    for (desc, c) in all() {
        let finish = c.finish.as_ref().unwrap();
        assert!(finish.boards.len() > 20 && finish.crowd.len() > 60);
        assert!(finish.s > c.length - 50.0 && c.goal() == finish.s);
        // Flach genug zum Ausrollen, auch hinter einem Steilstück.
        let grade = (c.at(c.length - 20.0).pos[1] - c.at(c.length).pos[1]) / 20.0;
        assert!((0.0..0.1).contains(&grade), "{}: {grade}", desc.id);
        let grid = c.terrain.as_ref().unwrap();
        for fan in &finish.crowd {
            // Gesucht wird nur in der Nähe, daher vom Ende aus. Hier ist der Trail gerade.
            let (s, u) = c.locate(fan.pos, finish.s + 20.0);
            assert!(
                u.abs() > 5.4 || s > c.length - 4.0,
                "Zuschauer auf dem Trail"
            );
            assert!(fan.pos[1] > grid.sample(fan.pos[0], fan.pos[2]) - 0.05);
            // Keine Bäume in der Menge.
            for t in &c.trees {
                assert!((t.pos[0] - fan.pos[0]).hypot(t.pos[2] - fan.pos[2]) > 1.0);
            }
        }
    }
}

#[test]
fn felsen_liegen_neben_dem_trail() {
    for (desc, c) in all() {
        assert!(c.rocks.len() > 100, "{}: {}", desc.id, c.rocks.len());
        assert!(c.rocks.iter().any(|r| r.size > 1.5));
        let grid = c.terrain.as_ref().unwrap();
        let half = |s: f32| {
            let i = desc.points.len() as f32 * s / c.length;
            desc.points[(i as usize).min(desc.points.len() - 1)].width * 0.5
        };
        for r in &c.rocks {
            assert!((0.05..=2.5).contains(&r.size), "{}", r.size);
            assert!((r.pos[1] - grid.sample(r.pos[0], r.pos[2])).abs() < 1e-3);
            // Der fahrbare Teil bleibt überall frei, auch in der nächsten Kehre.
            for p in c.stations.iter().step_by(4) {
                let away = (p.pos[0] - r.pos[0]).hypot(p.pos[2] - r.pos[2]);
                assert!(
                    away > half(p.s) + 1.0 + r.size * 0.5,
                    "{} bei {}",
                    desc.id,
                    p.s
                );
            }
        }
    }
}

#[test]
fn gras_waechst_neben_der_fahrspur() {
    for (desc, c) in all() {
        let grid = c.terrain.as_ref().unwrap();
        assert!(c.plants.len() > 5000, "{}: {}", desc.id, c.plants.len());
        for kind in [PlantKind::Grass, PlantKind::DryGrass, PlantKind::Fern] {
            assert!(c.plants.iter().any(|p| p.kind == kind), "{kind:?} fehlt");
        }
        let narrowest = desc.points.iter().map(|p| p.width).fold(f32::MAX, f32::min);
        for p in &c.plants {
            let [x, y, z] = p.pos;
            let near = c
                .stations
                .iter()
                .map(|s| (s.pos[0] - x).hypot(s.pos[2] - z))
                .fold(f32::MAX, f32::min);
            assert!(near > narrowest * 0.5, "{} auf der Fahrspur", desc.id);
            // Auf dem Band liegt das Gelände tiefer, in Steilkurven bis zu mehreren Metern.
            assert!(y > grid.sample(x, z) - 0.3, "{} im Boden", desc.id);
            assert!((p.up[0].hypot(p.up[2]).hypot(p.up[1]) - 1.0).abs() < 1e-3);
        }
        let mut without = desc.clone();
        without.forest.plants_per_100m = 0.0;
        let png: &[u8] = match desc.id.as_str() {
            "flow" => include_bytes!("../../../content/tracks/flow.png"),
            "steilhang" => include_bytes!("../../../content/tracks/steilhang.png"),
            _ => PNG,
        };
        assert!(build(&without, png).unwrap().plants.is_empty());
    }
}

#[test]
fn baeume_stehen_neben_dem_trail_und_auf_dem_boden() {
    for (desc, c) in all() {
        let grid = c.terrain.as_ref().unwrap();
        let widths = desc.points.iter().map(|p| p.width);
        let free = widths.fold(f32::MAX, f32::min) * 0.5 + 3.0 + desc.forest.clearance - 0.3;
        let set_by_hand = desc.trees.len();
        assert!(c.trees.len() > 200);
        for t in &c.trees[set_by_hand..] {
            let near = c
                .stations
                .iter()
                .map(|s| (s.pos[0] - t.pos[0]).hypot(s.pos[2] - t.pos[2]))
                .fold(f32::MAX, f32::min);
            // Halbe Breite, 3 m Rand und freier Streifen, abzüglich der groben Abtastung.
            assert!(near > free, "Baum {near} m neben der Mitte");
            assert!((grid.sample(t.pos[0], t.pos[2]) - t.pos[1]).abs() < 0.5);
        }
    }
}

#[test]
fn gleiche_datei_gleiche_strecke() {
    assert_eq!(course(), course());
}

#[test]
fn unfahrbare_aenderungen_werden_benannt() {
    assert_eq!(errors(|_| ()), "");
    assert!(errors(|d| d.points[100].pos[1] += 6.0).contains("Zu steil"));
    assert!(errors(|d| d.points[60].width = 12.0).contains("Breite"));
    assert!(errors(|d| d.points.truncate(20)).contains("nötig sind 80 m"));
    assert!(
        errors(|d| {
            for p in &mut d.points {
                p.pos[0] += 500.0;
            }
        })
        .contains("verlässt")
    );
    assert!(errors(|d| d.features[1].s = 110.0).contains("Kurve"));
    assert!(errors(|d| d.features[0].s = 5.0).contains("zu nah an Start"));
    assert!(
        errors(|d| {
            let s = d.features[1].s + 10.0;
            d.features.push(FeatureDesc {
                name: "Zweiter".into(),
                s,
                shape: ShapeDesc::Drop {
                    height: 1.0,
                    ramp: 6.0,
                },
            });
        })
        .contains("überlappen")
    );
    assert!(
        errors(|d| {
            d.features[1].shape = ShapeDesc::Table {
                height: 3.0,
                ramp: 4.0,
                top: 5.0,
                landing: 10.0,
            };
        })
        .contains("Rampe zu steil")
    );
}

#[test]
fn enge_kehre_und_kreuzung_werden_gemeldet() {
    // Haken mit 3 m Radius, danach zurück neben die eigene Spur.
    let text = errors(|d| {
        let start = d.points[0];
        d.features.clear();
        d.trees.clear();
        d.points = (0..120)
            .map(|i| {
                let mut p = start;
                let i = i as f32;
                let (x, z) = if i < 60.0 {
                    (0.0, -2.0 * i)
                } else {
                    (6.0, -118.0 + 2.0 * (i - 60.0))
                };
                p.pos = [x, start.pos[1] - i * 0.2, z];
                p
            })
            .collect();
    });
    assert!(text.contains("Kurve zu eng"), "{text}");
    assert!(text.contains("zu nahe"), "{text}");
}

#[test]
fn kaputte_dateien_werden_abgelehnt() {
    assert!(TrailDesc::from_json(&JSON.replace("\"id\"", "\"idd\"")).is_err());
    assert!(TrailDesc::from_json("{").is_err());
    let broken = build(&desc(), &PNG[..200]).unwrap_err().join("");
    assert!(broken.contains("Gelände"), "{broken}");
}
