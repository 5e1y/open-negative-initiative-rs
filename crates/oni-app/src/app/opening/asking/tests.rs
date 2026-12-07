//! The openings' reads: one thread a volume, the latest asked of a volume read alone, so a silent disk holds its own
//! openings and no other's, and a run of asks reads its last.

use super::*;
use oni_settings::ConversionMode;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

/// Photos A, B and C on a volume One, D on a volume Two, in a folder of the check's own; the computer that mounts them
/// as volumes, else one that knows no volume, every photo then on the boot disk.
fn roll(check: &str, volumes: bool) -> (PathBuf, Computer) {
    let root = std::env::temp_dir().join(format!("oni-opening-reads-{check}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (volume, names) in [("One", ["A.tif", "B.tif", "C.tif"].as_slice()), ("Two", ["D.tif"].as_slice())] {
        let folder = root.join("Volumes").join(volume);
        std::fs::create_dir_all(&folder).unwrap();
        for name in names {
            oni_fixtures::tiff::graded_tiff(&folder.join(name), 24, 16, 0.45);
        }
    }
    let mounted = if volumes { root.join("Volumes") } else { root.join("no volumes") };
    let computer = Computer { home: root.join("home").to_string_lossy().into_owned(), volumes: mounted.to_string_lossy().into_owned() };
    (root, computer)
}

/// `photo` asked of its volume's thread, the name it read sent to `read`.
fn ask(computer: &Computer, photo: &Path, read: &mpsc::Sender<String>) {
    let read = read.clone();
    let answer = Box::new(move |p: Option<Packet>| {
        let _ = read.send(p.map(|p| oni_library::paths::name(&p.path)).unwrap_or_default());
    });
    let posted = oni_settings::sidecar::pending::watch(photo);
    post(Job { ticket: 0, path: photo.to_string_lossy().into_owned(), posted, computer: computer.clone(), remembered: None, answer });
}

/// What `roll`'s photos answer, One silent while A's read waits on it and B, C then D are asked: what came while One was
/// silent, then what came once it answered.
fn asked(check: &str, volumes: bool) -> (Vec<String>, Vec<String>) {
    let (root, computer) = roll(check, volumes);
    let (tx, rx) = mpsc::channel();
    let silent = oni_settings::atomic::silence(&root.join("Volumes").join("One"));
    ask(&computer, &root.join("Volumes/One/A.tif"), &tx);
    let deadline = Instant::now() + Duration::from_secs(10);
    while silent.waiting() == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(silent.waiting(), 1, "A's read waits on its silent disk");
    for name in ["B.tif", "C.tif"] {
        ask(&computer, &root.join("Volumes/One").join(name), &tx);
    }
    ask(&computer, &root.join("Volumes/Two/D.tif"), &tx);
    let during: Vec<String> = rx.recv_timeout(Duration::from_millis(1500)).into_iter().collect();
    drop(silent);
    let after: Vec<String> = std::iter::from_fn(|| rx.recv_timeout(Duration::from_secs(2)).ok()).collect();
    let _ = std::fs::remove_dir_all(&root);
    (during, after)
}

/// A volume's thread reads the last photo asked of it once its disk answers, one overtaken never; another volume's photo
/// is read while the first is silent. Twin: one thread for every photo, the other volume's waits behind the silent one.
#[test]
fn a_silent_disk_holds_its_own_openings_alone_and_reads_the_last_asked() {
    let (during, after) = asked("volumes", true);
    assert_eq!(during, ["D.tif"], "the other volume's photo is read while One is silent");
    assert_eq!(after, ["A.tif", "C.tif"], "One reads the read under way, then the last asked; B, overtaken, never");
    let (during, after) = asked("one-reader", false);
    assert!(during.is_empty(), "twin: one thread for every disk, D waits behind the silent read");
    assert_eq!(after, ["A.tif", "D.tif"], "twin: D overtook B and C on the one thread");
}

/// An opening reads its photo once, its route giving whether it decodes through the mosaic, and whether its roll was
/// prepared; an original out of sight still says so from the sidecar beside it.
#[test]
fn an_opening_reads_its_photo_once_and_an_absent_one_still_says_its_roll() {
    let (root, computer) = roll("packet", true);
    let a = root.join("Volumes/One/A.tif");
    let packet = |ticket| read(ticket, a.to_string_lossy().into_owned(), &computer, None, oni_settings::sidecar::pending::watch(&a));
    let fresh = packet(1);
    assert!(fresh.read.stamp.is_some() && !fresh.read.mosaic && fresh.missing.is_none());
    assert!(!fresh.editable, "a photo of a roll never prepared");
    let mut prepared = PipelineSettings::rest(ConversionMode::Negative, false);
    let id = oni_settings::Id::new();
    prepared.roll_reference = Some(oni_settings::frame::RollReference { id, stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3],
        base: None, median: None, awaiting_base: false, camera_channels: false });
    let write = |s: &PipelineSettings| oni_settings::sidecar::write(s, &a, oni_settings::sidecar::WriteOptions::default()).unwrap();
    write(&prepared);
    assert!(packet(2).editable, "twin: its roll prepared, it opens");
    // Out of sight, its sidecar beside it still says whether its roll was prepared.
    let kept = std::fs::read(&a).unwrap();
    std::fs::remove_file(&a).unwrap();
    let gone = packet(3);
    assert!(gone.read.stamp.is_none() && gone.missing.is_some());
    assert!(gone.editable, "out of sight, its roll prepared");
    std::fs::write(&a, kept).unwrap();
    write(&PipelineSettings::rest(ConversionMode::Negative, false));
    std::fs::remove_file(&a).unwrap();
    assert!(!packet(4).editable, "twin: out of sight, its roll never prepared");
    let _ = std::fs::remove_dir_all(&root);
}

/// A write posted for a photo after its opening was asked and landed before the opening is laid has left its slot: the
/// opening's watch lays it. Twin: a read watching nothing opens on the sidecar as it was read.
#[test]
fn a_write_landed_before_an_opening_is_laid_reaches_the_photo() {
    let (root, computer) = roll("posted", true);
    let a = root.join("Volumes/One/A.tif");
    let path = a.to_string_lossy().into_owned();
    let at = |density| PipelineSettings { density, ..PipelineSettings::rest(ConversionMode::Negative, false) };
    oni_settings::sidecar::write(&at(0.3), &a, oni_settings::sidecar::WriteOptions::default()).unwrap();
    let watched = read(1, path.clone(), &computer, None, oni_settings::sidecar::pending::watch(&a));
    let unwatched = Read::of(&path, false);
    let writer = oni_settings::sidecar::writer::Writer::new(|_| None, || {});
    writer.post(oni_settings::sidecar::writer::Snapshot::new(a.clone(), at(0.5)).made_over(watched.read.stamp));
    writer.settle(&[&a]);
    let opened = |read: Read| {
        let mut store = oni_core::EditorStore::new(oni_core::Archive::new(vec![path.clone()], oni_decode::decodes_via_mosaic));
        store.open_read(&path, read, |_| {}).unwrap();
        store.settings().density
    };
    assert_eq!(opened(watched.read), 0.5, "the write landed since the ask reaches the photo");
    assert_eq!(opened(unwatched), 0.3, "twin: the read alone holds the sidecar as it was read");
    let _ = std::fs::remove_dir_all(&root);
}
