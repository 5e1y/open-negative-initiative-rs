//! The history as a list shows it for one photo: its steps in order among the other photos', where the state shown
//! stands, and a walk to any of them that is the keys' own walk.

use super::*;
use oni_library::history::Move;
use oni_settings::Medal;

/// Two fresh frames, a and b, and a store over them, none open.
fn two(label: &str) -> (EditorStore, std::path::PathBuf, String, String) {
    let dir = std::env::temp_dir().join(format!("oni-core-store-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let [a, b] = ["a.tif", "b.tif"].map(|n| dir.join(n).to_string_lossy().into_owned());
    for p in [&a, &b] {
        std::fs::write(p, b"").unwrap();
    }
    (EditorStore::new(Archive::new(vec![a.clone(), b.clone()], |_: &Path| false)), dir, a, b)
}

/// Five steps: a slider's rest on a, a medal on both, a rest on b, a rest on a, a reset of both; a stays open.
fn five(label: &str) -> (EditorStore, std::path::PathBuf, String, String) {
    let (mut store, dir, a, b) = two(label);
    let both = [a.clone(), b.clone()];
    store.open(&a).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    store.lay_medal(&both, Medal::Gold);
    store.open(&b).unwrap();
    store.apply_at(Command::Set { knob: Knob::Texture, value: 0.3 }, 1.0);
    store.open(&a).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 1.0 }, 2.0);
    store.reset_frames(&both);
    (store, dir, a, b)
}

/// Each listed step's mark, and how many of them stand done.
fn marks(store: &EditorStore, path: &str) -> (Vec<u64>, usize) {
    let listing = store.history().of(path);
    (listing.steps.iter().map(|e| e.mark).collect(), listing.done)
}

/// What the store shows and its photos hold: the open settings, each sidecar's settings and medal, the history's place.
fn state(store: &EditorStore, paths: [&str; 2]) -> (PipelineSettings, Vec<(PipelineSettings, Medal)>, bool, bool) {
    let held = |p: &str| sidecar::read(Path::new(p), false).map(|s| (s.settings, s.label)).unwrap();
    (store.settings().clone(), paths.map(held).to_vec(), store.can_undo(), store.can_redo())
}

#[test]
fn a_photos_steps_are_listed_in_order_across_slider_rests_and_batch_gestures() {
    let (store, dir, a, _) = five("listed");
    let listing = store.history().of(&a);
    let labels: Vec<&str> = listing.steps.iter().map(|e| e.step.label.as_str()).collect();
    assert_eq!(labels, ["", "Medal on 2 photos", "", "Reset 2 photos"], "b's own rest is not a's");
    assert_eq!(listing.done, 4);
    assert!(listing.steps.windows(2).all(|w| w[0].mark < w[1].mark && w[0].when <= w[1].when), "in the order they were taken");
    let vignette = FieldSet::from_iter([Knob::Vignette.field()]);
    assert_eq!(listing.steps.iter().map(|e| e.step.fields()).collect::<Vec<_>>()[..3], [vignette, FieldSet::EMPTY, vignette]);
    assert!(listing.steps[3].step.fields().contains(Knob::Vignette.field()));
    // Twin: the history unfiltered holds b's rest between a's two, which a's list must leave out.
    let every: Vec<u64> = (1..=5).collect();
    assert_ne!(marks(&store, &a).0, every);
    assert_eq!(marks(&store, &a).0, [1, 2, 4, 5]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_step_touching_two_photos_is_listed_under_both() {
    let (store, dir, a, b) = five("both");
    let (under_a, under_b) = (marks(&store, &a).0, marks(&store, &b).0);
    let shared: Vec<u64> = under_a.iter().filter(|m| under_b.contains(m)).copied().collect();
    assert_eq!(shared, [2, 5], "the medal and the reset, each one step under both photos");
    assert_eq!(under_b, [2, 3, 5]);
    // Twin: a step on one photo stays under it alone.
    assert!(!under_b.contains(&1) && !under_a.contains(&3));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_state_shown_stands_among_a_photos_steps_after_undo_and_redo() {
    let (mut store, dir, a, b) = five("position");
    let revision = store.history().revision();
    store.undo();
    assert_eq!((marks(&store, &a), marks(&store, &b)), ((vec![1, 2, 4, 5], 3), (vec![2, 3, 5], 2)), "the reset undone, still listed");
    assert_ne!(store.history().revision(), revision, "an undo moves the list's signal");
    store.undo();
    store.undo();
    assert_eq!((marks(&store, &a).1, marks(&store, &b).1), (2, 1));
    store.redo();
    assert_eq!((marks(&store, &a).1, marks(&store, &b).1), (2, 2), "b's rest done again, a's place unmoved");
    let revision = store.history().revision();
    store.history().of(&a);
    assert_eq!(store.history().revision(), revision, "a reading moves nothing");
    // Twin: a new edit drops the steps the redo could reach, from the list as from the history.
    store.apply_at(Command::Set { knob: Knob::Texture, value: 0.2 }, 10.0);
    assert_eq!(marks(&store, &a), (vec![1, 2, 6], 3));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn going_to_a_step_is_the_walk_the_undo_and_redo_keys_take() {
    let (mut gone, dir, a, b) = five("goto");
    let (mut keyed, keyed_dir, ka, kb) = five("goto-keys");
    assert_eq!(gone.history().walk_to(2), Some(-3));
    gone.go_to(2);
    (0..3).for_each(|_| _ = keyed.apply(Command::Undo));
    assert_eq!(state(&gone, [&a, &b]), state(&keyed, [&ka, &kb]), "back to just after the medal");
    assert_eq!((marks(&gone, &a), gone.history().walk_to(2)), (marks(&keyed, &ka), Some(0)));
    gone.go_to(5);
    (0..3).for_each(|_| _ = keyed.apply(Command::Redo));
    assert_eq!(state(&gone, [&a, &b]), state(&keyed, [&ka, &kb]), "and forward to the reset");
    // Twin: a walk one step short of the keys' leaves b's rest done, its texture moved.
    gone.go_to(3);
    (0..3).for_each(|_| _ = keyed.apply(Command::Undo));
    assert_ne!(state(&gone, [&a, &b]), state(&keyed, [&ka, &kb]));
    assert_eq!(gone.go_to(99), FieldSet::EMPTY, "a mark the history no longer holds walks nowhere");
    let _ = (std::fs::remove_dir_all(&dir), std::fs::remove_dir_all(&keyed_dir));
}

#[test]
fn a_walk_to_a_step_stops_where_the_host_lands_a_step_first() {
    let (mut store, dir, a, _) = two("handed");
    store.open(&a).unwrap();
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    store.apply_at(Command::Set { knob: Knob::Texture, value: 0.3 }, 1.0);
    let moves = vec![Move { from: dir.join("x").to_string_lossy().into_owned(), to: dir.join("y").to_string_lossy().into_owned() }];
    store.record_disk(Disk { moves, ..Disk::default() }, "New Roll");
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 1.0 }, 2.0);
    store.go_to(1);
    assert!(store.walking.take().is_some(), "the move is handed to the host");
    assert_eq!(store.history().walk_to(1), Some(-1), "the rest of the walk waits for it");
    store.go_to(1);
    let rest = Knob::Texture.get(&PipelineSettings::default());
    assert_eq!((store.history().walk_to(1), Knob::Vignette.get(store.settings()), Knob::Texture.get(store.settings())), (Some(0), 0.5, rest));
    // Twin: with no move between, one call reaches the step.
    let (mut plain, plain_dir, p, _) = two("handed-plain");
    plain.open(&p).unwrap();
    plain.apply_at(Command::Set { knob: Knob::Vignette, value: 0.5 }, 0.0);
    plain.apply_at(Command::Set { knob: Knob::Texture, value: 0.3 }, 1.0);
    plain.apply_at(Command::Set { knob: Knob::Vignette, value: 1.0 }, 2.0);
    plain.go_to(1);
    assert_eq!((plain.walking.is_some(), plain.history().walk_to(1)), (false, Some(0)));
    let _ = (std::fs::remove_dir_all(&dir), std::fs::remove_dir_all(&plain_dir));
}

/// Each edit of `path` its history bar lists, by mark, and how many stand.
fn shown(store: &EditorStore, path: &str) -> (Vec<u64>, usize) {
    let shown = store.history().shown(path);
    (shown.steps.iter().map(|e| e.mark).collect(), shown.standing)
}

#[test]
fn a_photo_laid_back_on_its_step_stands_there_and_a_step_on_both_lays_both_back() {
    let (mut store, dir, a, b) = five("back");
    let vignette = |p: &str| Knob::Vignette.get(&sidecar::read(Path::new(p), false).unwrap().settings);
    assert_eq!(shown(&store, &a), (vec![1, 4, 5], 3), "the medal is no edit");
    assert_eq!(store.back_to(1, "Back to Vignette".into()), 1);
    assert_eq!((Knob::Vignette.get(store.settings()), vignette(&a)), (0.5, 0.5), "a open and on disk at step 1");
    assert_eq!((shown(&store, &a), shown(&store, &b)), ((vec![1, 4, 5], 1), (vec![3, 5], 2)), "b untouched");
    assert_eq!(store.history().undo_label(), Some("Back to Vignette"), "one step the keys take back");
    store.undo();
    assert_eq!((shown(&store, &a), Knob::Vignette.get(store.settings())), ((vec![1, 4, 5], 3), Knob::Vignette.get(&PipelineSettings::default())));

    // Both moved since the reset: laying it back lays both, one step, and each stands on it.
    store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.8 }, 10.0);
    store.open(&b).unwrap();
    store.apply_at(Command::Set { knob: Knob::Texture, value: 0.6 }, 11.0);
    let marks = store.history().shown(&b).steps.iter().map(|e| e.mark).collect::<Vec<_>>();
    assert_eq!(store.back_to(5, "Back to Reset".into()), 2);
    assert_eq!((shown(&store, &a).1, shown(&store, &b)), (3, (marks, 2)), "each stands on the reset, its own edit greyed");
    // Twins: a step laid back on its own state changes nothing and opens none; a mark gone lays nothing.
    let revision = store.history().revision();
    assert_eq!((store.back_to(5, "Again".into()), store.back_to(99, "Gone".into())), (0, 0));
    assert_eq!(store.history().revision(), revision);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_kept_version_lays_the_photo_whole_in_one_step_the_keys_take_back() {
    let (mut store, dir, a, _) = five("version");
    let mut kept = Knob::Vignette.set(store.settings(), 0.25);
    kept.geometry.angle = 2.0;
    let before = store.settings().clone();
    assert_eq!(store.lay_version(&a, kept.clone(), "Version 1".into()), 1);
    assert_eq!(store.settings(), &kept, "the photo stands on the version, its framing included");
    assert_eq!(store.history().undo_label(), Some("Version 1"));
    store.undo();
    assert_eq!(store.settings(), &before);
    // Twin: a version the photo already stands on writes no step.
    store.redo();
    let revision = store.history().revision();
    assert_eq!(store.lay_version(&a, kept, "Again".into()), 0);
    assert_eq!(store.history().revision(), revision);
    let _ = std::fs::remove_dir_all(&dir);
}
