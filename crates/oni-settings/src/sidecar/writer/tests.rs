use super::*;
use crate::modes::ConversionMode;
use crate::sidecar::{WriteOptions, read, url_for};
use std::sync::mpsc;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("oni-writer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn photo(dir: &Path, name: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, name.as_bytes()).unwrap();
    path
}

fn edited(density: f32) -> PipelineSettings {
    PipelineSettings { density, ..PipelineSettings::rest(ConversionMode::Negative, false) }
}

fn density(original: &Path) -> f32 {
    read(original, false).unwrap().settings.density
}

/// The density the sidecar's file holds, unserved: what the disk has, whatever edits are kept for the hand.
fn filed(original: &Path) -> f32 {
    crate::document::decode(&std::fs::read(url_for(original)).unwrap()).unwrap().settings.density
}

/// A disk that lays each write once its gate opens, one opening a write, and tells each density it laid.
fn gated() -> (Arc<Disk>, mpsc::Sender<()>, mpsc::Receiver<f32>) {
    let (open, gate) = mpsc::channel::<()>();
    let (told, laid) = mpsc::channel();
    let (gate, told) = (Mutex::new(gate), Mutex::new(told));
    let disk: Arc<Disk> = Arc::new(move |s: &Snapshot| {
        let _ = lock(&gate).recv();
        let _ = lock(&told).send(s.settings.density);
        land(s)
    });
    (disk, open, laid)
}

/// Waits until `writer` lays a write of a volume, the boot disk's for `None`.
fn laying(writer: &Writer, volume: Option<&str>) {
    while !writer.under_way().iter().any(|s| s.volume.as_deref() == volume) {
        std::thread::yield_now();
    }
}

/// A photo's newest settings replace its write still waiting, and a write posted while one is laid is laid after it.
#[test]
fn the_newest_settings_win_and_one_posted_while_another_is_laid_comes_after_it() {
    let dir = folder("newest");
    let (a, b) = (photo(&dir, "A.tif"), photo(&dir, "B.tif"));
    let (disk, open, laid) = gated();
    let writer = Writer::on(disk, |_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.3)));
    laying(&writer, None);
    writer.post(Snapshot::new(a.clone(), edited(0.4)));
    writer.post(Snapshot::new(a.clone(), edited(0.5)));
    assert_eq!(density(&a), 0.5, "a read gives the newest posted");
    // Twin: another photo's write is its own, never replaced by A's.
    writer.post(Snapshot::new(b.clone(), edited(0.7)));
    for _ in 0..3 {
        open.send(()).unwrap();
    }
    writer.settle(&[&a, &b]);
    assert_eq!(laid.try_iter().collect::<Vec<_>>(), [0.3, 0.5, 0.7], "0.4 gave way to 0.5, laid after the write under way");
    assert_eq!((filed(&a), filed(&b)), (0.5, 0.7));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A post returns at once; a volume that does not answer holds its own writes alone, and a read meanwhile gives the
/// settings posted. A write made on the calling thread would wait on the silent disk.
#[test]
fn a_post_returns_at_once_and_a_silent_volume_holds_only_its_own() {
    let dir = folder("silent");
    let (quiet, heard) = (photo(&dir, "quiet.tif"), photo(&dir, "heard.tif"));
    let (gate, open, _) = gated();
    let silent = quiet.clone();
    let disk: Arc<Disk> = Arc::new(move |s: &Snapshot| if s.original == silent { gate(s) } else { land(s) });
    let writer = Writer::on(disk, move |p| (p.file_name()? == "quiet.tif").then(|| "silent".to_owned()), || {});
    writer.post(Snapshot::new(quiet.clone(), edited(0.4)));
    assert_eq!(density(&quiet), 0.4, "a read lays the newest write posted over the file's");
    writer.post(Snapshot::new(heard.clone(), edited(0.5)));
    writer.settle(&[&heard]);
    assert_eq!(filed(&heard), 0.5, "another volume writes while one is silent");
    laying(&writer, Some("silent"));
    assert!(writer.busy(Duration::MAX) && !writer.busy(Duration::ZERO), "a write under way is busy until its disk is silent");
    let stall = writer.under_way().into_iter().find(|s| s.volume.as_deref() == Some("silent")).unwrap();
    assert_eq!(stall.originals, std::slice::from_ref(&quiet), "the silent disk names the photo it holds");
    writer.drain(Duration::from_millis(50));
    // Twin: a drain that waits on every disk is held by the silent one.
    let (drained, gone) = mpsc::channel();
    let waiting = writer.clone();
    std::thread::spawn(move || {
        waiting.drain(Duration::MAX);
        let _ = drained.send(());
    });
    assert!(gone.recv_timeout(Duration::from_millis(300)).is_err(), "a drain past no silence waits for the disk");
    let (done, finished) = mpsc::channel();
    let path = quiet.clone();
    std::thread::spawn(move || done.send(crate::sidecar::write(&edited(0.6), &path, WriteOptions::default()).is_ok()).unwrap());
    // Twin: a write on the calling thread waits for the silent disk.
    assert!(finished.recv_timeout(Duration::from_millis(300)).is_err(), "a synchronous write is held");
    open.send(()).unwrap();
    assert_eq!(finished.recv_timeout(Duration::from_secs(5)), Ok(true));
    assert_eq!(filed(&quiet), 0.6, "the write made after the post lies over it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A gesture's thread laying a photo's write while the volume's writer lays an older one of it waits, and its own lands
/// after: the two land in the order they were posted.
#[test]
fn a_gesture_s_write_and_the_open_photo_s_land_in_the_order_posted() {
    let dir = folder("order");
    let a = photo(&dir, "A.tif");
    let (disk, open, _) = gated();
    let writer = Writer::on(disk, |_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.4)));
    laying(&writer, None);
    writer.post(Snapshot::new(a.clone(), edited(0.6)));
    let (here, path) = (writer.clone(), a.clone());
    let gesture = std::thread::spawn(move || here.land_here(&path));
    open.send(()).unwrap();
    open.send(()).unwrap();
    gesture.join().unwrap();
    assert_eq!(filed(&a), 0.6, "the gesture's write, posted last, lands last");
    // Twin: the gesture's write posted first, the open photo's after it, the open photo's lands last.
    writer.post(Snapshot::new(a.clone(), edited(0.7)));
    let (here, path) = (writer.clone(), a.clone());
    let gesture = std::thread::spawn(move || here.land_here(&path));
    laying(&writer, None);
    writer.post(Snapshot::new(a.clone(), edited(0.2)));
    open.send(()).unwrap();
    open.send(()).unwrap();
    gesture.join().unwrap();
    writer.settle(&[&a]);
    assert_eq!(filed(&a), 0.2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A write landing while its photo's sidecar is read leaves its slot before the read looks there: the slot as posted
/// before the read stands in for the file read. Twin: the slot looked at after the file alone gives the file as it was.
#[test]
fn a_read_across_a_write_s_landing_gives_the_settings_posted_before_it() {
    let dir = folder("read-across");
    let a = photo(&dir, "A.tif");
    crate::sidecar::write(&edited(0.3), &a, WriteOptions::default()).unwrap();
    let (disk, open, laid) = gated();
    let writer = Writer::on(disk, |_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.5)));
    laying(&writer, None);
    // `read`'s steps, the write landing between its file and its look at the slot.
    let posted = pending::waiting(&a);
    let file = crate::sidecar::read_stored(&a, false).unwrap();
    open.send(()).unwrap();
    assert_eq!(laid.recv().unwrap(), 0.5);
    writer.settle(&[&a]);
    let served = |posted| crate::sidecar::served(Ok(file.clone()), &a, posted).unwrap().settings.density;
    assert_eq!(served(posted), 0.5, "the read gives the write posted before it");
    assert_eq!(served(None), 0.3, "twin: the file as it was, the slot gone");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A write posted after a photo's read began and landed before the read is laid has left its slot: the watch begun
/// before the read lays it. Twin: the slot alone gives the file as the read found it.
#[test]
fn a_write_landed_between_a_read_and_its_laying_is_laid_through_the_watch() {
    let dir = folder("watched");
    let a = photo(&dir, "A.tif");
    crate::sidecar::write(&edited(0.3), &a, WriteOptions::default()).unwrap();
    let (watch, now) = (pending::watch(&a), stamp(&a));
    let file = crate::sidecar::read_stored(&a, false).unwrap();
    let writer = Writer::new(|_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.5)).made_over(now));
    writer.settle(&[&a]);
    assert!(pending::served(&a).is_none() && filed(&a) == 0.5, "the write landed, its slot gone");
    let laid = |read| crate::sidecar::served_as(read, &a, now).unwrap().settings.density;
    assert_eq!(laid(crate::sidecar::since(Ok(file.clone()), &watch, now)), 0.5, "the read lays the write posted since");
    assert_eq!(laid(Ok(file)), 0.3, "twin: the slot alone gives the file as it was read");
    crate::sidecar::write(&edited(0.7), &a, WriteOptions::default()).unwrap();
    assert_eq!(watch.posted(now).map(|s| s.settings.density), Some(0.7), "a write made on the spot since is the newest");
    drop(watch);
    let late = pending::watch(&a);
    assert_eq!(late.posted(now), None, "a watch begun after the write sees none of it");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A disk refusing the first write it is handed, then laying every other.
fn refusing_once() -> Arc<Disk> {
    let refused = std::sync::atomic::AtomicBool::new(false);
    Arc::new(move |s: &Snapshot| {
        if refused.swap(true, Ordering::Relaxed) { land(s) } else { Outcome::Refused("The disk is full.".to_owned()) }
    })
}

/// A refused write keeps its edits for the hand, read as the photo's meanwhile; a discard drops them, a retry lays them.
#[test]
fn a_refused_write_is_kept_until_a_retry_lays_it_or_a_discard_drops_it() {
    let dir = folder("kept");
    let a = photo(&dir, "A.tif");
    let writer = Writer::on(refusing_once(), |_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.4)));
    writer.settle(&[&a]);
    let kept = writer.kept();
    assert_eq!(kept.iter().map(|k| (k.snapshot.settings.density, k.refusal.clone())).collect::<Vec<_>>(), [(0.4, Outcome::Refused("The disk is full.".into()))]);
    assert_eq!((density(&a), url_for(&a).exists()), (0.4, false), "read as the photo's, on no disk");
    writer.discard(&a, None);
    assert!(writer.kept().is_empty() && pending::served(&a).is_none(), "dropped, the photo reads as its disk holds it");
    // Twin: kept again, a retry lays them.
    let writer = Writer::on(refusing_once(), |_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.5)));
    writer.settle(&[&a]);
    writer.retry(&a, None);
    writer.settle(&[&a]);
    assert!(writer.kept().is_empty());
    assert_eq!(filed(&a), 0.5);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Edits kept while their photo's disk was away follow the photo moved, and land where it went.
#[test]
fn a_write_follows_its_photo_moved_and_lands_where_it_went() {
    let dir = folder("follow");
    let (a, moved) = (dir.join("A.tif"), dir.join("Moved").join("A.tif"));
    let writer = Writer::on(Arc::new(land), |_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.4)));
    writer.settle(&[&a]);
    assert_eq!(writer.kept().first().map(|k| k.refusal.clone()), Some(Outcome::Away), "no photo there yet");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::write(&moved, b"A").unwrap();
    let (from, to) = (a.clone(), moved.clone());
    writer.follow(&|p| (p == from).then(|| to.clone()));
    writer.settle(&[&moved]);
    assert!(writer.kept().is_empty());
    assert_eq!(filed(&moved), 0.4);
    // Twin: not followed, the edits stay kept for the path the photo left.
    writer.post(Snapshot::new(a.clone(), edited(0.6)));
    writer.settle(&[&a]);
    assert_eq!(writer.kept().iter().map(|k| k.snapshot.original.clone()).collect::<Vec<_>>(), std::slice::from_ref(&a));
    writer.discard(&a, None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A move waits for the writes posted under its folders, which land before it, and for none beside them.
#[test]
fn a_move_settles_the_writes_under_its_folders_first() {
    let dir = folder("settle-under");
    let (roll, beside) = (dir.join("Roll"), dir.join("Beside"));
    for f in [&roll, &beside] {
        std::fs::create_dir_all(f).unwrap();
    }
    let (a, b) = (photo(&roll, "A.tif"), photo(&beside, "B.tif"));
    let (disk, open, _) = gated();
    let writer = Writer::on(disk, |_| None, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.4)));
    writer.post(Snapshot::new(b.clone(), edited(0.5)));
    // Twin: a move of another folder waits for none of them.
    pending::settle_under(&[&dir.join("Elsewhere")]);
    let (done, moved) = mpsc::channel();
    let (moving, read) = (roll.clone(), a.clone());
    std::thread::spawn(move || {
        pending::settle_under(&[&moving]);
        let _ = done.send(url_for(&read).exists().then(|| filed(&read)));
    });
    assert!(moved.recv_timeout(Duration::from_millis(300)).is_err(), "the move waits for the write under its folder");
    open.send(()).unwrap();
    assert_eq!(moved.recv_timeout(Duration::from_secs(5)), Ok(Some(0.4)), "the write landed before the move goes");
    open.send(()).unwrap();
    writer.settle(&[&b]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A write taken off its volume's queue counts under way from that instant: a drain never returns between the two, even
/// where the writer's thread would be held there.
#[test]
fn a_drain_never_returns_while_a_write_leaves_its_queue_for_the_disk() {
    let dir = folder("drain-gap");
    let a = photo(&dir, "A.tif");
    #[derive(Debug, PartialEq)]
    enum Seen {
        Held,
        Called,
    }
    let (seen, heard) = mpsc::channel();
    let (free, freed) = mpsc::channel::<()>();
    let (to_disk, freed) = (Mutex::new(seen.clone()), Mutex::new(freed));
    let disk: Arc<Disk> = Arc::new(move |s: &Snapshot| {
        let _ = lock(&to_disk).send(Seen::Called);
        land(s)
    });
    let to_held = Mutex::new(seen);
    let volume_of = move |_: &Path| {
        if std::thread::current().name() == Some("sidecar writes") {
            let _ = lock(&to_held).send(Seen::Held);
            let _ = lock(&freed).recv_timeout(Duration::from_secs(3));
        }
        None
    };
    let writer = Writer::on(disk, volume_of, || {});
    writer.post(Snapshot::new(a.clone(), edited(0.4)));
    let first = heard.recv_timeout(Duration::from_secs(5)).unwrap();
    writer.drain(Duration::from_secs(2));
    let called = first == Seen::Called || heard.try_iter().any(|s| s == Seen::Called);
    drop(free);
    assert!(called, "the drain returned before the disk was called");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Edits made over one file never land on another at its path, a disk of the same name: refused as another's and kept,
/// the other file read as its own; the same file back takes them.
#[test]
fn edits_made_over_one_file_never_land_on_another_at_its_path() {
    let dir = folder("another");
    let (a, away) = (photo(&dir, "A.tif"), dir.join("A away.tif"));
    let made_over = stamp(&a);
    let writer = Writer::on(Arc::new(land), |_| None, || {});
    std::fs::rename(&a, &away).unwrap();
    std::fs::write(&a, b"another photo of the same name").unwrap();
    crate::sidecar::write(&edited(0.2), &a, WriteOptions::default()).unwrap();
    writer.post(Snapshot::new(a.clone(), edited(0.4)).made_over(made_over));
    writer.settle(&[&a]);
    assert_eq!(writer.kept().iter().map(|k| k.refusal.clone()).collect::<Vec<_>>(), [Outcome::Another], "kept, the refusal said");
    assert_eq!((filed(&a), density(&a)), (0.2, 0.2), "the other file's sidecar untouched, read as its own");
    writer.retry(&a, made_over);
    writer.settle(&[&a]);
    assert_eq!((writer.kept().len(), filed(&a)), (1, 0.2), "a retry over the other file lays nothing");
    // Twin: the same file back, a retry lays the edits.
    std::fs::remove_file(&a).unwrap();
    std::fs::rename(&away, &a).unwrap();
    writer.retry(&a, made_over);
    writer.settle(&[&a]);
    assert!(writer.kept().is_empty());
    assert_eq!(filed(&a), 0.4);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A photo moved onto the path of an original out of sight whose edits are kept leaves them kept beside its own, listed
/// for the hand and never laid over it.
#[test]
fn a_photo_moved_where_another_s_edits_are_kept_leaves_them_kept() {
    let dir = folder("displaced");
    let (gone, b) = (dir.join("A.tif"), photo(&dir, "B.tif"));
    let refused = std::sync::atomic::AtomicBool::new(false);
    let refuses = b.clone();
    let disk: Arc<Disk> = Arc::new(move |s: &Snapshot| match s.original == refuses && !refused.swap(true, Ordering::Relaxed) {
        true => Outcome::Refused("The disk is full.".to_owned()),
        false => land(s),
    });
    let writer = Writer::on(disk, |_| None, || {});
    writer.post(Snapshot::new(gone.clone(), edited(0.3)).made_over(Some((7, None))));
    writer.post(Snapshot::new(b.clone(), edited(0.5)).made_over(stamp(&b)));
    writer.settle(&[&gone, &b]);
    std::fs::rename(&b, &gone).unwrap();
    let (from, to) = (b.clone(), gone.clone());
    writer.follow(&|p| (p == from).then(|| to.clone()));
    let kept = |w: &Writer| w.kept().iter().map(|k| (k.snapshot.settings.density, k.refusal.clone())).collect::<Vec<_>>();
    assert_eq!(kept(&writer), [(0.3, Outcome::Away), (0.5, Outcome::Refused("The disk is full.".into()))], "both kept, oldest first");
    writer.retry(&gone, Some((7, None)));
    writer.retry(&gone, stamp(&gone));
    writer.settle(&[&gone]);
    assert_eq!(kept(&writer), [(0.3, Outcome::Another)], "B's lands where it went, A's stays kept for its own file");
    assert_eq!(filed(&gone), 0.5);
    writer.discard(&gone, Some((7, None)));
    let _ = std::fs::remove_dir_all(&dir);
}

mod versions;
