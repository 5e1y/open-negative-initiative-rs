use super::*;
use oni_settings::sidecar::pending;
use oni_settings::sidecar::writer::{Disk, Snapshot, Writer, land};
use oni_settings::waits::{self, Mode};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// A writer whose disk lays each write once its gate opens, one opening a write.
fn gated() -> (Writer, mpsc::Sender<()>) {
    let (open, gate) = mpsc::channel::<()>();
    let gate = Mutex::new(gate);
    let disk: Arc<Disk> = Arc::new(move |s: &Snapshot| {
        let _ = gate.lock().unwrap().recv();
        land(s)
    });
    (Writer::on(disk, |_| None, || {}), open)
}

pub(super) fn photos(label: &str, names: &[&str]) -> (std::path::PathBuf, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("oni-core-written-off-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let paths = names.iter().map(|n| dir.join(n).to_string_lossy().into_owned()).collect::<Vec<_>>();
    paths.iter().for_each(|p| std::fs::write(p, p.as_bytes()).unwrap());
    (dir, paths)
}

pub(super) fn on_disk(path: &str) -> bool {
    sidecar::url_for(Path::new(path)).exists()
}

/// The settings `path`'s sidecar file holds, read past any write not yet on disk.
pub(super) fn filed(path: &str) -> PipelineSettings {
    document::decode(&std::fs::read(sidecar::url_for(Path::new(path))).unwrap()).unwrap().settings
}

/// Opens `gate` eight times unless `done` comes within ten seconds: what the calls the disk would hold needed to return.
fn watchdog(gate: mpsc::Sender<()>) -> (mpsc::Sender<()>, Arc<AtomicBool>) {
    let (done, finished) = mpsc::channel::<()>();
    let fired = Arc::new(AtomicBool::new(false));
    let fires = fired.clone();
    std::thread::spawn(move || {
        if finished.recv_timeout(Duration::from_secs(10)) == Err(mpsc::RecvTimeoutError::Timeout) {
            fires.store(true, Ordering::SeqCst);
            (0..8).for_each(|_| _ = gate.send(()));
        }
    });
    (done, fired)
}

/// A rest's write and an opening's write of the photo left return while the disk holds them, and what they wrote reads
/// back meanwhile; a store writing on its own thread waits for the same disk.
#[test]
fn a_rest_and_an_opening_return_while_the_disk_holds_their_writes() {
    let (dir, paths) = photos("barrier", &["A.tif", "B.tif", "C.tif"]);
    let (a, b) = (&paths[0], &paths[1]);
    let mut store = EditorStore::new(Archive::new(paths.clone(), |_: &Path| false));
    let (writer, open) = gated();
    store.attach_writer(writer.clone());
    // The disk opens only once every call returned, or on the watchdog's word, which would say a call waited for it.
    let (done, fired) = watchdog(open.clone());
    for (round, (from, to)) in [(a, b), (b, a), (a, b)].into_iter().enumerate() {
        store.open(from).unwrap();
        store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.1 * (round + 1) as f32 }, 0.0);
        let shown = store.settings().clone();
        assert_eq!(store.flush(), None);
        store.apply_at(Command::Set { knob: Knob::Texture, value: 0.1 * (round + 1) as f32 }, 1.0);
        let left = store.settings().clone();
        store.open_adjusted(to, |_| {}).unwrap();
        assert_ne!(shown, left);
        assert_eq!(sidecar::read(Path::new(from), false).unwrap().settings, left, "a read serves the write posted");
    }
    let _ = done.send(());
    assert!(!fired.load(Ordering::SeqCst), "a rest or an opening waited for the disk");
    assert!(!on_disk(a) && !on_disk(b), "the disk took nothing yet");
    assert!(store.take_heard() == Heard::default() && !store.kept());
    (0..8).for_each(|_| open.send(()).unwrap());
    writer.settle(&[Path::new(a), Path::new(b)]);
    let heard = store.take_heard();
    assert!(heard.refused.is_none() && heard.stranded == 0, "{heard:?}");
    let written = sidecar::read(Path::new(b), false).unwrap().settings;
    assert_eq!(written, *store.settings(), "the newest write lies on disk");
    assert!(store.kept(), "the open photo's sidecar holds what it shows once its write is answered");
    // Twin: a store writing on its own thread returns only once the disk let the write of the same sidecar go.
    let c = &paths[2];
    let mut held = EditorStore::new(Archive::new(paths.clone(), |_: &Path| false));
    held.open(c).unwrap();
    held.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    let (writer, open) = gated();
    writer.post(Snapshot::new(c.into(), held.settings().clone()));
    let opened = Arc::new(AtomicBool::new(false));
    let (opener, told) = (open.clone(), opened.clone());
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        told.store(true, Ordering::SeqCst);
        let _ = opener.send(());
    });
    assert_eq!(held.flush(), None);
    assert!(opened.load(Ordering::SeqCst), "the synchronous write returned before the disk let the posted one go");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The interface thread's waits in count mode: a rest, an undo and an opening's write of the photo left post their writes
/// and wait on no sidecar nor on a print of the original.
#[test]
fn a_rest_an_undo_and_an_opening_wait_on_no_sidecar() {
    let (dir, paths) = photos("trap", &["A.tif", "B.tif"]);
    let (a, b) = (&paths[0], &paths[1]);
    let mut store = EditorStore::new(Archive::new(paths.clone(), |_: &Path| false));
    let (writer, open) = gated();
    store.attach_writer(writer.clone());
    // A rest, the undo of the next rest's step and the opening of the other photo, each writing the photo it leaves.
    let flows = ["write at rest", "undo", "open's flush"];
    let run = |store: &mut EditorStore, from: &str, to: &str| {
        store.open(from).unwrap();
        store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.4 }, 0.0);
        {
            let _flow = waits::flow(flows[0]);
            store.flush();
        }
        store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.6 }, 1.0);
        store.flush();
        {
            let _flow = waits::flow(flows[1]);
            store.undo();
            store.flush();
        }
        store.apply_at(Command::Set { knob: Knob::Texture, value: 0.2 }, 2.0);
        store.open(to).unwrap();
    };
    waits::mark(Mode::Count);
    run(&mut store, a, b);
    assert_eq!(Knob::Vignette.get(&sidecar::read(Path::new(a), false).unwrap().settings), 0.4, "the undo posted its write");
    let blocking = |h: &waits::Hit| h.wait.starts_with("sidecar::") || h.wait == "identity::print";
    let hits = waits::hits();
    assert!(!hits.iter().any(|h| flows.contains(&h.flow) && blocking(h)), "{:?}", waits::said());
    // Twin: the same flows on a store writing on its own thread wait on its sidecar.
    (0..8).for_each(|_| open.send(()).unwrap());
    writer.settle(&[Path::new(a), Path::new(b)]);
    let mut sync = EditorStore::new(Archive::new(paths.clone(), |_: &Path| false));
    run(&mut sync, b, a);
    let hits = waits::hits();
    let waited = |flow: &str| hits.iter().any(|h| h.flow == flow && blocking(h));
    assert!(flows.iter().all(|f| waited(f)), "{:?}", waits::said());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A write that landed before its photo moved, its answer heard after, leaves the store knowing what the sidecar holds:
/// a rest after the move posts nothing again, which would land beside a photo the next move carries away.
#[test]
fn a_write_landed_before_its_photo_moved_is_not_posted_again() {
    let (dir, paths) = photos("follow", &["A.tif", "B.tif"]);
    std::fs::create_dir_all(dir.join("Roll")).unwrap();
    let run = |from: &str, lost: bool| {
        let mut store = EditorStore::new(Archive::new(vec![from.to_string()], |_: &Path| false));
        let (writer, open) = gated();
        store.attach_writer(writer.clone());
        store.open(from).unwrap();
        store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.3 }, 0.0);
        store.flush();
        open.send(()).unwrap();
        writer.settle(&[Path::new(from)]);
        if lost {
            writer.answers();
        }
        let to = dir.join("Roll").join(Path::new(from).file_name().unwrap()).to_string_lossy().into_owned();
        std::fs::rename(from, &to).unwrap();
        std::fs::rename(sidecar::url_for(Path::new(from)), sidecar::url_for(Path::new(&to))).unwrap();
        store.follow(&[oni_library::history::Move { from: from.to_string(), to: to.clone() }]);
        store.flush();
        let posted = pending::waits(Path::new(&to));
        open.send(()).unwrap();
        writer.settle(&[Path::new(&to)]);
        (posted, store.kept())
    };
    assert_eq!(run(&paths[0], false), (false, true), "the moved photo's sidecar already holds what it shows");
    // Twin: a landing whose answer the store never hears leaves it blind, and the rest posts the same settings again.
    assert!(run(&paths[1], true).0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A writer laying each write as it comes.
pub(super) fn landing() -> Writer {
    Writer::on(Arc::new(land), |_| None, || {})
}

/// A frame together whose sidecar takes no write, a newer format's, is read again by each step and left alone.
#[test]
fn a_step_together_leaves_a_frame_whose_sidecar_takes_no_write() {
    let (dir, paths) = photos("together-newer", &["A.tif", "B.tif", "C.tif"]);
    let (a, b, c) = (&paths[0], &paths[1], &paths[2]);
    for p in [b, c] {
        sidecar::write(&PipelineSettings::default(), Path::new(p), WriteOptions::default()).unwrap();
    }
    let url = sidecar::url_for(Path::new(b));
    let mut newer: serde_json::Value = serde_json::from_slice(&std::fs::read(&url).unwrap()).unwrap();
    newer["version"] = (document::VERSION + 1).into();
    std::fs::write(&url, serde_json::to_vec(&newer).unwrap()).unwrap();
    let before = std::fs::read(&url).unwrap();
    let mut store = EditorStore::new(Archive::new(paths.clone(), |_: &Path| false));
    let writer = landing();
    store.attach_writer(writer.clone());
    store.open(a).unwrap();
    store.set_together(vec![b.clone(), c.clone()]);
    let mut next = store.settings().clone();
    next.vignette.stops = 0.4;
    store.apply_at(Command::Write(Box::new(next)), 0.0);
    store.flush();
    writer.settle(&[Path::new(b), Path::new(c)]);
    let heard = store.take_heard();
    assert_eq!(std::fs::read(&url).unwrap(), before, "the newer sidecar stands");
    assert!(heard.stranded == 0 && store.unsaved().is_empty(), "no write of it was posted to be refused: {heard:?}");
    // Twin: the frame together whose sidecar takes writes takes the step.
    assert_eq!(filed(c).vignette.stops, 0.4);
    let _ = std::fs::remove_dir_all(&dir);
}
