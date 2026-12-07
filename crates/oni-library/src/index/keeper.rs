//! The index's keeper: one thread opens the connection every gesture of the window writes and reads through, and runs
//! what it is handed in the order handed, so the window hands its work over and never waits on the file.

use super::LibraryIndex;
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Work on the index, `None` where SQLite refused to open it.
pub type Job = Box<dyn FnOnce(Option<&LibraryIndex>) + Send>;

/// A thread running what it is handed in the order handed, on what it made first; posting returns at once, and the
/// thread ends once every handle is gone.
pub struct Line<S: 'static> {
    jobs: Option<Sender<Box<dyn FnOnce(Option<&S>) + Send>>>,
    count: Arc<Count>,
}

impl<S> Clone for Line<S> {
    fn clone(&self) -> Self {
        Line { jobs: self.jobs.clone(), count: self.count.clone() }
    }
}

/// Jobs posted and ended since the line started, and since when the one running runs, so a worker waits for those
/// posted before it and a close tells a job that runs from one stuck on a disk that does not answer.
#[derive(Default)]
struct Count {
    counts: Mutex<Counts>,
    ended: Condvar,
}

#[derive(Default)]
struct Counts {
    posted: u64,
    ended: u64,
    running: Option<Instant>,
}

impl Count {
    fn lock(&self) -> MutexGuard<'_, Counts> {
        self.counts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Counts {
    /// Whether a job waits or runs, but for one that has run for `silent`.
    fn busy(&self, silent: Duration) -> bool {
        self.ended < self.posted && self.running.is_none_or(|since| since.elapsed() < silent)
    }
}

impl<S> Line<S> {
    /// The line named `name`, its thread making its state with `make` before its first job.
    pub fn open(name: &str, make: impl FnOnce() -> S + Send + 'static) -> Line<S> {
        let (jobs, taken) = mpsc::channel::<Box<dyn FnOnce(Option<&S>) + Send>>();
        let count = Arc::new(Count::default());
        let ending = count.clone();
        let serving = std::thread::Builder::new().name(name.into()).spawn(move || {
            let state = make();
            for job in taken {
                ending.lock().running = Some(Instant::now());
                // A job that panics loses its own work alone: the next ones still run.
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(Some(&state))));
                let mut counts = ending.lock();
                (counts.ended, counts.running) = (counts.ended + 1, None);
                drop(counts);
                ending.ended.notify_all();
            }
        });
        Line { jobs: serving.is_ok().then_some(jobs), count }
    }

    /// `job` run after every job posted before it, on the line's thread; returns at once. Without the line's thread it
    /// runs here with nothing.
    pub fn post(&self, job: impl FnOnce(Option<&S>) + Send + 'static) {
        let job: Box<dyn FnOnce(Option<&S>) + Send> = Box::new(job);
        let mut counts = self.count.lock();
        let refused = match &self.jobs {
            Some(jobs) => jobs.send(job).err().map(|e| e.0),
            None => Some(job),
        };
        match refused {
            None => counts.posted += 1,
            Some(job) => {
                drop(counts);
                job(None);
            }
        }
    }

    /// `job`'s answer once it ran after every job posted before it: for a worker's thread, never the window's, and never
    /// from inside a job of the same line.
    pub fn run<T: Send + 'static>(&self, job: impl FnOnce(Option<&S>) -> T + Send + 'static) -> Option<T> {
        let (answer, answered) = mpsc::channel();
        self.post(move |state| {
            let _ = answer.send(job(state));
        });
        answered.recv().ok()
    }

    /// Returns once every job posted before the call has run.
    pub fn settled(&self) {
        self.drain(Duration::MAX);
    }

    /// Returns once every job posted before the call has run, or the one running has run for `silent`.
    pub fn drain(&self, silent: Duration) {
        let mut counts = self.count.lock();
        let posted = counts.posted;
        while counts.ended < posted && counts.busy(silent) {
            let ended = &self.count.ended;
            counts = if silent == Duration::MAX {
                ended.wait(counts).unwrap_or_else(PoisonError::into_inner)
            } else {
                let left = counts.running.map_or(silent, |since| silent.saturating_sub(since.elapsed()));
                ended.wait_timeout(counts, left).unwrap_or_else(PoisonError::into_inner).0
            };
        }
    }

    /// Whether a job waits or runs, but for one that has run for `silent`.
    pub fn busy(&self, silent: Duration) -> bool {
        self.count.lock().busy(silent)
    }
}

/// The keeper's handle on the index: a line whose thread opened the index.
#[derive(Clone)]
pub struct Keeper(Line<Option<LibraryIndex>>);

impl Keeper {
    /// The keeper of the index at `path` (`:memory:` for one in memory), opened on its own thread.
    pub fn open(path: PathBuf) -> Keeper {
        Keeper(Line::open("library index", move || LibraryIndex::open(&path)))
    }

    /// `job` run after every job posted before it, on the keeper's thread; returns at once.
    pub fn post(&self, job: impl FnOnce(Option<&LibraryIndex>) + Send + 'static) {
        self.0.post(move |index| job(index.and_then(Option::as_ref)));
    }

    /// `job`'s answer once it ran after every job posted before it: for a worker's thread, never the window's.
    pub fn run<T: Send + 'static>(&self, job: impl FnOnce(Option<&LibraryIndex>) -> T + Send + 'static) -> Option<T> {
        self.0.run(move |index| job(index.and_then(Option::as_ref)))
    }

    /// Returns once every job posted before the call has run: a worker's thread reads the index as the window left it.
    pub fn settled(&self) {
        self.0.settled();
    }

    /// `settled`, or the job running has run for `silent`.
    pub fn drain(&self, silent: Duration) {
        self.0.drain(silent);
    }

    /// Whether a job waits or runs, but for one that has run for `silent`.
    pub fn busy(&self, silent: Duration) -> bool {
        self.0.busy(silent)
    }
}

/// The index's write lock held until dropped, as another process's write holds it: what a check holds to see that no
/// gesture of the window waits behind it.
pub struct Held<'a>(&'a LibraryIndex);

impl LibraryIndex {
    /// `Held` on this connection: every other connection's write waits for it, up to `BUSY`.
    pub fn held(&self) -> rusqlite::Result<Held<'_>> {
        self.connection.execute_batch("BEGIN IMMEDIATE")?;
        Ok(Held(self))
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        let _ = self.0.connection.execute_batch("COMMIT");
    }
}

#[cfg(test)]
mod tests;
