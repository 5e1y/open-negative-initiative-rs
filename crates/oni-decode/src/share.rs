//! How far the files being decoded have been read, for a hand that waits on a slow disk: looked at through a second handle
//! on each, whose place in the file is the reader's own, so the decoder counts nothing.

use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// A whole file is read by this much at a time: its place moves only as each piece lands.
const PIECE: u64 = 1 << 20;

struct Open {
    id: u64,
    path: PathBuf,
    file: File,
    size: u64,
    at: At,
}

/// Where a decode stands in its file: at its head, looked up here and there, then along its pixels, then past them all.
#[derive(Clone, Copy, PartialEq)]
enum At {
    Head,
    Pixels,
    Past,
}

/// The files being read, and the last number given to one.
static OPEN: Mutex<(u64, Vec<Open>)> = Mutex::new((0, Vec::new()));

fn open() -> MutexGuard<'static, (u64, Vec<Open>)> {
    OPEN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A file being read, no longer once dropped.
pub(crate) struct Reading(u64);

impl Reading {
    /// `file`, just opened at `path`; none where the system gives no second handle on it, which only leaves it untold.
    pub(crate) fn of(path: &Path, file: &File) -> Option<Reading> {
        let (size, file) = (file.metadata().ok()?.len(), file.try_clone().ok()?);
        let mut open = open();
        open.0 += 1;
        let id = open.0;
        open.1.push(Open { id, path: path.to_path_buf(), file, size, at: At::Head });
        Some(Reading(id))
    }

    /// Its pixels are read from here on.
    pub(crate) fn pixels(&self) {
        self.stands(At::Pixels);
    }

    /// Nothing is left to read of it.
    pub(crate) fn past(&self) {
        self.stands(At::Past);
    }

    fn stands(&self, at: At) {
        open().1.iter_mut().filter(|o| o.id == self.0).for_each(|o| o.at = at);
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        open().1.retain(|o| o.id != self.0);
    }
}

/// How much of the photo at `path` has been read, 0 to 1, 1 once nothing is left to, while it is being decoded; else none.
pub fn share(path: &Path) -> Option<f32> {
    let path = &*oni_settings::cut::source(path);
    // The last bytes given are still to be worked on: only `Past` says all of it has come.
    let of = |o: &Open| match o.at {
        At::Head => 0.0,
        At::Pixels => (&o.file).stream_position().map_or(0.0, |at| at as f32 / o.size.max(1) as f32).min(0.99),
        At::Past => 1.0,
    };
    open().1.iter().filter(|o| o.path == path).map(of).reduce(f32::max)
}

/// The bytes of the file at `path`, told as they come, and its reading to hold while they are decoded.
pub(crate) fn whole(path: &Path) -> std::io::Result<(Vec<u8>, Option<Reading>)> {
    let mut file = File::open(path)?;
    let reading = Reading::of(path, &file);
    reading.iter().for_each(Reading::pixels);
    let mut bytes = Vec::with_capacity(file.metadata().map_or(0, |m| m.len()) as usize);
    while (&mut file).take(PIECE).read_to_end(&mut bytes)? > 0 {}
    reading.iter().for_each(Reading::past);
    Ok((bytes, reading))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_told_as_it_is_read_and_no_longer_once_it_is() {
        let at = std::env::temp_dir().join(format!("oni-share-{}", std::process::id()));
        std::fs::write(&at, vec![7u8; 3 << 20]).expect("a file");
        assert_eq!(share(&at), None);
        let mut file = File::open(&at).expect("opened");
        let reading = Reading::of(&at, &file);
        assert_eq!(share(&at), Some(0.0));
        let mut piece = vec![0; 3 << 19];
        file.read_exact(&mut piece).expect("half of it");
        // Twin: a head looked up far into the file is no pixel come.
        assert_eq!(share(&at), Some(0.0));
        reading.as_ref().expect("told").pixels();
        assert_eq!(share(&at), Some(0.5));
        file.read_to_end(&mut piece).expect("the rest");
        assert_eq!(share(&at), Some(0.99));
        reading.as_ref().expect("told").past();
        assert_eq!(share(&at), Some(1.0));
        // Twin: another file is no part of it.
        assert_eq!(share(Path::new("elsewhere")), None);
        drop(reading);
        assert_eq!(share(&at), None);
        let (bytes, reading) = whole(&at).expect("read");
        assert_eq!((bytes, share(&at)), (std::fs::read(&at).expect("read"), Some(1.0)));
        drop(reading);
        assert_eq!(share(&at), None);
        std::fs::remove_file(&at).expect("removed");
    }
}
