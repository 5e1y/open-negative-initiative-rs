//! The gestures on the disk counted: one runs at a time, and a close waits for those in flight while their disk answers,
//! naming them where it does not.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Held while a gesture's writes or moves run, so they run one at a time.
pub(super) static RUNNING: Mutex<()> = Mutex::new(());

/// The disk's turn, held: a gesture asked meanwhile runs once it is let go, what a check holds to see what waits behind.
pub fn disk_turn() -> MutexGuard<'static, ()> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A gesture handed to a thread and not yet ended: what a close names should its disk stop answering.
struct Flying {
    id: u64,
    title: String,
    photos: Vec<String>,
}

/// The gestures in flight, counted from their hand-off to their landing laid so a close asked meanwhile waits for them,
/// and the disks' answers last heard with when they moved.
struct Flights {
    flying: Vec<Flying>,
    next: u64,
    heard: Option<(u64, Instant)>,
}

static FLIGHTS: Mutex<Flights> = Mutex::new(Flights { flying: Vec::new(), next: 0, heard: None });

fn flights() -> MutexGuard<'static, Flights> {
    FLIGHTS.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Every answer the disks gave in this run: each sidecar write ended and each rename tried, a carry's included.
fn answers() -> u64 {
    oni_settings::sidecar::pending::beat() + oni_settings::atomic::answered()
}

impl Flights {
    /// A gesture handed, begun or ended: its disk is heard from now.
    fn heard_now(&mut self) {
        self.heard = Some((answers(), Instant::now()));
    }

    /// Whether a gesture flies and no disk has answered for `silent`.
    fn silent(&mut self, silent: Duration) -> bool {
        let now = answers();
        match self.heard {
            _ if self.flying.is_empty() => false,
            Some((last, at)) if last == now => at.elapsed() >= silent,
            _ => {
                self.heard = Some((now, Instant::now()));
                false
            }
        }
    }
}

/// Whether a gesture flies on a disk that answered within `silent`: a close waits for it.
pub(in crate::app) fn disk_answering(silent: Duration) -> bool {
    let mut f = flights();
    !f.flying.is_empty() && !f.silent(silent)
}

/// The gestures in flight on a disk silent for `silent`, each its title and the photos it acts on; none while it answers.
pub(in crate::app) fn silent_flights(silent: Duration) -> Vec<(String, Vec<String>)> {
    let mut f = flights();
    if !f.silent(silent) {
        return Vec::new();
    }
    f.flying.iter().map(|g| (g.title.clone(), g.photos.clone())).collect()
}

/// One gesture counted in flight until dropped, its landing laid or its spawn failed.
pub(in crate::app) struct Flight(u64);

impl Flight {
    /// `title` handed to a thread, acting on `photos`.
    pub(in crate::app) fn new(title: &str, photos: Vec<String>) -> Flight {
        let mut f = flights();
        let id = f.next;
        f.next += 1;
        f.flying.push(Flying { id, title: title.to_owned(), photos });
        f.heard_now();
        Flight(id)
    }

    /// The gesture has the disk's turn: its disk's silence counts from now.
    pub(super) fn began(&self) {
        flights().heard_now();
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        let mut f = flights();
        f.flying.retain(|g| g.id != self.0);
        f.heard_now();
    }
}
