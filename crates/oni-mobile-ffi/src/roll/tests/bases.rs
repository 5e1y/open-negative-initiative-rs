//! A film's black laid with no hand, by a roll's Prepare or as a photo alone opens, where its bare film is sure.

use super::*;
use oni_settings::frame::RollReference;

/// A colour negative with its rebate round the picture, or cut to the picture, saved at `file`.
pub(crate) fn negative(file: &Path, scene: u32, rebate: bool) {
    let (w, h, margin) = (600u32, 400u32, if rebate { 36 } else { 0 });
    let picture = |x: u32, y: u32| {
        let (u, v) = (x as f32 / 60.0 + scene as f32, y as f32 / 45.0 + 2.0 * scene as f32);
        let dense = 0.2 + 0.32 * (1.0 + u.sin() * v.cos());
        // Dyes the scene spreads apart, as a colour film's are.
        [0.3 + dense, 0.55 + dense * (1.0 + 0.25 * v.sin()), 0.8 + dense * (1.0 + 0.25 * u.cos())]
    };
    image::RgbImage::from_fn(w, h, |x, y| {
        let inside = (margin..w - margin).contains(&x) && (margin..h - margin).contains(&y);
        // The densities over the lamp's white, the holder's on the border.
        let d = match inside {
            true => picture(x, y),
            false if x.min(w - 1 - x).min(y).min(h - 1 - y) < 8 => [3.0; 3],
            false => [0.3, 0.55, 0.8],
        };
        image::Rgb(d.map(|d| crate::srgb_code(10f32.powf(-d))))
    })
    .save(file)
    .unwrap();
}

fn rolled(name: &str, rebate: bool) -> Option<(PathBuf, Arc<Core>)> {
    let (root, core) = roll(name, 0, None)?;
    let folder = root.join("roll");
    (0..4).for_each(|i| negative(&folder.join(format!("N{i}.png")), i, rebate));
    core.open_roll(folder.to_string_lossy().into_owned()).ok()?;
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    Some((root, core))
}

fn references(core: &Core) -> Vec<RollReference> {
    core.lock().store.flush();
    (0..4).map(|i| kept(&core.path_of(i).expect("a photo")).roll_reference.expect("on the roll")).collect()
}

/// Prepare lays the roll's one black where its photos show their rebate, as a pick there does, each photo then read for
/// itself; the point it was read at is told.
#[test]
fn a_prepare_lays_the_black_its_photos_show() {
    let Some((root, core)) = rolled("bases", true) else { return crate::skipped("SKIPPED the black found: no device") };
    assert!(core.awaiting().is_empty(), "no photo asks its base");
    core.behind.idle();
    let laid = references(&core);
    assert!(laid.iter().all(|r| r.base.is_some() && r.black == laid[0].black && r.own.is_some_and(|o| o.black == r.black)), "{laid:?}");
    core.ask_photo(0);
    let photo = core.open_photo(0).expect("a prepared photo");
    let at = core.find_base().expect("where it was read");
    assert!(!photo.awaiting_base && at.x.min(1.0 - at.x).min(at.y).min(1.0 - at.y) < 0.09, "on the rebate: {at:?}");
    core.pick_base(at.x, at.y).expect("a pick there");
    let picked = references(&core)[0].black;
    assert!((0..3).all(|c| (picked[c] - laid[0].black[c]).abs() < 5e-3), "{picked:?} for {:?}", laid[0].black);
    // Twin: a pick in the picture lays another.
    core.pick_base(0.5, 0.5).expect("a pick elsewhere");
    let elsewhere = references(&core)[0].black;
    assert!((0..3).any(|c| (elsewhere[c] - laid[0].black[c]).abs() > 5e-2));
    let _ = std::fs::remove_dir_all(&root);
}

/// Photos cut to their pictures leave the roll waiting on the hand, its point standing on the lightest film seen.
#[test]
fn a_roll_showing_no_rebate_waits_on_the_hand() {
    let Some((root, core)) = rolled("bases-cut", false) else { return crate::skipped("SKIPPED the black not found: no device") };
    assert_eq!(core.awaiting(), vec![0, 1, 2, 3]);
    core.ask_photo(1);
    let photo = core.open_photo(1).expect("a prepared photo");
    assert!(photo.awaiting_base && core.find_base().is_some());
    let _ = std::fs::remove_dir_all(&root);
}

/// A photo opened alone has its black laid as it opens, no undo step, on itself alone; one cut to its picture waits.
#[test]
fn a_photo_alone_opens_on_the_black_it_shows() {
    let Some((root, core)) = roll("bases-alone", 0, None) else { return crate::skipped("SKIPPED the photo alone: no device") };
    let files = [("framed.png", true), ("cut.png", false)].map(|(name, rebate)| {
        let file = root.join(name);
        negative(&file, 1, rebate);
        file.to_string_lossy().into_owned()
    });
    core.open_photos(root.join("apart").to_string_lossy().into_owned(), files.to_vec()).expect("opened");
    core.ask_photo(0);
    let photo = core.open_photo(0).expect("a photo");
    assert!(!photo.awaiting_base && !photo.can_undo && photo.base_shown.is_some(), "{} {:?} {:?}", photo.awaiting_base, photo.laid_film, photo.base_shown);
    core.ask_photo(1);
    // Twin: nothing of the other's black lies on this one.
    let cut = core.open_photo(1).expect("a photo");
    assert!(cut.awaiting_base && cut.base_shown.is_some());
    let _ = std::fs::remove_dir_all(&root);
}

/// The point follows the black on every photo of a roll, whatever was forgotten since: the engine started again, a photo
/// turned over on its scan, the black picked elsewhere and that pick undone.
#[test]
fn the_point_lies_where_each_photo_holds_the_black_laid() {
    let Some((root, core)) = rolled("bases-each", true) else { return crate::skipped("SKIPPED the black on each photo: no device") };
    let laid = references(&core)[0].black;
    let near = |core: &Core, index: u32| {
        core.ask_photo(index);
        core.open_photo(index).expect("a photo");
        let at = core.find_base().expect("a place");
        let mut st = core.lock();
        let (read, _, r, s) = st.base_at(at.x, at.y).expect("a reading");
        let black = oni_measure::roll::rebased(&r, read.fractions, s.mode).black;
        (at, (0..3).map(|c| (black[c] - laid[c]).abs()).fold(0.0, f32::max))
    };
    for index in 0..4 {
        assert!(near(&core, index).1 < 1e-2, "photo {index}");
    }
    core.lock().bases.clear();
    assert!(near(&core, 0).1 < 1e-2, "looked for again");
    // Twin: the middle of the picture reads another black, picked there the point stands there, and undone it goes back.
    let photo = core.pick_base(0.5, 0.5).expect("a pick");
    assert!(photo.base_laid);
    let picked = photo.base_shown.expect("the pick's place");
    assert_eq!((picked.x, picked.y), (0.5, 0.5));
    core.undo();
    let (back, off) = near(&core, 0);
    assert!(off < 1e-2 && (back.x, back.y) != (0.5, 0.5), "{back:?} {off}");
    let _ = std::fs::remove_dir_all(&root);
}

/// The search tells each photo as it is read, so the screen shows which it still waits on.
#[test]
fn the_search_for_a_black_tells_each_photo_it_has_read() {
    let Some((root, core)) = rolled("black-told", true) else { return crate::skipped("SKIPPED the black's search told: no device") };
    let photos: Vec<_> = (0..4).map(|i| core.path_of(i).unwrap()).map(|p| (p.clone(), kept(&p))).collect();
    let counter = crate::Counter::default();
    let doing = counter.acting(crate::Act::Reading);
    doing.over(crate::Act::Black, 4, vec![0, 1, 2, 3]);
    let at = |path: &str| photos.iter().position(|(p, _)| p == path).map(|i| i as u32);
    crate::roll::found(&photos[..3], |path| doing.one(at(path))).expect("read");
    // Twin: the photo it was not given is still waited on.
    assert_eq!(counter.told(None), Some(crate::Doing { act: crate::Act::Black, done: 3, total: 4, under: vec![3], share: None }));
    let _ = std::fs::remove_dir_all(&root);
}
