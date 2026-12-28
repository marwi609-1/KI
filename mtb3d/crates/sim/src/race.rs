//! Uhr für das Zeitfahren: Countdown, laufende Zeit und Zwischenzeiten, gezählt in Takten.

use crate::TICK_HZ;

/// Dauer des Countdowns in Takten: drei Schläge zu je 0,8 s.
const COUNTDOWN: u32 = 3 * COUNTDOWN_BEAT;
const COUNTDOWN_BEAT: u32 = TICK_HZ * 4 / 5;

/// Eine Fahrt auf Zeit, vom Countdown bis zum Ziel.
#[derive(Clone, Debug, PartialEq)]
pub struct Race {
    /// Takte bis zum Start.
    wait: u32,
    /// Takte seit dem Start, bleibt im Ziel stehen.
    ticks: u32,
    /// Zeit am Ende jedes geschafften Trailteils in Sekunden. Die letzte ist die Zielzeit.
    splits: Vec<f32>,
    finished: bool,
}

impl Race {
    pub(crate) fn new() -> Self {
        Self {
            wait: COUNTDOWN,
            ticks: 0,
            splits: Vec::new(),
            finished: false,
        }
    }

    /// Zählt einen Takt weiter. `false`: Das Bike muss noch stehen bleiben.
    pub(crate) fn tick(&mut self) -> bool {
        if self.wait > 0 {
            self.wait -= 1;
            return false;
        }
        if !self.finished {
            self.ticks += 1;
        }
        true
    }

    pub(crate) fn split(&mut self) {
        self.splits.push(self.time());
    }

    pub(crate) fn finish(&mut self) {
        self.split();
        self.finished = true;
    }

    /// Zahl des Countdowns: 3, 2, 1. `None`: Die Fahrt läuft.
    pub fn countdown(&self) -> Option<u32> {
        (self.wait > 0).then(|| self.wait.div_ceil(COUNTDOWN_BEAT))
    }

    /// Fahrzeit in Sekunden.
    pub fn time(&self) -> f32 {
        self.ticks as f32 / TICK_HZ as f32
    }

    /// Zeit am Ende jedes geschafften Trailteils in Sekunden.
    pub fn splits(&self) -> &[f32] {
        &self.splits
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }
}
