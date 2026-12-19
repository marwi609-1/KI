//! Zeichnet eine Strecke als SVG-Draufsicht (Norden oben) und prüft sie.
//! Aufruf: `cargo run -p track --release --example vorschau -- content/tracks/steinbruch.json [ausgabe.svg]`

use std::fmt::Write as _;

use track::{SolidKind, Surface, TrackDesc, build, validate};

const SCALE: f32 = 2.0;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let input = args
        .get(1)
        .map(String::as_str)
        .unwrap_or("content/tracks/steinbruch.json");
    let output = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "target/strecke.svg".to_string());
    let json = std::fs::read_to_string(input).expect("Streckendatei lesbar");
    let desc = TrackDesc::from_json(&json).expect("gültiges JSON");
    let errors = validate(&desc);
    let geo = build(&desc);

    println!("Strecke: {} ({})", desc.display_name, desc.id);
    println!(
        "Länge: {:.0} m, {} Abtastpunkte",
        geo.centerline.length,
        geo.centerline.samples.len()
    );
    for (i, s) in geo.centerline.point_s.iter().enumerate() {
        let p = &desc.points[i];
        println!(
            "  Punkt {i:2}: s = {s:6.1} m, Breite {:4.1}, Höhe {:5.1}, Neigung {:4.0}°",
            p.width, p.height, p.bank_deg
        );
    }
    let min_radius = geo
        .centerline
        .samples
        .iter()
        .map(|s| 1.0 / s.curvature.abs().max(1e-6))
        .fold(f32::INFINITY, f32::min);
    println!("Engster Radius: {min_radius:.1} m");
    println!(
        "Gelände: {} × {} Punkte, Höhe {:.1} … {:.1} m",
        geo.terrain.cols,
        geo.terrain.rows,
        geo.terrain
            .heights
            .iter()
            .copied()
            .fold(f32::INFINITY, f32::min),
        geo.terrain
            .heights
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max)
    );
    println!(
        "Quader: {}, Tore: {}, Respawn-Punkte: {}",
        geo.solids.len(),
        geo.gates.len(),
        geo.respawns.len()
    );
    if errors.is_empty() {
        println!("Prüfung: in Ordnung");
    } else {
        println!("Prüfung: {} Fehler", errors.len());
        for e in &errors {
            println!("  - {e}");
        }
    }

    let t = &geo.terrain;
    let [w, h] = t.extent();
    let (ox, oz) = (t.origin[0], t.origin[1]);
    let px = |x: f32| (x - ox) * SCALE;
    let pz = |z: f32| (z - oz) * SCALE;
    let mut svg = String::new();
    let _ = writeln!(
        svg,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" font-family="sans-serif">"#,
        w * SCALE,
        h * SCALE + 40.0
    );
    // Gelände als Höhenfarben (jeder zweite Rasterpunkt).
    let (hmin, hmax) = (
        t.heights.iter().copied().fold(f32::INFINITY, f32::min),
        t.heights.iter().copied().fold(f32::NEG_INFINITY, f32::max),
    );
    let step = 2;
    for row in (0..t.rows).step_by(step) {
        for col in (0..t.cols).step_by(step) {
            let v = (t.height(col, row) - hmin) / (hmax - hmin).max(0.1);
            let g = (90.0 + v * 120.0) as u8;
            let p = t.position(col, row);
            let _ = writeln!(
                svg,
                r#"<rect x="{:.1}" y="{:.1}" width="{:.1}" height="{:.1}" fill="rgb({},{},{})"/>"#,
                px(p[0]),
                pz(p[2]),
                t.cell_size * step as f32 * SCALE,
                t.cell_size * step as f32 * SCALE,
                g,
                g.saturating_sub(15),
                g.saturating_sub(40)
            );
        }
    }
    for mesh in &geo.road {
        let fill = match mesh.surface {
            Surface::Gravel => "#D9C3A0",
            Surface::Asphalt => "#E4E4E0",
            Surface::Mud => "#5A4233",
            Surface::Grass => "#7D8F4E",
        };
        for tri in &mesh.indices {
            let pts: Vec<String> = tri
                .iter()
                .map(|&i| {
                    let v = mesh.vertices[i as usize];
                    format!("{:.1},{:.1}", px(v[0]), pz(v[2]))
                })
                .collect();
            let _ = writeln!(
                svg,
                r#"<polygon points="{}" fill="{fill}" stroke="{fill}" stroke-width="0.6"/>"#,
                pts.join(" ")
            );
        }
    }
    for solid in &geo.solids {
        let fill = match solid.kind {
            SolidKind::Wall => "#6E6560",
            SolidKind::Tires => "#2A2930",
            SolidKind::Rock => "#8E8580",
            SolidKind::Ramp => "#F2C230",
        };
        let (s, c) = solid.yaw.sin_cos();
        let [hx, _, hz] = solid.half_extents;
        let hz = hz * solid.pitch.cos();
        let pts: Vec<String> = [[-hx, -hz], [hx, -hz], [hx, hz], [-hx, hz]]
            .iter()
            .map(|[x, z]| {
                let wx = solid.center[0] + x * c + z * s;
                let wz = solid.center[2] - x * s + z * c;
                format!("{:.1},{:.1}", px(wx), pz(wz))
            })
            .collect();
        let _ = writeln!(
            svg,
            r##"<polygon points="{}" fill="{fill}" stroke="#222" stroke-width="0.5"/>"##,
            pts.join(" ")
        );
    }
    for (k, gate) in geo.gates.iter().enumerate() {
        let color = if k == 0 { "#E8483B" } else { "#2FD4E0" };
        let width = if k == 0 { 3.0 } else { 1.0 };
        let _ = writeln!(
            svg,
            r#"<line x1="{:.1}" y1="{:.1}" x2="{:.1}" y2="{:.1}" stroke="{color}" stroke-width="{width}"/>"#,
            px(gate.left[0]),
            pz(gate.left[2]),
            px(gate.right[0]),
            pz(gate.right[2])
        );
    }
    for k in 0..4 {
        let spot = geo.grid_slot(k);
        let _ = writeln!(
            svg,
            r##"<circle cx="{:.1}" cy="{:.1}" r="3" fill="#3B7BE8"/>"##,
            px(spot.position[0]),
            pz(spot.position[2])
        );
    }
    for (i, p) in desc.points.iter().enumerate() {
        let _ = writeln!(
            svg,
            r##"<circle cx="{:.1}" cy="{:.1}" r="5" fill="none" stroke="#E8483B" stroke-width="1.5"/><text x="{:.1}" y="{:.1}" font-size="13" fill="#000">{i}</text>"##,
            px(p.pos[0]),
            pz(p.pos[1]),
            px(p.pos[0]) + 7.0,
            pz(p.pos[1]) - 7.0
        );
    }
    let status = if errors.is_empty() {
        format!(
            "{}: {:.0} m, in Ordnung",
            desc.display_name, geo.centerline.length
        )
    } else {
        format!(
            "{}: {:.0} m, {}",
            desc.display_name, geo.centerline.length, errors[0]
        )
    };
    let _ = writeln!(
        svg,
        r##"<text x="8" y="{:.1}" font-size="16" fill="#000">{status}</text></svg>"##,
        h * SCALE + 26.0
    );
    std::fs::write(&output, svg).expect("SVG schreibbar");
    println!("Vorschau: {output}");
    if !errors.is_empty() {
        std::process::exit(1);
    }
}
