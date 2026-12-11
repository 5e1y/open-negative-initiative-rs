use super::*;
use oni_library::history::Move;

fn read(path: &str) -> PipelineSettings {
    sidecar::read(Path::new(path), false).unwrap().settings
}

fn vignetted(stops: f32) -> PipelineSettings {
    let mut s = PipelineSettings::default();
    s.vignette.stops = stops;
    s
}

/// A paste on the open frame from the gallery, its undo when `undone`, then an edit and its undo in
/// the editor; the vignette the frame is left with.
fn pasted_then_edited(label: &str, undone: bool) -> f32 {
    let (mut store, dir) = fresh(label);
    let frame = dir.join("frame.tif").to_string_lossy().into_owned();
    let rest = Knob::Vignette.get(store.settings());
    store.board.settings = Some(oni_settings::document::encode_settings(&vignetted(-0.7)).unwrap());
    assert_eq!(store.paste_settings(std::slice::from_ref(&frame)), 1);
    assert_eq!(Knob::Vignette.get(store.settings()), -0.7);
    if undone {
        store.undo();
        assert_eq!(Knob::Vignette.get(store.settings()), rest, "the undo lays the frame back");
    }
    store.apply_at(Command::Set { knob: Knob::Texture, value: 0.3 }, 10.0);
    store.undo();
    assert_eq!(Knob::Texture.get(store.settings()), Knob::Texture.get(&PipelineSettings::default()));
    let _ = std::fs::remove_dir_all(&dir);
    Knob::Vignette.get(store.settings()) - rest
}

#[test]
fn a_paste_undone_never_comes_back_with_the_next_undo() {
    assert_eq!(pasted_then_edited("paste-undone", true), 0.0, "the frame stays at its rest");
    // Twin: the paste left standing is where the undo of the edit lands.
    assert_ne!(pasted_then_edited("paste-kept", false), 0.0);
}

/// The open frame edited, its sidecar refused when `refused`, then sent to the ONI Trash.
fn trashed_after(label: &str, refused: bool) -> (EditorStore, std::path::PathBuf, String) {
    let (mut store, dir) = fresh(label);
    let frame = dir.join("frame.tif").to_string_lossy().into_owned();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    if refused {
        // A folder where the sidecar goes: every write of it is refused, as a lock would.
        std::fs::create_dir(sidecar::url_for(Path::new(&frame))).unwrap();
    }
    store.mark_begun(std::slice::from_ref(&frame), Some(Date::now()));
    assert!(store.path().is_none(), "the frame closes as it goes");
    (store, dir, frame)
}

#[test]
fn a_frame_trashed_after_a_refused_write_keeps_its_edits_unsaved() {
    let (store, dir, frame) = trashed_after("trash-refused", true);
    let kept: Vec<_> = store.unsaved().iter().map(|u| (u.path.clone(), Knob::Vignette.get(&u.settings))).collect();
    assert_eq!(kept, [(frame, 0.5)]);
    let _ = std::fs::remove_dir_all(&dir);
    // Twin: a write taken keeps nothing back, the sidecar holding the edit.
    let (store, dir, frame) = trashed_after("trash-written", false);
    assert!(store.unsaved().is_empty());
    assert_eq!(Knob::Vignette.get(&read(&frame)), 0.5);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn edits_kept_unsaved_and_the_open_frame_follow_a_move() {
    let (mut store, dir, a, _) = edited_then_switched("follow", true);
    let spelt = |p: std::path::PathBuf| oni_library::paths::normal(&p.to_string_lossy()).into_owned();
    let moved = spelt(dir.join("T7 away/Roll/A.tif"));
    let away = Move { from: spelt(dir.join("T7")), to: spelt(dir.join("T7 away")) };
    store.follow(std::slice::from_ref(&away));
    assert_eq!(store.unsaved()[0].path, moved);
    store.open(&moved).unwrap();
    assert_eq!(Knob::Vignette.get(store.settings()), 0.5, "the moved photo opens with its edits");
    assert!(store.unsaved().is_empty(), "and takes them as its own");
    // The open frame follows too: its next write lands beside the photo where it now is.
    std::fs::rename(dir.join("T7 away"), dir.join("T7")).unwrap();
    store.follow(&[Move { from: away.to.clone(), to: away.from.clone() }]);
    assert_eq!(store.path(), Some(a.as_str()));
    store.flush();
    assert_eq!(Knob::Vignette.get(&read(&a)), 0.5);
    let _ = std::fs::remove_dir_all(&dir);
    // Twin: unfollowed, the moved photo opens without them, kept under the old path.
    let (mut store, dir, _, _) = edited_then_switched("unfollowed", true);
    let moved = spelt(dir.join("T7 away/Roll/A.tif"));
    store.open(&moved).unwrap();
    assert_eq!(Knob::Vignette.get(store.settings()), 0.0);
    assert_eq!(store.unsaved().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
