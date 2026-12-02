//! The welcome's screens: which gift each shows, the scroll's places, the gifts kept opened, and the state the clock
//! moves through them, one screen a gift, the message last.

use super::super::reels::Reel;
use super::super::{EDITION, KIT_GIFT};
use crate::stage::direction::{self, Cue};
use crate::stage::glide;
use slint::Timer;
use std::time::Instant;

/// How long one screen takes to give way to the next, in seconds.
const TRAVEL: f32 = 0.7;
/// The message's announcement holds alone this many seconds, then turns to what it says in `TURN`.
const ANNOUNCED: f32 = 2.2;
const TURN: f32 = 0.8;
/// The message's screen, after the four gifts'.
pub(super) const MESSAGE: i32 = 5;

/// What Continue did.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::app) enum On {
    Skipped,
    Opened,
    Moved,
    Left,
}

/// The gift a screen shows, none on the message's.
pub(super) fn gift_of(page: i32) -> Option<usize> {
    (1..=4).contains(&page).then(|| page as usize - 1)
}

/// The screen `by` from `page`, the Collection's passed over without its gift.
fn step(page: i32, by: i32) -> i32 {
    let next = (page + by).clamp(1, MESSAGE);
    if next == 2 && !KIT_GIFT { (next + by).clamp(1, MESSAGE) } else { next }
}

/// A screen's place in the list of screens, one under the other, the Collection's taking none without its gift.
pub(super) fn slot(page: i32) -> f32 {
    (if !KIT_GIFT && page > 2 { page - 2 } else { page - 1 }) as f32
}

/// The gifts opened, as kept for this edition: one bit a gift.
pub fn progress(kept: Option<&str>) -> u8 {
    kept.and_then(|k| k.strip_prefix(EDITION)?.strip_prefix(':')?.parse::<u8>().ok()).unwrap_or(0) & 0b1111
}

/// The welcome while it shows: its clock, its screens, its films.
pub(in crate::app) struct Playing {
    /// The gifts' takes, each decoded as it plays off this thread, and the gift whose take the sheet holds a frame of.
    pub(super) takes: Vec<Reel>,
    pub(super) filmed: Option<usize>,
    pub(super) began: Instant,
    /// A check's clock, in seconds, in place of the time since the welcome opened.
    pub(super) held: Option<f32>,
    /// The screen shown, the one it came from, when it left it and where the list of screens stood then.
    pub(super) page: i32,
    pub(super) from: i32,
    pub(super) moved: f32,
    pub(super) origin: f32,
    /// When each gift was opened, on the welcome's clock; one opened on an earlier launch long before.
    pub(super) opened: [Option<f32>; 4],
    /// The sheet's size, in the window's points.
    pub(super) size: (f32, f32),
    /// Where the film stands across the sheet, as a share of its width: the wrapped gift stands there.
    pub(super) middle: f32,
    /// When the message was asked past its announcement, on the welcome's clock; how far it had turned when the
    /// screens last left it, kept on it as it glides away.
    pub(super) told: Option<f32>,
    pub(super) left_turn: f32,
    /// Whether the Wrapped over the welcome was opened from the mystery gift's key.
    pub(super) wrapped: bool,
    /// Whether the overture, 1.6 turning into 2.0, still plays over the first screen.
    pub(super) overture: bool,
    /// The screens' demos, each decoded as it plays off this thread.
    pub(super) reels: Vec<Reel>,
    /// Kept so its frames keep coming; dropped with the welcome.
    pub(super) _timer: Timer,
}

impl Playing {
    pub(super) fn now(&self) -> f32 {
        self.held.unwrap_or_else(|| self.began.elapsed().as_secs_f32())
    }

    pub(super) fn bits(&self) -> u8 {
        self.opened.iter().enumerate().fold(0, |bits, (i, o)| bits | (u8::from(o.is_some()) << i))
    }

    /// Opens the screen's gift if it is still wrapped, at once, as it comes too; whether it did.
    pub(super) fn open(&mut self, now: f32, still: bool) -> bool {
        let Some(i) = gift_of(self.page).filter(|i| self.opened[*i].is_none()) else { return false };
        // With nothing moving it lies open at once.
        self.opened[i] = Some(if still { now - 1000.0 } else { now });
        true
    }

    /// Continue on the screen shown, at once whatever still moves, so presses in a row run out of the welcome: the
    /// gift opened, else the next screen; on the message, its announcement turned, else the welcome left.
    pub(super) fn on(&mut self, now: f32, still: bool) -> On {
        if std::mem::take(&mut self.overture) {
            return On::Skipped;
        }
        if self.open(now, still) {
            return On::Opened;
        }
        if self.page != MESSAGE {
            self.go(1, now, still);
            return On::Moved;
        }
        if !self.said(now, still) {
            self.told = Some(now);
            return On::Moved;
        }
        On::Left
    }

    /// Whether the message is asked past its announcement or has turned by itself: Continue then leaves the welcome.
    pub(super) fn said(&self, now: f32, still: bool) -> bool {
        self.page == MESSAGE && (self.told.is_some() || self.turned(now, still) >= 1.0)
    }

    /// Whether the screen shown has come and stands still: a flick of the wheel moves one screen, and the message's
    /// keys act only on what it says once it stands. It takes its travel with nothing moving too.
    pub(super) fn come(&self, now: f32, still: bool) -> bool {
        let turn = self.turned(now, still);
        let turning = self.page == MESSAGE && turn > 0.0 && turn < 1.0;
        now - self.moved >= TRAVEL && !turning
    }

    /// Whether the message says what it has to say, standing still: its keys act only then.
    pub(super) fn told_all(&self, now: f32, still: bool) -> bool {
        self.page == MESSAGE && self.come(now, still) && self.turned(now, still) >= 1.0
    }

    /// Goes `by` screens, at once, the screens setting off from where they stand: on only past an opened gift.
    pub(super) fn go(&mut self, by: i32, now: f32, still: bool) {
        if by > 0 && !gift_of(self.page).is_some_and(|i| self.opened[i].is_some()) {
            return;
        }
        let next = step(self.page, by.signum());
        if next != self.page {
            let origin = self.scroll(now, still);
            self.left_turn = self.turned(now, still);
            (self.from, self.page, self.moved, self.origin, self.told) = (self.page, next, now, origin, None);
        }
    }

    /// Where the list of screens stands, in screens: gliding from where it stood to the screen shown.
    pub(super) fn scroll(&self, now: f32, still: bool) -> f32 {
        self.origin + (slot(self.page) - self.origin) * self.travelled(now, still)
    }

    /// The screen whose gift the stage shows: the one shown, or while the screens glide the one they leave if its gift
    /// is still wrapped and the one shown has none to show.
    pub(super) fn staged(&self, now: f32) -> i32 {
        let showing = |page: i32| gift_of(page).is_some_and(|i| direction::kept(i, self.opened[i].map(|o| now - o)) > 0.0);
        if !showing(self.page) && showing(self.from) { self.from } else { self.page }
    }

    /// How far the message has turned from its announcement to what it says: by itself once the announcement has
    /// held, at once when asked; as it was on the message the screens leave; 0 on any other screen.
    pub(super) fn turned(&self, now: f32, still: bool) -> f32 {
        if self.page != MESSAGE {
            return if self.from == MESSAGE { self.left_turn } else { 0.0 };
        }
        if still {
            return 1.0;
        }
        let by_itself = glide(((now - self.moved - TRAVEL - ANNOUNCED) / TURN).clamp(0.0, 1.0));
        by_itself.max(self.told.map_or(0.0, |t| glide(((now - t) / TURN).clamp(0.0, 1.0))))
    }

    /// How far the screens have travelled from the last to this one, 0 to 1.
    pub(super) fn travelled(&self, now: f32, still: bool) -> f32 {
        if still { 1.0 } else { glide(((now - self.moved) / TRAVEL).clamp(0.0, 1.0)) }
    }

    /// How far into its take gift `i` is while it runs, from its opening until it has faded, whichever screen shows.
    pub(super) fn running(&self, i: usize, now: f32) -> Option<f32> {
        self.opened[i].map(|opened| now - opened).filter(|since| *since < direction::take(i))
    }

    pub(super) fn cue(&self, now: f32) -> Cue {
        let (page, shown) = (self.staged(now), 1.0);
        let gift = gift_of(page);
        let since = gift.and_then(|i| self.opened[i]).map(|o| now - o);
        let aspect = self.size.0 / self.size.1.max(1.0);
        // A wrapped gift stands as its take's first frame, a take's clock being its own.
        Cue { gift, since, clock: since.unwrap_or(0.0), aspect, shown, middle: self.middle }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing() -> Playing {
        let (takes, reels, began) = (Vec::new(), Vec::new(), Instant::now());
        let (page, from, moved, origin, opened) = (1, 1, 0.0, 0.0, [None; 4]);
        let (size, middle, told, left_turn) = ((1440.0, 900.0), 0.5, None, 0.0);
        Playing { takes, filmed: None, began, held: None, page, from, moved, origin, opened, size, middle, told, left_turn, wrapped: false, overture: false, reels, _timer: Timer::default() }
    }

    #[test]
    fn a_take_runs_from_its_gifts_opening_until_it_has_faded_whichever_screen_shows() {
        let (mut play, take) = (playing(), direction::take(0));
        assert_eq!(play.running(0, 5.0), None, "wrapped, no take runs");
        assert!(play.open(5.0, false));
        assert_eq!(play.running(0, 5.0), Some(0.0));
        assert!(play.running(0, 5.0 + take - 0.01).is_some(), "through its fade, to its last frame");
        assert_eq!(play.running(0, 5.0 + take), None, "run, the stage left to the sheet's black");
        // Behind the next screen it runs on, so a screen come back to finds its take where it would be.
        play.go(1, 5.5, false);
        assert!(play.page != 1 && play.running(0, 5.6).is_some_and(|since| (since - 0.6).abs() < 1e-4));
        // Twin: with nothing moving a gift lies open at once, and no take runs.
        let mut still = playing();
        assert!(still.open(5.0, true) && still.running(0, 5.0).is_none());
    }
}
