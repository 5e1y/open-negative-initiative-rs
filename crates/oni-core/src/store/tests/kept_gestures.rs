//! A gesture's writes go through the writer the open photo's go through, in the order posted; a move takes a photo's
//! write where its file went, and a discard leaves no copy of a photo's edits for a later write.

use super::written_off::{filed, on_disk};
use super::*;
use oni_library::history::Move;
use oni_settings::frame::RollReference;
use oni_settings::sidecar::pending;
use oni_settings::sidecar::writer::{Disk, Outcome, Snapshot, Writer, land};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};

/// What the check steers its disk by: the originals it refuses as full, and while `gate` holds one, a key a write.
#[derive(Default)]
struct Steer {
    refusing: Mutex<HashSet<String>>,
    gate: Mutex<Option<mpsc::Receiver<()>>>,
}

/// Frames a, b and c of one roll and d on none, the store open on a, its writer's disk steered by `Steer`.
fn roll(label: &str) -> (EditorStore, PathBuf, [String; 4], Writer, Arc<Steer>) {
    let dir = std::env::temp_dir().join(format!("oni-core-kept-gestures-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let paths = ["a.tif", "b.tif", "c.tif", "d.tif"].map(|n| dir.join(n).to_string_lossy().into_owned());
    let reference = RollReference { id: Id::new(), stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: None };
    let on = PipelineSettings { roll_reference: Some(reference), ..PipelineSettings::default() };
    for p in &paths {
        std::fs::write(p, p.as_bytes()).unwrap();
    }
    for p in &paths[..3] {
        sidecar::write(&on, Path::new(p), WriteOptions::default()).unwrap();
    }
    let steer = Arc::new(Steer::default());
    let steered = steer.clone();
    let disk: Arc<Disk> = Arc::new(move |s: &Snapshot| {
        if let Some(gate) = steered.gate.lock().unwrap().as_ref() {
            let _ = gate.recv();
        }
        let full = steered.refusing.lock().unwrap().contains(&*s.original.to_string_lossy());
        if full { Outcome::Refused("the disk is full".into()) } else { land(s) }
    });
    let writer = Writer::on(disk, |_| None, || {});
    let mut store = EditorStore::new(Archive::new(paths.to_vec(), |_: &Path| false));
    store.attach_writer(writer.clone());
    store.open(&paths[0]).unwrap();
    (store, dir, paths, writer, steer)
}

/// `path`'s Vignette set to 0.5 and left for `then`, its write posted.
fn left(store: &mut EditorStore, path: &str, then: &str) {
    store.open(path).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    store.open(then).unwrap();
}

/// The open frame's Texture set to 0.3 and copied, its Paste to Roll begun for a thread of its own as a gesture's is.
fn paste_begun(store: &mut EditorStore) -> super::super::Deferred {
    store.apply_at(Command::Set { knob: Knob::Texture, value: 0.3 }, 1.0);
    store.copy_settings(None, &BTreeSet::from(["texture".to_string()]));
    store.paste_to_roll_begun().off().expect("a roll to paste on")
}

/// The paste laid past the writer, on the settings a read of `path` gives.
fn pasted_past_the_writer(path: &str) {
    let pasted = Knob::Texture.set(&sidecar::read(Path::new(path), false).unwrap().settings, 0.3);
    assert_eq!(land(&Snapshot::new(path.into(), pasted)), Outcome::Saved);
}

fn looks(path: &str) -> (f32, f32) {
    let on = filed(path);
    (Knob::Vignette.get(&on), Knob::Texture.get(&on))
}

fn kept_of(store: &EditorStore, path: &str) -> Option<f32> {
    store.unsaved().into_iter().find(|u| u.path == path).map(|u| Knob::Vignette.get(&u.settings))
}

/// Paste to Roll on a gesture's thread reads a photo through the write posted as the hand left it, and lands after it
/// while the disk still lays it: the photo holds both.
#[test]
fn a_gesture_s_write_lands_after_the_photo_s_own_posted_before_it() {
    for past_the_writer in [false, true] {
        let (mut store, dir, [a, b, ..], writer, steer) = roll(if past_the_writer { "order-twin" } else { "order" });
        let (key, gate) = mpsc::channel();
        *steer.gate.lock().unwrap() = Some(gate);
        left(&mut store, &b, &a);
        while writer.under_way().is_empty() {
            std::thread::yield_now();
        }
        let deferred = paste_begun(&mut store);
        let paste = if past_the_writer {
            // Twin: the paste laid past the writer lands first, and the write under way then lies over it.
            pasted_past_the_writer(&b);
            None
        } else {
            let paste = std::thread::spawn(move || deferred.run());
            while !paste.is_finished() && pending::served(Path::new(&b)).is_none_or(|s| Knob::Texture.get(&s) != 0.3) {
                std::thread::yield_now();
            }
            Some(paste)
        };
        (0..8).for_each(|_| key.send(()).unwrap());
        if let Some(paste) = paste {
            store.land_rewrite(paste.join().unwrap());
        }
        writer.settle(&[Path::new(&a), Path::new(&b)]);
        assert_eq!(looks(&b), if past_the_writer { (0.5, 0.0) } else { (0.5, 0.3) });
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Edits a refused write kept, read by Paste to Roll, are carried by its write through the writer: it lands, and they
/// are kept no more.
#[test]
fn paste_to_roll_carries_kept_edits_through_the_writer() {
    for past_the_writer in [false, true] {
        let (mut store, dir, [a, b, c, _], writer, steer) = roll(if past_the_writer { "carried-twin" } else { "carried" });
        steer.refusing.lock().unwrap().insert(b.clone());
        left(&mut store, &b, &a);
        writer.settle(&[Path::new(&b)]);
        assert_eq!(kept_of(&store, &b), Some(0.5));
        steer.refusing.lock().unwrap().clear();
        let deferred = paste_begun(&mut store);
        if past_the_writer {
            // Twin: the carried write laid past the writer leaves the edits kept, for a write that lays them again.
            pasted_past_the_writer(&b);
        } else {
            store.land_rewrite(std::thread::spawn(move || deferred.run()).join().unwrap());
            assert!(store.failure.take().is_none(), "no frame left out");
            assert_eq!(looks(&c), (0.0, 0.3));
        }
        assert_eq!(looks(&b), (0.5, 0.3), "the paste carries the kept edits");
        assert_eq!(store.unsaved().is_empty(), !past_the_writer);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// A move takes the open photo's write where its file went, and a write that met its photo gone while it moved lands
/// there once the store follows it.
#[test]
fn a_photo_s_write_follows_its_move() {
    let (mut store, dir, [a, _, c, d], writer, _) = roll("moved");
    std::fs::create_dir_all(dir.join("moved")).unwrap();
    let to = |name: &str| dir.join("moved").join(name).to_string_lossy().into_owned();
    let went = to("d.tif");
    store.open(&d).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    std::fs::rename(&d, &went).unwrap();
    store.follow(&[Move { from: d.clone(), to: went.clone() }]);
    store.open(&a).unwrap();
    writer.settle(&[Path::new(&went)]);
    assert_eq!(looks(&went), (0.5, 0.0), "the edits land where the file went");
    assert!(!on_disk(&d));
    let carried = to("c.tif");
    store.open(&c).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.7 }, 0.0);
    for (from, to) in [(sidecar::url_for(Path::new(&c)), sidecar::url_for(Path::new(&carried))), (c.clone().into(), carried.clone().into())] {
        std::fs::rename(from, to).unwrap();
    }
    store.open(&a).unwrap();
    writer.settle(&[Path::new(&c)]);
    // Twin: not followed, the edits are kept for the path the photo left.
    assert_eq!(kept_of(&store, &c), Some(0.7), "kept as away until the move is followed");
    store.follow(&[Move { from: c.clone(), to: carried.clone() }]);
    writer.settle(&[Path::new(&carried)]);
    assert_eq!(looks(&carried), (0.7, 0.0));
    assert!(store.unsaved().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Another hand's sidecar for `path`, `value` its Vignette: another app's or another Mac's, which no write here made.
fn another_hand(path: &str, value: f32) {
    let theirs = Knob::Vignette.set(&filed(path), value);
    std::fs::write(sidecar::url_for(Path::new(path)), document::encode(&document::Document::of(theirs)).unwrap()).unwrap();
}

/// Discarding the open photo's kept edits drops every copy of them: the store posts them no more, and the photo opens
/// again on its sidecar.
#[test]
fn a_discard_drops_the_open_photo_s_edits_from_the_store_too() {
    for writer_alone in [false, true] {
        let (mut store, dir, [_, b, ..], writer, steer) = roll(if writer_alone { "discard-open-twin" } else { "discard-open" });
        steer.refusing.lock().unwrap().insert(b.clone());
        store.open(&b).unwrap();
        store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
        store.flush();
        writer.settle(&[Path::new(&b)]);
        assert_eq!(kept_of(&store, &b), Some(0.5));
        steer.refusing.lock().unwrap().clear();
        if writer_alone {
            // Twin: the writer's copy dropped alone, the store's copy of the open photo posts the edits again.
            writer.discard(Path::new(&b), oni_settings::sidecar::writer::stamp(Path::new(&b)));
        } else {
            assert!(store.discard_unsaved(std::slice::from_ref(&b)), "the open photo showed them");
        }
        store.flush();
        writer.settle(&[Path::new(&b)]);
        assert_eq!(looks(&b), if writer_alone { (0.5, 0.0) } else { (0.0, 0.0) }, "the discarded edits come back");
        assert!(store.unsaved().is_empty());
        if !writer_alone {
            store.open(&b).unwrap();
            assert_eq!(Knob::Vignette.get(store.settings()), 0.0, "the photo opens again on its sidecar");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// Discarding the kept edits of a frame open with others drops the store's copy of them too: the next step leaves that
/// frame until it opens again, so it never lays the dropped edits again.
#[test]
fn a_discard_drops_a_frame_together_s_edits_from_the_store_too() {
    for writer_alone in [false, true] {
        let (mut store, dir, [_, b, ..], writer, steer) = roll(if writer_alone { "discard-together-twin" } else { "discard-together" });
        assert!(joined(&mut store, std::slice::from_ref(&b)));
        steer.refusing.lock().unwrap().insert(b.clone());
        store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.4 }, 0.0);
        store.flush();
        writer.settle(&[Path::new(&b)]);
        assert_eq!(kept_of(&store, &b), Some(0.4));
        steer.refusing.lock().unwrap().clear();
        if writer_alone {
            // Twin: the writer's copy dropped alone, the store's copy of the frame together takes the next step.
            writer.discard(Path::new(&b), oni_settings::sidecar::writer::stamp(Path::new(&b)));
        } else {
            store.discard_unsaved(std::slice::from_ref(&b));
        }
        another_hand(&b, 0.7);
        store.apply_at(Command::Set { knob: Knob::Texture, value: 0.3 }, 1.0);
        store.flush();
        writer.settle(&[Path::new(&b)]);
        assert_eq!(looks(&b), if writer_alone { (0.4, 0.3) } else { (0.7, 0.0) }, "the other hand's sidecar stands");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
