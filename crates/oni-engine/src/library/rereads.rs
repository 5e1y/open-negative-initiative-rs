//! A gesture's photos read again off their sidecars into the index: one line a volume reads them in the order asked and
//! the index's keeper lays what they say, so neither the window nor another volume waits on a disk that does not answer.

use super::{Reread, Said, shown_under};
use oni_library::index::{Keeper, LibraryIndex, Line};
use oni_library::{Entry, library};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

/// What reads a photo's sidecar: `Said::of`, or a check's stand-in for a disk.
pub type Reader = dyn Fn(&str) -> Said + Send + Sync;

/// The volume a photo lies on, read from its path alone; `None` for the boot disk.
pub type VolumeOf = dyn Fn(&str) -> Option<String> + Send + Sync;

/// The keeper and the volumes' lines, each line started as its first read comes.
#[derive(Clone)]
pub struct Rereads {
    keeper: Keeper,
    inner: Arc<Inner>,
}

struct Inner {
    volume_of: Box<VolumeOf>,
    read: Box<Reader>,
    lanes: Mutex<HashMap<Option<String>, Line<()>>>,
}

/// A photo as its volume's line read it: its sidecar where the index holds its row, its whole file where it does not.
enum Read {
    Said(String, Said),
    Whole(Entry),
}

impl Rereads {
    /// The rereads laid through `keeper`, each photo's line the volume `volume_of` names.
    pub fn new(keeper: Keeper, volume_of: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Rereads {
        Rereads::reading(keeper, volume_of, |path| Said::of(path, false))
    }

    /// `new`, each sidecar read by `read`.
    pub fn reading(keeper: Keeper, volume_of: impl Fn(&str) -> Option<String> + Send + Sync + 'static, read: impl Fn(&str) -> Said + Send + Sync + 'static) -> Rereads {
        let inner = Inner { volume_of: Box::new(volume_of), read: Box::new(read), lanes: Mutex::default() };
        Rereads { keeper, inner: Arc::new(inner) }
    }

    pub fn keeper(&self) -> &Keeper {
        &self.keeper
    }

    /// `paths` by the volume they lie on, each part in their order.
    fn parts(&self, paths: &[String]) -> Vec<(Option<String>, Vec<String>)> {
        let mut parts: Vec<(Option<String>, Vec<String>)> = Vec::new();
        for path in paths {
            let volume = (self.inner.volume_of)(path);
            match parts.iter_mut().find(|(v, _)| *v == volume) {
                Some((_, part)) => part.push(path.clone()),
                None => parts.push((volume, vec![path.clone()])),
            }
        }
        parts
    }

    fn lane(&self, volume: Option<String>) -> Line<()> {
        let mut lanes = self.inner.lanes.lock().unwrap_or_else(PoisonError::into_inner);
        lanes.entry(volume).or_insert_with(|| Line::open("library reread", || ())).clone()
    }

    /// Each volume's part of `paths` read on its line and laid by the keeper, which then hands `then` that part and what
    /// the gallery of `opened` lays from the index; returns at once, with how many parts `then` is handed.
    pub fn post(&self, paths: &[String], opened: Option<String>, then: impl Fn(Vec<String>, Reread) + Send + Sync + 'static) -> usize {
        let then = Arc::new(then);
        let parts = self.parts(paths);
        let count = parts.len();
        for (volume, part) in parts {
            let (keeper, inner, then, opened) = (self.keeper.clone(), self.inner.clone(), then.clone(), opened.clone());
            self.lane(volume).post(move |_| {
                let reads = read(&keeper, &inner.read, &part);
                keeper.post(move |index| {
                    let reread = index.map(|i| laid(i, reads, opened.as_deref())).unwrap_or_default();
                    then(part, reread);
                });
            });
        }
        count
    }

    /// `post` for a worker's thread, never the window's: returns once every part is laid, with what the gallery of
    /// `opened` lays from the index then.
    pub fn run(&self, paths: &[String], opened: Option<&str>) -> Reread {
        let parts = self.parts(paths);
        let (done, ended) = mpsc::channel();
        let count = parts.len();
        for (volume, part) in parts {
            let (keeper, inner, done) = (self.keeper.clone(), self.inner.clone(), done.clone());
            self.lane(volume).post(move |_| {
                let reads = read(&keeper, &inner.read, &part);
                keeper.post(move |index| {
                    if let Some(index) = index {
                        lay(index, reads);
                    }
                    let _ = done.send(());
                });
            });
        }
        // A part whose line or keeper dropped its job ends the wait as well as one laid.
        drop(done);
        for _ in 0..count {
            let _ = ended.recv();
        }
        let opened = opened.map(str::to_owned);
        self.keeper.run(move |index| index.map(|i| cut(i, opened.as_deref()))).flatten().unwrap_or_default()
    }

    /// Returns once every read asked before of the volumes `paths` lie on is handed to the keeper: a move waits for them,
    /// so no read taken under an old name is laid after the rows follow it.
    pub fn settle_under(&self, paths: &[&str]) {
        let volumes: HashSet<Option<String>> = paths.iter().map(|p| (self.inner.volume_of)(p)).collect();
        let lanes: Vec<Line<()>> = {
            let lanes = self.inner.lanes.lock().unwrap_or_else(PoisonError::into_inner);
            volumes.iter().filter_map(|v| lanes.get(v).cloned()).collect()
        };
        lanes.iter().for_each(Line::settled);
    }

    fn lanes(&self) -> Vec<Line<()>> {
        self.inner.lanes.lock().unwrap_or_else(PoisonError::into_inner).values().cloned().collect()
    }

    /// Whether a read waits or runs, but for one that has run for `silent` as its disk does not answer, or the keeper
    /// works: it touches no disk but the index's, each statement bounded by the index's `BUSY`.
    pub fn busy(&self, silent: Duration) -> bool {
        self.lanes().iter().any(|l| l.busy(silent)) || self.keeper.busy(Duration::MAX)
    }

    /// Returns once every read asked before is laid, but for one that has run for `silent`, and the keeper's work done.
    pub fn drain(&self, silent: Duration) {
        self.lanes().iter().for_each(|l| l.drain(silent));
        self.keeper.settled();
    }
}

/// `part` read on its volume's line: the keeper asked which rows it holds, a held one's sidecar read, another whole.
fn read(keeper: &Keeper, read: &Reader, part: &[String]) -> Vec<Read> {
    let asked = part.to_vec();
    let held: HashSet<String> = keeper.run(move |index| index.map(|i| asked.into_iter().filter(|p| i.row(p).is_some()).collect())).flatten().unwrap_or_default();
    part.iter().filter_map(|path| if held.contains(path) { Some(Read::Said(path.clone(), read(path))) } else { library::indexed(path).map(Read::Whole) }).collect()
}

/// `reads` laid on the rows as the index holds them now, all in one transaction; a row gone meanwhile stays gone.
fn lay(index: &LibraryIndex, reads: Vec<Read>) {
    let entries: Vec<Entry> = reads
        .into_iter()
        .filter_map(|read| match read {
            Read::Said(path, said) => index.row(&path).map(|row| said.over(&row)),
            Read::Whole(entry) => Some(entry),
        })
        .collect();
    // The error's code alone, so no path reaches the log.
    if let Err(e) = index.upsert_all(&entries) {
        crate::timing::line(&format!("library: {} rows not written: {:?}", entries.len(), e.sqlite_error_code()));
    }
}

/// What the gallery of `opened` lays from the index, and the copies.
fn cut(index: &LibraryIndex, opened: Option<&str>) -> Reread {
    let rows = opened.map(|folder| shown_under(index, folder)).unwrap_or_default();
    Reread { folder: opened.map(str::to_owned), rows, copies: index.copies() }
}

/// `lay` then `cut`.
fn laid(index: &LibraryIndex, reads: Vec<Read>, opened: Option<&str>) -> Reread {
    lay(index, reads);
    cut(index, opened)
}

#[cfg(test)]
mod tests;
