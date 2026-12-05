//! One writer at a time per sidecar across the process, from a helper's read to its rename; the
//! thread holding one may hold it again, as a write migrates the file it reads first. A folder held holds every sidecar
//! beneath it, so none is written while the folder moves.

use super::url_for;
use std::path::{Path, PathBuf};
use std::thread::ThreadId;

/// The sidecars a write holds and the folders a move holds, each by one thread, as many times as it took it: a field
/// set on one thread is never lost under a whole rewrite another read before it.
static HELD: std::sync::Mutex<Vec<(PathBuf, ThreadId, usize)>> = std::sync::Mutex::new(Vec::new());
static FREED: std::sync::Condvar = std::sync::Condvar::new();

/// A sidecar held, let go when dropped.
pub struct Held(PathBuf);

/// The sidecar by its folder's resolved path: two spellings of one folder, `/tmp` and `/private/tmp`,
/// are one file, so one writer.
fn key(original: &Path) -> PathBuf {
    let sidecar = url_for(original);
    match (sidecar.parent().and_then(|p| std::fs::canonicalize(p).ok()), sidecar.file_name()) {
        (Some(folder), Some(name)) => folder.join(name),
        _ => sidecar,
    }
}

/// `original`'s sidecar held for this thread, once every other thread let it go and the folders above it: a check holding
/// it is a disk that does not answer the writes of that sidecar.
pub fn hold(original: &Path) -> Held {
    taken(key(original))
}

/// Every sidecar beneath `folder` held for this thread, once every other thread let go of those it holds there.
pub fn hold_under(folder: &Path) -> Held {
    taken(std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf()))
}

/// `path` held, a sidecar or a folder: it waits while another thread holds it, a folder above it or a sidecar beneath.
fn taken(path: PathBuf) -> Held {
    let me = std::thread::current().id();
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some((_, _, count)) = held.iter_mut().find(|(p, owner, _)| *p == path && *owner == me) {
            *count += 1;
            return Held(path);
        }
        if !held.iter().any(|(p, owner, _)| *owner != me && (path.starts_with(p) || p.starts_with(&path))) {
            break;
        }
        held = FREED.wait(held).unwrap_or_else(|e| e.into_inner());
    }
    held.push((path.clone(), me, 1));
    Held(path)
}

impl Drop for Held {
    fn drop(&mut self) {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(at) = held.iter().position(|(p, _, _)| *p == self.0) {
            held[at].2 -= 1;
            if held[at].2 == 0 {
                held.remove(at);
            }
        }
        drop(held);
        FREED.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sidecar::{read, set_label};
    use crate::modes::Medal;
    use std::time::Duration;
    use std::sync::mpsc;

    #[test]
    fn a_field_set_waits_for_the_write_holding_its_sidecar() {
        let dir = std::env::temp_dir().join(format!("oni-sidecar-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (photo, other) = (dir.join("A.tif"), dir.join("B.tif"));
        std::fs::write(&photo, b"a").unwrap();
        std::fs::write(&other, b"b").unwrap();
        let held = hold(&photo);
        let (tx, rx) = mpsc::channel();
        let path = photo.clone();
        std::thread::spawn(move || tx.send(set_label(Medal::Gold, &path, false).is_ok()).unwrap());
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "no read of the sidecar while a write holds it");
        // Twin: another photo's sidecar is free.
        set_label(Medal::Silver, &other, false).unwrap();
        drop(held);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true), "once let go, the label is set");
        assert_eq!(read(&photo, false).unwrap().label, Medal::Gold);
        // The thread holding a sidecar takes it again without waiting on itself.
        let again = (hold(&other), hold(&other));
        drop(again);
        set_label(Medal::Gold, &other, false).unwrap();
        // Another spelling of the same folder holds the same sidecar: macOS's temporary folder under /private.
        let long = photo.strip_prefix("/").map(|rest| Path::new("/private").join(rest));
        if let Some(long) = long.ok().filter(|l| l.exists()) {
            let held = hold(&long);
            let (tx, rx) = mpsc::channel();
            let path = photo.clone();
            std::thread::spawn(move || tx.send(set_label(Medal::Bronze, &path, false).is_ok()).unwrap());
            assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "the other spelling waits");
            drop(held);
            assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(true));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_held_holds_every_sidecar_beneath_it_and_waits_for_those_held() {
        let dir = std::env::temp_dir().join(format!("oni-sidecar-held-under-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (roll, beside) = (dir.join("Roll"), dir.join("Beside"));
        for folder in [roll.join("Inner"), beside.clone()] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let (photo, deep, other) = (roll.join("A.tif"), roll.join("Inner").join("B.tif"), beside.join("C.tif"));
        for path in [&photo, &deep, &other] {
            std::fs::write(path, b"a").unwrap();
        }
        let folder = hold_under(&roll);
        let (tx, rx) = mpsc::channel();
        for path in [photo.clone(), deep.clone()] {
            let tx = tx.clone();
            std::thread::spawn(move || tx.send(set_label(Medal::Gold, &path, false).is_ok()).unwrap());
        }
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "no sidecar beneath the folder is written while it is held");
        // Twin: a sidecar beside the folder is free, and the thread holding the folder writes beneath it.
        set_label(Medal::Silver, &other, false).unwrap();
        set_label(Medal::Silver, &photo, false).unwrap();
        drop(folder);
        assert_eq!([rx.recv_timeout(Duration::from_secs(5)), rx.recv_timeout(Duration::from_secs(5))], [Ok(true), Ok(true)]);
        // A sidecar held beneath it holds the folder back until it is let go.
        let sidecar = hold(&deep);
        let (tx, rx) = mpsc::channel();
        let held_roll = roll.clone();
        std::thread::spawn(move || {
            let _folder = hold_under(&held_roll);
            tx.send(()).unwrap();
        });
        assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "the folder waits for the sidecar held beneath it");
        drop(sidecar);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)), Ok(()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
