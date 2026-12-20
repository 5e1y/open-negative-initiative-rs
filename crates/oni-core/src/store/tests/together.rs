//! Frames open together: each takes every step, a knob moved by its distance, a value set or written as it lands, and
//! nothing the step left alone; each is written at rest.

use super::*;
use crate::Each;
use oni_settings::tone::Print;

#[test]
fn a_step_sets_the_same_value_on_the_frames_together_keeps_their_own_and_undoes_as_one() {
    let dir = std::env::temp_dir().join(format!("oni-core-store-together-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let [a, b, c] = ["a.tif", "b.tif", "c.tif"].map(|n| dir.join(n).to_string_lossy().into_owned());
    std::fs::write(&a, b"").unwrap();
    let mut theirs = PipelineSettings::default();
    theirs.vignette.stops = -0.7;
    theirs.manual_order = Some(4.0);
    for p in [&b, &c] {
        std::fs::write(p, b"").unwrap();
        sidecar::write(&theirs, Path::new(p), WriteOptions::default()).unwrap();
    }
    let mut store = EditorStore::new(Archive::new(vec![a.clone(), b.clone(), c.clone()], |_: &Path| false));
    store.open(&a).unwrap();
    assert!(joined(&mut store, std::slice::from_ref(&b)));
    let mut next = store.settings().clone();
    next.vignette.stops = 0.5;
    next.manual_order = Some(9.0);
    store.apply_at(Command::Write(Box::new(next)), 0.0);
    let read = |p: &str| sidecar::read(Path::new(p), false).unwrap().settings;
    assert_eq!(store.live(&b).unwrap().vignette.stops, 0.5, "shown as written");
    store.flush();
    assert_eq!(read(&b).vignette.stops, 0.5, "the value set, not the difference");
    assert_eq!(read(&b).manual_order, Some(4.0), "a frame's own field stays its own");
    assert_eq!(read(&c).vignette.stops, -0.7, "twin: a frame left out keeps its value");
    store.undo();
    store.flush();
    assert_eq!(read(&b).vignette.stops, -0.7, "one undo takes the others back");
    assert_eq!(store.live(&b).unwrap().vignette.stops, -0.7, "and shows them back");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Frames a, b and c, b and c with a vignette of their own, and the store open on a.
fn three(label: &str, b_settings: PipelineSettings, c_settings: PipelineSettings) -> (EditorStore, std::path::PathBuf, [String; 3]) {
    let dir = std::env::temp_dir().join(format!("oni-core-store-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let [a, b, c] = ["a.tif", "b.tif", "c.tif"].map(|n| dir.join(n).to_string_lossy().into_owned());
    std::fs::write(&a, b"").unwrap();
    for (p, s) in [(&b, b_settings), (&c, c_settings)] {
        std::fs::write(p, b"").unwrap();
        sidecar::write(&s, Path::new(p), WriteOptions::default()).unwrap();
    }
    // c stays out of the archive, so no roll gesture reaches it but the step laid together.
    let mut store = EditorStore::new(Archive::new(vec![a.clone(), b.clone()], |_: &Path| false));
    store.open(&a).unwrap();
    (store, dir, [a, b, c])
}

fn read(p: &str) -> PipelineSettings {
    sidecar::read(Path::new(p), false).unwrap().settings
}

#[test]
fn a_paste_on_frames_together_is_one_step_undone_to_each_one_s_own_settings() {
    let own = |stops| PipelineSettings { vignette: oni_settings::blocks::Vignette { stops }, ..PipelineSettings::default() };
    let (mut store, dir, [a, b, c]) = three("together-paste", own(-0.7), own(-0.4));
    assert!(joined(&mut store, &[b.clone(), c.clone()]));
    store.board.settings = Some(oni_settings::document::encode_settings(&own(0.2)).unwrap());
    assert_eq!(store.paste_settings(&[a.clone(), b.clone()]), 2);
    store.flush();
    assert_eq!(read(&b).vignette.stops, 0.2, "every target takes the paste");
    // Twin: c, open but no target, keeps its own, the paste's value another.
    assert_eq!((read(&c).vignette.stops, store.live(&c).map(|s| s.vignette.stops)), (-0.4, Some(-0.4)), "a frame open left out of the targets");
    assert!(!store.history().undo_paths().contains(&c), "and stays out of its step");
    store.undo();
    store.flush();
    assert_eq!(read(&b).vignette.stops, -0.7, "the undo lays its own settings back, not a mix");
    assert_eq!((read(&c).vignette.stops, store.live(&c).map(|s| s.vignette.stops)), (-0.4, Some(-0.4)), "the frame left out untouched by it");
    assert!(!store.can_undo(), "one step");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_roll_field_moved_together_stays_on_the_frames_of_that_roll() {
    let roll = |id| oni_settings::frame::RollReference { id, stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: None };
    let (r1, r2) = (Id::new(), Id::new());
    let on = |id| PipelineSettings { roll_reference: Some(roll(id)), ..PipelineSettings::default() };
    let (mut store, dir, [_, b, c]) = three("together-rolls", on(r2), on(r1));
    let mut next = PipelineSettings { roll_reference: Some(roll(r1)), ..store.settings().clone() };
    store.apply_at(Command::Write(Box::new(next.clone())), 0.0);
    assert!(joined(&mut store, &[b.clone(), c.clone()]));
    next.levels.red.black = 0.2;
    next.vignette.stops = 0.5;
    store.apply_at(Command::Write(Box::new(next)), 5.0);
    let live: Vec<f32> = [&b, &c].map(|p| store.live(p).unwrap().levels.red.black).to_vec();
    store.flush();
    assert_eq!(read(&b).levels.red.black, 0.0, "another roll keeps its own windows");
    assert_eq!(read(&b).vignette.stops, 0.5, "and takes the look");
    assert_eq!(live[0], 0.0, "shown as written");
    // Twin: a frame of the same roll takes the window moved.
    assert_eq!(read(&c).levels.red.black, 0.2);
    assert_eq!(live[1], 0.2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Frame settings at a temperature and a tint, as a balance measured on that frame leaves them.
fn balanced(temperature: f32, tint: f32) -> PipelineSettings {
    Knob::Tint.set(&Knob::Temperature.set(&PipelineSettings::default(), temperature), tint)
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-5
}

#[test]
fn a_temperature_drag_moves_each_frame_by_its_distance_and_leaves_its_tint() {
    let (mut store, dir, [_, b, c]) = three("together-drag", balanced(0.6, -0.3), balanced(-0.4, 0.2));
    assert!(joined(&mut store, &[b.clone(), c.clone()]));
    store.hold();
    store.apply_at(Command::Step { knob: Knob::Temperature, by: 0.25 }, 0.0);
    store.apply_at(Command::Step { knob: Knob::Temperature, by: 0.25 }, 0.1);
    let live = Knob::Temperature.get(store.live(&b).unwrap());
    assert!(near(live, 1.1), "shown under the hand: {live}");
    store.release_at(0.2);
    store.flush();
    let (rb, rc) = (read(&b), read(&c));
    assert!(near(Knob::Temperature.get(&rb), 1.1) && near(Knob::Temperature.get(&rc), 0.1), "each moved 0.5 from its own");
    assert!(near(Knob::Tint.get(&rb), -0.3) && near(Knob::Tint.get(&rc), 0.2), "the tint no hand moved stays each frame's");
    // Twins: the open frame's value laid whole, or its print carried whole, would land elsewhere.
    assert!(!near(Knob::Temperature.get(&rb), Knob::Temperature.get(store.settings())));
    let mut whole = balanced(0.6, -0.3);
    Field::Print.carry(store.settings(), &mut whole);
    assert!(!near(Knob::Tint.get(&whole), -0.3));
    store.undo();
    store.flush();
    assert!(near(Knob::Temperature.get(&read(&b)), 0.6), "one undo takes every frame back");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_frame_held_at_a_knob_s_end_finds_its_offset_again_within_the_drag() {
    let (mut store, dir, [_, b, _]) = three("together-end", balanced(3.6, 0.0), balanced(0.0, 0.0));
    assert!(joined(&mut store, std::slice::from_ref(&b)));
    store.hold();
    store.apply_at(Command::Step { knob: Knob::Temperature, by: 0.6 }, 0.0);
    assert!(near(Knob::Temperature.get(store.live(&b).unwrap()), Print::TEMPERATURE_RANGE.1), "held at the end");
    store.apply_at(Command::Step { knob: Knob::Temperature, by: -0.4 }, 0.1);
    store.release_at(0.2);
    store.flush();
    assert!(near(Knob::Temperature.get(&read(&b)), 3.8), "0.2 past its own");
    // Twin: each notch laid on the last, the end ate the frame's offset.
    let notched = Knob::Temperature.set(&balanced(Print::TEMPERATURE_RANGE.1, 0.0), Print::TEMPERATURE_RANGE.1 - 0.4);
    assert!(!near(Knob::Temperature.get(&notched), 3.8));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A drag renewed under one key stands for the moves before it within its step: each frame lands once on its own value.
#[test]
fn a_renewed_edit_stands_for_the_last_within_a_step() {
    let (mut store, dir, [_, b, c]) = three("together-renewed", balanced(1.0, 0.0), balanced(2.0, 0.0));
    assert!(joined(&mut store, &[b.clone(), c.clone()]));
    let by = |d: f32| Each::renewed("drag", move |_, s| Knob::Temperature.set(s, Knob::Temperature.get(s) + d));
    store.hold();
    store.apply_at(Command::Each(by(0.2)), 0.0);
    store.apply_at(Command::Each(by(0.5)), 0.1);
    store.release_at(0.2);
    let at = |store: &EditorStore, p: &str| Knob::Temperature.get(store.live(p).unwrap());
    assert!(near(at(&store, &b), 1.5) && near(at(&store, &c), 2.5), "each half a stop past its own");
    // Twin: two edits under no key add up.
    let plain = |d: f32| Each::new(move |_, s| Knob::Temperature.set(s, Knob::Temperature.get(s) + d));
    store.hold();
    store.apply_at(Command::Each(plain(0.2)), 0.3);
    store.apply_at(Command::Each(plain(0.5)), 0.4);
    store.release_at(0.5);
    assert!(near(at(&store, &b), 2.2), "{}", at(&store, &b));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_value_set_lands_on_every_frame_and_moves_nothing_else() {
    let (mut store, dir, [_, b, c]) = three("together-set", balanced(0.6, -0.3), balanced(0.6, -0.3));
    store.apply_at(Command::Step { knob: Knob::Temperature, by: 0.4 }, 0.0);
    assert!(joined(&mut store, std::slice::from_ref(&b)));
    store.apply_at(Command::Set { knob: Knob::Temperature, value: 0.0 }, 5.0);
    store.flush();
    assert!(near(Knob::Temperature.get(&read(&b)), 0.0) && near(Knob::Tint.get(&read(&b)), -0.3));
    // Twin: the same distance as a move leaves a frame at its own value, never at the one set.
    assert!(joined(&mut store, std::slice::from_ref(&c)));
    store.apply_at(Command::Step { knob: Knob::Temperature, by: 0.4 }, 10.0);
    store.apply_at(Command::Step { knob: Knob::Temperature, by: -0.4 }, 15.0);
    store.flush();
    assert!(near(Knob::Temperature.get(&read(&c)), 0.6));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A curve drawn on frames together lays the same curve on every one, their own curves given up, and no other field.
#[test]
fn a_written_edit_lays_the_fields_it_moved_whole_and_no_other() {
    use oni_settings::cg::Point;
    let mut own = PipelineSettings { vignette: oni_settings::blocks::Vignette { stops: -0.7 }, ..PipelineSettings::default() };
    own.manual_curves.red.add(Point::new(0.5, 0.6));
    let (mut store, dir, [_, b, _]) = three("together-written", own.clone(), own.clone());
    assert!(joined(&mut store, std::slice::from_ref(&b)));
    let (was, mut next) = (store.settings().clone(), store.settings().clone());
    next.manual_curves.linked.add(Point::new(0.5, 0.4));
    store.apply_at(Command::Write(Box::new(next.clone())), 0.0);
    store.flush();
    assert_eq!(read(&b).manual_curves, next.manual_curves, "the open frame's curves, b's own red given up");
    assert_eq!(read(&b).vignette.stops, -0.7, "a field the edit left stays b's own");
    // Twin: laid leaf by leaf, b would keep its own red curve beside the one drawn.
    let mut patched = own;
    Field::ManualCurves.patch(&was, &next, &mut patched);
    assert_ne!(patched.manual_curves, next.manual_curves);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_filter_moved_as_c_m_or_y_moves_each_frame_together_by_its_distance() {
    let mut own = PipelineSettings::default();
    own.print.set_filters([0.0, 0.0, 0.2]);
    let (mut store, dir, [_, b, _]) = three("together-filtration", own.clone(), own);
    assert!(joined(&mut store, std::slice::from_ref(&b)));
    let knob = Knob::Filtration(crate::knob::Channel::Blue);
    let (open, theirs) = (knob.get(store.settings()), knob.get(&read(&b)));
    store.apply_at(Command::Step { knob, by: 0.2 }, 0.0);
    store.flush();
    assert!((knob.get(&read(&b)) - theirs - 0.2).abs() < 1e-4, "a fifth of a stop more Y on its own {theirs}");
    // Twin: the open frame's own Y is another, which a value laid whole would have copied.
    assert!((knob.get(store.settings()) - open - 0.2).abs() < 1e-4 && (open - theirs).abs() > 0.1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A read of frames to join while a gesture rewrites them, or a write landing before its answer, may hold what the
/// writes replace: it is let wait and read again, so no frame joins on what its sidecar no longer holds.
#[test]
fn frames_read_to_join_while_they_are_written_join_on_what_the_writes_laid() {
    let own = |stops| PipelineSettings { vignette: oni_settings::blocks::Vignette { stops }, ..PipelineSettings::default() };
    let (mut store, dir, [a, b, _]) = three("together-joining", own(-0.7), own(-0.4));
    store.board.settings = Some(oni_settings::document::encode_settings(&own(0.2)).unwrap());
    let both = [a.clone(), b.clone()];
    let answered = |store: &mut EditorStore| {
        let (ticket, mosaic) = store.frames_asked();
        (ticket, vec![(b.clone(), Read::of(&b, mosaic(Path::new(&b))))])
    };
    let held = |reads: &[(String, Read)]| reads[0].1.loaded.as_ref().unwrap().settings.vignette.stops;
    // The paste's rewrite of b parked, as the host parks a gesture's to run it off its thread.
    store.defer_rewrites(true);
    store.paste_settings(std::slice::from_ref(&b));
    store.defer_rewrites(false);
    let parked = store.parked().expect("b's rewrite parked");
    let (ticket, reads) = answered(&mut store);
    assert_eq!(held(&reads), -0.7, "twin: read while its rewrite waits, b holds what the paste replaces");
    assert_eq!(store.open_frames_read(ticket, &both, reads, |_, _| {}), Joined::Waits, "answered while b is written");
    let (ticket, reads) = answered(&mut store);
    store.land_rewrite(parked.run());
    assert_eq!(read(&b).vignette.stops, 0.2, "the paste written");
    assert_eq!(store.open_frames_read(ticket, &both, reads, |_, _| {}), Joined::Waits, "asked while b was written, answered after");
    assert_eq!(store.paths(), std::slice::from_ref(&a), "b never joins on what the paste replaced");
    // A write landing between a read and its answer lets it wait too, the open frame unmoved.
    store.board.settings = Some(oni_settings::document::encode_settings(&own(0.5)).unwrap());
    let (ticket, reads) = answered(&mut store);
    store.paste_settings(std::slice::from_ref(&b));
    assert_eq!(held(&reads), 0.2, "twin: the read holds what the second paste replaced");
    assert_eq!(store.open_frames_read(ticket, &both, reads, |_, _| {}), Joined::Waits);
    // Read again with no write under way, b joins on its sidecar as written.
    assert!(joined(&mut store, std::slice::from_ref(&b)), "a read with no write under way joins at once");
    assert_eq!(store.live(&b).unwrap().vignette.stops, 0.5);
    let _ = std::fs::remove_dir_all(&dir);
}
