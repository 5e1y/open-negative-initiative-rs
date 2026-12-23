//! At most `DECODES` decodes at once across the app, one always left to the hand: each holds 0.4 to 0.7 GB
//! of pixels at 24 MP, so an 8 GB Mac never holds a thumbnail pass and an open's decodes together.

use oni_decode::{Abandon, DecodeError};
use std::cell::Cell;
use std::path::PathBuf;
use std::sync::{Condvar, Mutex};

/// Decodes running at once across the app, background work taking at most one less.
pub(crate) const DECODES: usize = 2;

/// Whose decode a thread asks: the hand's goes first, then the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Hand,
    Background,
}

thread_local! {
    static KIND: Cell<Kind> = const { Cell::new(Kind::Hand) };
    static WANTED: std::cell::RefCell<Option<Box<dyn Fn() -> bool>>> = const { std::cell::RefCell::new(None) };
}

/// Marks the calling thread's decodes as background work: thumbnails, measuring copies, neighbours,
/// dust patches, which yield to any decode the hand waits on.
pub fn in_background() {
    KIND.with(|k| k.set(Kind::Background));
}

/// The calling thread's decodes are wanted while `wanted` holds: one superseded while it waited for
/// its place decodes nothing, and leaves the place to the work that superseded it.
pub fn only_while(wanted: impl Fn() -> bool + 'static) {
    WANTED.with(|w| *w.borrow_mut() = Some(Box::new(wanted)));
}

fn wanted() -> bool {
    WANTED.with(|w| w.borrow().as_ref().is_none_or(|f| f()))
}

/// The decode a place is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Wanted {
    pub path: PathBuf,
    /// Its result is kept on disk, where any other reading of the photo finds it.
    pub kept: bool,
    /// It lies on disk already: a read, no decode.
    pub read_back: bool,
}

struct Places {
    running: usize,
    /// The hand's decodes waiting for a place.
    hands: usize,
    /// The background decodes running, and the flag that calls each off.
    behind: Vec<(Wanted, Abandon)>,
}

pub(crate) struct Slots {
    state: Mutex<Places>,
    turn: Condvar,
}

static SLOTS: Slots = Slots::new();

/// A background decode running, watched by its flag until dropped.
struct Behind<'a>(&'a Slots, Abandon);

impl Drop for Behind<'_> {
    fn drop(&mut self) {
        oni_decode::watched_by(None);
        self.0.places().behind.retain(|(_, flag)| !flag.same(&self.1));
    }
}

/// A place among the decodes running, given back when dropped.
pub struct Slot<'a>(&'a Slots);

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        self.0.places().running -= 1;
        self.0.turn.notify_all();
    }
}

/// `decode` run in a place of its own, for the calling thread's kind of work; none when that work was superseded while it
/// waited. A background decode gives way to the hand's, whose cores it would share, and starts again once that one is done.
pub(crate) fn placed<T>(wanted: &Wanted, decode: impl Fn() -> Result<T, DecodeError>) -> Option<Result<T, DecodeError>> {
    SLOTS.placed(wanted, slot, decode)
}

/// A place among the app's decodes, for the calling thread's kind of work; none when the thread's
/// work was superseded while it waited (`only_while`).
pub fn slot() -> Option<Slot<'static>> {
    let (kind, asked) = (KIND.with(Cell::get), std::time::Instant::now());
    let slot = SLOTS.take_wanted(kind);
    let waited = asked.elapsed();
    if waited > std::time::Duration::from_millis(5) {
        let kind = match kind {
            Kind::Hand => "the hand's",
            Kind::Background => "a background",
        };
        let thread = std::thread::current().name().unwrap_or("unnamed").to_owned();
        crate::timing::line(&format!("{kind} decode waited {:.0} ms for its place, on {thread}", waited.as_secs_f64() * 1000.0));
    }
    slot
}

impl Default for Slots {
    fn default() -> Self {
        Self::new()
    }
}

impl Slots {
    pub const fn new() -> Slots {
        Slots { state: Mutex::new(Places { running: 0, hands: 0, behind: Vec::new() }), turn: Condvar::new() }
    }

    fn places(&self) -> std::sync::MutexGuard<'_, Places> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `placed` among these places, each taken by `slot`.
    fn placed<'a, T>(&'a self, wanted: &Wanted, slot: impl Fn() -> Option<Slot<'a>>, decode: impl Fn() -> Result<T, DecodeError>) -> Option<Result<T, DecodeError>> {
        // A decode another flag watches answers to that one alone.
        if KIND.with(Cell::get) == Kind::Hand || oni_decode::watching().is_some() {
            let _slot = slot()?;
            if !wanted.read_back {
                self.clear_way(wanted);
            }
            return Some(decode());
        }
        loop {
            let slot = slot()?;
            let behind = self.behind(wanted);
            let made = decode();
            drop((behind, slot));
            if !matches!(&made, Err(e) if e.is_abandoned()) {
                return Some(made);
            }
        }
    }

    /// The calling thread's decode of `wanted` running behind the hand, which may call it off.
    fn behind(&self, wanted: &Wanted) -> Behind<'_> {
        let flag = Abandon::default();
        self.places().behind.push((wanted.clone(), flag.clone()));
        oni_decode::watched_by(Some(flag.clone()));
        Behind(self, flag)
    }

    /// The background decodes called off for the hand's `wanted`, but the one it can read back.
    fn clear_way(&self, wanted: &Wanted) {
        let serves = |w: &Wanted| w.path == wanted.path && w.kept;
        self.places().behind.iter().filter(|(w, _)| !serves(w)).for_each(|(_, flag)| flag.abandon());
    }

    /// Waits for a place: the hand's while one is free; background work while one more stays beside every
    /// decode and no hand waits.
    pub fn take(&self, kind: Kind) -> Slot<'_> {
        let mut p = self.places();
        match kind {
            Kind::Hand => {
                p.hands += 1;
                while p.running >= DECODES {
                    p = self.turn.wait(p).unwrap_or_else(|e| e.into_inner());
                }
                p.hands -= 1;
            }
            Kind::Background => {
                while p.running + 1 >= DECODES || p.hands > 0 {
                    p = self.turn.wait(p).unwrap_or_else(|e| e.into_inner());
                }
            }
        }
        p.running += 1;
        Slot(self)
    }

    /// `take`, then the place given back at once when the calling thread's work is no longer wanted.
    pub fn take_wanted(&self, kind: Kind) -> Option<Slot<'_>> {
        let slot = self.take(kind);
        wanted().then_some(slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;
    use std::sync::mpsc;
    use std::time::Duration;

    /// A decode of `kind` asked on a thread of its own: told when it takes its place, which it gives back when released.
    fn took(slots: &'static Slots, kind: Kind) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (tx, rx) = mpsc::channel();
        let (release, hold) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            let slot = slots.take(kind);
            tx.send(()).unwrap();
            let _ = hold.recv();
            drop(slot);
        });
        (rx, release)
    }

    #[test]
    fn background_decodes_leave_a_place_to_the_hand_and_yield_to_it() {
        static OWN: Slots = Slots::new();
        let took = |kind: Kind| took(&OWN, kind);
        let short = Duration::from_millis(200);
        let (first, free_first) = took(Kind::Background);
        assert!(first.recv_timeout(Duration::from_secs(5)).is_ok(), "one background decode runs");
        let (second, free_second) = took(Kind::Background);
        assert!(second.recv_timeout(short).is_err(), "a second background decode waits");
        let (hand, free_hand) = took(Kind::Hand);
        assert!(hand.recv_timeout(Duration::from_secs(5)).is_ok(), "the hand finds its place beside it");
        // Twin: a second hand waits, the places all taken.
        let (hand2, free_hand2) = took(Kind::Hand);
        assert!(hand2.recv_timeout(short).is_err(), "a third decode waits");
        free_first.send(()).unwrap();
        assert!(hand2.recv_timeout(Duration::from_secs(5)).is_ok(), "the hand waiting goes first");
        assert!(second.recv_timeout(short).is_err(), "the background still waits behind the hand");
        free_hand.send(()).unwrap();
        free_hand2.send(()).unwrap();
        assert!(second.recv_timeout(Duration::from_secs(5)).is_ok(), "then the background decode runs");
        free_second.send(()).unwrap();
    }

    /// The hand's decode calls off the one running behind it, which starts again once the hand's is done.
    #[test]
    fn a_decode_behind_gives_way_to_the_hand_s_and_starts_again() {
        static OWN: Slots = Slots::new();
        let wanted = |path: &str, kept, read_back| Wanted { path: path.into(), kept, read_back };
        // How many times a decode of "a" kept on disk starts while the hand decodes `hand` beside its first.
        let starts = |hand: Wanted| {
            let (began, heard) = mpsc::channel();
            let (ended, end) = mpsc::channel::<()>();
            let end = std::sync::Mutex::new(end);
            let behind = std::thread::spawn(move || {
                in_background();
                let runs = Cell::new(0);
                let decode = || {
                    runs.set(runs.get() + 1);
                    began.send(()).unwrap();
                    // LibRaw's own loop: it stops at the step after its flag is set, or runs to its end.
                    while end.lock().unwrap().recv_timeout(Duration::from_millis(5)).is_err() {
                        if oni_decode::watching().is_some_and(|flag| flag.abandoned()) {
                            return Err(DecodeError(-100_010));
                        }
                    }
                    Ok(runs.get())
                };
                OWN.placed(&wanted("a", true, false), || Some(OWN.take(Kind::Background)), decode)
            });
            heard.recv_timeout(Duration::from_secs(5)).expect("the background decode runs");
            OWN.placed(&hand, || Some(OWN.take(Kind::Hand)), || Ok(std::thread::sleep(Duration::from_millis(100))));
            let _ = heard.recv_timeout(Duration::from_millis(200));
            ended.send(()).unwrap();
            behind.join().unwrap().expect("never superseded").expect("decoded")
        };
        assert_eq!(starts(wanted("b", true, false)), 2);
        // Twins: the hand's decode reading this very one back, and one only read from the disk, call nothing off.
        assert_eq!(starts(wanted("a", false, false)), 1);
        assert_eq!(starts(wanted("b", true, true)), 1);
    }

    #[test]
    fn a_decode_superseded_while_it_waits_takes_no_place() {
        static OWN: Slots = Slots::new();
        let held = [OWN.take(Kind::Hand), OWN.take(Kind::Hand)];
        let waiting = |still: bool| {
            let (tx, rx) = mpsc::channel();
            let wanted = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
            let flag = wanted.clone();
            std::thread::spawn(move || {
                only_while(move || flag.load(Ordering::SeqCst));
                let slot = OWN.take_wanted(Kind::Hand);
                tx.send(slot.is_some()).unwrap();
            });
            std::thread::sleep(Duration::from_millis(50));
            wanted.store(still, Ordering::SeqCst);
            rx
        };
        let superseded = waiting(false);
        let [first, second] = held;
        drop(first);
        assert_eq!(superseded.recv_timeout(Duration::from_secs(5)), Ok(false), "superseded while it waited, it takes nothing");
        // Twin: one still wanted when its place frees takes it.
        let again = OWN.take(Kind::Hand);
        let wanted = waiting(true);
        drop(again);
        assert_eq!(wanted.recv_timeout(Duration::from_secs(5)), Ok(true));
        drop(second);
    }
}
