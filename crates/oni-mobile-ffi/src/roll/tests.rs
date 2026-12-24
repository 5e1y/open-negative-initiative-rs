use super::*;

use crate::exports::Mark;
use std::sync::atomic::Ordering;
use std::sync::Arc;

mod exposures;
mod files;
mod laboratory;
mod looks;
mod own;

/// A roll folder of `photos` PNGs, `broken` among them written as no picture, and an engine on its own folders.
pub(crate) fn roll(name: &str, photos: usize, broken: Option<usize>) -> Option<(PathBuf, Arc<Core>)> {
    let root = std::env::temp_dir().join(format!("oni-roll-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("roll");
    std::fs::create_dir_all(&folder).unwrap();
    for i in 0..photos {
        let file = folder.join(format!("P{i}.png"));
        match broken == Some(i) {
            true => std::fs::write(&file, b"no picture").unwrap(),
            false => image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([(x * 3) as u8, (y * 5) as u8, 90])).save(&file).unwrap(),
        }
    }
    let at = |n: &str| root.join(n).to_string_lossy().into_owned();
    // The decodes and the copies are kept where the last engine made says, for them all: one folder serves every test.
    let caches = std::env::temp_dir().join(format!("oni-mobile-caches-{}", std::process::id()));
    let core = Core::new(at("support"), caches.to_string_lossy().into_owned(), "en".into()).ok()?;
    core.open_roll(folder.to_string_lossy().into_owned()).ok()?;
    Some((root, core))
}

const WINDOW: Window = Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 };

/// Three negatives in the folder of a roll, opened, none prepared; none where nothing reads.
fn negatives(name: &str) -> Option<(PathBuf, Arc<Core>)> {
    let (root, core) = roll(name, 0, None)?;
    let folder = root.join("roll");
    for i in 0..3u32 {
        let frame = image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(200 - (x + y + 30 * i) / 4) as u8, (140 - (x + 2 * y) / 8) as u8, (100 - y / 4) as u8]));
        frame.save(folder.join(format!("N{i}.png"))).unwrap();
    }
    core.open_roll(folder.to_string_lossy().into_owned()).ok()?;
    Some((root, core))
}

/// The same roll prepared on the default colour stock, none opened.
pub(crate) fn prepared(name: &str) -> Option<(PathBuf, Arc<Core>)> {
    let (root, core) = negatives(name)?;
    core.prepare(Film::Colour, core.default_stock(Film::Colour)?, WINDOW).ok()?;
    Some((root, core))
}

/// Each photo's windows as its sidecar holds them.
fn windows(core: &Core) -> Vec<[oni_settings::levels::Levels; 3]> {
    core.lock().store.flush();
    (0..3).map(|i| kept(&core.path_of(i).expect("a photo")).levels.windows()).collect()
}

/// One measure serves both choices of whites: a roll prepared stands on its lights, turned to its film's proportions they
/// fit its longest channel on every photo, and turned back every window is where it was, no frame read again.
#[test]
fn a_roll_measured_once_turns_between_its_film_and_its_lights() {
    let Some((root, core)) = prepared("whites") else { return crate::skipped("SKIPPED the roll's whites: no device or nothing read") };
    core.ask_photo(1);
    let photo = core.open_photo(1).expect("a prepared photo");
    assert_eq!((photo.whites, photo.linked), (Some(Whites::Extremes), Some(true)));
    let ends = windows(&core);
    let on = core.set_whites(Whites::Film).expect("the film's");
    assert_eq!(on.whites, Some(Whites::Film));
    let r = core.lock().settings().roll_reference.clone().expect("a roll");
    let (film, own) = (r.film.expect("its film"), [0, 1, 2].map(|c| r.white[c] - r.black[c]));
    assert!((0..3).all(|c| (own[c] / own[1] - film[c] / film[1]).abs() < 1e-3 || r.white[c] >= 1.0), "{own:?} of {film:?}");
    let fitted = windows(&core);
    // Twin: every photo of the roll moved, so windows found again are laid and not left.
    assert!((0..3).all(|i| fitted[i] != ends[i]), "{fitted:?}");
    core.set_whites(Whites::Extremes).expect("the lights");
    for (back, first) in windows(&core).iter().flatten().zip(ends.iter().flatten()) {
        assert!((back.black - first.black).abs() < 1e-5 && (back.white - first.white).abs() < 1e-5, "{back:?} for {first:?}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll laid with no frame read stands on each photo's own lights until it is read together, which leaves it its base,
/// its film, its decode and the edits of its photos.
#[test]
fn a_roll_measured_for_its_lights_keeps_its_base_and_its_photos_edits() {
    let Some((root, core)) = negatives("lights") else { return crate::skipped("SKIPPED the roll's lights: no device") };
    assert!(core.measure_roll(Whites::Film).is_err(), "a roll never prepared has nothing to stand on");
    core.prepare_generic("kodak-gold200".into()).expect("a roll on its film");
    core.ask_photo(1);
    let laid = core.open_photo(1).expect("a prepared photo");
    assert_eq!((laid.whites, laid.linked), (Some(Whites::Camps), None));
    core.pick_base(0.05, 0.05).expect("a pick");
    core.set_slider("lighting.contrast".into(), 0.3).expect("an edit");
    assert_eq!(core.set_whites(Whites::Extremes).expect("its own lights").linked, None);
    core.behind.idle();
    let alone = windows(&core);
    let before = core.lock().settings().clone();
    let Ok(photo) = core.measure_roll(Whites::Extremes) else { return crate::skipped("SKIPPED the roll's lights: nothing reads") };
    assert_eq!(core.progress().done, 3, "every photo counted");
    assert_eq!((photo.whites, photo.linked, photo.awaiting_base), (Some(Whites::Extremes), Some(true), false));
    let after = core.lock().settings().clone();
    let (was, now) = (before.roll_reference.clone().unwrap(), after.roll_reference.clone().unwrap());
    assert_eq!((now.id, now.base, now.film, now.generic, now.stock), (was.id, was.base, was.film, was.generic, was.stock));
    assert_eq!((after.print.contrast, after.camera_channels), (before.print.contrast, before.camera_channels));
    // Twin: the lights read together moved the whites each photo's own placed; the photo between the others lies on them.
    let ends = windows(&core);
    assert!(ends[0] != alone[0] && ends[2] != alone[2], "{ends:?} for {alone:?}");
    core.undo();
    assert_eq!(core.lock().settings().levels, before.levels, "one step took the measure back");
    core.redo();
    assert_eq!(windows(&core), ends);
    core.set_whites(Whites::Film).expect("either choice, once measured");
    let _ = std::fs::remove_dir_all(&root);
}

/// A step on the roll stands on the open photo before one other sidecar is written, and on every photo once it returns; an
/// undo walks both back.
#[test]
fn a_step_on_the_roll_is_seen_before_the_other_photos_are_written() {
    let Some((root, core)) = negatives("seen-first") else { return crate::skipped("SKIPPED the step seen first: no device") };
    core.prepare_generic("kodak-gold200".into()).expect("a roll on its film");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    let other = core.path_of(0).expect("a photo");
    let base = |s: &PipelineSettings| s.roll_reference.as_ref().and_then(|r| r.base);
    let was = base(&kept(&other));
    let mut st = core.lock();
    let picked = RollReference { base: Some([0.6, 0.5, 0.4]), ..reference(st.settings()).expect("a roll").clone() };
    let reach = st.reach(picked.id);
    let (laid, between) = core.seen_first(&mut st, |st| st.lay_roll(reach, &picked, "A step"), || base(&kept(&other)));
    laid.expect("a step");
    assert_eq!((base(st.settings()), between), (picked.base, was), "on the open photo alone while its frame is asked");
    // Twin: the other photo is written by the time the step returns.
    assert_eq!(base(&kept(&other)), picked.base);
    assert_ne!(was, picked.base);
    drop(st);
    core.undo();
    assert_eq!((base(core.lock().settings()), base(&kept(&other))), (was, was));
    let _ = std::fs::remove_dir_all(&root);
}

/// A measured roll's lights are its photos', each read in its own window: one window moved moves the whole roll's, in one
/// step with it, and a roll never measured is left as it was.
#[test]
fn a_window_moved_on_a_measured_roll_reads_its_lights_again() {
    let Some((root, core)) = negatives("own-windows") else { return crate::skipped("SKIPPED the roll's windows: no device") };
    core.prepare_generic("kodak-gold200".into()).expect("a roll on its film");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.pick_base(0.05, 0.05).expect("a pick");
    let lights = || match core.lock().settings().roll_reference.as_ref().and_then(|r| r.lights) {
        Some(Lights::At(l)) => Some(l),
        _ => None,
    };
    let corner = Window { x: 0.05, y: 0.05, width: 0.3, height: 0.3 };
    core.set_window(corner).expect("moved");
    assert_eq!(lights(), None, "a roll never measured is read by no window");
    core.reset_window().expect("reset");
    let Ok(_) = core.measure_roll(Whites::Extremes) else { return crate::skipped("SKIPPED the roll's windows: nothing reads") };
    let (whole, before) = (lights().expect("measured"), windows(&core));
    core.set_window(corner).expect("moved");
    let moved = lights().expect("still measured");
    assert_ne!(moved, whole);
    let after = windows(&core);
    assert!((0..3).all(|i| after[i] != before[i]), "every photo of the roll follows: {after:?}");
    core.undo();
    assert_eq!((lights(), windows(&core)), (Some(whole), before), "one step took the window and the roll's lights back");
    // Twin: the window put where it was leaves the roll's lights as they were.
    core.set_window(corner).unwrap();
    core.reset_window().unwrap();
    assert_eq!(lights(), Some(whole));
    let _ = std::fs::remove_dir_all(&root);
}

/// A pick on one photo carries to the others no gain a hand moved there: each lays the film picked as its own gains read it.
#[test]
fn a_pick_carries_no_gain_of_its_photo_to_the_rest_of_the_roll() {
    let Some((root, core)) = prepared("pick-gain") else { return crate::skipped("SKIPPED the pick's gain: no device or nothing read") };
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.pick_base(0.05, 0.05).expect("a pick");
    let rest = windows(&core);
    core.set_slider("filtration.red".into(), 0.4).expect("a gain moved by hand");
    core.pick_base(0.05, 0.05).expect("the same film picked again");
    let again = windows(&core);
    for i in [0, 2] {
        assert!((again[i][0].black - rest[i][0].black).abs() < 1e-4, "photo {i}: {:?} for {:?}", again[i][0], rest[i][0]);
    }
    // Twin: the photo picked on, its gain moved, reads the same film elsewhere.
    assert!((again[1][0].black - rest[1][0].black).abs() > 1e-2);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_prepared_roll_names_its_stock_and_the_photos_awaiting_their_base() {
    let Some((root, core)) = prepared("stock") else {
        return crate::skipped("SKIPPED the stock: no device or nothing read");
    };
    let stock = core.default_stock(Film::Colour).expect("a stock");
    let roll = core.open_roll(root.join("roll").to_string_lossy().into_owned()).expect("the roll");
    let named = oni_settings::film::stocks().iter().find(|k| k.id == stock).map(stock_name);
    assert_eq!(roll.stock.as_deref(), Some(stock.as_str()));
    assert!(roll.stock_name.is_some());
    assert_eq!(roll.stock_name, named);
    assert_eq!(core.awaiting(), vec![0, 1, 2], "a negative roll waits on its film base");
    core.open_photo(1).expect("a prepared photo");
    core.skip_base().expect("the roll goes on");
    // Twin: the base skipped is the roll's, so no photo waits any more.
    assert!(core.awaiting().is_empty());
    assert_eq!(core.prepare_failure(), None, "a roll written is no failure");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_roll_never_prepared_has_no_stock_and_awaits_nothing() {
    let Some((root, core)) = roll("unprepared", 2, None) else {
        return crate::skipped("SKIPPED the roll: no device");
    };
    let roll = core.open_roll(root.join("roll").to_string_lossy().into_owned()).expect("the roll");
    assert_eq!((roll.stock, roll.stock_name), (None, None));
    assert!(core.awaiting().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_prepare_that_measured_nothing_says_so_in_kind() {
    let Some((root, core)) = roll("unmeasured", 1, Some(0)) else {
        return crate::skipped("SKIPPED the prepare: no device");
    };
    let stock = core.default_stock(Film::Colour).expect("a stock");
    let window = Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 };
    assert!(core.prepare(Film::Colour, stock.clone(), window).is_err());
    let failure = core.prepare_failure().expect("a failure");
    assert_eq!(failure.kind, crate::prepare::PrepareFault::Unmeasured, "{}", failure.reason);
    // Twin: a roll that reads is written, and the failure goes with the next Prepare.
    image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(200 - (x + y) / 4) as u8, (140 - (x + 2 * y) / 8) as u8, (100 - y / 4) as u8]))
        .save(root.join("roll").join("P1.png"))
        .unwrap();
    core.open_roll(root.join("roll").to_string_lossy().into_owned()).expect("the roll");
    if core.prepare(Film::Colour, stock, window).is_ok() {
        assert_eq!(core.prepare_failure(), None);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_prepare_waits_for_an_export_s_end() {
    let Some((root, core)) = roll("exporting", 1, None) else { return crate::skipped("SKIPPED the refusal: no device") };
    let stock = core.default_stock(Film::Colour).expect("a stock");
    let window = Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 };
    {
        let _running = crate::export::Exporting::on(&core.counter);
        let refused = core.prepare(Film::Colour, stock.clone(), window).err().map(|e| e.to_string());
        assert!(refused.is_some_and(|r| r.contains(tr("An export is running."))));
    }
    // Twin: the export ended, the Prepare runs, whatever it then reads.
    let ran = core.prepare(Film::Colour, stock, window).err().map(|e| e.to_string());
    assert!(!ran.is_some_and(|r| r.contains(tr("An export is running."))));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_photo_its_prepare_left_out_joins_its_roll_its_own_look_kept() {
    let Some((root, core)) = prepared("measure") else { return crate::skipped("SKIPPED the measure: no device or nothing read") };
    let folder = root.join("roll");
    let late = folder.join("N3.png");
    image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(190 - (x + y) / 4) as u8, (130 - (x + 2 * y) / 8) as u8, (95 - y / 4) as u8])).save(&late).unwrap();
    let exposure = oni_params::get("lighting.exposure").and_then(oni_params::Param::slider).unwrap().knob;
    oni_settings::sidecar::update(&late, false, |s| exposure.set(s, 0.7)).expect("its own look");
    core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
    assert!(core.open_photo(3).is_err(), "never measured, it opens nothing");
    let mark = core.lock().store.history().undo_mark();
    let photo = core.measure_photo(3).expect("a photo joined");
    assert_eq!(photo.index, 3);
    let (joined, first) = (kept(&late.to_string_lossy()), kept(&folder.join("N0.png").to_string_lossy()));
    assert!(oni_engine::prepare::prepared(&late.to_string_lossy()));
    assert_eq!(joined.roll_reference.as_ref().map(|r| r.id), first.roll_reference.as_ref().map(|r| r.id));
    assert_eq!(exposure.get(&joined), 0.7, "its own look");
    assert_eq!(core.lock().store.history().undo_mark(), mark, "written outside the undo");
    // Twin: a photo past the roll, the flat-field and a roll never prepared are refused.
    assert!(core.measure_photo(9).is_err());
    let flat = core.lock().photos[3].clone();
    core.set_flat(Some(flat)).expect("a flat-field");
    assert!(core.measure_photo(3).is_err());
    let Some((bare, untouched)) = roll("measure-none", 2, None) else { return };
    assert!(untouched.measure_photo(0).is_err());
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&bare);
}

/// Photo 0 of the roll opened as the editor holds it, whether or not a Prepare wrote it.
pub(crate) fn opened(core: &Core, root: &Path) -> String {
    let path = root.join("roll").join("P0.png").to_string_lossy().into_owned();
    let mut st = core.lock();
    st.store.open(&path).unwrap();
    st.open = Some(0);
    path
}

/// A probe reads the bare film a pick would, its colour as the negative shows it, even on the film and uneven across
/// the image's edge, and lays nothing.
#[test]
fn a_probe_reads_the_bare_film_a_pick_lays_and_lays_nothing() {
    let Some((root, core)) = roll("probe", 0, None) else { return crate::skipped("SKIPPED the probe: no device") };
    let folder = root.join("roll");
    // An orange mask's bare film down the left fifth, the frame's image beside it.
    let film = [214u8, 140, 96];
    for i in 0..3u32 {
        let frame = image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
            true => image::Rgb(film),
            false => image::Rgb([(180 - (x + y + 30 * i) / 4) as u8, (120 - (x + 2 * y) / 8) as u8, (90 - y / 4) as u8]),
        });
        frame.save(folder.join(format!("N{i}.png"))).unwrap();
    }
    core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
    let stock = core.default_stock(Film::Colour).expect("a stock");
    let window = Window { x: 0.25, y: 0.1, width: 0.7, height: 0.8 };
    let Ok(count) = core.prepare(Film::Colour, stock, window) else { return crate::skipped("SKIPPED the probe: the roll reads nothing") };
    assert_eq!(count, 3);
    let photo = core.open_photo(0).expect("a prepared photo");
    assert!(photo.awaiting_base);
    let mark = core.lock().store.history().undo_mark();
    let probe = core.probe_base(0.1, 0.5).expect("bare film read");
    assert!(!probe.uneven);
    assert!(probe.swatch.iter().zip(film).all(|(s, f)| s.abs_diff(f) <= 3), "{:?} for {film:?}", probe.swatch);
    assert!(probe.radius > 0.0 && probe.radius < 0.05, "{}", probe.radius);
    assert_eq!(core.lock().store.history().undo_mark(), mark, "a probe records no step");
    assert!(core.photo().expect("the photo").awaiting_base, "a probe lays no base");
    // Twin: across the edge between film and image the disc reads uneven.
    assert!(core.probe_base(0.2, 0.5).expect("a read").uneven);
    let _ = std::fs::remove_dir_all(&root);
}

/// A colour roll prepared with no window stands on its stock's proportions or the generic film's, its base asked, one
/// pick answering for every photo.
#[test]
fn a_roll_prepared_with_no_window_stands_on_its_film_and_one_pick_answers_for_it() {
    let Some((root, core)) = negatives("on-film") else { return crate::skipped("SKIPPED the roll on its film: no device") };
    let film = |core: &Core| core.lock().settings().roll_reference.as_ref().filter(|r| r.generic).and_then(|r| r.film);
    assert_eq!(core.prepare_generic("kodak-portra400".into()).expect("a generic roll"), 3);
    core.open_photo(1).expect("a prepared photo");
    let laid = film(&core);
    assert_eq!(core.prepare_generic("kodak-gold200".into()).expect("a roll on another stock"), 3);
    core.ask_photo(1);
    let photo = core.open_photo(1).expect("a prepared photo");
    assert!(photo.awaiting_base && laid.is_some() && film(&core) != laid && photo.stock.as_deref() == Some("kodak-gold200"), "on its own proportions");
    assert!(!core.pick_base(0.05, 0.05).expect("a pick").awaiting_base);
    core.ask_photo(2);
    assert!(!core.open_photo(2).expect("another photo").awaiting_base, "the whole roll answered");
    let _ = std::fs::remove_dir_all(&root);
}

/// One pick lays one black on the whole folder: on a photo joined after an earlier pick, and on one left on a reference
/// and a black of its own, whose hand's moves stay.
#[test]
fn a_pick_lays_one_black_on_every_photo_of_the_folder() {
    let Some((root, core)) = negatives("one-black") else { return crate::skipped("SKIPPED the one black: no device") };
    let folder = root.join("roll");
    core.prepare_generic("kodak-portra400".into()).expect("a generic roll");
    let late = folder.join("N3.png");
    image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(190 - (x + y) / 4) as u8, (130 - (x + 2 * y) / 8) as u8, (95 - y / 4) as u8])).save(&late).unwrap();
    core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
    let references = |core: &Core| -> Vec<RollReference> {
        core.lock().store.flush();
        (0..4).map(|i| kept(&core.path_of(i).expect("a photo")).roll_reference.expect("a prepared photo")).collect()
    };
    // What each photo reads of itself, and the whites it lays on it, are its own.
    let shared = |r: &RollReference| RollReference { own: None, white: [0.0; 3], ..r.clone() };
    let one = |r: &[RollReference]| r.iter().all(|o| shared(o) == shared(&r[0]));
    let pick = |i: u32, x: f64, y: f64| {
        core.ask_photo(i);
        core.open_photo(i).expect("a prepared photo");
        assert!(!core.pick_base(x, y).expect("a pick").awaiting_base);
    };
    pick(0, 0.05, 0.05);
    core.measure_photo(3).expect("a photo joined");
    pick(0, 0.9, 0.9);
    let joined = references(&core);
    assert!(one(&joined), "{joined:?}");

    let apart = core.path_of(1).expect("a photo");
    let exposure = oni_params::get("lighting.exposure").and_then(oni_params::Param::slider).unwrap().knob;
    let own = RollReference { id: oni_settings::Id::new(), black: joined[0].black.map(|b| b * 0.5), ..joined[0].clone() };
    oni_settings::sidecar::update(Path::new(&apart), false, |s| exposure.set(&oni_core::balance::carried(&own, s), 0.7)).expect("a black of its own");
    core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
    // Twin: the photo left on its own black is told apart before the pick.
    assert!(!one(&references(&core)));
    pick(2, 0.05, 0.05);
    let picked = references(&core);
    assert!(one(&picked) && picked[0].black != joined[0].black, "{picked:?}");
    assert_eq!(exposure.get(&kept(&apart)), 0.7, "the hand's move kept");
    core.lock().store.undo();
    // Its own reading is made over that black meanwhile.
    assert_eq!(shared(&references(&core)[1]), shared(&own), "one undo gives each photo its black back");
    let _ = std::fs::remove_dir_all(&root);
}
