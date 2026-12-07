//! An opening asked of its photo's disk: its route, stamp and sidecar read by its volume's thread, then laid here; a newer
//! ask overtakes a read under way, so a silent disk holds no window and a run of arrows lands on the last photo asked.

use super::missing::Cause;
use super::*;
use crate::latest::Worker;
use oni_core::store::Read;
use oni_library::navigator::Computer;
use oni_settings::PipelineSettings;
use oni_settings::sidecar::pending::Watch;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// What runs once an opening has landed.
type Then = Box<dyn FnOnce(&Rc<Ctl>)>;

/// The opening asked and not landed yet.
struct Asked {
    ticket: u64,
    path: String,
    since: Instant,
    /// Asked from the gallery: a photo of a roll never prepared says why there, rather than taking the gallery to it.
    told: bool,
    thens: Vec<Then>,
}

/// What a photo's volume read for its opening, off the interface thread.
pub(super) struct Packet {
    ticket: u64,
    pub(super) path: String,
    pub(super) read: Read,
    /// Whether a roll's Prepare lets it open (`roll_card::editable_read`).
    pub(super) editable: bool,
    /// Why the canvas cannot show it, and the nearest folder that stands.
    pub(super) missing: Option<(Cause, String)>,
    /// What its balance is found on as it opens.
    pub(super) looked: crate::measuring::Looked,
}

/// A read asked of a volume's thread, and where its packet goes: none where the read panicked, which the log keeps.
struct Job {
    ticket: u64,
    path: String,
    posted: Watch,
    computer: Computer,
    remembered: Option<[f64; 3]>,
    answer: Box<dyn FnOnce(Option<Packet>) + Send>,
}

thread_local! {
    static ASKED: RefCell<Option<Asked>> = const { RefCell::new(None) };
    static TICKETS: Cell<u64> = const { Cell::new(0) };
    /// One reading thread a volume, the boot disk's under none: a silent disk holds its own openings alone.
    static READERS: RefCell<HashMap<Option<String>, Worker<Job>>> = RefCell::new(HashMap::new());
}

fn ticket() -> u64 {
    TICKETS.with(|t| t.replace(t.get() + 1) + 1)
}

/// Whether an opening is asked and not landed yet, which a check's pump waits out.
pub(in crate::app) fn opening_awaited() -> bool {
    ASKED.with_borrow(Option::is_some)
}

/// The settings an opening lays before its balance: the flat-field sliders last dialled where the frame has none of its
/// own, and the measuring window proposed to a frame never balanced; whether that window is armed.
pub(super) fn adjusted(s: &mut PipelineSettings, remembered: Option<[f64; 3]>) -> bool {
    s.flat_field = crate::flat_fields::with_remembered(&s.flat_field, remembered);
    oni_core::balance::opening_window(s)
}

/// `path` read for its opening, its file's route once: on its volume's thread, never the interface's.
fn read(ticket: u64, path: String, computer: &Computer, remembered: Option<[f64; 3]>, posted: Watch) -> Packet {
    let branch = oni_decode::route(Path::new(&path));
    let mosaic = branch == oni_decode::Branch::Mosaic;
    let read = Read::watched(&path, mosaic, posted);
    // An original out of sight reads its sidecar still: one standing beside it says whether its roll was prepared.
    let editable = match read.stamp {
        Some(_) => crate::app::organising::roll_card::editable_read(&read.loaded),
        None => crate::app::organising::roll_card::editable_read(&oni_settings::sidecar::read(Path::new(&path), mosaic)),
    };
    let mut settings = read.loaded.as_ref().map_or_else(|_| PipelineSettings::rest(ConversionMode::Negative, mosaic), |l| l.settings.clone());
    let missing = super::missing::looked(computer, &path, settings.rgb_passes.as_ref(), branch);
    adjusted(&mut settings, remembered);
    let looked = crate::measuring::Looked::of(&path, settings, read.loaded.as_ref().ok().and_then(|l| l.auto_balance.clone()));
    Packet { ticket, path, read, editable, missing, looked }
}

/// `job` handed to its volume's thread, replacing one of the same volume not yet read.
fn post(job: Job) {
    let volume = job.computer.volume_root(&job.path);
    READERS.with_borrow_mut(|readers| {
        let reader = readers.entry(volume).or_insert_with(|| {
            Worker::spawn("opening reads", |job: Job| {
                let Job { ticket, path, posted, computer, remembered, answer } = job;
                // A read that panics leaves its volume's thread reading the openings after it.
                answer(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(ticket, path, &computer, remembered, posted))).ok());
            })
        });
        reader.ask(job);
    });
}

impl Ctl {
    /// Opens a photo: its reads asked of its disk's own thread and laid as they land, so no disk holds the window;
    /// whether it was asked, which a gesture's rewrite under way refuses.
    pub(in crate::app) fn open_photo(self: &Rc<Self>, path: &str) -> bool {
        self.ask_opening(path, false, Box::new(|_| {}))
    }

    /// `open_photo`, `then` run once the photo has opened: never where a later opening overtakes it or it is refused.
    pub(in crate::app) fn open_photo_then(self: &Rc<Self>, path: &str, then: impl FnOnce(&Rc<Ctl>) + 'static) -> bool {
        self.ask_opening(path, false, Box::new(then))
    }

    /// `open_photo_then` from the gallery: a photo of a roll never prepared opens nothing and a notice says why.
    pub(in crate::app) fn open_photo_told(self: &Rc<Self>, path: &str, then: impl FnOnce(&Rc<Ctl>) + 'static) -> bool {
        self.ask_opening(path, true, Box::new(then))
    }

    fn ask_opening(self: &Rc<Self>, path: &str, told: bool, then: Then) -> bool {
        let began = Instant::now();
        let _flow = oni_settings::waits::flow("open");
        // A photo opened before a gesture's rewrite reached it would show and keep it unrewritten.
        if self.state.borrow().store.deferring() {
            self.busy_said_alone();
            return false;
        }
        // The same photo asked again keeps what waited on it; another drops it, the hand having moved on.
        let mut thens = ASKED.take().filter(|a| a.path == path).map(|a| a.thens).unwrap_or_default();
        thens.push(then);
        let ticket = ticket();
        ASKED.set(Some(Asked { ticket, path: path.to_string(), since: Instant::now(), told, thens }));
        self.worker.opening(path);
        self.post_read(ticket, path);
        self.state.borrow_mut().notches.record_opening(began.elapsed(), true);
        true
    }

    fn post_read(&self, ticket: u64, path: &str) {
        let (computer, remembered) = (self.state.borrow().nav.computer.clone(), self.remembered_flat_field());
        let answer = Box::new(move |packet: Option<Packet>| {
            with_shell(move |c| match packet {
                Some(packet) => c.opening_read(packet),
                None => c.opening_lost(ticket),
            });
        });
        // Watched from the ask, so a write posted for the photo before its read lands is laid on it.
        let posted = oni_settings::sidecar::pending::watch(Path::new(path));
        post(Job { ticket, path: path.to_string(), posted, computer, remembered, answer });
    }

    /// An opening whose read panicked called off, the photo left shown.
    fn opening_lost(&self, ticket: u64) {
        if ASKED.with_borrow(|a| a.as_ref().map(|a| a.ticket)) == Some(ticket) {
            ASKED.take();
        }
    }

    /// An opening's reads landed: laid where they answer the opening last asked, what waited on it run once the photo is
    /// open; a read an ask has since overtaken lays nothing.
    fn opening_read(self: &Rc<Self>, packet: Packet) {
        let began = Instant::now();
        if ASKED.with_borrow(|a| a.as_ref().map(|a| a.ticket)) != Some(packet.ticket) {
            return;
        }
        let _flow = oni_settings::waits::flow("open");
        // A gesture's rewrite begun since the ask holds the opening until it lands, the photo read again where it lies.
        if self.state.borrow().store.deferring() {
            let ticket = packet.ticket;
            return self.after_disk_on(vec![packet.path], move |c, at| c.opening_again(ticket, &at));
        }
        let Some(asked) = ASKED.take() else { return };
        let opened = self.land_opening(packet, asked.told, asked.since);
        self.state.borrow_mut().notches.record_opening(began.elapsed(), false);
        if opened {
            asked.thens.into_iter().for_each(|then| then(self));
        }
    }

    /// The opening asked under `asked`, if still asked, read again at `at`, where a move carried its photo, under a ticket
    /// of its own.
    fn opening_again(self: &Rc<Self>, asked: u64, at: &[String]) {
        let Some(path) = at.first() else { return };
        let again = ASKED.with_borrow_mut(|a| {
            let a = a.as_mut().filter(|a| a.ticket == asked)?;
            (a.path, a.ticket) = (path.clone(), ticket());
            Some(a.ticket)
        });
        if let Some(ticket) = again {
            self.post_read(ticket, path);
        }
    }

    /// A move landed: the opening asked follows its photo, read again where it now lies; whether one is asked, which then
    /// leaves the photo open as it is.
    pub(in crate::app) fn opening_moved(self: &Rc<Self>, moved: &dyn Fn(&str) -> Option<String>) -> bool {
        let to = ASKED.with_borrow(|a| a.as_ref().map(|a| (a.ticket, moved(&a.path))));
        if let Some((asked, Some(to))) = &to {
            self.opening_again(*asked, std::slice::from_ref(to));
        }
        to.is_some()
    }

    /// Whether the editor already goes to `path`: asked, or open, an opening of another asked since called off, as the
    /// hand came back to it.
    pub(in crate::app) fn aims_at(&self, path: &str) -> bool {
        if ASKED.with_borrow(|a| a.as_ref().is_some_and(|a| a.path == path)) {
            return true;
        }
        let open = self.state.borrow().open_path() == Some(path);
        if open {
            ASKED.take();
        }
        open
    }

    /// `then` once the opening asked has landed, at once where none is asked.
    pub(in crate::app) fn after_opening(self: &Rc<Self>, then: impl FnOnce(&Rc<Ctl>) + 'static) {
        let mut then = Some(Box::new(then) as Then);
        ASKED.with_borrow_mut(|a| {
            if let Some(a) = a.as_mut() {
                a.thens.extend(then.take());
            }
        });
        if let Some(then) = then {
            then(self);
        }
    }
}

impl State {
    /// The photo the editor goes to, which the arrows walk from: the one asked and not landed yet, else the one open.
    pub(in crate::app) fn aimed_path(&self) -> Option<String> {
        ASKED.with_borrow(|a| a.as_ref().map(|a| a.path.clone())).or_else(|| self.open_path().map(str::to_string))
    }

    /// The opening asked, by its photo, and since when: its load bar's.
    pub(in crate::app) fn asked_opening(&self) -> Option<(String, Instant)> {
        ASKED.with_borrow(|a| a.as_ref().map(|a| (a.path.clone(), a.since)))
    }
}

#[cfg(test)]
mod tests;
