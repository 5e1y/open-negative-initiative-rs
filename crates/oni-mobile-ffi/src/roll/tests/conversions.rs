//! What a photo's own controls, a step walked back and a reading of the roll lay on each photo of it.

use super::*;
use oni_settings::frame::{FlatFieldMask, RollReference};

fn all(core: &Core) -> Vec<PipelineSettings> {
    core.lock().store.flush();
    (0..core.lock().photos.len() as u32).map(|i| kept(&core.path_of(i).expect("a photo"))).collect()
}

fn references(core: &Core) -> Vec<RollReference> {
    all(core).into_iter().map(|s| s.roll_reference.expect("on the roll")).collect()
}

fn go(core: &Core, i: u32) -> Photo {
    core.ask_photo(i);
    core.open_photo(i).expect("a prepared photo")
}

/// A colour roll laid with no frame read, photo 1 open on it.
fn laid(name: &str) -> Option<(PathBuf, Arc<Core>)> {
    let (root, core) = negatives(name)?;
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    go(&core, 1);
    Some((root, core))
}

/// The most two references' proportions differ.
fn apart(a: &RollReference, b: &RollReference) -> f32 {
    let (a, b) = (a.spreads.and_then(|s| s.camps).expect("read"), b.spreads.and_then(|s| s.camps).expect("read"));
    (0..2).map(|c| (a[c] - b[c]).abs()).fold(0.0, f32::max)
}

/// A channel's gain, its stretch and the measuring window are their photo's own: moved on one, the others stay as they were.
#[test]
fn a_photo_s_own_channel_moves_no_other_photo() {
    let Some((root, core)) = laid("own-channel") else { return crate::skipped("SKIPPED a photo's own channel: no device") };
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    let slider = |id: &'static str| Box::new(move |c: &Core| _ = c.set_slider(id.into(), 0.6).expect("a slider")) as Box<dyn Fn(&Core)>;
    let window = Box::new(|c: &Core| _ = c.set_window(Window { x: 0.3, y: 0.2, width: 0.4, height: 0.4 }).expect("a window"));
    let mut moved_others = Vec::new();
    for (name, moved) in [("gain", slider("filtration.red")), ("stretch", slider("stretch.green")), ("window", window)] {
        let before = all(&core);
        moved(&core);
        let after = all(&core);
        assert_ne!(after[1], before[1], "{name}");
        if (&after[0], &after[2]) != (&before[0], &before[2]) {
            moved_others.push(name);
        }
        core.undo();
    }
    assert!(moved_others.is_empty(), "{moved_others:?}");
    // Twin: what the panel says is the roll's still reaches every photo of it.
    let was = all(&core);
    core.lock().store.apply(oni_core::command::Command::Each(oni_core::command::Each::new(|_, s| PipelineSettings { density_ceiling: s.density_ceiling + 0.5, ..s.clone() })));
    assert!(all(&core).iter().zip(&was).all(|(a, b)| a.density_ceiling == b.density_ceiling + 0.5));
    let _ = std::fs::remove_dir_all(&root);
}

/// A step of the roll taken back and laid again leaves the photo open meanwhile on what it read of itself.
#[test]
fn a_step_walked_over_the_open_photo_leaves_it_read() {
    let Some((root, core)) = laid("walked") else { return crate::skipped("SKIPPED the step walked: no device") };
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    let path = core.path_of(2).expect("a photo");
    // The photo as the pick left it, before the reading behind the hand.
    let unread = |s: &PipelineSettings| {
        let r = s.roll_reference.clone().unwrap();
        oni_core::balance::carried(&oni_settings::span::placed(RollReference { own: None, ..r }), s)
    };
    go(&core, 2);
    let shown = core.lock().settings().clone();
    core.undo();
    core.redo();
    let walked = core.lock().settings().clone();
    assert_eq!((&walked.roll_reference, &walked.levels, walked.geometry.measure_window), (&shown.roll_reference, &shown.levels, shown.geometry.measure_window));
    // Twin: unread, the photo stands on other whites.
    assert_ne!(unread(&shown).levels, shown.levels, "{path}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll prepared again with no flat-field named stands on none, whatever its photos were corrected by.
#[test]
fn a_flat_field_taken_off_is_off_every_photo_prepared_again() {
    let Some((root, core)) = negatives("flat-off") else { return crate::skipped("SKIPPED the flat-field taken off: no device") };
    let flat = root.join("flat.png");
    image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(240 - x / 5) as u8, (240 - y / 5) as u8, 230])).save(&flat).unwrap();
    let masks = || all(&core).iter().map(|s| s.flat_field.mask).collect::<Vec<_>>();
    core.set_flat(Some(flat.to_string_lossy().into_owned())).expect("a flat-field");
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    assert_eq!(masks(), [FlatFieldMask::Custom; 3]);
    core.set_flat(None).expect("none");
    assert_eq!(core.prepared_on(0, Film::Colour).expect("a photo").1.flat_field.mask, FlatFieldMask::None, "the step's own picture");
    core.prepare_generic("kodak-portra400".into()).expect("laid again");
    assert_eq!(masks(), [FlatFieldMask::None; 3]);
    let _ = std::fs::remove_dir_all(&root);
}

/// The proportions a roll shares are read over the black it stands on, whichever of the two came first.
#[test]
fn a_roll_s_proportions_are_read_over_the_black_it_stands_on() {
    let Some((root, core)) = laid("black-after") else { return crate::skipped("SKIPPED the black after: no device") };
    core.pick_base(0.05, 0.05).expect("a pick");
    core.measure_roll(Whites::Camps).expect("read together");
    let first = references(&core)[1].clone();
    core.pick_base(0.9, 0.9).expect("another black");
    core.behind.idle();
    core.lay_shared();
    let after = references(&core);
    core.measure_roll(Whites::Camps).expect("read again");
    let again = references(&core);
    assert!(apart(&after[1], &again[1]) < 1e-5 && after[0].white == again[0].white, "{after:?} {again:?}");
    // Twin: the first black's proportions are others.
    assert!(apart(&first, &again[1]) > 1e-3, "{first:?} {again:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll whose base was passed reads its proportions over the black its photos say: read again, it finds them again.
#[test]
fn a_roll_with_no_base_picked_is_read_over_the_black_it_takes() {
    let Some((root, core)) = laid("black-passed") else { return crate::skipped("SKIPPED the black passed: no device") };
    core.skip_base().expect("passed");
    core.behind.idle();
    let was = references(&core)[1].black;
    core.measure_roll(Whites::Camps).expect("read together");
    core.behind.idle();
    let first = references(&core);
    core.measure_roll(Whites::Camps).expect("read again");
    core.behind.idle();
    let again = references(&core);
    // Twin: the measure moved the black, so proportions read over the first one would differ.
    assert_ne!(first[1].black, was);
    assert!(first[1].black == again[1].black && apart(&first[1], &again[1]) < 1e-5, "{first:?} {again:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A black and white photo put back alone stands on its own lights, and on the roll's again once linked.
#[test]
fn a_monochrome_photo_put_back_alone_stands_on_its_own_lights() {
    let Some((root, core)) = negatives("mono-alone") else { return crate::skipped("SKIPPED the monochrome photo: no device") };
    let stock = core.default_stock(Film::Monochrome).expect("a stock");
    if core.prepare(Film::Monochrome, stock, WINDOW).is_err() {
        return crate::skipped("SKIPPED the monochrome photo: nothing reads");
    }
    // Not the photo of the brightest lights, which its roll's stand on.
    go(&core, 1);
    core.skip_base().expect("the black its photos read");
    core.measure_roll(Whites::Extremes).expect("read together");
    let linked = windows(&core);
    assert_eq!(core.set_linked(false).expect("alone").linked, Some(false));
    let alone = windows(&core);
    assert!(alone[1] != linked[1] && (alone[0], alone[2]) == (linked[0], linked[2]), "{alone:?} {linked:?}");
    core.set_linked(true).expect("linked");
    assert_eq!(windows(&core), linked);
    // A photo an earlier app left alone, never read for itself, keeps its picture as it opens.
    let path = core.path_of(0).expect("a photo");
    let parted = |s: &PipelineSettings| PipelineSettings { roll_reference: s.roll_reference.clone().map(|r| RollReference { alone: true, own: None, ..r }), ..s.clone() };
    oni_settings::sidecar::update(Path::new(&path), false, parted).expect("written");
    go(&core, 0);
    assert_eq!(core.lock().settings().levels.windows(), linked[0]);
    let _ = std::fs::remove_dir_all(&root);
}

/// A photo nothing can be read on is never put back alone: it says so and stays on its roll.
#[test]
fn a_photo_that_reads_nothing_stays_linked() {
    let Some((root, core)) = negatives("alone-blank") else { return crate::skipped("SKIPPED the blank photo: no device") };
    let folder = root.join("roll");
    image::RgbImage::from_pixel(300, 200, image::Rgb([0, 0, 0])).save(folder.join("N3.png")).unwrap();
    core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    go(&core, 1);
    core.pick_base(0.05, 0.05).expect("a pick");
    core.measure_roll(Whites::Camps).expect("read together");
    let blank = go(&core, 3);
    assert_eq!(blank.linked, Some(true));
    let mark = core.lock().store.history().undo_mark();
    assert!(core.set_linked(false).is_err());
    assert_eq!((core.photo().unwrap().linked, core.lock().store.history().undo_mark()), (Some(true), mark));
    // Twin: a photo that reads is put back alone.
    go(&core, 1);
    assert_eq!(core.set_linked(false).expect("alone").linked, Some(false));
    let _ = std::fs::remove_dir_all(&root);
}

/// Extremes may be chosen before the film's base is answered: nothing is read yet, the pick then reads each photo's lights.
#[test]
fn extremes_chosen_before_the_base_are_read_by_the_pick() {
    let Some((root, core)) = laid("early-extremes") else { return crate::skipped("SKIPPED the early extremes: no device") };
    assert!(core.whites_picture(1, Whites::Extremes, 96).is_ok());
    let chosen = core.set_whites(Whites::Extremes).expect("chosen");
    assert_eq!((chosen.whites, chosen.awaiting_base), (Some(Whites::Extremes), true));
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    let after = references(&core);
    assert!(after.iter().all(|r| r.own.is_some_and(|o| r.white == o.lights)), "{after:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll read while the hand walks to a photo left on a reference of its own is laid all the same.
#[test]
fn a_roll_read_lands_on_a_photo_left_on_another_reference() {
    let Some((root, core)) = laid("another-id") else { return crate::skipped("SKIPPED the other reference: no device") };
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    let path = core.path_of(2).expect("a photo");
    let apart = |s: &PipelineSettings| PipelineSettings { roll_reference: s.roll_reference.clone().map(|r| RollReference { id: oni_settings::Id::new(), ..r }), ..s.clone() };
    oni_settings::sidecar::update(Path::new(&path), false, apart).expect("a reference of its own");
    go(&core, 1);
    // Walked to while the roll reads.
    let photo = core.roll_measured(Whites::Camps, || _ = go(&core, 2)).expect("laid");
    assert_eq!(photo.index, 2);
    let after = references(&core);
    assert!(photo.linked == Some(true) && after.iter().all(|r| r.spreads.is_some() && r.spreads == after[0].spreads), "{after:?}");
    let _ = std::fs::remove_dir_all(&root);
}
