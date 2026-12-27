//! Trailteile der Großen Abfahrt: Namen, Baumdichte und Wiese.

use track::course::Course;
use track::schema::TrailDesc;

fn desc() -> TrailDesc {
    TrailDesc::from_json(include_str!("../../../content/tracks/abfahrt.json")).unwrap()
}

fn build(desc: &TrailDesc) -> Course {
    let png = include_bytes!("../../../content/tracks/abfahrt.png");
    track::trail::build(desc, png).unwrap()
}

/// Bäume je 100 m in jedem Teil, gezählt an der nächsten Stelle der Mittellinie.
fn tree_density(course: &Course) -> Vec<f32> {
    let mut counts = vec![0; course.sections.len()];
    for tree in &course.trees {
        let gap = |s: &&track::course::Station| {
            (s.pos[0] - tree.pos[0]).powi(2) + (s.pos[2] - tree.pos[2]).powi(2)
        };
        let near = course.stations.iter().step_by(8);
        let s = near.min_by(|a, b| gap(a).total_cmp(&gap(b))).unwrap().s;
        if s < course.goal() {
            counts[course.sections.partition_point(|p| p.s <= s) - 1] += 1;
        }
    }
    let ends = course.sections.iter().skip(1).map(|p| p.s);
    let ends = ends.chain([course.goal()]);
    let parts = course.sections.iter().zip(ends).zip(counts);
    parts
        .map(|((part, end), count)| count as f32 * 100.0 / (end - part.s))
        .collect()
}

/// Anteil von Moos und Gras am Boden, gemittelt über das Gelände rund um eine Stelle.
fn green(course: &Course, s: f32) -> f32 {
    let [x, _, z] = course.at(s).pos;
    let points = course
        .hill
        .iter()
        .flat_map(|m| m.positions.iter().zip(&m.layers));
    let near = points.filter(|(p, _)| (p[0] - x).hypot(p[2] - z) < 60.0);
    let (sum, count) = near.fold((0.0, 0), |(sum, n), (_, layer)| (sum + layer[2], n + 1));
    sum / count as f32
}

#[test]
fn jeder_teil_hat_seine_baeume_und_seinen_boden() {
    let desc = desc();
    let course = build(&desc);
    assert_eq!(course.sections.len(), 5);
    let density = tree_density(&course);
    for (part, density) in desc.sections.iter().zip(&density) {
        let wanted = desc.forest.per_100m * part.trees;
        assert!(
            (density - wanted).abs() < 6.0 + wanted * 0.25,
            "{}: {density:.0} statt {wanted:.0} Bäume je 100 m",
            part.name
        );
    }
    let (meadow, forest) = (green(&course, 300.0), green(&course, 1800.0));
    assert!(meadow > 0.75, "Gipfelwiese ist zu {meadow:.2} grün");
    assert!(forest < 0.55, "Tannendickicht ist zu {forest:.2} grün");
}

#[test]
fn falsche_teile_werden_gemeldet() {
    let mut late = desc();
    late.sections[0].s = 10.0;
    assert_eq!(late.validate().len(), 1);
    let mut short = desc();
    short.sections[2].s = short.sections[1].s + 20.0;
    assert_eq!(short.validate().len(), 1);
    let mut dense = desc();
    dense.sections[3].trees = 1.5;
    assert_eq!(dense.validate().len(), 1);
}
