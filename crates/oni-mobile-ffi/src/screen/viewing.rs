//! The viewer's work in flight, which everything done behind the hand gives way to.

use super::*;

/// The viewer's work in flight: photos opening, and a frame of the screen asked or painting. An export waits on it at
/// each stage a frame reaches, so the photo the hand looks at renders first.
#[derive(Default)]
pub(crate) struct Viewing {
    busy: Mutex<Busy>,
    idle: Condvar,
}

#[derive(Default)]
struct Busy {
    opening: u32,
    /// A frame asked or painting.
    frame: bool,
    /// When the last frame was asked.
    asked: Option<Instant>,
    /// Whether an export is chosen, and whether one is written.
    exports: [bool; 2],
}

impl Busy {
    fn works(&self) -> bool {
        self.opening > 0 || self.frame
    }
}

/// How long after its last frame a hand counts at rest: longer than between two frames of a slow drag.
const REST: Duration = Duration::from_millis(300);

impl Viewing {
    /// A photo opening, its work counted until the guard drops.
    pub fn opening(&self) -> Opening<'_> {
        self.busy.lock().unwrap_or_else(PoisonError::into_inner).opening += 1;
        Opening(self)
    }

    /// A frame asked by `ask`, run under the lock.
    pub(super) fn moved(&self, ask: impl FnOnce()) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        ask();
        (busy.frame, busy.asked) = (true, Some(Instant::now()));
    }

    /// A frame painted: the viewer's work ends unless another frame is `waiting`, read under the lock `ask` takes.
    pub(super) fn painted(&self, waiting: impl FnOnce() -> bool) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        if !waiting() {
            busy.frame = false;
            self.idle.notify_all();
        }
    }

    /// Waits while the viewer works, `most` at the longest, so an export never starves.
    pub fn yielded(&self, most: Duration) {
        let busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = self.idle.wait_timeout_while(busy, most, |b| b.works());
    }

    /// Waits while a frame is asked or painting, `most` at the longest; a photo opening is no frame, so the grid laid over
    /// it fills at once.
    pub fn stilled(&self, most: Duration) {
        let busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = self.idle.wait_timeout_while(busy, most, |b| b.frame);
    }

    /// Waits until the hand has rested, however long it moves: what is made ready ahead never slows the frame under it.
    pub fn rested(&self) {
        let mut busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            let left = busy.asked.map_or(Duration::ZERO, |at| REST.saturating_sub(at.elapsed()));
            busy = match (busy.works(), left.is_zero()) {
                (true, _) => self.idle.wait(busy).unwrap_or_else(PoisonError::into_inner),
                (false, false) => self.idle.wait_timeout(busy, left).unwrap_or_else(PoisonError::into_inner).0,
                (false, true) => return,
            };
        }
    }
}

/// What makes an export hold the phone's memory: its screen open on a photo, or its files being written.
#[derive(Clone, Copy)]
pub(crate) enum Export {
    Chosen,
    Written,
}

impl Viewing {
    /// An export chosen or written, or no longer: nothing is read ahead beside a photo held whole.
    pub fn exports(&self, what: Export, now: bool) {
        self.busy.lock().unwrap_or_else(PoisonError::into_inner).exports[what as usize] = now;
        self.idle.notify_all();
    }

    /// `rested`, once no export is chosen or written.
    pub fn alone(&self) {
        loop {
            self.rested();
            let busy = self.busy.lock().unwrap_or_else(PoisonError::into_inner);
            if busy.exports == [false; 2] {
                return;
            }
            drop(self.idle.wait_while(busy, |b| b.exports != [false; 2]));
        }
    }
}

/// A photo opening, counted in the viewer's work while it lives.
pub(crate) struct Opening<'a>(&'a Viewing);

impl Drop for Opening<'_> {
    fn drop(&mut self) {
        let mut busy = self.0.busy.lock().unwrap_or_else(PoisonError::into_inner);
        busy.opening = busy.opening.saturating_sub(1);
        if !busy.works() {
            self.0.idle.notify_all();
        }
    }
}
