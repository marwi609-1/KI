//! Prüffahrt für neue Trails: jeder Sprung mit drei Tempi, dazu der ganze Trail am Stück.
//!
//! Das Ergebnis sagt, ob der Trail fahrbar ist. Ob er Spaß macht, entscheidet der Mensch.

use track::course::Course;

use crate::{Autopilot, BikeSpec, CrashReason, Sim, TICK_HZ};

/// Tempi an der Absprungkante in m/s: langsam, normal, schnell.
const SPEEDS: [f32; 3] = [8.0, 11.0, 14.0];
/// So weit vor der Kante beginnt ein Sprungversuch, in Metern.
const RUN_UP: f32 = 12.0;

/// So weit ist die Bikemitte hinter der Kante, wenn das Hinterrad sie sicher verlassen hat.
const REAR_CLEAR: f32 = 1.0;

/// Ein Sprungversuch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JumpRun {
    /// Tempo beim Anlauf in m/s.
    pub speed: f32,
    /// Weg von der Absprungkante bis zur Landung in Metern.
    pub distance: f32,
    /// Aufprall senkrecht zum Boden in m/s.
    pub impact: f32,
    /// Lage zur Landung: negativ = so viele Meter zu kurz, positiv = zu weit, 0 = getroffen.
    pub miss: f32,
    pub crash: Option<CrashReason>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct RideReport {
    /// Je Sprung der Name und die drei Versuche.
    pub jumps: Vec<(String, Vec<JumpRun>)>,
    /// Sprünge, an denen ein Backflip mit hohem Tempo gelingt.
    pub flips: Vec<String>,
    /// Sprünge, an denen mit demselben Tempo und Absprung ein doppelter gelingt.
    pub double_flips: Vec<String>,
    /// Checkpoints, von denen aus der Neustart nach einem Sturz nicht bis zum nächsten reicht.
    pub stuck: Vec<String>,
    /// Fahrzeit des Autopiloten in Sekunden, wenn er ankommt.
    pub time: Option<f32>,
    /// Stelle und Grund des ersten Sturzes auf der ganzen Fahrt.
    pub crash: Option<(f32, CrashReason)>,
    pub top_speed: f32,
}

/// Fährt den Trail ab. Dauert auf dem Server je Minute Fahrzeit rund eine Viertelsekunde.
pub fn check_ride(course: &Course, spec: &BikeSpec) -> RideReport {
    let mut sim = Sim::new(course.clone(), spec.clone());
    let mut report = RideReport::default();
    for jump in &course.jumps {
        let Some(lip) = jump.lip() else { continue };
        let until = jump.landing().map_or(lip, |l| l.start) + 3.0;
        let runs = SPEEDS
            .iter()
            .map(|&speed| {
                let mut run = try_jump(&mut sim, lip, until, speed, 0);
                if let Some(landing) = jump.landing() {
                    let at = lip + run.distance;
                    run.miss = (at - landing.end).max(0.0) + (at - landing.start).min(0.0);
                }
                run
            })
            .collect();
        report.jumps.push((jump.name.clone(), runs));
        for (turns, landed) in [(1, &mut report.flips), (2, &mut report.double_flips)] {
            let flip = try_jump(&mut sim, lip, until, SPEEDS[2], turns);
            if flip.crash.is_none() && sim.state().flips >= turns {
                landed.push(jump.name.clone());
            }
        }
    }

    // Nach einem Sturz muss der Anlauf vom Checkpoint über die nächste Schanze reichen.
    for (i, cp) in course.checkpoints.iter().enumerate().skip(1) {
        let next = course.checkpoints.get(i + 1).map_or(cp.s + 60.0, |n| n.s);
        sim.go_to_checkpoint(i, spec.crash.restart_speed);
        let pilot = Autopilot::default();
        for _ in 0..40 * TICK_HZ {
            let input = pilot.drive(&sim);
            sim.step(&input);
            if sim.state().crash.is_some() || sim.progress().0 >= next {
                break;
            }
        }
        if sim.progress().0 < next {
            report.stuck.push(cp.name.clone());
        }
    }

    sim.go_to_checkpoint(0, 0.0);
    let pilot = Autopilot::default();
    let end = course.goal();
    // Großzügig: im Schnitt 3 m/s müssen reichen.
    for tick in 0..(course.length / 3.0) as u32 * TICK_HZ {
        let input = pilot.drive(&sim);
        sim.step(&input);
        report.top_speed = report.top_speed.max(sim.state().speed);
        if let Some(reason) = sim.state().crash {
            report.crash = Some((sim.progress().0, reason));
            break;
        }
        if sim.progress().0 > end {
            report.time = Some(tick as f32 / TICK_HZ as f32);
            break;
        }
    }
    report
}

/// `turns`: Backflips im Flug, jeder mit einem eigenen Druck auf die Tricktaste. Ab zwei springt
/// das Bike an der Kante zusätzlich ab.
fn try_jump(sim: &mut Sim, lip: f32, until: f32, speed: f32, turns: u32) -> JumpRun {
    sim.start_at((lip - RUN_UP).max(3.0), speed);
    let pilot = Autopilot {
        max_speed: speed,
        ..Autopilot::default()
    };
    let mut run = JumpRun {
        speed,
        distance: 0.0,
        impact: 0.0,
        miss: 0.0,
        crash: None,
    };
    let mut first_contact = None;
    let mut presses = 0;
    let mut turning = false;
    for _ in 0..6 * TICK_HZ {
        let mut input = pilot.drive(sim);
        // Nach jedem Beginn einer Drehung kurz loslassen und neu drücken, falls noch eine fehlt.
        let started = sim.state().flip.is_some() && !turning;
        turning = sim.state().flip.is_some();
        presses += u32::from(started);
        input.flip = !started && presses < turns && sim.progress().0 > lip - 1.0;
        input.preload = turns > 1 && sim.progress().0 < lip - 0.4;
        sim.step(&input);
        let at = sim.progress().0;
        let state = sim.state();
        run.crash = state.crash;
        // Erst zählen, wenn auch das Hinterrad über die Kante ist.
        if first_contact.is_none() && state.grounded && at > lip + REAR_CLEAR {
            first_contact = Some(at);
            run.distance = at - lip;
            // Ohne Flug ist das Bike über die Kante gerollt.
            run.impact = if state.last_air_time > 0.0 {
                state.last_landing_speed
            } else {
                0.0
            };
        }
        // Zu kurze Sprünge enden erst in der Lücke, deshalb weiter bis hinter die Landung.
        if run.crash.is_some() || (first_contact.is_some() && at > until) {
            break;
        }
    }
    run
}
