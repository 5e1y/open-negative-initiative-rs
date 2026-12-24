//! How far the files being decoded have been read, for a hand that waits on a slow disk: each reader leaves its place in
//! memory as a piece lands, and whoever asks looks there alone, so a disk that stalls holds up no one but its reader.

use oni_settings::cut::{self, Cut};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// A file is read by this much at most at a time: its place moves only as each piece lands.
const PIECE: usize = 1 << 20;

struct Open {
    id: u64,
    path: PathBuf,
    size: u64,
    place: Arc<AtomicU64>,
    at: At,
}

/// Where a decode stands in its file: at its head, looked up here and there, then along its pixels, then past them all.
#[derive(Clone, Copy, PartialEq)]
enum At {
    Head,
    Pixels,
    Past,
}

/// The files being read, and the last number given to one; no file is ever touched under it.
static OPEN: Mutex<(u64, Vec<Open>)> = Mutex::new((0, Vec::new()));

/// The scan each cut picture read so far lies on, so asking after one reads nothing.
static SCANS: Mutex<BTreeMap<PathBuf, PathBuf>> = Mutex::new(BTreeMap::new());

fn held<T>(of: &'static Mutex<T>) -> MutexGuard<'static, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A file being read, no longer once dropped.
pub(crate) struct Reading {
    id: u64,
    place: Arc<AtomicU64>,
}

impl Reading {
    /// `file`, just opened at `path`.
    pub(crate) fn of(path: &Path, file: &File) -> std::io::Result<Reading> {
        let (size, place) = (file.metadata()?.len(), Arc::new(AtomicU64::new(0)));
        let mut open = held(&OPEN);
        open.0 += 1;
        let id = open.0;
        open.1.push(Open { id, path: path.to_path_buf(), size, place: place.clone(), at: At::Head });
        Ok(Reading { id, place })
    }

    /// Its pixels are read from here on, wherever its head was looked up.
    pub(crate) fn pixels(&self) {
        self.place.store(0, Relaxed);
        self.stands(At::Pixels);
    }

    /// Nothing is left to read of it.
    pub(crate) fn past(&self) {
        self.stands(At::Past);
    }

    /// Where its reader leaves its place in the file, for as long as `self` lives.
    pub(crate) fn place(&self) -> &AtomicU64 {
        &self.place
    }

    /// `file` read through this, its place left as it goes.
    pub(crate) fn told(&self, file: File) -> Told {
        Told { file, at: 0, place: self.place.clone() }
    }

    fn stands(&self, at: At) {
        held(&OPEN).1.iter_mut().filter(|o| o.id == self.id).for_each(|o| o.at = at);
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        held(&OPEN).1.retain(|o| o.id != self.id);
    }
}

/// A file read in pieces, its place left after each: a jump alone brings nothing.
pub(crate) struct Told {
    file: File,
    at: u64,
    place: Arc<AtomicU64>,
}

impl Read for Told {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        let most = to.len().min(PIECE);
        let come = self.file.read(&mut to[..most])?;
        self.at += come as u64;
        self.place.store(self.at, Relaxed);
        Ok(come)
    }
}

impl Seek for Told {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        self.at = self.file.seek(to)?;
        Ok(self.at)
    }
}

/// What the file at `path` cuts, as `cut::of` reads it, its scan kept for `share`.
pub(crate) fn cut_of(path: &Path) -> Option<Cut> {
    let cut = cut::of(path)?;
    held(&SCANS).insert(path.to_path_buf(), cut.scan.clone());
    Some(cut)
}

/// How much of the photo at `path` has been read, 0 to 1, 1 once nothing is left to, while it is being decoded; else none.
/// It touches no file, so it never waits on a disk.
pub fn share(path: &Path) -> Option<f32> {
    let scan = cut::is_cut(path).then(|| held(&SCANS).get(path).cloned()).flatten();
    let path = scan.as_deref().unwrap_or(path);
    // The last bytes given are still to be worked on: only `Past` says all of it has come.
    let of = |o: &Open| match o.at {
        At::Head => 0.0,
        At::Pixels => (o.place.load(Relaxed) as f32 / o.size.max(1) as f32).min(0.99),
        At::Past => 1.0,
    };
    held(&OPEN).1.iter().filter(|o| o.path == path).map(of).reduce(f32::max)
}

/// The bytes of the file at `path`, told as they come, and its reading to hold while they are decoded.
pub(crate) fn whole(path: &Path) -> std::io::Result<(Vec<u8>, Reading)> {
    let file = File::open(path)?;
    let reading = Reading::of(path, &file)?;
    reading.pixels();
    let mut bytes = Vec::with_capacity(file.metadata().map_or(0, |m| m.len()) as usize);
    reading.told(file).read_to_end(&mut bytes)?;
    reading.past();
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
        let file = File::open(&at).expect("opened");
        let reading = Reading::of(&at, &file).expect("told");
        assert_eq!(share(&at), Some(0.0));
        let mut file = reading.told(file);
        let mut piece = vec![0; 3 << 19];
        file.read_exact(&mut piece).expect("half of it");
        // Twin: a head looked up far into the file is no pixel come.
        assert_eq!(share(&at), Some(0.0));
        reading.pixels();
        assert_eq!(share(&at), Some(0.0));
        file.seek(SeekFrom::End(0)).and_then(|_| file.rewind()).expect("jumps");
        assert_eq!(share(&at), Some(0.0));
        file.read_exact(&mut piece).expect("half of it");
        assert_eq!(share(&at), Some(0.5));
        // A read asked whole still lands in pieces.
        assert_eq!(file.seek(SeekFrom::Start(0)).and_then(|_| file.read(&mut vec![0; 3 << 20])).expect("a piece"), PIECE);
        assert_eq!(share(&at), Some(1.0 / 3.0));
        file.read_to_end(&mut piece).expect("the rest");
        assert_eq!(share(&at), Some(0.99));
        reading.past();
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

    /// A pipe stands for the disk that stalls: its reader waits inside `read`, as long as nothing is written.
    #[cfg(unix)]
    #[test]
    fn a_disk_that_stalls_holds_up_no_one_who_asks() {
        use std::io::Write;
        use std::os::fd::OwnedFd;
        use std::time::{Duration, Instant};
        let (from, mut to) = std::io::pipe().expect("a pipe");
        let (file, path) = (File::from(OwnedFd::from(from)), PathBuf::from("a stalled disk"));
        let reading = Reading::of(&path, &file).expect("told");
        reading.pixels();
        let mut told = reading.told(file);
        let reader = std::thread::spawn(move || told.read(&mut [0; 4]));
        std::thread::sleep(Duration::from_millis(50));
        let asked = Instant::now();
        assert_eq!(share(&path), Some(0.0));
        drop(Reading::of(Path::new("another"), &File::open(std::env::current_exe().expect("a file")).expect("opened")));
        assert!(asked.elapsed() < Duration::from_millis(50), "{:?}", asked.elapsed());
        // Twin: its reader was waiting all along.
        assert!(!reader.is_finished());
        to.write_all(&[1; 4]).expect("the disk gives");
        assert_eq!(reader.join().expect("read").expect("bytes"), 4);
    }

    #[test]
    fn a_picture_cut_from_a_scan_is_told_by_its_scan_without_reading_the_cut() {
        let folder = std::env::temp_dir().join(format!("oni-share-cut-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let scan = folder.join("Scan.tif");
        std::fs::write(&scan, [1u8; 8]).expect("a scan");
        let frame = cut::Frame { left: 0.1, top: 0.1, right: 0.4, bottom: 0.9 };
        let picture = cut::lay(&scan, &folder, &[frame]).expect("cut").remove(0);
        let reading = whole(&scan).expect("read").1;
        // Twin: a cut no decode has read yet names no scan.
        assert_eq!(share(&picture), None);
        assert_eq!(cut_of(&picture).map(|c| c.scan), Some(scan));
        std::fs::remove_dir_all(&folder).expect("removed");
        assert_eq!(share(&picture), Some(1.0));
        drop(reading);
        assert_eq!(share(&picture), None);
    }
}
