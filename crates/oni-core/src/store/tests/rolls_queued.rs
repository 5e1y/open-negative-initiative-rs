//! An edit's writes on the rest of its roll, queued off the host's thread: what waits for them and what they wait for.

use super::*;

/// Frames a, b and c of one roll, its levels shared, the store open on a and writing the roll's others later.
fn roll_of_three(label: &str) -> (EditorStore, std::path::PathBuf, [String; 3]) {
    let dir = std::env::temp_dir().join(format!("oni-core-store-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let paths = ["a.tif", "b.tif", "c.tif"].map(|n| dir.join(n).to_string_lossy().into_owned());
    let reference = oni_settings::frame::RollReference { id: Id::new(), stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false };
    let on = PipelineSettings { roll_reference: Some(reference), ..PipelineSettings::default() };
    for p in &paths {
        std::fs::write(p, b"").unwrap();
        sidecar::write(&on, Path::new(p), WriteOptions::default()).unwrap();
    }
    let mut store = EditorStore::new(Archive::new(paths.to_vec(), |_: &Path| false));
    store.defer_roll_writes();
    store.open(&paths[0]).unwrap();
    (store, dir, paths)
}

fn black(p: &str) -> f32 {
    sidecar::read(Path::new(p), false).unwrap().settings.levels.red.black
}

/// The roll's black moved under a hand still down: the step and its roll's writes wait for the release.
fn moved_held(store: &mut EditorStore) {
    let mut next = store.settings().clone();
    next.levels.red.black = 0.2;
    store.hold();
    store.apply_at(Command::Write(Box::new(next)), 0.0);
}

#[test]
fn an_undo_under_a_roll_edit_waits_for_its_roll_s_writes_and_then_takes_the_whole_roll_back() {
    let (mut store, dir, [_, b, c]) = roll_of_three("rolls-undo");
    moved_held(&mut store);
    assert!(store.undo().is_empty(), "the release queues the roll's writes, which the undo waits for");
    assert_eq!(store.settings().levels.red.black, 0.2, "the open frame keeps the edit meanwhile");
    store.rolls_here();
    assert_eq!((black(&b), black(&c)), (0.2, 0.2), "the roll's others take it");
    assert!(!store.undo().is_empty());
    assert_eq!((store.settings().levels.red.black, black(&b), black(&c)), (0.0, 0.0, 0.0), "one undo, the whole roll");
    // Twin: an undo that went first would leave the queued writes to lay the edit back on b and c.
    store.rolls_here();
    assert_eq!((black(&b), black(&c)), (0.0, 0.0), "nothing left to write after the undo");
    assert!(!store.redo().is_empty());
    assert_eq!((store.settings().levels.red.black, black(&b), black(&c)), (0.2, 0.2, 0.2), "and the redo lays it on the roll again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_frame_joins_the_frames_together_while_the_roll_s_writes_wait() {
    let (mut store, dir, [_, b, _]) = roll_of_three("rolls-together");
    moved_held(&mut store);
    assert!(!store.set_together(vec![b.clone()]), "b would be written here and by the roll's writes");
    assert!(store.together().is_empty());
    assert!(store.set_together(Vec::new()), "leaving the frames together never waits");
    store.rolls_here();
    // Twin: the writes landed, b joins.
    assert!(store.set_together(vec![b.clone()]));
    assert_eq!(store.together(), [b]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_roll_s_writes_that_never_end_free_the_store() {
    let (mut store, dir, _) = roll_of_three("rolls-abandoned");
    moved_held(&mut store);
    store.release();
    assert!(store.next_roll().is_some());
    assert!(store.deferring(), "twin: the store waits while they run");
    store.abandoned();
    assert!(!store.deferring(), "a run that panicked or never started leaves no gesture refused for good");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn paste_to_roll_says_a_frame_whose_card_left_meanwhile() {
    for gone in [true, false] {
        let (mut store, dir, [_, b, _]) = roll_of_three(if gone { "rolls-paste-gone" } else { "rolls-paste-kept" });
        let mut look = store.settings().clone();
        look.vignette.stops = 0.4;
        store.board.settings = Some(oni_settings::document::encode_settings(&look).unwrap());
        let deferred = store.paste_to_roll_begun().expect("a roll to paste on");
        if gone {
            std::fs::remove_file(&b).unwrap();
        }
        store.land_rewrite(deferred.run());
        // Twin: every original still there, nothing is left out.
        assert_eq!(store.failure.take().is_some(), gone, "a frame unread is said left out");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn paste_to_roll_passes_over_a_photo_beside_it_whose_sidecar_reads_wrong() {
    let (store, dir, [a, b, c]) = roll_of_three("rolls-paste-unread");
    drop(store);
    let d = dir.join("d.tif").to_string_lossy().into_owned();
    std::fs::write(&d, b"").unwrap();
    std::fs::write(sidecar::url_for(Path::new(&d)), b"{ not a sidecar").unwrap();
    let mut store = EditorStore::new(Archive::new(vec![a.clone(), b.clone(), c.clone(), d.clone()], |_: &Path| false));
    store.defer_roll_writes();
    store.open(&a).unwrap();
    let mut look = store.settings().clone();
    look.vignette.stops = 0.4;
    store.board.settings = Some(oni_settings::document::encode_settings(&look).unwrap());
    let deferred = store.paste_to_roll_begun().expect("a roll to paste on");
    let (count, _) = store.land_rewrite(deferred.run());
    assert_eq!(store.failure.take(), None, "a photo no roll can be read from is no frame left out");
    // Twin: the roll's own frames took the paste.
    assert_eq!(count, 3, "a, b and c pasted");
    let _ = std::fs::remove_dir_all(&dir);
}


fn red_gain(p: &str) -> f32 {
    sidecar::read(Path::new(p), false).unwrap().settings.gains.stops[0]
}

#[test]
fn notches_gathered_in_one_step_share_one_pass_of_the_roll() {
    let (mut store, dir, [_, b, c]) = roll_of_three("rolls-absorbed");
    let gain = crate::knob::Knob::Gain(crate::Channel::Red);
    let start = store.settings().gains.stops[0];
    for i in 0..10 {
        store.apply_at(Command::Step { knob: gain, by: 0.01 }, f64::from(i) * 0.1);
    }
    assert_eq!(store.rolls.len(), 1, "ten notches of one step wait as one pass of the roll");
    store.rolls_here();
    let moved = store.settings().gains.stops[0];
    assert!((moved - start - 0.1).abs() < 1e-4, "the open frame took the ten notches: {moved}");
    assert_eq!((red_gain(&b), red_gain(&c)), (moved, moved), "the one pass laid all ten on the roll");
    assert!(!store.undo().is_empty());
    assert_eq!((store.settings().gains.stops[0], red_gain(&b), red_gain(&c)), (start, start, start), "one undo, the whole roll");
    // Twin: notches spaced past the step's window are steps of their own, each its own pass.
    for i in 0..3 {
        store.apply_at(Command::Step { knob: gain, by: 0.01 }, 100.0 + f64::from(i) * 10.0);
    }
    assert_eq!(store.rolls.len(), 3);
    store.rolls_here();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_landing_under_a_hand_on_the_roll_waits_for_its_writes_the_hand_keeping_its_hold() {
    let (mut store, dir, [a, b, _]) = roll_of_three("rolls-landing");
    moved_held(&mut store);
    let found = HashMap::from([(a.clone(), balance::Outcome { reference: None, filters: [0.1, 0.0, -0.1] })]);
    let land = |store: &mut EditorStore| store.lay_balance(std::slice::from_ref(&a), Strategy::Each, balance::Auto::Neutral, &found);
    assert_eq!(land(&mut store), Err(Writing), "the hand's step leaves the roll's writes, which the landing waits for");
    assert!(store.settings().balance_filters.is_none(), "nothing laid while it waits");
    store.rolls_here();
    assert_eq!(black(&b), 0.2, "the roll's others take the hand's step");
    assert_eq!(land(&mut store), Ok(None), "the writes landed, the balance lands");
    assert!(store.settings().balance_filters.is_some());
    // Twin: the hand still down after the landing, its next move waits for its release.
    let mut next = store.settings().clone();
    next.levels.red.black = 0.3;
    store.apply_at(Command::Write(Box::new(next)), 1.0);
    assert!(!store.deferring(), "the hand kept its hold: no step taken under it");
    store.release();
    store.rolls_here();
    assert_eq!(black(&b), 0.3, "its release takes the step");
    let _ = std::fs::remove_dir_all(&dir);
}
