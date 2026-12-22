//! The pace the engine keeps under a hand: the definition its renders hold so each lands within a frame of the screen,
//! and the times of what the person waits on, which the app shows and shares.

use crate::Core;
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The definition a hand's renders hold: every pixel the screen shows, half of them only on a GPU that proves too slow to
/// follow the hand, so the photo stays the one being judged.
#[derive(Default)]
pub(crate) struct Definition {
    halved: bool,
    /// The renders in a row that said the other definition fits better.
    run: u32,
}

/// A render of every pixel past this leaves the hand under 60 images a second.
const LATE: Duration = Duration::from_millis(15);
/// The late ones in a row that halve it: the first after a change makes every stage anew.
const LATE_RUN: u32 = 4;
/// Half the pixels under this would all land in time.
const EARLY: Duration = Duration::from_millis(6);
/// The early ones in a row that bring every pixel back, so it never swings under one gesture.
const EARLY_RUN: u32 = 20;

impl Definition {
    /// The share of its pixels the next hand's render holds.
    pub fn share(&self) -> f64 {
        if self.halved { 0.5 } else { 1.0 }
    }

    /// A hand's render ran in `took` on the GPU, the screen's own wait left out.
    pub fn ran(&mut self, took: Duration) {
        let (other, enough) = if self.halved { (took < EARLY, EARLY_RUN) } else { (took > LATE, LATE_RUN) };
        self.run = if other { self.run + 1 } else { 0 };
        if self.run >= enough {
            (self.halved, self.run) = (!self.halved, 0);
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
    /// A photo of the roll decoded ahead of its opening.
    Ahead,
    /// A photo's file read whole from where the roll lies, a memory card most often, before its decode.
    File,
}

const WAITS: [Wait; 5] = [Wait::Open, Wait::Edit, Wait::Tile, Wait::Ahead, Wait::File];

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
    fn only_renders_too_slow_for_the_hand_halve_its_definition_and_never_past_half() {
        let mut d = Definition::default();
        let (late, fine, early) = (Duration::from_millis(30), Duration::from_millis(12), Duration::from_millis(3));
        (0..500).for_each(|i| d.ran(if i % LATE_RUN == 0 { fine } else { late }));
        assert_eq!(d.share(), 1.0, "a few late renders, stages made anew, change nothing");
        (0..500).for_each(|_| d.ran(fine));
        assert_eq!(d.share(), 1.0, "a render over a 120 Hz frame still holds every pixel");
        (0..500).for_each(|_| d.ran(late));
        assert_eq!(d.share(), 0.5, "twin: late ones in a row halve it, once");
        (0..500).for_each(|_| d.ran(fine));
        assert_eq!(d.share(), 0.5, "all of them would land late");
        (0..EARLY_RUN).for_each(|_| d.ran(early));
        assert_eq!(d.share(), 1.0);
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
