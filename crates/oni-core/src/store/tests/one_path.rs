//! Every input of frames open together takes one path: each frame keeps its own offset, what a roll
//! shares reaches each frame's whole roll and no other, and a step the first frame stood still for still lands.

use super::*;
use crate::command::Each;
use crate::knob::{Channel, Handle};
use oni_settings::DyeSet;
use oni_settings::frame::RollReference;

fn roll(id: Id) -> RollReference {
    RollReference { id, stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: None }
}

fn on(id: Id) -> PipelineSettings {
    PipelineSettings { roll_reference: Some(roll(id)), ..PipelineSettings::default() }
}

/// Frames written as `laid` in one folder, every one in the archive, a NEF read through its mosaic,
/// and the store open on the first.
fn frames(label: &str, laid: Vec<(&str, PipelineSettings)>) -> (EditorStore, std::path::PathBuf, Vec<String>) {
    let dir = std::env::temp_dir().join(format!("oni-core-store-one-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut paths = Vec::new();
    for (name, settings) in laid {
        let path = dir.join(name).to_string_lossy().into_owned();
        std::fs::create_dir_all(Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(&path, b"").unwrap();
        sidecar::write(&settings, Path::new(&path), WriteOptions::default()).unwrap();
        paths.push(path);
    }
    let mut store = EditorStore::new(Archive::new(paths.clone(), |p: &Path| p.extension().is_some_and(|e| e == "NEF")));
    store.open(&paths[0]).unwrap();
    (store, dir, paths)
}

fn read(p: &str) -> PipelineSettings {
    let mosaic = p.ends_with(".NEF");
    sidecar::read(Path::new(p), mosaic).unwrap().settings
}

fn ceiling(id: Id, at: f32) -> PipelineSettings {
    PipelineSettings { density_ceiling: at, ..on(id) }
}

#[test]
fn a_roll_block_reset_on_frames_together_reaches_each_one_s_roll_and_no_other() {
    let (r, other, third) = (Id::new(), Id::new(), Id::new());
    let laid = vec![
        ("a.tif", ceiling(r, 2.5)),
        ("b.tif", ceiling(r, 2.5)),
        ("c.tif", ceiling(r, 2.5)),
        ("d.tif", ceiling(other, 2.2)),
        ("e.tif", ceiling(other, 2.2)),
        ("f.tif", ceiling(third, 2.2)),
    ];
    let (mut store, dir, p) = frames("roll-reset", laid);
    assert!(joined(&mut store, &[p[1].clone(), p[3].clone()]));
    let rest = Each::new(|_, s| PipelineSettings { density_ceiling: 2.3, ..s.clone() });
    store.apply_at(Command::Each(rest.clone()), 0.0);
    store.flush();
    let at = |p: &str| read(p).density_ceiling;
    assert_eq!((at(&p[1]), at(&p[2])), (2.3, 2.3), "the frame together and the roll's frame left unselected, as a slider move");
    assert_eq!((at(&p[3]), at(&p[4])), (2.3, 2.3), "a frame together on another roll, and that roll with it");
    assert_eq!(at(&p[5]), 2.2, "a roll no frame together stands on keeps its own");
    store.undo();
    store.flush();
    assert_eq!([at(&p[1]), at(&p[2]), at(&p[3]), at(&p[4])], [2.5, 2.5, 2.2, 2.2], "one undo takes every frame back");
    // Twin: the gesture laid on the selection alone splits the roll, the frame left out on the old value.
    store.reset_each(&[p[0].clone(), p[1].clone(), p[3].clone()], move |s| rest.on("", s));
    store.flush();
    assert_eq!((at(&p[2]), at(&p[3])), (2.5, 2.3));
    let _ = std::fs::remove_dir_all(&dir);
}

fn dyed(id: Id, set: DyeSet) -> PipelineSettings {
    PipelineSettings { dye_set: set, ..on(id) }
}

#[test]
fn a_stock_reset_lays_each_frame_s_own_roll_stock_on_its_roll() {
    let (portra, fuji) = (Id::new(), Id::new());
    let (kodak, fujifilm) = (DyeSet::of("kodak-portra-400"), DyeSet::of("fujifilm-xtra-400"));
    let stock = move |s: &PipelineSettings| if s.roll_reference.as_ref().is_some_and(|r| r.id == fuji) { fujifilm } else { kodak };
    let laid = vec![("a.tif", dyed(portra, fujifilm)), ("b.tif", dyed(fuji, kodak)), ("c.tif", dyed(portra, fujifilm)), ("d.tif", dyed(fuji, kodak))];
    let (mut store, dir, p) = frames("dyes", laid);
    assert!(joined(&mut store, &[p[1].clone()]));
    let rest = move |s: &PipelineSettings| PipelineSettings { dye_set: stock(s), ..s.clone() };
    store.apply_at(Command::Each(Each::new(move |_, s| rest(s))), 0.0);
    store.flush();
    assert_eq!(read(&p[2]).dye_set, kodak, "the Portra roll's frame left out takes its stock");
    assert_eq!((read(&p[1]).dye_set, read(&p[3]).dye_set), (fujifilm, fujifilm), "the Fuji frame and its roll take their own");
    // Twin: the open roll's stock laid on every frame shown gives the Fuji frame Kodak's.
    store.reset_each(&[p[1].clone()], move |s| PipelineSettings { dye_set: kodak, ..s.clone() });
    store.flush();
    assert_eq!(read(&p[1]).dye_set, kodak);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_action_the_first_frame_stands_still_for_still_reaches_the_frames_together() {
    let mut theirs = PipelineSettings { vignette: oni_settings::blocks::Vignette { stops: -0.7 }, ..PipelineSettings::default() };
    theirs.print.set_filters([0.25, 0.0, -0.25]);
    theirs.manual_curves.red.add(oni_settings::cg::Point::new(0.5, 0.7));
    let (mut store, dir, p) = frames("still", vec![("a.tif", PipelineSettings::default()), ("b.tif", theirs.clone()), ("c.tif", theirs)]);
    let (own, left) = (read(&p[1]), read(&p[2]));
    assert!(joined(&mut store, &[p[1].clone()]));
    let first = store.settings().clone();
    let set = store.apply_at(Command::Set { knob: Knob::Vignette, value: 0.0 }, 0.0);
    let warmth = store.apply_at(Command::Set { knob: Knob::Temperature, value: 0.0 }, 5.0);
    let curves = store.apply_at(Command::Each(Each::new(|_, s| PipelineSettings { manual_curves: Default::default(), ..s.clone() })), 15.0);
    // Twin: the first frame stood each time, so a step read off its own change alone would land nowhere.
    assert_eq!(*store.settings(), first);
    assert!([set, warmth, curves].iter().all(|a| !a.changed.is_empty()), "each said what it moved on the frame beside");
    store.flush();
    let b = read(&p[1]);
    assert_eq!((b.vignette.stops, Knob::Temperature.get(&b)), (0.0, 0.0), "the double clicks on Vignette and Temperature");
    assert!(b.manual_curves.red.is_neutral(), "the curves reset on a frame whose own were moved");
    assert_eq!(read(&p[2]), left, "a frame left out is written nothing");
    for _ in 0..3 {
        store.undo();
    }
    store.flush();
    assert_eq!(read(&p[1]), own, "the undos lay its own settings back, exactly");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_edit_read_off_each_frame_reads_that_frame_s_own_path() {
    let (mut store, dir, p) = frames("each-path", vec![("a.tif", PipelineSettings::default()), ("b.tif", PipelineSettings::default())]);
    assert!(joined(&mut store, &[p[1].clone()]));
    // What is kept for each photo, as a block's reset reads its own readings by path.
    let kept = |path: &str| if path.ends_with("b.tif") { -0.6 } else { -0.2 };
    let each = Each::new(move |path, s| PipelineSettings { vignette: oni_settings::blocks::Vignette { stops: kept(path) }, ..s.clone() });
    store.apply_at(Command::Each(each), 0.0);
    store.flush();
    assert_eq!(store.settings().vignette.stops, -0.2, "the first frame takes what is kept for its own path");
    assert_eq!(read(&p[1]).vignette.stops, -0.6, "the frame together takes its own");
    // Twin: an edit handed one path for every frame lays the open frame's value on the other.
    assert_ne!(store.settings().vignette.stops, read(&p[1]).vignette.stops);
    let _ = std::fs::remove_dir_all(&dir);
}

fn slide(white: f32) -> PipelineSettings {
    let mut s = PipelineSettings::rest(ConversionMode::Positive, false);
    s.levels.red.white = white;
    s
}

#[test]
fn a_levels_handle_moves_each_slide_together_from_its_own_window() {
    let laid = vec![("Roll/a.tif", slide(2.4)), ("Roll/b.tif", slide(2.2)), ("Roll/c.tif", slide(2.0))];
    let (mut store, dir, p) = frames("slides", laid);
    assert!(joined(&mut store, &[p[1].clone()]));
    store.apply_at(Command::Step { knob: Knob::Level(Channel::Red, Handle::White), by: -0.1 }, 0.0);
    store.flush();
    let white = |p: &str| read(p).levels.red.white;
    assert!((white(&p[1]) - 2.1).abs() < 1e-5, "0.1 down from its own Auto levels: {}", white(&p[1]));
    assert_eq!(white(&p[2]), 2.0, "a slide not together keeps its own, as the roll never shares a slide's levels");
    // Twin: the window written as a value lays the open slide's white on the other.
    let mut next = store.settings().clone();
    next.levels.red.white = 2.2;
    store.apply_at(Command::Write(Box::new(next)), 5.0);
    store.flush();
    assert!((white(&p[1]) - 2.2).abs() < 1e-5);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_frame_on_no_roll_takes_a_roll_setting_from_its_own_and_a_contact_sheet_takes_no_flat_field() {
    let unprepared = |ceiling| PipelineSettings { density_ceiling: ceiling, ..PipelineSettings::default() };
    let (mut store, dir, p) = frames("no-roll", vec![("a.tif", unprepared(2.4)), ("b.tif", unprepared(2.2))]);
    assert!(joined(&mut store, &[p[1].clone()]));
    store.apply_at(Command::Step { knob: Knob::DensityCeiling, by: 0.1 }, 0.0);
    store.flush();
    let b = read(&p[1]);
    assert!((store.settings().density_ceiling - 2.5).abs() < 1e-5, "the open frame's moved");
    assert!((b.density_ceiling - 2.3).abs() < 1e-5, "a frame on no roll moves as far from its own ceiling: {}", b.density_ceiling);
    // Twin: the open frame's value laid whole would stand it on 2.5.
    assert!((b.density_ceiling - store.settings().density_ceiling).abs() > 0.1);
    let r = Id::new();
    let grid = oni_settings::frame::ContactSheetGrid { columns: 1, rows: 1, frames: 1, tile: Default::default(), margin: 0.0, windows: None };
    let sheet = PipelineSettings { sheet: Some(grid), ..on(r) };
    let (mut store, dir2, p) = frames("sheet", vec![("a.tif", on(r)), ("b.tif", sheet), ("c.tif", on(r)), ("d.tif", on(r))]);
    assert!(joined(&mut store, &[p[1].clone(), p[2].clone()]));
    store.apply_at(Command::Step { knob: Knob::FlatFieldTemperature, by: 0.2 }, 0.0);
    store.flush();
    let temperature = |p: &str| read(p).flat_field.temperature;
    assert_eq!(temperature(&p[1]), 0.0, "the roll's contact sheet open beside its frames takes no flat-field");
    assert!((temperature(&p[2]) - 0.2).abs() < 1e-6 && (temperature(&p[3]) - 0.2).abs() < 1e-6, "twin: a frame of the roll, open or not, does");
    // The sheet open alone moves its own flat-field, in a step that also moves what its roll shares.
    let base = read(&p[3]).density_ceiling;
    store.open(&p[1]).unwrap();
    store.hold();
    store.apply_at(Command::Step { knob: Knob::FlatFieldTemperature, by: 0.1 }, 5.0);
    store.apply_at(Command::Step { knob: Knob::DensityCeiling, by: 0.1 }, 5.1);
    store.release_at(5.2);
    store.flush();
    assert!((temperature(&p[1]) - 0.1).abs() < 1e-6, "the sheet's own flat-field: {}", temperature(&p[1]));
    assert!((temperature(&p[3]) - 0.2).abs() < 1e-6, "never its roll's: {}", temperature(&p[3]));
    // Twin: the ceiling the roll shares goes on from the sheet.
    assert!((read(&p[3]).density_ceiling - base - 0.1).abs() < 1e-5, "{}", read(&p[3]).density_ceiling);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

#[test]
fn a_roll_holds_one_value_of_what_it_shares_whatever_order_its_frames_opened_in() {
    let r = Id::new();
    let laid = vec![("a.tif", ceiling(r, 2.4)), ("b.tif", ceiling(r, 2.2)), ("c.tif", ceiling(r, 2.2))];
    for (label, order) in [("donor-ab", [0, 1]), ("donor-ba", [1, 0])] {
        let (mut store, dir, p) = frames(label, laid.clone());
        assert_eq!(store.open_frames(&order.map(|i| p[i].clone()), |_, _| {}), Joined::Joined);
        store.apply_at(Command::Step { knob: Knob::DensityCeiling, by: 0.1 }, 0.0);
        assert!((store.live(&p[1]).unwrap().density_ceiling - 2.5).abs() < 1e-5, "{label}: shown as its roll holds it");
        store.flush();
        let at: Vec<f32> = p.iter().map(|p| read(p).density_ceiling).collect();
        assert!(at.iter().all(|c| (c - 2.5).abs() < 1e-5), "{label}: the roll on its first frame in the folder's order: {at:?}");
        // Twin: b's own move would stand it apart from its roll.
        assert!((2.2 + 0.1 - at[1]).abs() > 0.1, "{label}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_frame_of_the_roll_on_another_decode_takes_its_roll_settings() {
    let (r, other) = (Id::new(), Id::new());
    let raw = PipelineSettings { decoded_from_mosaic: true, ..ceiling(r, 2.4) };
    let tiff = PipelineSettings { decoded_from_mosaic: false, ..ceiling(r, 2.4) };
    let (mut store, dir, p) = frames("decode", vec![("a.NEF", raw), ("b.tif", tiff), ("c.tif", ceiling(other, 2.2))]);
    assert!(joined(&mut store, &[p[1].clone(), p[2].clone()]));
    store.apply_at(Command::Step { knob: Knob::DensityCeiling, by: 0.1 }, 0.0);
    store.flush();
    assert!((read(&p[1]).density_ceiling - 2.5).abs() < 1e-5, "{}", read(&p[1]).density_ceiling);
    // Twin: a frame of another roll moves from its own, never onto this roll's.
    assert!((read(&p[2]).density_ceiling - 2.3).abs() < 1e-5, "{}", read(&p[2]).density_ceiling);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_selection_changed_under_the_hand_keeps_the_drag_one_held_step() {
    let r = Id::new();
    let (mut store, dir, p) = frames("regroup", ["a.tif", "b.tif", "c.tif", "d.tif"].map(|n| (n, ceiling(r, 2.2))).to_vec());
    assert!(joined(&mut store, &[p[1].clone()]));
    store.hold();
    store.apply_at(Command::Step { knob: Knob::DensityCeiling, by: 0.1 }, 0.0);
    // The step under way recorded as c joins, the roll's frames not open written with it, the hand still down.
    assert!(joined(&mut store, &[p[1].clone(), p[2].clone()]));
    let at = |p: &str| read(p).density_ceiling;
    let joined_at = at(&p[3]);
    store.apply_at(Command::Step { knob: Knob::DensityCeiling, by: 0.1 }, 1.0);
    store.apply_at(Command::Step { knob: Knob::DensityCeiling, by: 0.1 }, 2.0);
    assert_eq!(at(&p[3]), joined_at, "still under the hand, the roll's frame not open is rewritten on no notch");
    store.release_at(3.0);
    store.flush();
    // Twin: once the hand lifts, the roll's frame not open takes the drag, and the frame joined mid-drag its notches.
    assert!((at(&p[3]) - 2.5).abs() < 1e-5 && (at(&p[2]) - 2.5).abs() < 1e-5 && (at(&p[1]) - 2.5).abs() < 1e-5, "{}", at(&p[3]));
    store.undo();
    store.undo();
    assert!(!store.can_undo(), "two steps: the one recorded as c joined, and the drag after it");
    store.flush();
    assert!(p.iter().all(|p| (at(p) - 2.2).abs() < 1e-5), "{:?}", p.iter().map(|p| at(p)).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_base_picked_lays_the_roll_s_reference_on_every_frame_of_its_roll_and_no_other() {
    let (r, other) = (Id::new(), Id::new());
    let awaiting = |id| PipelineSettings { roll_reference: Some(RollReference { awaiting_base: true, ..roll(id) }), ..PipelineSettings::default() };
    let laid = vec![("a.tif", awaiting(r)), ("b.tif", awaiting(r)), ("c.tif", awaiting(other))];
    let (mut store, dir, p) = frames("pick-base", laid);
    let picked = RollReference { black: [0.2, 0.25, 0.3], base: Some([0.2, 0.25, 0.3]), ..roll(r) };
    assert_eq!(store.lay_base(&picked, "Pick the Film Base", |_, s| s), 2);
    let ends = |s: &PipelineSettings| [s.levels.red.black, s.levels.green.black, s.levels.blue.black];
    let want = picked.black.map(|b| oni_settings::axis::graduation::value(b, ConversionMode::Negative));
    for s in [store.settings().clone(), read(&p[1])] {
        assert_eq!(s.roll_reference.as_ref(), Some(&picked), "the open frame and the roll's other frame stand on the base");
        assert_eq!(ends(&s), want);
    }
    // Twin: another roll keeps its base awaited, and one undo takes the roll back to it.
    assert!(read(&p[2]).roll_reference.is_some_and(|r| r.awaiting_base && r.base.is_none()));
    store.undo();
    assert!(read(&p[1]).roll_reference.is_some_and(|r| r.awaiting_base && r.base.is_none()));
    let _ = std::fs::remove_dir_all(&dir);
}
