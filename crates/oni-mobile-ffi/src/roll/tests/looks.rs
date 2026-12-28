//! A photo of the roll on the screen: opened, drawn, turned, and whether a hand has moved it.

use super::*;
use crate::roll::pictures::frame_size;
use oni_core::balance::Auto;

#[test]
fn an_open_overtaken_before_its_reading_lands_lays_nothing_and_the_later_one_opens() {
    let Some((root, core)) = prepared("overtaken") else {
        return crate::skipped("SKIPPED the overtaken open: no device or nothing read");
    };
    let left = core.path_of(1).expect("a photo");
    let before = kept(&left);
    // A step holds the state: the open waits for it, and the photo asked meanwhile never waits on it.
    let opening = |asked: u32| {
        let held = core.lock();
        let first = std::thread::spawn({
            let core = core.clone();
            move || core.open_photo(1)
        });
        std::thread::sleep(std::time::Duration::from_millis(200));
        core.ask_photo(asked);
        drop(held);
        first.join().unwrap()
    };
    assert!(opening(2).is_err(), "overtaken, the first open is called off");
    assert_eq!(core.open_photo(2).expect("the later photo opens").index, 2);
    assert_eq!(kept(&left), before, "the photo left lays nothing");
    // Twin: the same photo asked again keeps its open running.
    core.ask_photo(1);
    assert_eq!(opening(1).expect("the photo still asked opens").index, 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_photo_no_roll_holds_is_read_by_its_path_and_shown_as_its_tile_until_that_is_stale() {
    let Some((root, core)) = prepared("by-path") else {
        return crate::skipped("SKIPPED the photo by its path: no device or nothing read");
    };
    let apart = root.join("elsewhere");
    std::fs::create_dir_all(&apart).unwrap();
    let (photo, words) = (apart.join("A.png"), apart.join("B.png"));
    image::RgbImage::from_pixel(600, 400, image::Rgb([200, 120, 60])).save(&photo).unwrap();
    std::fs::write(&words, "no picture").unwrap();
    let read = |p: &Path, side: u32| core.file_picture(p.to_string_lossy().into_owned(), side);
    let picture = read(&photo, 120).expect("a photo of a folder never opened");
    assert_eq!((picture.width, picture.height, picture.rgba.len()), (120, 80, 120 * 80 * 4));
    assert!(read(&words, 120).is_none() && read(&apart.join("C.png"), 120).is_none(), "nothing to read, no picture");
    // A converted photo shows as its tile, a positive; twin: that tile left behind by an edit, the file shows again.
    let own = PathBuf::from(core.path_of(1).expect("a photo"));
    let scan = read(&own, 320).expect("its file").rgba;
    let tile = core.thumbnail(1, 0).expect("a tile").rgba;
    let shown = read(&own, 320).expect("its tile").rgba;
    assert!(shown == tile && shown != scan, "the tile kept takes the scan's place");
    oni_settings::sidecar::update(&own, false, |s| {
        let mut turned = s.clone();
        turned.geometry.mirrored = !turned.geometry.mirrored;
        turned
    })
    .unwrap();
    assert!(read(&own, 320).expect("its file").rgba != tile, "a stale tile is shown no more");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_photo_s_preview_lies_where_its_render_will_and_stands_as_it_does() {
    let Some((root, core)) = prepared("placed") else {
        return crate::skipped("SKIPPED the place: no device or nothing read");
    };
    core.stage(1080, 1920);
    let placed = core.placed(1).expect("a place read before the open");
    core.open_photo(1).expect("a prepared photo");
    assert_eq!(core.displayed(), Some(placed), "the preview lies where the render lands");
    let shape = |d: crate::screen::Displayed| (d.photo.right - d.photo.left) / (d.photo.bottom - d.photo.top);
    let preview = core.photo_preview(1, 120).expect("a frame read small");
    assert!((f64::from(preview.width) / f64::from(preview.height) - shape(placed)).abs() < 0.02);
    // Turned a quarter and left, the photo is placed and previewed upright the other way.
    core.rotate(1).expect("a turn");
    core.ask_photo(0);
    core.open_photo(0).expect("another photo");
    let turned = core.placed(1).expect("a place");
    assert!(shape(turned) < 1.0 && shape(placed) > 1.0, "the place turns with the photo");
    let preview = core.photo_preview(1, 120).expect("a frame read small");
    assert!(preview.height > preview.width, "the preview turns with it");
    core.ask_photo(1);
    core.open_photo(1).expect("back");
    assert_eq!(core.displayed(), Some(turned));
    // Twin: the place read before the turn no longer matches.
    assert_ne!(core.displayed(), Some(placed));
    assert!(core.placed(9).is_none() && core.photo_preview(9, 120).is_none(), "no photo, no place");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_prepare_step_opens_on_its_glimpse_else_on_the_strip_s_scan() {
    let Some((root, core)) = roll("glimpse", 2, None) else { return crate::skipped("SKIPPED the glimpse: no device") };
    let folder = root.join("roll");
    image::RgbImage::from_fn(800, 500, |x, y| image::Rgb([(x / 4) as u8, (y / 2) as u8, 90])).save(folder.join("P1.png")).unwrap();
    assert!(core.prepare_glimpse(0, Film::Colour).is_none(), "nothing kept yet");
    core.thumbnail(0, 0).expect("a tile");
    let scan = core.prepare_glimpse(0, Film::Colour).expect("the strip's scan");
    assert_eq!((scan.width, scan.height), (64, 48));
    let picture = core.prepare_picture(1, Film::Colour, 1000).expect("Prepare's picture");
    let glimpse = core.prepare_glimpse(1, Film::Colour).expect("its glimpse");
    assert_eq!(glimpse.width.max(glimpse.height), 384);
    let shape = |p: &Picture| f64::from(p.width) / f64::from(p.height);
    assert!((shape(&glimpse) / shape(&picture) - 1.0).abs() < 0.01, "{}x{} of {}x{}", glimpse.width, glimpse.height, picture.width, picture.height);
    // Another flat-field finds no glimpse, and photo 1 has no strip tile to stand in.
    let flat = core.lock().photos[0].clone();
    core.set_flat(Some(flat)).expect("a flat-field");
    assert!(core.prepare_glimpse(1, Film::Colour).is_none());
    core.set_flat(None).expect("no flat-field");
    assert!(core.prepare_glimpse(1, Film::Colour).is_some());
    // Twin: a sidecar turning photo 0 refuses the scan its tile shows unturned.
    oni_settings::sidecar::update(&folder.join("P0.png"), false, |s| {
        let mut out = s.clone();
        out.geometry.rotate(1, (64.0, 48.0));
        out
    })
    .expect("a turn");
    assert!(core.prepare_glimpse(0, Film::Colour).is_none());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn a_comparison_without_a_control_records_and_writes_nothing() {
    let Some((root, core)) = roll("without", 1, None) else { return crate::skipped("SKIPPED the comparison: no device") };
    let path = opened(&core, &root);
    core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
    core.flush();
    let sidecar = || std::fs::read(oni_settings::sidecar::url_for(Path::new(&path))).ok();
    let (mark, written) = (core.lock().store.history().undo_mark(), sidecar());
    assert!(written.is_some());
    assert!(core.compare_without(Some("lighting.exposure".into())));
    core.compare(1.0);
    core.flush();
    assert_eq!(core.lock().store.history().undo_mark(), mark, "no step");
    assert_eq!(sidecar(), written, "no write");
    // Twin: a control at rest lays nothing.
    assert!(!core.compare_without(Some("colour.tint".into())));
    assert!(core.render_without(64, "colour.tint".into()).expect("a render").is_none());
    assert!(core.render_without(64, "lighting.exposure".into()).expect("a render").is_some());
    let _ = std::fs::remove_dir_all(&root);
}

/// The strip's marks through a roll's life: prepared and opened untouched, its base picked, edited, exported, edited
/// since.
#[test]
fn a_frame_is_edited_only_by_a_hand_and_its_export_goes_stale_with_it() {
    let Some((root, core)) = roll("marks", 0, None) else { return crate::skipped("SKIPPED the marks: no device") };
    let folder = root.join("roll");
    for i in 0..3u32 {
        let frame = image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(200 - (x + y + 30 * i) / 4) as u8, (140 - (x + 2 * y) / 8) as u8, (100 - y / 4) as u8]));
        frame.save(folder.join(format!("N{i}.png"))).unwrap();
    }
    core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
    let stock = core.default_stock(Film::Colour).expect("a stock");
    let Ok(_) = core.prepare(Film::Colour, stock, Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 }) else {
        return crate::skipped("SKIPPED the marks: the roll reads nothing");
    };
    let untouched = |marks: &[FrameMark]| marks.iter().all(|f| !f.edited && f.export == Mark::None);
    core.open_photo(0).expect("a prepared photo");
    assert!(untouched(&core.frames()), "what opening lays is no edit");
    core.skip_base().expect("the roll goes on");
    assert!(untouched(&core.frames()), "a base skipped is the roll's, no edit");
    core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
    let marks = core.frames();
    assert!(marks[0].edited && !marks[1].edited, "{marks:?}");
    assert_eq!(core.export_record(), None);
    let exported = core.export(vec![0], true, None).expect("an export");
    assert_eq!(exported.photos, vec![0]);
    let mark = core.frames()[0];
    assert_eq!((mark.edited, mark.export, mark.jpeg), (true, Mark::Current, Some(true)));
    // Twin: edited since its export, the file stands for another look.
    core.set_slider("lighting.exposure".into(), 0.3).expect("a slider");
    assert_eq!(core.frames()[0].export, Mark::Stale);
    assert_eq!(core.export_record().map(|r| (r.changed, r.exported)), Some((1, 1)));
    let _ = std::fs::remove_dir_all(&root);
}

/// A step on the whole roll gives every photo another look, so the host draws their tiles again, and its undo the look
/// they had; an edit of the open photo moves its own alone.
#[test]
fn a_roll_s_step_and_its_undo_move_every_photo_s_look() {
    let Some((root, core)) = prepared("looks") else { return crate::skipped("SKIPPED the looks: no device or nothing read") };
    core.ask_photo(1);
    core.open_photo(1).expect("a prepared photo");
    let looks = || core.frames().iter().map(|f| f.look).collect::<Vec<_>>();
    let first = looks();
    core.set_whites(Whites::Film).expect("the film's");
    assert!(looks().iter().zip(&first).all(|(now, was)| now != was), "every photo converted otherwise");
    core.undo();
    assert_eq!(looks(), first);
    assert!(core.frames().iter().all(|f| !f.edited), "the roll's step taken back is no hand's edit");
    // Twin: a slider on the open photo leaves the others as they were.
    core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
    let edited = looks();
    assert_eq!([0, 1, 2].map(|i| edited[i] == first[i]), [true, false, true]);
    let _ = std::fs::remove_dir_all(&root);
}

/// A burst of quarter turns that ends where it began is no step; one that ends turned is one.
#[test]
fn four_quarter_turns_in_one_gesture_record_no_step() {
    let Some((root, core)) = roll("turns", 1, None) else { return crate::skipped("SKIPPED the turns: no device") };
    let path = root.join("roll").join("P0.png").to_string_lossy().into_owned();
    let turned = |quarters: usize| {
        let mut st = core.lock();
        st.store.open(&path).unwrap();
        st.store.hold();
        for _ in 0..quarters {
            let mut s = st.settings().clone();
            s.geometry.rotate(1, (64.0, 48.0));
            st.store.apply(oni_core::command::Command::Write(Box::new(s)));
        }
        st.store.release();
        let undo = st.store.can_undo();
        st.store.close();
        undo
    };
    assert!(!turned(4));
    // Twin: a burst of three turns is a step.
    assert!(turned(3));
    let _ = std::fs::remove_dir_all(&root);
}

/// A tile's size is its file's header turned and cut as its sidecar says, read without decoding.
#[test]
fn a_frame_s_size_is_its_header_s_turned_by_its_sidecar() {
    let root = std::env::temp_dir().join(format!("oni-frame-size-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let (plain, turned) = (root.join("Plain.png"), root.join("Turned.png"));
    for file in [&plain, &turned] {
        image::RgbImage::new(6, 4).save(file).unwrap();
    }
    let mut s = PipelineSettings::default();
    s.geometry.quarter_turns = 1;
    oni_settings::sidecar::write(&s, &turned, Default::default()).unwrap();
    let size = |p: &Path| frame_size(&p.to_string_lossy()).map(|e| (e.width, e.height));
    assert_eq!(size(&plain), Some((6.0, 4.0)));
    assert_eq!(size(&turned), Some((4.0, 6.0)));
    // Twin: the header alone, the sidecar's turn left out, reads the turned photo on its side.
    let header = oni_decode::full_size(&turned).map(|(w, h)| (w as f64, h as f64));
    assert_ne!(header, size(&turned));
    assert_eq!(size(&root.join("Missing.png")), None);
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll an older build laid on the former film opens on today's with no Prepare, each photo no hand moved still no edit.
#[test]
fn a_roll_laid_on_the_former_film_opens_on_todays_and_reads_as_no_edit() {
    let Some((root, core)) = negatives("former-film") else { return crate::skipped("SKIPPED the former film: no device") };
    core.prepare_generic(core.default_stock(Film::Colour).expect("a stock")).expect("laid");
    let paths: Vec<String> = (0..3).map(|i| core.path_of(i).expect("a photo")).collect();
    let folder = root.join("roll");
    // Each sidecar as format 97 held it: red's span and window on the former film, the last photo moved by a hand.
    let mut record = Record::load(&root.join("support"), &folder);
    for (i, path) in paths.iter().enumerate() {
        let side = oni_settings::sidecar::url_for(Path::new(path));
        let mut stored: serde_json::Value = serde_json::from_slice(&std::fs::read(&side).unwrap()).unwrap();
        stored["version"] = 97.into();
        let s = &mut stored["settings"];
        s["rollReference"].as_object_mut().unwrap().remove("whites");
        let (black, white) = (s["rollReference"]["black"][0].as_f64().unwrap(), s["levels"]["red"]["black"].as_f64().unwrap());
        s["rollReference"]["film"][0] = 0.345.into();
        s["rollReference"]["white"][0] = (black + 0.345).into();
        s["levels"]["red"]["white"] = (white + 0.345 * f64::from(oni_settings::axis::graduation::span())).into();
        let held: PipelineSettings = serde_json::from_value(s.clone()).unwrap();
        record.prepared([(path.clone(), held)]);
        if i == 2 {
            s["print"]["contrast"] = 0.3.into();
        }
        std::fs::write(&side, serde_json::to_vec(&stored).unwrap()).unwrap();
    }
    record.save(&root.join("support"), &folder).unwrap();
    core.open_roll(folder.to_string_lossy().into_owned()).expect("opened again");
    let film = oni_settings::virtual_film::StockReference::laid_roll(None, false).unwrap().spans();
    for path in &paths {
        let s = kept(path);
        assert_eq!(s.roll_reference.as_ref().unwrap().film, Some(film));
        let w = s.levels.windows().map(|w| w.white - w.black);
        assert!((w[0] / w[1] - film[0] / film[1]).abs() < 1e-3, "{w:?} on {film:?}");
    }
    // Twin: the photo a hand moved before stays an edit.
    assert_eq!(core.frames().iter().map(|f| f.edited).collect::<Vec<_>>(), [false, false, true]);
    let _ = std::fs::remove_dir_all(&root);
}

/// A photo opens with no balance laid, its own White point read all the same, on the choice a rest goes back to.
#[test]
fn a_new_photo_opens_on_no_balance_and_keeps_its_auto_white_point() {
    let Some((root, core)) = prepared("no-balance") else { return crate::skipped("SKIPPED the opening: no device or nothing read") };
    core.open_photo(0).expect("a prepared photo");
    core.skip_base().expect("the roll goes on");
    core.flush();
    let s = kept(&core.path_of(0).expect("a photo"));
    assert_eq!((s.auto_balance_mode(), s.print.filters()), (Some(Auto::Original), [0.0; 3]));
    let bare = PipelineSettings { print: oni_settings::tone::Print::rest(s.mode), ..s.clone() };
    assert!(s.auto_white_point.is_some_and(|w| oni_core::auto::whitened(&bare, w).print == s.print), "{:?} at {:?}", s.auto_white_point, s.print);
    // Twin: a balance asked by the hand is laid.
    core.press("balance.soft".into()).expect("Soft");
    core.flush();
    assert_eq!(kept(&core.path_of(0).expect("a photo")).auto_balance_mode(), Some(Auto::Soft));
    let _ = std::fs::remove_dir_all(&root);
}

/// A roll whose photos opened on Soft by default comes back on no balance, once: Warm, a filter moved and every other edit
/// stay, a photo no hand moved is still no edit, and Soft chosen afterwards stays.
#[test]
fn a_roll_opened_on_soft_by_default_loses_it_once_and_no_other_choice() {
    let Some((root, core)) = prepared("soft-once") else { return crate::skipped("SKIPPED the default taken off: no device or nothing read") };
    let folder = root.join("roll");
    let support = root.join("support");
    let paths: Vec<String> = (0..3).map(|i| core.path_of(i).expect("a photo")).collect();
    let pressed = |s: &PipelineSettings, auto: Auto| {
        let outcome = oni_core::balance::Outcome { reference: s.roll_reference.clone(), filters: [0.3, 0.0, -0.2] };
        oni_core::balance::pressed(&outcome, s, auto)
    };
    let lay = |path: &str, to: &dyn Fn(&PipelineSettings) -> PipelineSettings| {
        oni_settings::sidecar::update(Path::new(path), false, to).expect("a write");
    };
    // As the build before left them: Soft on a photo no hand moved, Soft under an exposure, Warm chosen.
    lay(&paths[0], &|s| pressed(s, Auto::Soft));
    lay(&paths[1], &|s| oni_core::knob::Knob::Exposure.set(&pressed(s, Auto::Soft), 0.5));
    lay(&paths[2], &|s| pressed(s, Auto::Warm));
    let mut record = Record::load(&support, &folder);
    record.prepared([(paths[0].clone(), kept(&paths[0]))]);
    record.unbalanced = false;
    record.save(&support, &folder).unwrap();
    let before: Vec<PipelineSettings> = paths.iter().map(|p| kept(p)).collect();

    let open = || core.open_roll(folder.to_string_lossy().into_owned()).expect("opened again");
    open();
    let after: Vec<PipelineSettings> = paths.iter().map(|p| kept(p)).collect();
    assert_eq!(after[0], oni_core::balance::original(&before[0]));
    assert_eq!(after[1], oni_core::balance::original(&before[1]), "the balance alone leaves an edited photo");
    assert_eq!(after[1].print.exposure, before[1].print.exposure);
    assert_eq!(after[2], before[2], "Warm is a hand's choice");
    let marks = core.frames();
    assert!(!marks[0].edited && marks[1].edited, "{marks:?}");

    // Twin: Soft chosen since stays through the next opening.
    lay(&paths[0], &|s| pressed(s, Auto::Soft));
    open();
    assert_eq!(kept(&paths[0]).auto_balance_mode(), Some(Auto::Soft));

    // A roll the phone never prepared keeps the choices it came with.
    std::fs::remove_file(support.join("exports").read_dir().unwrap().next().unwrap().unwrap().path()).unwrap();
    open();
    assert_eq!(kept(&paths[0]).auto_balance_mode(), Some(Auto::Soft));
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
