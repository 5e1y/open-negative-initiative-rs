//! What a file's head says, read once while the file stays the same: a roll asks it of every photo at each of its steps,
//! and on a phone's card an open costs far more than looking at the file's date.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

/// More files than a person's rolls in one run hold: past it the answers are read again.
const MOST: usize = 8192;

/// What tells a file from another at its path, or from itself written again.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Look {
    len: u64,
    modified: Option<SystemTime>,
    /// The file's number and its last change, which a copy keeping the date moves.
    own: (u64, i64, i64),
}

impl Look {
    fn at(path: &Path) -> Option<Look> {
        let m = std::fs::metadata(path).ok()?;
        #[cfg(unix)]
        let own = {
            use std::os::unix::fs::MetadataExt;
            (m.ino(), m.ctime(), m.ctime_nsec())
        };
        #[cfg(not(unix))]
        let own = (0, 0, 0);
        Some(Look { len: m.len(), modified: m.modified().ok(), own })
    }
}

/// The answers to one question asked of files' heads.
pub(crate) struct Heads<T>(LazyLock<Mutex<HashMap<PathBuf, (Look, T)>>>);

impl<T: Clone> Heads<T> {
    pub(crate) const fn new() -> Heads<T> {
        Heads(LazyLock::new(Mutex::default))
    }

    /// The answer kept for the file now at `path`, else the one `read` gives, kept in turn; a file out of sight keeps none.
    pub(crate) fn of(&self, path: &Path, read: impl FnOnce() -> T) -> T {
        let Some(look) = Look::at(path) else { return read() };
        let held = || self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, answer)) = held().get(path).filter(|(of, _)| *of == look) {
            return answer.clone();
        }
        let answer = read();
        // Written while it was read, it answers for neither file.
        if Look::at(path) == Some(look) {
            let mut kept = held();
            if kept.len() >= MOST {
                kept.clear();
            }
            kept.insert(path.to_path_buf(), (look, answer.clone()));
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn a_head_is_read_once_while_its_file_stays_the_same() {
        static HEADS: Heads<u32> = Heads::new();
        let at = std::env::temp_dir().join(format!("oni-heads-{}", std::process::id()));
        std::fs::write(&at, b"one").expect("a file");
        let reads = Cell::new(0);
        let ask = || {
            HEADS.of(&at, || {
                reads.set(reads.get() + 1);
                reads.get()
            })
        };
        assert_eq!((ask(), ask(), reads.get()), (1, 1, 1));
        // Twins: the file written again is read again, and a file out of sight keeps no answer.
        std::fs::write(&at, b"another").expect("a file");
        assert_eq!((ask(), ask()), (2, 2));
        std::fs::remove_file(&at).expect("removed");
        assert_eq!((ask(), ask()), (3, 4));
    }
}
