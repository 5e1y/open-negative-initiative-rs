//! The pace the engine keeps under a hand: the definition its renders hold so each lands within a frame of the screen,
//! and the times of what the person waits on, which the app shows and shares.

use crate::Core;
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The definition a hand's renders hold: brought down while they land late, up again once they land early, the sharp
/// render following the lift whatever it stood at.
pub(crate) struct Definition {
    /// The pixels a hand's render holds at most.
    pub pixels: f64,
    late: u32,
    early: u32,
}

/// A render landing past this misses a frame of a 120 Hz screen.
const LATE: Duration = Duration::from_millis(8);
/// A render landing under this would still land in time with twice its pixels.
const EARLY: Duration = Duration::from_millis(3);
/// The late renders in a row that bring the definition down: the first one after a change makes every stage anew.
const LATE_RUN: u32 = 2;
/// The early ones in a row that bring it up again, so it never swings under one gesture.
const EARLY_RUN: u32 = 60;
/// The least a hand's render holds, about a third of a phone's stage each way.
const LEAST: f64 = 3.0e5;

impl Definition {
    pub fn new() -> Definition {
        Definition { pixels: oni_engine::render::GESTURE_PIXELS, late: 0, early: 0 }
    }

    /// A hand's render of `held` pixels landed in `took`.
    pub fn landed(&mut self, held: f64, took: Duration) {
        self.late = if took > LATE { self.late + 1 } else { 0 };
        self.early = if took < EARLY { self.early + 1 } else { 0 };
        if self.late >= LATE_RUN {
            // From what the render held, not the ceiling: a stage smaller than it gains nothing until it is under.
            self.pixels = (held.min(self.pixels) / 2.0).max(LEAST);
            self.late = 0;
        } else if self.early >= EARLY_RUN {
            self.pixels = (self.pixels * 2.0).min(oni_engine::render::GESTURE_PIXELS);
            self.early = 0;
        }
    }
}

/// What the person waits on.
#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    /// A photo asked, to its first frame laid.
    Open,
    /// A control moved or a choice made, to its frame laid.
    Edit,
    /// A tile drawn, its photo's decode included.
    Tile,
    /// A photo of the roll read ahead of its opening.
    Ahead,
}

const WAITS: [Wait; 4] = [Wait::Open, Wait::Edit, Wait::Tile, Wait::Ahead];

/// A wait's last times, in milliseconds: how many, the middle one, and the one nineteen in twenty stay under.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Waited {
    pub wait: Wait,
    pub count: u32,
    pub median: f64,
    pub worst: f64,
}

/// The times kept of each wait, the oldest let go.
const KEPT: usize = 300;

#[derive(Default)]
pub(crate) struct Waits([Mutex<VecDeque<f64>>; WAITS.len()]);

impl Waits {
    pub fn took(&self, wait: Wait, time: Duration) {
        let mut kept = self.0[wait as usize].lock().unwrap_or_else(PoisonError::into_inner);
        if kept.len() == KEPT {
            kept.pop_front();
        }
        kept.push_back(time.as_secs_f64() * 1e3);
    }

    /// Each wait that happened, on its last times.
    pub fn read(&self) -> Vec<Waited> {
        let of = |wait: Wait| {
            let mut times: Vec<f64> = self.0[wait as usize].lock().unwrap_or_else(PoisonError::into_inner).iter().copied().collect();
            times.sort_by(f64::total_cmp);
            let at = |share: f64| times.get(((times.len() as f64 * share) as usize).min(times.len().saturating_sub(1))).copied();
            Some(Waited { wait, count: times.len() as u32, median: at(0.5)?, worst: at(0.95)? })
        };
        WAITS.into_iter().filter_map(of).collect()
    }
}

#[uniffi::export]
impl Core {
    /// How long the person waited lately, wait by wait, since the engine opened; none for what never happened.
    pub fn waited(&self) -> Vec<Waited> {
        self.screens.waits.read()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_renders_bring_the_definition_down_and_early_ones_up_again() {
        let mut d = Definition::new();
        let full = d.pixels;
        let (late, early, fine) = (Duration::from_millis(20), Duration::from_millis(1), Duration::from_millis(5));
        d.landed(1.6e6, late);
        assert_eq!(d.pixels, full, "one late render, a stage made anew, changes nothing");
        d.landed(1.6e6, late);
        assert_eq!(d.pixels, 0.8e6, "halved from what the render held");
        (0..200).for_each(|_| d.landed(0.8e6, fine));
        assert_eq!(d.pixels, 0.8e6, "twin: renders landing in time leave it");
        (0..20).for_each(|_| d.landed(d.pixels, late));
        assert_eq!(d.pixels, LEAST);
        (0..EARLY_RUN * 10).for_each(|_| d.landed(d.pixels, early));
        assert_eq!(d.pixels, full, "never past a gesture's own ceiling");
    }

    #[test]
    fn a_wait_reads_its_middle_and_its_long_end_on_the_last_times() {
        let waits = Waits::default();
        (0..500u64).for_each(|i| waits.took(Wait::Edit, Duration::from_millis(if i < 200 { 9000 } else { i % 100 })));
        let read = waits.read();
        assert_eq!(read.len(), 1, "a wait that never happened is not said");
        assert_eq!((read[0].wait, read[0].count, read[0].median, read[0].worst), (Wait::Edit, 300, 50.0, 95.0));
    }
}
