//! Prüft jede Strecke in `content/tracks/` und die Geometrie-Erzeugung.

use track::{
    ControlPoint, Edge, MeshKind, SolidKind, Surface, TrackDesc, TrackObject, build, validate,
};

fn content_tracks() -> Vec<(String, String)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../content/tracks");
    let mut tracks = Vec::new();
    for entry in std::fs::read_dir(dir).expect("content/tracks lesbar") {
        let path = entry.expect("Eintrag").path();
        if path.extension().is_some_and(|e| e == "json") {
            let json = std::fs::read_to_string(&path).expect("Datei lesbar");
            tracks.push((path.display().to_string(), json));
        }
    }
    assert!(!tracks.is_empty(), "keine Strecken gefunden");
    tracks
}

#[test]
fn all_content_tracks_are_valid() {
    for (path, json) in content_tracks() {
        let desc = TrackDesc::from_json(&json).unwrap_or_else(|e| panic!("{path}: {e}"));
        let errors = validate(&desc);
        assert!(errors.is_empty(), "{path}:\n{}", errors.join("\n"));
        let stem = std::path::Path::new(&path)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        assert_eq!(desc.id, stem, "{path}: id muss dem Dateinamen entsprechen");
    }
}

#[test]
fn builtin_tracks_load() {
    // build.rs bindet jede Datei ein.
    assert_eq!(track::BUILTIN.len(), content_tracks().len());
    for (id, _) in track::BUILTIN {
        let desc = track::builtin(id).expect("mitgelieferte Strecke lädt");
        assert_eq!(&desc.id, id);
    }
}

#[test]
fn json_roundtrip() {
    let desc = track::builtin("steinbruch").expect("Steinbruch");
    assert_eq!(TrackDesc::from_json(&desc.to_json()).expect("JSON"), desc);
}

#[test]
fn unknown_fields_are_rejected() {
    let desc = track::builtin("steinbruch").expect("Steinbruch");
    let json = desc.to_json().replacen("\"width\"", "\"breite\"", 1);
    assert!(TrackDesc::from_json(&json).is_err());
    let json = desc
        .to_json()
        .replacen("\"depth\"", "\"depth\": 1, \"tiefe\"", 1);
    assert!(
        TrackDesc::from_json(&json).is_err(),
        "unbekanntes Feld in Objekt"
    );
}

#[test]
fn steinbruch_matches_gdd() {
    let desc = track::builtin("steinbruch").expect("Steinbruch");
    let geo = build(&desc);
    let len = geo.centerline.length;
    assert!(
        (680.0..=820.0).contains(&len),
        "Länge {len:.0} m, Ziel ca. 750 m"
    );
    assert_eq!(desc.laps, 3);
    // Abschnitte laut GDD: Rampe, Graben, Schlamm, Reifenstapel, Wände, Querneigung, Kuppe.
    let has = |f: &dyn Fn(&TrackObject) -> bool| desc.objects.iter().any(f);
    assert!(has(&|o| matches!(o, TrackObject::Ramp { .. })));
    assert!(has(&|o| matches!(o, TrackObject::Ditch { .. })));
    assert!(has(&|o| matches!(
        o,
        TrackObject::Patch {
            surface: Surface::Mud,
            ..
        }
    )));
    assert!(geo.solids.iter().any(|s| s.kind == SolidKind::Tires));
    assert!(geo.solids.iter().any(|s| s.kind == SolidKind::Wall));
    assert!(desc.points.iter().any(|p| p.bank_deg >= 12.0));
    assert!(desc.points.iter().any(|p| p.height > 0.5));
    for p in &desc.points {
        assert!((10.0..=14.0).contains(&p.width), "Breite {} m", p.width);
    }
}

#[test]
fn centerline_is_closed_and_evenly_sampled() {
    let geo = build(&track::builtin("steinbruch").expect("Steinbruch"));
    let line = &geo.centerline;
    let ds = line.spacing();
    let n = line.samples.len();
    for i in 0..n {
        let a = line.samples[i].pos;
        let b = line.samples[(i + 1) % n].pos;
        let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        assert!(
            (d - ds).abs() < 0.15 * ds,
            "Abstand {d:.2} m bei Punkt {i}, Soll {ds:.2} m"
        );
    }
    // Punkt 0 liegt auf der Start-Ziel-Linie.
    let p0 = track::builtin("steinbruch").expect("Steinbruch").points[0].pos;
    assert!(
        line.samples[0]
            .pos
            .iter()
            .zip(p0)
            .all(|(a, b)| (a - b).abs() < 0.01)
    );
}

#[test]
fn nearest_finds_points_on_the_road() {
    let geo = build(&track::builtin("steinbruch").expect("Steinbruch"));
    let line = &geo.centerline;
    for k in (0..line.samples.len()).step_by(7) {
        let smp = &line.samples[k];
        let r = smp.right();
        let p = [smp.pos[0] + r[0] * 3.0, smp.pos[1] + r[1] * 3.0];
        let near = line.nearest(p);
        assert!(
            line.loop_distance(near.s, smp.s) < 0.5,
            "s {} statt {}",
            near.s,
            smp.s
        );
        assert!(
            (near.lateral - 3.0).abs() < 0.1,
            "Querversatz {}",
            near.lateral
        );
        let local = line.nearest_near(p, k + 3, 10);
        assert!(line.loop_distance(local.s, smp.s) < 0.5);
    }
}

#[test]
fn road_triangles_face_up_and_terrain_stays_below() {
    let geo = build(&track::builtin("steinbruch").expect("Steinbruch"));
    for mesh in &geo.road {
        for [a, b, c] in &mesh.indices {
            let (a, b, c) = (
                mesh.vertices[*a as usize],
                mesh.vertices[*b as usize],
                mesh.vertices[*c as usize],
            );
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let ny = u[2] * v[0] - u[0] * v[2];
            assert!(ny > 0.0, "Dreieck zeigt nach unten ({:?})", mesh.kind);
        }
    }
    // Gelände unter der Fahrbahn liegt knapp darunter (gemessen am jeweiligen Rasterpunkt).
    let t = &geo.terrain;
    let line = &geo.centerline;
    let mut checked = 0;
    for smp in line.samples.iter().step_by(5) {
        let col = ((smp.pos[0] - t.origin[0]) / t.cell_size).round() as usize;
        let row = ((smp.pos[1] - t.origin[1]) / t.cell_size).round() as usize;
        let p = t.position(col, row);
        let near = line.nearest([p[0], p[2]]);
        let on_road = line.at(near.s);
        if near.lateral.abs() > on_road.width * 0.5 - 0.5 {
            continue;
        }
        let road = on_road.height_at(near.lateral);
        if p[1] < road - 1.0 {
            continue; // Graben
        }
        assert!(
            p[1] < road && p[1] > road - 0.4,
            "Gelände {:.2} m, Fahrbahn {road:.2} m bei s = {:.0}",
            p[1],
            near.s
        );
        checked += 1;
    }
    assert!(checked > 50);
}

#[test]
fn ditch_leaves_a_gap_in_the_road() {
    let desc = track::builtin("steinbruch").expect("Steinbruch");
    let (s0, len) = desc
        .objects
        .iter()
        .find_map(|o| match o {
            TrackObject::Ditch { s, length, .. } => Some((*s, *length)),
            _ => None,
        })
        .expect("Graben");
    let geo = build(&desc);
    let mid = geo.centerline.at(s0 + len * 0.5);
    for mesh in geo.road.iter().filter(|m| m.kind == MeshKind::Road) {
        for v in &mesh.vertices {
            let d = ((v[0] - mid.pos[0]).powi(2) + (v[2] - mid.pos[1]).powi(2)).sqrt();
            assert!(d > len * 0.3, "Fahrbahn im Graben bei {v:?}");
        }
    }
}

#[test]
fn grid_is_behind_the_line_and_gates_start_at_zero() {
    let geo = build(&track::builtin("steinbruch").expect("Steinbruch"));
    assert_eq!(geo.gates[0].s, 0.0);
    assert!(geo.gates.windows(2).all(|w| w[0].s < w[1].s));
    let len = geo.centerline.length;
    for k in 0..4 {
        let slot = geo.grid_slot(k);
        let behind = len - slot.s;
        assert!(
            (5.0..60.0).contains(&behind),
            "Startplatz {k}: {behind:.1} m hinter der Linie"
        );
    }
    assert!(geo.respawns.len() > 20);
}

fn square(width: f32) -> TrackDesc {
    let p = |x: f32, z: f32| ControlPoint {
        pos: [x, z],
        height: 0.0,
        width,
        bank_deg: 0.0,
        surface: Surface::Gravel,
        left: Edge::Open,
        right: Edge::Wall,
    };
    let mut desc = track::builtin("steinbruch").expect("Steinbruch");
    desc.points = vec![p(0.0, 0.0), p(0.0, -100.0), p(100.0, -100.0), p(100.0, 0.0)];
    desc.objects.clear();
    desc
}

#[test]
fn simple_track_is_valid() {
    let desc = square(12.0);
    assert!(validate(&desc).is_empty(), "{:?}", validate(&desc));
    let geo = build(&desc);
    assert!(geo.solids.iter().all(|s| s.kind == SolidKind::Wall));
}

#[test]
fn validation_catches_errors() {
    let mut narrow = square(12.0);
    narrow.points[1].width = 4.0;
    assert!(validate(&narrow).iter().any(|e| e.contains("Breite")));

    let mut crossing = square(12.0);
    crossing.points.swap(1, 2); // Achterschleife
    assert!(
        validate(&crossing)
            .iter()
            .any(|e| e.contains("nah") || e.contains("eng"))
    );

    let mut tight = square(12.0);
    tight.points[2].pos = [8.0, -100.0];
    tight.points[3].pos = [8.0, -2.0];
    assert!(!validate(&tight).is_empty());

    let mut steep = square(12.0);
    steep.points[2].height = 50.0;
    assert!(validate(&steep).iter().any(|e| e.contains("steil")));

    let mut bad_object = square(12.0);
    bad_object.objects.push(TrackObject::Patch {
        s: 50.0,
        length: 10.0,
        offset: 5.0,
        width: 6.0,
        surface: Surface::Mud,
    });
    assert!(validate(&bad_object).iter().any(|e| e.contains("ragt")));

    let mut bad_id = square(12.0);
    bad_id.id = "Stein Bruch".into();
    assert!(validate(&bad_id).iter().any(|e| e.contains("id")));
}
