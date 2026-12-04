//! A gesture's sidecar writes or file moves run off this thread, one at a time, the window answering
//! meanwhile; another such gesture waits for it, and a quit waits for it too.

use super::*;
use oni_library::roll_folder::{self, Walked};
use std::sync::{Condvar, Mutex, PoisonError};

/// Held while a gesture's writes or moves run, so they run one at a time.
static RUNNING: Mutex<()> = Mutex::new(());

/// The gestures handed to a thread and not yet run, counted before the thread starts, so a quit
/// landing first still waits for them.
static IN_FLIGHT: Mutex<usize> = Mutex::new(0);
static LANDED: Condvar = Condvar::new();

/// The disk's turn, held: a gesture asked meanwhile runs once it is let go, what a check holds to see what waits behind.
pub fn disk_turn() -> std::sync::MutexGuard<'static, ()> {
    RUNNING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether this thread's window waits on a disk gesture, a roll's writes or frames to edit together being read: what
/// a check's pump waits out.
pub fn landing_awaited_here() -> bool {
    crate::app::SHELL.with(|s| s.borrow().upgrade()).is_some_and(|c| c.disk_held() || c.state.borrow().store.together_reading())
}

/// Returns once no gesture's writes or moves run nor wait to, so a quit never cuts a frame's move halfway.
pub(in crate::app) fn wait_for_disk() {
    let _wait = oni_settings::waits::wait("wait_for_disk");
    let mut flying = IN_FLIGHT.lock().unwrap_or_else(PoisonError::into_inner);
    while *flying > 0 {
        flying = LANDED.wait(flying).unwrap_or_else(PoisonError::into_inner);
    }
}

/// A gesture's landing, handed back by its thread before that thread counts itself done, so a quit's wait finds it.
type Due = Box<dyn FnOnce(&Rc<Ctl>) + Send>;
static DUE: Mutex<Vec<Due>> = Mutex::new(Vec::new());

/// Every gesture's landing handed back and not laid yet, laid here in the order they came; whether there was one.
pub(in crate::app) fn lay_due(c: &Rc<Ctl>) -> bool {
    let due = std::mem::take(&mut *DUE.lock().unwrap_or_else(PoisonError::into_inner));
    let any = !due.is_empty();
    due.into_iter().for_each(|landing| landing(c));
    any
}

/// One gesture counted in flight until dropped, its thread's run done or its spawn failed.
struct Flight;

impl Flight {
    fn new() -> Flight {
        *IN_FLIGHT.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        Flight
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        *IN_FLIGHT.lock().unwrap_or_else(PoisonError::into_inner) -= 1;
        LANDED.notify_all();
    }
}

impl Ctl {
    /// A gesture refused, and said so, while another's writes or moves run.
    pub(in crate::app) fn busy_said(&self, title: &str) -> bool {
        // The edit under way is recorded first, a hand still down keeping its hold: the roll's writes it leaves hold
        // this gesture back too.
        self.state.borrow_mut().store.settle_under_way();
        let Some(running) = self.disk_gesture() else { return false };
        self.told(title, &tr!("“{gesture}” is still under way: try again once it is done.", gesture = running));
        true
    }

    /// `busy_said` under the running gesture's own name, for a hand that has none of its own.
    pub(in crate::app) fn busy_said_alone(&self) -> bool {
        let running = self.disk_gesture();
        running.is_some_and(|running| self.busy_said(&running))
    }

    /// The disk gesture running, or the roll's writes an edit left waiting for their turn: the one gate every gesture
    /// on the disk and every Prepare landing reads.
    pub(in crate::app) fn disk_held(&self) -> bool {
        self.disk_gesture().is_some()
    }

    /// `disk_held` for a landing: the edit under way recorded first, a hand still down keeping its hold, as the roll's
    /// writes it leaves hold the landing back too.
    pub(in crate::app) fn landing_held(&self) -> bool {
        self.state.borrow_mut().store.settle_under_way();
        self.disk_held()
    }

    fn disk_gesture(&self) -> Option<String> {
        let s = self.state.borrow();
        s.org.disk_busy.clone().or_else(|| s.store.deferring().then(|| tr("Writing…").to_string()))
    }

    /// `then` once no disk gesture runs nor waits, at once when none does.
    pub(in crate::app) fn after_disk(self: &Rc<Self>, then: impl FnOnce(&Rc<Ctl>) + 'static) {
        self.after_disk_on(Vec::new(), move |c, _| then(c));
    }

    /// `after_disk` for what acts on `paths`: a move landing meanwhile carries them, so it acts where they now lie.
    pub(in crate::app) fn after_disk_on(self: &Rc<Self>, paths: Vec<String>, then: impl FnOnce(&Rc<Ctl>, Vec<String>) + 'static) {
        if !self.disk_held() {
            return then(self, paths);
        }
        self.state.borrow_mut().org.after_disk.after.push((paths, Box::new(then)));
    }

    /// A disk gesture landed: the roll's writes left go on, else what waited for the disk runs, each gating itself again.
    fn disk_freed(self: &Rc<Self>) {
        self.rolls_off();
        if self.disk_held() {
            return;
        }
        let waiting = std::mem::take(&mut self.state.borrow_mut().org.after_disk.after);
        waiting.into_iter().for_each(|(paths, then)| self.after_disk_on(paths, then));
    }

    /// `gesture_as`, `then` told the photos it changed once its rewrite of the others, run off this thread, lands.
    pub(in crate::app) fn gesture_then(
        self: &Rc<Self>,
        title: &str,
        touched: &[String],
        run: impl FnOnce(&mut oni_core::EditorStore) -> usize,
        then: impl FnOnce(&Rc<Ctl>, usize) + Send + 'static,
    ) {
        if self.busy_said(title) {
            return;
        }
        let (count, failure, marked, parked) = {
            let mut s = self.state.borrow_mut();
            let store = &mut s.store;
            store.defer_rewrites(true);
            let count = run(store);
            store.defer_rewrites(false);
            (count, store.failure.take(), store.marked.take(), store.parked())
        };
        if let Some(message) = failure {
            self.told(title, &message);
        }
        if let Some((folder, film)) = marked {
            self.marker_landed(&folder, film);
        }
        let Some(deferred) = parked else {
            self.landed(touched);
            return then(self, count);
        };
        // The open photo's part shows at once; the others' rows are read on the rewrite's thread.
        self.publish(false);
        let (title, touched) = (title.to_string(), touched.to_vec());
        self.rewrite_off(tr("Writing…"), deferred, touched.clone(), move |c, landed, _, reread| {
            if let Some(message) = c.state.borrow_mut().store.failure.take() {
                c.told(&title, &message);
            }
            c.landed_with(&touched, Some(reread));
            then(c, count + landed);
        });
    }

    /// A gesture's rewrite of many photos run off this thread, the load bar counting them, the rows of `touched` and of
    /// the frames it reached read again there; then `land` back here with the frames it changed among its targets,
    /// every frame it reached and those rows. What waited for it runs then.
    pub(in crate::app) fn rewrite_off(
        self: &Rc<Self>,
        busy: &str,
        deferred: oni_core::store::Deferred,
        touched: Vec<String>,
        land: impl FnOnce(&Rc<Ctl>, usize, Vec<String>, library::Reread) + Send + 'static,
    ) {
        self.rewrite_indexed(busy, deferred, touched, |_| {}, land);
    }

    /// `rewrite_off`, `index` laid on the library's index there before its rows are read again.
    pub(in crate::app) fn rewrite_indexed(
        self: &Rc<Self>,
        busy: &str,
        deferred: oni_core::store::Deferred,
        touched: Vec<String>,
        index: impl FnOnce(&LibraryIndex) + Send + 'static,
        land: impl FnOnce(&Rc<Ctl>, usize, Vec<String>, library::Reread) + Send + 'static,
    ) {
        self.state.borrow_mut().org.disk_progress = Some(deferred.progress());
        let apart = self.reread_apart_after(index);
        let run = move || {
            let done = deferred.run();
            let mut rows: Vec<String> = touched.into_iter().chain(done.reached().iter().cloned()).collect();
            rows.sort();
            rows.dedup();
            let reread = apart(&rows);
            (done, reread)
        };
        self.on_disk(busy, run, move |c, (done, reread)| {
            let (count, reached) = c.state.borrow_mut().store.land_rewrite(done);
            land(c, count, reached, reread);
        });
    }

    /// The next roll's writes an edit left, run off this thread, the load bar counting them, its rows read again
    /// there; landed into the edit's step, then the next.
    pub(in crate::app) fn rolls_off(self: &Rc<Self>) {
        if self.state.borrow().org.disk_busy.is_some() {
            return;
        }
        let Some((mark, deferred)) = self.state.borrow_mut().store.next_roll() else { return };
        self.state.borrow_mut().org.disk_progress = Some(deferred.progress());
        let apart = self.reread_apart();
        let run = move || {
            let done = deferred.run();
            let reread = apart(done.reached());
            (done, reread)
        };
        self.on_disk(tr("Writing…"), run, move |c, (done, reread)| {
            let reached = c.state.borrow_mut().store.roll_landed(mark, done);
            if let Some(message) = c.state.borrow_mut().store.failure.take() {
                c.say(&message);
            }
            c.landed_with(&reached, Some(reread));
        });
    }

    /// `on_disk` for a gesture moving files: until it lands no hand edits and no photo opens, as each would plan writes
    /// on the paths it changes.
    pub(in crate::app) fn moves_on_disk<T: Send + 'static>(
        self: &Rc<Self>,
        busy: &str,
        run: impl FnOnce() -> T + Send + 'static,
        land: impl FnOnce(&Rc<Ctl>, T) + Send + 'static,
    ) {
        self.state.borrow_mut().store.set_moving(true);
        self.on_disk(busy, run, land);
    }

    /// `run` off this thread, `busy` on the status bar meanwhile, then `land` back here with what it did.
    pub(in crate::app) fn on_disk<T: Send + 'static>(
        self: &Rc<Self>,
        busy: &str,
        run: impl FnOnce() -> T + Send + 'static,
        land: impl FnOnce(&Rc<Ctl>, T) + Send + 'static,
    ) {
        self.state.borrow_mut().org.disk_busy = Some(busy.to_owned());
        self.reads_held();
        let said = busy.to_owned();
        let flight = Flight::new();
        let spawned = std::thread::Builder::new().name("disk gesture".into()).spawn(move || {
            let outcome = {
                let _turn = RUNNING.lock().unwrap_or_else(PoisonError::into_inner);
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
            };
            let landing = move |c: &Rc<Ctl>| {
                c.state.borrow_mut().org.disk_busy = None;
                c.state.borrow_mut().store.set_moving(false);
                c.state.borrow_mut().org.disk_progress = None;
                match outcome {
                    Ok(done) => land(c, done),
                    Err(_) => {
                        c.state.borrow_mut().store.abandoned();
                        c.told(&said, tr("It stopped halfway: read the folder again to see where each file is."));
                    }
                }
                c.reads_freed();
                c.disk_freed();
            };
            // Handed back before the flight ends: a quit waiting on the disk lays it, the loop being gone.
            DUE.lock().unwrap_or_else(PoisonError::into_inner).push(Box::new(landing));
            drop(flight);
            with_shell(|c| {
                lay_due(c);
            });
        });
        if spawned.is_err() {
            self.state.borrow_mut().org.disk_busy = None;
            self.state.borrow_mut().store.set_moving(false);
            self.state.borrow_mut().org.disk_progress = None;
            self.state.borrow_mut().store.abandoned();
            self.told(busy, tr("It could not start: nothing was changed."));
            self.reads_freed();
            self.disk_freed();
        }
    }

    /// Marks or clears the ONI Trash's mark on `targets` off this thread, then one gallery step.
    pub(in crate::app) fn mark_off_thread(self: &Rc<Self>, title: &'static str, targets: Vec<String>, date: Option<oni_settings::Date>) {
        if targets.is_empty() || self.busy_said(title) {
            return;
        }
        let mosaic = {
            let mut s = self.state.borrow_mut();
            let store = &mut s.store;
            store.mark_begun(&targets, date);
            store.mosaic_rule()
        };
        self.closed_if_trashed();
        let busy = if date.is_some() { tr("Moving to the ONI Trash") } else { tr("Restoring from the ONI Trash") };
        let (run, apart) = (targets.clone(), self.reread_apart());
        let marked = move || {
            let outcome = oni_core::store::mark_run(&run, date, &|p: &Path| mosaic(p));
            (outcome, apart(&run))
        };
        self.on_disk(busy, marked, move |c, (outcome, reread)| c.marks_landed(title, &targets, &outcome, date, reread));
    }

    /// `library::reread` for a gesture's thread, on a connection of its own, of the folder shown now.
    fn reread_apart(&self) -> impl FnOnce(&[String]) -> library::Reread + Send + 'static {
        self.reread_apart_after(|_| {})
    }

    /// `reread_apart`, `index` laid first on the same connection.
    fn reread_apart_after(&self, index: impl FnOnce(&LibraryIndex) + Send + 'static) -> impl FnOnce(&[String]) -> library::Reread + Send + 'static {
        let (index_path, shown) = {
            let s = self.state.borrow();
            (s.index_path.clone(), s.shown().map(str::to_owned))
        };
        move |paths| {
            let opened = LibraryIndex::open(&index_path);
            opened.map(|i| {
                index(&i);
                library::reread(&i, paths, shown.as_deref())
            })
            .unwrap_or_default()
        }
    }

    fn marks_landed(self: &Rc<Self>, title: &str, targets: &[String], outcome: &oni_library::trash::Outcome, date: Option<oni_settings::Date>, reread: library::Reread) {
        let (failure, frames, folder) = {
            let mut s = self.state.borrow_mut();
            let folder = s.org.restore_told.take().filter(|(_, asked)| asked == targets).map(|(f, _)| f);
            let store = &mut s.store;
            let frames = store.mark_landed(targets, outcome, date);
            (store.failure.take(), frames, folder)
        };
        if let Some(message) = failure {
            self.told(title, &message);
        } else if date.is_some() && frames > 0 {
            // A photo leaves its folder's view: the notice says so, its Undo bringing it back.
            self.told_step(title, &trn("One photo moved to the ONI Trash.", "{n} photos moved to the ONI Trash.", frames as u64));
        } else if let Some(folder) = folder.filter(|_| date.is_none() && frames > 0) {
            // A folder row's RESTORE asks nothing first, and its row goes: the notice brings it back.
            let said = trn("One photo of “{folder}” is back in its folder.", "{n} photos of “{folder}” are back in their folder.", frames as u64);
            self.told_step(title, &said.replace("{folder}", &oni_library::paths::name(&folder)));
        }
        self.landed_with(targets, Some(reread));
        if date.is_none() {
            let gone: HashSet<String> = targets.iter().cloned().collect();
            self.state.borrow_mut().trash_picks.forget(&gone);
            self.lay_grid();
        }
    }

    /// An undo or a redo of a roll, its moves off this thread; a refused one keeps its step.
    pub(in crate::app) fn walk_off_thread(self: &Rc<Self>, title: &'static str, walk: roll_folder::Walk, touched: Vec<String>) {
        let undoing = walk.undoing;
        let busy = if undoing { tr("Putting the photos back") } else { tr("Moving the photos into the roll again") };
        let (read, apart) = (touched.clone(), self.reread_apart());
        let run = move || {
            let walked = roll_folder::walk(&walk, &roll_folder::rename_new);
            (walked, apart(&read))
        };
        self.moves_on_disk(busy, run, move |c, (walked, reread)| c.walked(title, undoing, &touched, walked, reread));
    }

    fn walked(self: &Rc<Self>, title: &str, undoing: bool, touched: &[String], walked: Walked, reread: library::Reread) {
        if walked.refused {
            self.state.borrow_mut().store.walk_refused(undoing);
        }
        if let Some(message) = &walked.said {
            self.told_with(title, message, walked.left_in.clone());
        }
        self.landed_with(touched, Some(reread));
        if !walked.made.is_empty() {
            self.followed(&walked.made);
        }
        self.publish_bar();
    }
}
