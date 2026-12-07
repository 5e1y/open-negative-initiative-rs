use super::*;
use crate::fields::Field;
use crate::knob::Knob;

/// What a gesture leaves with the open frame: its undo steps, its kept edits, its moves.
mod digital;
mod history_list;
mod kept;
mod kept_gestures;
mod lighting;
mod manual;
mod modes;
mod narrowed;
mod one_history;
mod one_path;
mod reset_reach;
mod rolls_queued;
mod rows_roll;
mod slides;
mod together;
mod unwritten;
mod written_off;

fn fresh(label: &str) -> (EditorStore, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("oni-core-store-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let frame = dir.join("frame.tif").to_string_lossy().into_owned();
    std::fs::write(&frame, b"").unwrap();
    let mut store = EditorStore::new(Archive::new(vec![frame.clone()], |_: &Path| false));
    store.open(&frame).unwrap();
    (store, dir)
}

#[test]
fn a_notch_reports_its_field_once_and_an_unmoved_value_reports_nothing() {
    let (mut store, dir) = fresh("changes");
    store.take_changes();
    let revision = store.revision();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    assert_eq!(store.take_changes().iter().collect::<Vec<_>>(), vec![Field::Vignette]);
    assert!(store.take_changes().is_empty());
    assert_eq!(store.revision(), revision + 1);
    // Twin: the same value again moves nothing, bumps nothing and opens no step.
    let applied = store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 5.0);
    assert!(applied.changed.is_empty() && store.take_changes().is_empty());
    assert_eq!(store.revision(), revision + 1);
    store.undo();
    assert!(!store.can_undo());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two presses on two settings, the second landing `gap` seconds after the first lifts.
fn two_presses(store: &mut EditorStore, gap: f64) {
    store.hold();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    store.release_deferred_at(0.1);
    let pressed = 0.1 + gap;
    let _ = store.settle_if_due_at(pressed);
    store.hold();
    store.apply_at(Command::Set { knob: Knob::Texture, value: 0.3 }, pressed);
    store.release_deferred_at(pressed + 0.05);
    assert!(store.settle_if_due_at(pressed + 0.05 + SETTLE_DELAY - 0.01).is_some(), "still waiting");
    assert_eq!(store.settle_if_due_at(pressed + 0.05 + SETTLE_DELAY + 0.01), None);
}

#[test]
fn a_press_within_the_settle_delay_joins_the_step_before_it() {
    let (mut store, dir) = fresh("settle");
    let rest = (Knob::Vignette.get(store.settings()), Knob::Texture.get(store.settings()));
    two_presses(&mut store, 0.1);
    store.undo();
    assert_eq!((Knob::Vignette.get(store.settings()), Knob::Texture.get(store.settings())), rest, "one step for both presses");
    assert!(!store.can_undo());
    // Twin: the second press after the delay makes a step of its own.
    let (mut apart, dir2) = fresh("settle-apart");
    two_presses(&mut apart, SETTLE_DELAY + 0.05);
    apart.undo();
    assert_eq!((Knob::Vignette.get(apart.settings()), Knob::Texture.get(apart.settings())), (0.5, rest.1));
    assert!(apart.can_undo());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

#[test]
fn an_unheld_change_moves_the_waiting_step_on_and_a_plain_release_records_it() {
    let (mut store, dir) = fresh("settle-moved");
    store.hold();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    store.release_deferred_at(0.0);
    store.apply_at(Command::Set { knob: Knob::Texture, value: 0.3 }, 0.1);
    assert!(store.settle_if_due_at(0.2).is_some(), "the key's change restarted the delay");
    assert!(!store.can_undo(), "twin: nothing recorded before the delay");
    // An open or a slider's release records what waits, so it never reaches the next frame.
    store.release_at(0.2);
    assert!(store.can_undo());
    assert_eq!(store.settle_if_due_at(1.0), None);
    store.undo();
    assert!(!store.can_undo(), "both edits are one step");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The remembered flat-field sliders are where the frame's steps start, as `History(opened)` does.
#[test]
fn an_adjusted_opening_starts_the_history_on_the_adjusted_settings() {
    let (mut store, dir) = fresh("adjusted");
    let frame = dir.join("frame.tif").to_string_lossy().into_owned();
    store.open_adjusted(&frame, |s| s.flat_field.temperature = 0.4).unwrap();
    assert_eq!(store.settings().flat_field.temperature, 0.4);
    assert!(!store.can_undo(), "the adjustment is no step of its own");
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    store.undo();
    assert_eq!(store.settings().flat_field.temperature, 0.4, "an undo lands on the adjusted opening");
    // Twin: a plain opening of another frame reads its sidecar as it stands.
    std::fs::write(dir.join("other.tif"), b"").unwrap();
    store.open(&dir.join("other.tif").to_string_lossy()).unwrap();
    assert_eq!(store.settings().flat_field.temperature, 0.0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_untouched_frame_gains_no_sidecar_and_a_written_edit_keeps_one() {
    let (mut store, dir) = fresh("flush");
    let written = sidecar::url_for(&dir.join("frame.tif"));
    store.flush();
    assert!(!written.exists());
    assert!(!store.kept(), "an untouched frame has no sidecar holding its settings");
    store.apply_at(Command::Step { knob: Knob::Texture, by: 0.4 }, 0.0);
    assert!(!written.exists(), "an edit writes nothing by itself");
    assert!(!store.kept(), "an edit not written yet is not kept");
    store.flush();
    assert!(written.exists());
    assert!(store.kept());
    // Twin: the next edit is not kept until its own write.
    store.apply_at(Command::Step { knob: Knob::Texture, by: 0.4 }, 2.0);
    assert!(!store.kept());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_roll_set_on_its_frames_writes_the_others_at_once_keeps_their_dates_and_undoes_as_one_step() {
    let dir = std::env::temp_dir().join(format!("oni-core-store-film-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let [a, b, c] = ["a.tif", "b.tif", "c.tif"].map(|n| dir.join(n).to_string_lossy().into_owned());
    std::fs::write(&a, b"").unwrap();
    for p in [&b, &c] {
        std::fs::write(p, b"").unwrap();
        sidecar::write(&PipelineSettings::default(), Path::new(p), WriteOptions::default()).unwrap();
    }
    let stamp = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
    std::fs::File::options().write(true).open(sidecar::url_for(Path::new(&b))).unwrap().set_modified(stamp).unwrap();
    let mut store = EditorStore::new(Archive::new(vec![a.clone(), b.clone(), c.clone()], |_: &Path| false));
    store.open(&a).unwrap();
    let film = oni_settings::Film::new("Roll 3");
    let read = |p: &str| sidecar::read(Path::new(p), false).unwrap().settings.film;
    assert_eq!(store.set_film(&[a.clone(), b.clone()], Some(film.clone()), "Rename Roll"), 2);
    assert_eq!(store.settings().film.as_ref(), Some(&film), "the open frame takes it in memory");
    assert!(!sidecar::url_for(Path::new(&a)).exists(), "and writes it at rest, not at once");
    assert_eq!(read(&b), Some(film.clone()));
    let kept = std::fs::metadata(sidecar::url_for(Path::new(&b))).unwrap().modified().unwrap();
    assert_eq!(kept, stamp, "the revision holds, so the thumbnail key does");
    assert_eq!(read(&c), None, "twin: a frame not named keeps its roll");
    assert_eq!(store.history().undo_label(), Some("Rename Roll"));
    assert_eq!(store.set_film(std::slice::from_ref(&b), Some(film.clone()), "Rename Roll"), 0, "an unchanged roll writes nothing");
    store.undo();
    assert_eq!(read(&b), None, "one undo takes the others back");
    // Twin: `None` ungroups.
    store.set_film(std::slice::from_ref(&b), Some(film.clone()), "Set Film Stock");
    store.set_film(std::slice::from_ref(&b), None, "Ungroup");
    assert_eq!(read(&b), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_roll_made_with_its_stock_writes_the_marker_and_the_measured_dyes_and_undoes_as_one_step() {
    use oni_settings::DyeSet;
    let dir = std::env::temp_dir().join(format!("oni-core-store-dyes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let roll = dir.join("Roll");
    std::fs::create_dir_all(&roll).unwrap();
    let frames: Vec<String> = ["a.tif", "b.tif", "c.tif"].iter().map(|n| roll.join(n).to_string_lossy().into_owned()).collect();
    let outside = dir.join("d.tif").to_string_lossy().into_owned();
    let fuji = PipelineSettings { dye_set: DyeSet::of("fujifilm-xtra-400"), ..PipelineSettings::default() };
    for p in frames.iter().chain([&outside]) {
        std::fs::write(p, b"").unwrap();
        sidecar::write(&fuji, Path::new(p), WriteOptions::default()).unwrap();
    }
    let mut all = frames.clone();
    all.push(outside.clone());
    let mut store = EditorStore::new(Archive::new(all, |_: &Path| false));
    let family = |p: &str| sidecar::read(Path::new(p), false).unwrap().settings.dye_set;
    let folder = roll.to_string_lossy().into_owned();
    let mut film = oni_settings::Film::new("2026-09-14");
    film.stock = Some("kodak-portra".into());
    let marker = Marker { folder: folder.clone(), before: None, after: Some(film.clone()) };
    let dyes = oni_settings::dyes::dye_set("kodak-portra");
    let laid = store.lay_roll(&frames, Some(marker), move |s| s.dye_set = dyes.unwrap_or(s.dye_set), "Make a Roll");
    assert_eq!(laid, 3);
    assert!(frames.iter().all(|p| family(p) == DyeSet::of("kodak-portra-400")), "Portra writes its dyes on every frame");
    assert_eq!(family(&outside), DyeSet::of("fujifilm-xtra-400"), "twin: a frame outside the roll keeps its own");
    assert_eq!(oni_library::folders::roll(&folder), Some(film.clone()));
    assert_eq!(store.marked.take(), Some((folder.clone(), Some(film.clone()))));
    assert_eq!(store.history().undo_label(), Some("Make a Roll"));
    store.undo();
    assert!(frames.iter().all(|p| family(p) == DyeSet::of("fujifilm-xtra-400")), "one undo gives every set back");
    assert_eq!(oni_library::folders::roll(&folder), None, "and takes the marker away");
    assert_eq!(store.marked.take(), Some((folder.clone(), None)));
    assert!(!store.history().can_undo(), "one step");
    store.redo();
    assert_eq!(oni_library::folders::roll(&folder), Some(film.clone()));

    // A black-and-white stock writes the marker alone, every set kept.
    let mut hp5 = film.clone();
    hp5.stock = Some("ilford-hp5".into());
    let dyes = oni_settings::dyes::dye_set("ilford-hp5");
    let marker = Marker { folder: folder.clone(), before: Some(film.clone()), after: Some(hp5.clone()) };
    assert_eq!(store.lay_roll(&frames, Some(marker), move |s| s.dye_set = dyes.unwrap_or(s.dye_set), "Set Film Stock"), 0);
    assert!(frames.iter().all(|p| family(p) == DyeSet::of("kodak-portra-400")));
    assert_eq!(oni_library::folders::roll(&folder), Some(hp5));
    store.undo();
    assert_eq!(oni_library::folders::roll(&folder), Some(film), "the marker alone is a step too");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_medal_laid_on_several_photos_undoes_as_one_step_to_each_one_s_own() {
    use oni_settings::Medal;
    let dir = std::env::temp_dir().join(format!("oni-core-store-medals-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let [a, b] = ["a.tif", "b.tif"].map(|n| dir.join(n).to_string_lossy().into_owned());
    for p in [&a, &b] {
        std::fs::write(p, b"").unwrap();
    }
    let medal = |p: &str| sidecar::read(Path::new(p), false).unwrap().label;
    let mut store = EditorStore::new(Archive::new(vec![a.clone(), b.clone()], |_: &Path| false));
    store.lay_medal(std::slice::from_ref(&b), Medal::Bronze);
    let written = store.lay_medal(&[a.clone(), b.clone()], Medal::Gold);
    assert_eq!(written.len(), 2, "both photos labelled");
    assert_eq!((medal(&a), medal(&b)), (Medal::Gold, Medal::Gold));
    assert_eq!(store.history().undo_label(), Some("Medal on 2 photos"));
    store.undo();
    assert_eq!((medal(&a), medal(&b)), (Medal::None, Medal::Bronze), "each photo gets its own medal back");
    store.redo();
    assert_eq!((medal(&a), medal(&b)), (Medal::Gold, Medal::Gold));
    // Twin: the medal both already wear opens no step, so undo reaches the one before.
    store.lay_medal(&[a.clone(), b.clone()], Medal::Gold);
    assert_eq!(store.history().undo_label(), Some("Medal on 2 photos"));
    store.undo();
    store.undo();
    assert_eq!(medal(&b), Medal::None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_frame_whose_original_is_gone_opens_read_only_and_writes_nothing() {
    let dir = std::env::temp_dir().join(format!("oni-core-store-gone-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // A roll on a disk that was unplugged: neither the original nor its sidecar can be seen.
    let gone = dir.join("Unplugged").join("P1.RW2").to_string_lossy().into_owned();
    let mut store = EditorStore::new(Archive::new(vec![gone.clone()], |_: &Path| true));
    let opened = store.open(&gone);
    assert_eq!(opened.map_err(|e| e.to_string()), Err(super::opening::UNREACHABLE.to_string()));
    assert!(!store.writable(), "an unreachable frame is no new photo to write");
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    assert_eq!(store.flush(), None);
    std::fs::create_dir_all(dir.join("Unplugged")).unwrap();
    store.flush();
    assert!(!sidecar::url_for(Path::new(&gone)).exists(), "the disk come back takes no sidecar from it");
    assert!(!store.kept(), "a read-only frame never says its settings are kept");
    // Twin: an original present without a sidecar is a new photo, open to edits.
    let present = dir.join("P2.RW2").to_string_lossy().into_owned();
    std::fs::write(&present, b"").unwrap();
    store.open(&present).unwrap();
    assert!(store.writable());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A frame on a disk of its own, edited, then the disk taken away as the hand opens another photo.
fn edited_then_switched(label: &str, unplug: bool) -> (EditorStore, std::path::PathBuf, String, String) {
    let dir = std::env::temp_dir().join(format!("oni-core-store-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("T7/Roll")).unwrap();
    // The archive's own spelling, `/` between names on every system, as a move is followed in.
    let a = oni_library::paths::normal(&dir.join("T7/Roll/A.tif").to_string_lossy()).into_owned();
    let b = oni_library::paths::normal(&dir.join("B.tif").to_string_lossy()).into_owned();
    std::fs::write(&a, b"a").unwrap();
    std::fs::write(&b, b"b").unwrap();
    let mut store = EditorStore::new(Archive::new(vec![a.clone(), b.clone()], |_: &Path| false));
    store.open(&a).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    if unplug {
        std::fs::rename(dir.join("T7"), dir.join("T7 away")).unwrap();
    }
    store.open(&b).unwrap();
    (store, dir, a, b)
}

#[test]
fn a_flush_refused_on_switch_keeps_the_edits_and_asks() {
    let (mut store, dir, a, b) = edited_then_switched("unsaved", true);
    let kept: Vec<_> = store.unsaved().iter().map(|u| (u.path.clone(), Knob::Vignette.get(&u.settings))).collect();
    assert_eq!(kept, [(a.clone(), 0.5)], "the edits stay in memory, and their presence is the host's cue to ask");
    assert!(!store.unsaved()[0].message.is_empty(), "with the disk's refusal");
    assert!(store.retry_unsaved(None).is_some() && store.unsaved().len() == 1, "a retry while the disk is away keeps them");
    // Opened again while away, the frame shows the kept edits, read-only and deaf to every hand.
    assert!(store.open(&a).is_err());
    assert_eq!(Knob::Vignette.get(store.settings()), 0.5);
    assert!(store.inert() && !store.writable());
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.9 }, 1.0);
    assert_eq!(Knob::Vignette.get(store.settings()), 0.5, "a hand on a frame out of sight moves nothing");
    store.open(&b).unwrap();
    assert_eq!(store.unsaved().len(), 1, "leaving it again keeps its edits");
    // A disk of the same name holding another A.tif takes none of them.
    std::fs::create_dir_all(dir.join("T7/Roll")).unwrap();
    std::fs::write(&a, b"another photo").unwrap();
    assert_eq!(store.retry_unsaved(None).as_deref(), Some(super::opening::ANOTHER));
    assert!(!sidecar::url_for(Path::new(&a)).exists() && store.unsaved().len() == 1);
    std::fs::remove_dir_all(dir.join("T7")).unwrap();
    std::fs::rename(dir.join("T7 away"), dir.join("T7")).unwrap();
    assert_eq!(store.retry_unsaved(None), None, "the disk back, the retry writes");
    assert!(store.unsaved().is_empty());
    let written = sidecar::read(Path::new(&a), false).unwrap().settings;
    assert_eq!(Knob::Vignette.get(&written), 0.5);
    // Discard drops what a refusal kept.
    store.open(&a).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.7 }, 2.0);
    std::fs::rename(dir.join("T7"), dir.join("T7 away")).unwrap();
    store.open(&b).unwrap();
    store.discard_unsaved(std::slice::from_ref(&a));
    assert!(store.unsaved().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_flush_taken_on_switch_stays_silent() {
    // Twin: the disk there, the write takes the edits and nothing is kept to ask about.
    let (store, dir, a, _) = edited_then_switched("saved", false);
    assert!(store.unsaved().is_empty() && !store.inert());
    let written = sidecar::read(Path::new(&a), false).unwrap().settings;
    assert_eq!(Knob::Vignette.get(&written), 0.5);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The library's paths laid again keep every roll found, so a lay reads no sidecar; a path come or
/// gone has every roll scanned again on the next ask.
#[test]
fn a_roll_s_frames_found_outlive_a_lay_of_the_same_paths_alone() {
    let paths: Vec<String> = ["/r/a.tif", "/r/b.tif", "/r/c.tif"].iter().map(|p| p.to_string()).collect();
    let mut store = EditorStore::new(Archive::new(paths.clone(), |_: &Path| false));
    let roll = oni_settings::Id::new();
    let found = |store: &mut EditorStore| _ = store.measured.insert(roll.into(), ["/r/a.tif".to_string()].into());
    found(&mut store);
    store.set_archive_paths(paths.iter().rev().cloned().collect());
    assert!(store.measured_group(roll).is_some(), "the same paths in another order keep the roll found");
    // Twins: a path come, or one gone, has the roll scanned again.
    let mut more = paths.clone();
    more.push("/r/d.tif".into());
    store.set_archive_paths(more);
    assert!(store.measured_group(roll).is_none());
    found(&mut store);
    store.set_archive_paths(paths[..2].to_vec());
    assert!(store.measured_group(roll).is_none());
}

/// A roll asked for while another folder is laid finds none of its frames there; laid again, its
/// own folder gives them all, not what the other folder gave.
#[test]
fn a_roll_asked_for_beside_another_folder_is_found_whole_back_in_its_own() {
    let dir = std::env::temp_dir().join(format!("oni-core-store-beside-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let id = Id::new();
    let reference = oni_settings::frame::RollReference { id, stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false };
    let on_roll = PipelineSettings { roll_reference: Some(reference), ..PipelineSettings::default() };
    let laid = |name: &str, settings: &PipelineSettings| {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"").unwrap();
        sidecar::write(settings, &path, WriteOptions::default()).unwrap();
        path.to_string_lossy().into_owned()
    };
    let eight: Vec<String> = ["Roll 8/a.tif", "Roll 8/b.tif", "Roll 8/c.tif"].iter().map(|n| laid(n, &on_roll)).collect();
    let nine: Vec<String> = ["Roll 9/d.tif", "Roll 9/e.tif"].iter().map(|n| laid(n, &PipelineSettings::default())).collect();
    let mut store = EditorStore::new(Archive::new(eight.clone(), |_: &Path| false));
    store.open(&eight[0]).unwrap();
    assert_eq!(store.measured_with(id).len(), 3);
    store.set_archive_paths(nine);
    assert_eq!(store.measured_with(id).len(), 1, "beside Roll 9, the open frame alone is found");
    store.set_archive_paths(eight);
    assert_eq!(store.measured_with(id).len(), 3, "back in Roll 8, the roll is found whole");
    let _ = std::fs::remove_dir_all(&dir);
}
