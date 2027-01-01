//! A roll whose photos share their black alone, then read together, and a photo put back on its own reading.

use super::*;
use oni_settings::frame::RollReference;

fn references(core: &Core) -> Vec<RollReference> {
    core.lock().store.flush();
    (0..3).map(|i| kept(&core.path_of(i).expect("a photo")).roll_reference.expect("on the roll")).collect()
}

/// The spans of a reference over green's.
fn proportions(r: &RollReference) -> [f32; 2] {
    let span = [0, 1, 2].map(|c| r.white[c] - r.black[c]);
    [span[0] / span[1], span[2] / span[1]]
}

fn near(a: [f32; 2], b: [f32; 2]) -> bool {
    (0..2).all(|c| (a[c] - b[c]).abs() < 1e-3)
}

/// A pick lays one black on every photo, each then read for itself; read together they stand on one set of proportions,
/// each on its own lights, and the photo put back alone finds its first picture, the others left on the roll's.
#[test]
fn photos_share_their_black_alone_until_their_roll_is_read_together() {
    let Some((root, core)) = negatives("own") else { return crate::skipped("SKIPPED the photos read alone: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    let picked = core.pick_base(0.05, 0.05).expect("a pick");
    assert_eq!((picked.whites, picked.linked), (Some(Whites::Straightened), None));
    core.behind.idle();
    let one_by_one = references(&core);
    assert!(one_by_one.iter().all(|r| r.black == one_by_one[0].black && r.own.is_some_and(|o| o.black == r.black)), "{one_by_one:?}");
    assert!(one_by_one[0].white != one_by_one[1].white && one_by_one[1].white != one_by_one[2].white, "each on its own lights");
    let looks: Vec<Vec<u8>> = (0..3).map(|i| core.thumbnail(i, 0).expect("a tile").rgba).collect();

    let together = core.measure_roll(Whites::Straightened).expect("read together");
    assert_eq!((together.whites, together.linked), (Some(Whites::Straightened), Some(true)));
    let linked = references(&core);
    assert!(linked.iter().all(|r| near(proportions(r), proportions(&linked[0])) && r.spreads.is_some()), "one film for the roll: {linked:?}");
    // Twin: read one by one they differed.
    assert!(!one_by_one.iter().all(|r| near(proportions(r), proportions(&one_by_one[0]))));
    assert!(linked[0].white != linked[2].white, "each reaches its own light");
    assert!(linked.iter().zip(&one_by_one).all(|(a, b)| a.own == b.own), "each keeps what it read of itself");

    assert_eq!(core.set_linked(false).expect("put back alone").linked, Some(false));
    let parted = references(&core);
    assert_eq!(parted[1].white, one_by_one[1].white);
    // Twin: the others stay on the roll's white.
    assert!(parted[0].white == linked[0].white && parted[2].white == linked[2].white);
    assert_eq!(core.thumbnail(1, 0).expect("a tile").rgba, looks[1], "its first picture");
    let turned = core.set_whites(Whites::Extremes).expect("another choice for the roll");
    assert_eq!(turned.linked, Some(false), "a choice of whites links no photo again");
    core.undo();
    assert_eq!(core.set_linked(true).expect("linked again").linked, Some(true));
    assert_eq!(references(&core)[1].white, linked[1].white);
    core.undo();
    assert_eq!(references(&core)[1].white, parted[1].white, "one step");
    let _ = std::fs::remove_dir_all(&root);
}

/// A window moved on one photo reads that photo alone again, one step, its roll not read together.
#[test]
fn a_window_moved_reads_its_photo_alone_again() {
    let Some((root, core)) = negatives("own-window") else { return crate::skipped("SKIPPED the photo's window: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    let before = references(&core);
    core.set_window(Window { x: 0.05, y: 0.05, width: 0.4, height: 0.4 }).expect("moved");
    let after = references(&core);
    assert!(after[1].own != before[1].own && after[1].white != before[1].white && after[1].black == before[1].black);
    // Twin: the photos beside it read nothing again.
    assert_eq!((&after[0], &after[2]), (&before[0], &before[2]));
    core.undo();
    assert_eq!(references(&core)[1], before[1]);
    let _ = std::fs::remove_dir_all(&root);
}

/// A photo never read for itself is as it is shown: its tile and its opening read it over the roll's black, whatever its
/// sidecar still says, and a roll nothing read together has no link to break.
#[test]
fn a_photo_is_read_before_it_is_shown() {
    let Some((root, core)) = negatives("own-shown") else { return crate::skipped("SKIPPED the photo shown: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(0);
    core.open_photo(0).expect("a prepared photo");
    core.pick_base(0.05, 0.05).expect("a pick");
    assert!(core.set_linked(false).is_err() && core.set_linked(true).is_err());
    core.behind.idle();
    let path = core.path_of(2).expect("a photo");
    let read = kept(&path);
    let tile = core.thumbnail(2, 0).expect("a tile").rgba;
    let forgotten = |s: &PipelineSettings| {
        let r = s.roll_reference.clone().unwrap();
        oni_core::balance::carried(&oni_settings::span::placed(RollReference { own: None, ..r }), s)
    };
    oni_settings::sidecar::update(Path::new(&path), false, forgotten).expect("written");
    let waiting = kept(&path);
    // Twin: before it is read, its sidecar stands on its film's proportions.
    assert!(waiting.roll_reference.as_ref().unwrap().unread() && waiting.levels != read.levels);
    assert_eq!(core.thumbnail(2, 0).expect("a tile").rgba, tile);
    core.ask_photo(2);
    core.open_photo(2).expect("opened");
    let shown = core.lock().settings().clone();
    assert_eq!(shown.roll_reference, read.roll_reference);
    assert!(!core.photo().unwrap().can_undo || core.lock().settings().levels == shown.levels, "a reading is no step");
    let _ = std::fs::remove_dir_all(&root);
}

/// The film aimed at is read over while the hand stands there, so its pick reads nothing; twin: a pick on a film never
/// aimed at makes its reading then.
#[test]
fn a_pick_finds_its_photo_read_while_the_hand_aimed() {
    let Some((root, core)) = negatives("own-aimed") else { return crate::skipped("SKIPPED the film aimed at: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    let path = core.path_of(1).expect("a photo");
    let held = || {
        let name = format!("{:016x}.spreads", oni_engine::render::copies::hashed(&path));
        std::fs::read(oni_engine::render::copies::folder().expect("a folder").join(name)).ok()
    };
    assert!(held().is_none(), "no film, no reading");
    core.probe_base(0.05, 0.05).expect("a film");
    core.behind.idle();
    let aimed = held().expect("read while the hand aimed");
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    assert!(held().as_ref() == Some(&aimed) && core.lock().settings().roll_reference.as_ref().is_some_and(|r| r.own.is_some()));
    core.pick_base(0.5, 0.5).expect("another pick");
    core.behind.idle();
    assert!(held() != Some(aimed));
    let _ = std::fs::remove_dir_all(&root);
}

/// Each conversion's picture is the photo as that conversion shows it once chosen, on a roll read one by one or together,
/// and drawing it lays nothing.
#[test]
fn each_conversion_is_pictured_as_it_would_be_laid() {
    let Some((root, core)) = negatives("own-pictured") else { return crate::skipped("SKIPPED the conversions pictured: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    for together in [false, true] {
        if together {
            core.measure_roll(Whites::Camps).expect("read together");
        }
        let before = references(&core);
        let offered = core.photo().unwrap().conversions;
        let pictured: Vec<Vec<u8>> = offered.iter().map(|w| core.whites_picture(1, *w, 96).expect("a picture").expect("the open photo").rgba).collect();
        assert_eq!(references(&core), before, "nothing laid");
        for (w, seen) in offered.iter().zip(&pictured) {
            core.set_whites(*w).expect("chosen");
            assert!(core.render(96, false).expect("a render").rgba == *seen, "{w:?} as pictured");
        }
        // Twin: the conversions differ, so a picture of another one would be told.
        assert!(pictured[0] != pictured[3]);
        core.set_whites(Whites::Camps).expect("back");
    }
    assert!(core.whites_picture(0, Whites::Camps, 96).expect("no fault").is_none(), "another photo's is not drawn on this one");
    let _ = std::fs::remove_dir_all(&root);
}

/// A photo laid with no frame read opens on its automatic Highlights, its Exposure at rest, and one no mode laid keeps its
/// look until a press, which moves Highlights alone.
#[test]
fn a_one_shot_photo_opens_on_the_paper_s_white_and_one_laid_before_moves_on_a_press_alone() {
    let Some((root, core)) = negatives("own-paper-white") else { return crate::skipped("SKIPPED the paper's white: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.pick_base(0.05, 0.05).expect("a pick");
    core.behind.idle();
    let print = || core.lock().settings().print;
    let opened = print();
    assert!(opened.highlights != 0.0 && (opened.white_point, opened.exposure) == (0.0, 0.0), "{opened:?}");
    core.flush();
    // The photo as no mode laid it.
    let path = core.path_of(2).expect("a photo");
    oni_settings::sidecar::update(Path::new(&path), false, |s| PipelineSettings { print: Default::default(), auto_white_point: None, ..s.clone() }).expect("written");
    core.ask_photo(2);
    core.open_photo(2).expect("a photo laid before");
    core.behind.idle();
    assert_eq!(print(), Default::default(), "nothing moves as it opens");
    core.press("lighting.auto-white".into()).expect("a press");
    let laid = print();
    assert!(laid.highlights != 0.0 && laid == oni_settings::tone::Print { highlights: laid.highlights, ..Default::default() }, "{laid:?}");
    // Twin: the hand's own Exposure stays, and the lights, read before it, are laid alike.
    core.set_slider("lighting.exposure".into(), 0.55).expect("a slider");
    let hand = print().exposure;
    core.press("lighting.auto-white".into()).expect("a press");
    assert!((print().exposure, print().highlights) == (hand, laid.highlights) && hand != 0.0);
    let _ = std::fs::remove_dir_all(&root);
}

/// Once its base is answered each photo's Highlights lies on its own lights, read again as its black moves, in the pick's
/// one step and marking no photo edited; one the hand set stays.
#[test]
fn every_photo_s_automatic_white_point_follows_its_black() {
    let Some((root, core)) = negatives("own-white-follows") else { return crate::skipped("SKIPPED the White point following the black: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    let all = || -> Vec<PipelineSettings> {
        core.lock().store.flush();
        (0..3).map(|i| kept(&core.path_of(i).expect("a photo"))).collect()
    };
    let whites = |of: &[PipelineSettings]| of.iter().map(|s| s.auto_white_point.expect("a reading")).collect::<Vec<_>>();
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.behind.idle();
    assert_eq!(whites(&all()), [oni_core::auto::ASSUMED; 3], "no light is read before the base");
    core.pick_base(0.05, 0.05).expect("a pick");
    let opened = core.lock().settings().clone();
    core.behind.idle();
    let first = all();
    let pressed = |i: usize| {
        let path = core.path_of(i as u32).expect("a photo");
        oni_engine::measuring::white::read(&path, &windowed(&path, &first[i], &core.scanned()), false).expect("a reading")
    };
    assert_eq!(whites(&first), [pressed(0), pressed(1), pressed(2)], "each on what its key reads");
    assert_eq!((opened.print, opened.auto_white_point), (first[1].print, first[1].auto_white_point), "the open one as it was picked");
    assert!(core.frames().iter().all(|f| !f.edited), "no reading is an edit");
    let hand = 0.2;
    core.set_slider("lighting.highlights".into(), hand).expect("a slider");
    let set = core.lock().settings().print;
    core.ask_photo(0);
    core.open_photo(0).expect("another photo");
    assert_eq!(core.lock().settings().print, first[0].print, "it opens as its tile shows it");
    core.pick_base(0.5, 0.5).expect("another pick");
    core.behind.idle();
    let second = all();
    assert_ne!(second[0].roll_reference.as_ref().unwrap().black, first[0].roll_reference.as_ref().unwrap().black);
    assert!(second[0].print.highlights != first[0].print.highlights && second[2].print.highlights != first[2].print.highlights, "{:?} {:?}", whites(&first), whites(&second));
    // Twin: the hand's own is no reading's to move.
    assert_eq!(second[1].print, set);
    core.undo();
    core.behind.idle();
    assert_eq!(core.lock().settings().print, first[0].print, "one step");
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll read together by a build that never straightened the film keeps its picture; put there, each photo is read for
/// itself, nothing shared, until its roll is read together again.
#[test]
fn a_roll_read_before_the_film_was_straightened_is_read_again_for_it() {
    let Some((root, core)) = negatives("own-straightened") else { return crate::skipped("SKIPPED the film straightened: no device") };
    core.prepare_generic("kodak-portra400".into()).expect("a roll laid");
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    core.pick_base(0.05, 0.05).expect("a pick");
    core.measure_roll(Whites::Camps).expect("read together");
    core.behind.idle();
    let whole = references(&core);
    let path = core.path_of(2).expect("a photo");
    let older = |s: &PipelineSettings| {
        let mut s = s.clone();
        let r = s.roll_reference.as_mut().unwrap();
        r.spreads.as_mut().unwrap().straightened = None;
        r.own.as_mut().unwrap().spreads.straightened = None;
        s
    };
    oni_settings::sidecar::update(Path::new(&path), false, older).expect("written");
    core.ask_photo(2);
    let opened = core.open_photo(2).expect("a photo read before");
    assert_eq!((opened.linked, references(&core)[2].white), (Some(true), whole[2].white), "its picture is as it was");
    assert_eq!(core.set_whites(Whites::Straightened).expect("chosen").linked, None);
    let own = references(&core)[2].clone();
    assert_eq!(own.own, whole[2].own, "read again, it says the same");
    assert_eq!(core.measure_roll(Whites::Straightened).expect("read together").linked, Some(true));
    // Twin: together, it stands on its roll's proportions and no more on its own.
    let together = references(&core);
    assert!(!near(proportions(&together[2]), proportions(&own)) && near(proportions(&together[2]), proportions(&together[0])));
    let _ = std::fs::remove_dir_all(&root);
}
