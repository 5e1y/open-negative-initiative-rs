use super::*;
use crate::library::refresh;
use oni_library::paths;
use oni_settings::{Date, Medal};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

/// How long a disk stays silent in these checks: well over a hand-over, well under a check's patience.
const HELD: Duration = Duration::from_millis(400);

/// Two folders on two volumes, A's under `Silent` and B's under `Other`, both held by the index at `index_at`.
struct Disks {
    root: PathBuf,
    index_at: PathBuf,
    a: String,
    b: String,
}

fn disks(label: &str) -> Disks {
    let root = std::env::temp_dir().join(format!("oni-app-rereads-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for folder in ["Silent/Roll", "Other/Roll"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let (a, b) = (root.join("Silent/Roll/A.tif"), root.join("Other/Roll/B.tif"));
    std::fs::write(&a, b"pixels a").unwrap();
    std::fs::write(&b, b"pixels b").unwrap();
    let index_at = root.join("Caches/index.sqlite");
    let index = LibraryIndex::open(&index_at).unwrap();
    for photo in [&a, &b] {
        index.upsert(&library::indexed(&paths::canonical(photo)).unwrap()).unwrap();
    }
    Disks { root, index_at, a: paths::canonical(&a), b: paths::canonical(&b) }
}

impl Disks {
    fn rereads(&self) -> Rereads {
        let root = paths::canonical(&self.root);
        let volume_of = move |p: &str| paths::below(&root, p).and_then(|rest| rest.split('/').next().map(str::to_owned));
        Rereads::new(Keeper::open(self.index_at.clone()), volume_of)
    }

    fn index(&self) -> LibraryIndex {
        LibraryIndex::open(&self.index_at).unwrap()
    }

    /// A's sidecar turned into a pipe, which a read of it waits on until the check writes it: a disk that does not answer.
    fn silence_a(&self) -> PathBuf {
        let side = oni_settings::sidecar::url_for(Path::new(&self.a));
        let _ = std::fs::remove_file(&side);
        oni_fixtures::fifo::make(&side);
        side
    }
}

impl Drop for Disks {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[cfg(unix)]
#[test]
fn a_reread_on_a_silent_disk_returns_at_once_and_holds_no_other_volume() {
    let d = disks("silent");
    let rereads = d.rereads();
    let side = d.silence_a();
    oni_library::trash::mark(std::slice::from_ref(&d.b), Some(Date::now()), &|_: &Path| true);
    let (landed, landings) = std::sync::mpsc::channel::<String>();
    let asked = Instant::now();
    for photo in [&d.a, &d.b] {
        let landed = landed.clone();
        rereads.post(std::slice::from_ref(photo), None, move |part, _| drop(landed.send(part[0].clone())));
    }
    let handed = asked.elapsed();
    assert!(handed < Duration::from_millis(50), "the hand-over waits on no disk: {handed:?}");
    assert_eq!(landings.recv_timeout(Duration::from_secs(10)).as_deref(), Ok(d.b.as_str()), "the other volume's reread lands meanwhile");
    assert!(d.index().row(&d.b).unwrap().trashed_at.is_some(), "B's mark reached its row");
    std::thread::sleep(HELD);
    assert!(rereads.busy(Duration::MAX) && !rereads.busy(HELD / 2), "A's read waits on its silent disk, past the silence a close allows");
    let a_landed = AtomicBool::new(false);
    oni_fixtures::fifo::give(&side, b"{}", || {}, || {
        a_landed.store(a_landed.load(Ordering::SeqCst) || landings.try_recv().is_ok(), Ordering::SeqCst);
        a_landed.load(Ordering::SeqCst)
    });
    rereads.drain(Duration::MAX);
    assert!(!rereads.busy(Duration::MAX), "A lands once its disk answers");

    // Twin: the same reread made on the caller's thread waits as long as the disk stays silent.
    let done = std::sync::Arc::new(AtomicBool::new(false));
    let (ended, pipe) = (done.clone(), side.clone());
    let answering = std::thread::spawn(move || {
        std::thread::sleep(HELD);
        oni_fixtures::fifo::give(&pipe, b"{}", || {}, || ended.load(Ordering::SeqCst));
    });
    let asked = Instant::now();
    refresh(&d.index(), std::slice::from_ref(&d.a));
    let waited = asked.elapsed();
    done.store(true, Ordering::SeqCst);
    answering.join().unwrap();
    assert!(waited >= HELD - Duration::from_millis(50), "twin: the caller's thread waits on the silent disk, {waited:?}");
}

#[cfg(unix)]
#[test]
fn a_reread_lays_its_sidecar_on_the_row_as_the_index_holds_it_when_laid() {
    let d = disks("laid");
    // A's sidecar as a medal writes it, handed to the read through the pipe once the index moved meanwhile.
    oni_settings::sidecar::set_label(Medal::Gold, Path::new(&d.a), false).unwrap();
    let gold = std::fs::read(oni_settings::sidecar::url_for(Path::new(&d.a))).unwrap();
    let before = d.index().row(&d.a).unwrap();
    let side = d.silence_a();
    let rereads = d.rereads();
    let (landed, landing) = std::sync::mpsc::channel();
    rereads.post(std::slice::from_ref(&d.a), None, move |_, _| {
        let _ = landed.send(());
    });
    let roll = paths::parent(&d.a);
    let keeper = rereads.keeper().clone();
    let film = oni_settings::Film { camera_body: Some("FM2".into()), lens: Some("50mm".into()), ..oni_settings::Film::new("Roll") };
    let marker = film.clone();
    oni_fixtures::fifo::give(&side, &gold, move || keeper.post(move |i| i.unwrap().set_marker(&roll, Some(&marker)).unwrap()), || landing.try_recv().is_ok());
    rereads.drain(Duration::MAX);
    let row = d.index().row(&d.a).unwrap();
    let (body, lens) = oni_library::index::marker_gear(Some(&film));
    assert_eq!(row.label, Medal::Gold, "the sidecar's medal reached the row");
    assert_eq!((row.marker_body.clone(), row.marker_lens.clone()), (body.clone(), lens), "the marker laid while the read waited is kept");
    // Twin: the same sidecar laid over the row as it was read before the marker loses it.
    std::fs::remove_file(&side).unwrap();
    std::fs::write(&side, &gold).unwrap();
    let stale = Said::of(&d.a, false).over(&before);
    assert_eq!(stale.label, Medal::Gold);
    assert_ne!(stale.marker_body, body, "twin: a row taken before the marker would write it away");
}
