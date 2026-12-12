//! A roll of negatives refused by the editor until prepared, its window laid, its base skipped, its stock typed and
//! landed on the roll its photos or its folder name; a slide opened unprepared, then laid on one window, on ONI Flat.

use crate::common::{self, Root, number};

#[test]
fn a_negative_roll_is_prepared_its_base_skipped_and_edited() {
    let root = Root::new("negatives");
    let frames: Vec<_> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 96, 64, 0.9 - 0.1 * i as f32);
    }
    let steps = [
        "wait 2000",
        "edit",
        "wait 800",
        "state refused",
        "prepare negative",
        "wait 600",
        "state window",
        "prepare negative",
        "wait 5000",
        "state prepared",
        "edit",
        "wait 3000",
        "state awaiting",
        "pass",
        "wait 2000",
        "state skipped",
        "keys cmd-a",
        "wait 500",
        "state whole",
    ];
    common::run(&root, &steps, &[]);

    let refused = root.state("refused");
    assert_eq!(refused["editing"], false, "a photo of a roll never prepared opens nothing");
    assert!(refused["notice"].is_string(), "a notice says to prepare it first: {refused}");
    assert_eq!(root.state("window")["window_step"], true, "Prepare goes on to the window");
    let prepared = root.state("prepared");
    assert_eq!(prepared["window_step"], false, "the window step ends once the roll is written");
    let row = |state: &str| root.state(state)["tree"]["rows"].as_array().and_then(|r| r.iter().find(|w| w["name"] == "Scans").cloned());
    assert_eq!(row("refused").map(|r| r["unprepared"].clone()), Some(true.into()), "the library marks the roll never prepared");
    // Twin: prepared, its row loses the mark.
    assert_eq!(row("prepared").map(|r| r["unprepared"].clone()), Some(false.into()), "the roll prepared is marked no more");
    for f in &frames {
        assert!(common::sidecar(f).roll_reference.is_some(), "{} carries its roll's reference", f.display());
    }
    let awaiting = root.state("awaiting");
    assert_eq!(awaiting["editing"], true, "the prepared photo opens");
    assert_eq!(awaiting["hint"], "Select All (⌘A) to edit the whole roll", "alone, the status line says how to edit the whole roll");
    // Twin: the whole roll shown together needs no word on it.
    let whole = root.state("whole");
    assert!(whole["together"] == true && whole["hint"].is_null(), "together, the hint goes: {}", whole["hint"]);
    assert_eq!(awaiting["armed"], "film_base.pick", "the editor waits on the bare film");
    let skipped = root.state("skipped");
    assert!(skipped["armed"].is_null(), "Skip lets the roll go on: {}", skipped["armed"]);
    assert!(number(&skipped["renders"]) >= 1.0 && skipped["shown"] == true, "and the photo renders");

    // A second launch: the other photo opens on its own, the skip written on every frame.
    common::run(&root, &["wait 2000", "select 1", "edit", "wait 3000", "state again"], &[]);
    let again = root.state("again");
    assert_eq!((again["editing"].clone(), again["photo"].clone()), (true.into(), "B.tif".into()), "B opens: {again}");
    assert!(again["armed"].is_null(), "no photo of the roll asks for its base again: {}", again["armed"]);
}

#[test]
fn a_roll_reset_is_unprepared_again() {
    let root = Root::new("reset-roll");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    common::run(&root, &["wait 2000", "select 0 1", "reset-roll", "wait 1500", "state reset", "edit", "wait 800", "state refused"], &[]);

    assert!(frames.iter().all(|f| oni_settings::sidecar::read(f, false).map_or(true, |l| l.settings.roll_reference.is_none())), "no frame keeps its reference");
    let refused = root.state("refused");
    assert!(refused["editing"] == false && refused["notice"].is_string(), "a photo of the reset roll asks for a Prepare: {refused}");
}

#[test]
fn the_film_base_picked_on_the_bare_film_is_kept_for_the_roll() {
    let root = Root::new("base-pick");
    let frames: Vec<_> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (k, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::pixels_tiff(f, 240, 160, |x, y| {
            if x < 24 {
                return [0.85, 0.55, 0.35];
            }
            let v = 0.25 + 0.3 * (x as f32 / 240.0) + 0.1 * (y as f32 / 160.0) + 0.05 * k as f32;
            [v, 0.7 * v, 0.5 * v]
        });
    }
    let steps = [
        "wait 1500",
        "prepare negative",
        "wait 300",
        "prepare negative",
        "until prepared 30000",
        "edit",
        "until shown 20000",
        "wait 500",
        "state awaiting",
        "press 0.04 0.5",
        "wait 2000",
        "state picked",
        "back",
        "wait 600",
    ];
    common::run(&root, &steps, &[]);

    let awaiting = root.state("awaiting");
    assert_eq!(awaiting["armed"], "film_base.pick", "a prepared roll waits on its bare film: {awaiting}");
    let picked = root.state("picked");
    assert!(picked["armed"].is_null(), "the pick lets the mode go: {}", picked["armed"]);
    for f in &frames {
        let reference = common::sidecar(f).roll_reference.expect("a roll reference");
        assert!(reference.base.is_some() && !reference.awaiting_base, "{} keeps the roll's base: {:?}", f.display(), reference.base);
    }
}

/// A roll of `kind` prepared in the studio and its first photo opened, the state read once it shows; a slide roll
/// keeps no roll reference, its gains read photo by photo.
fn prepared_as(root: &Root, kind: &str, mode: oni_settings::ConversionMode, frames: &[std::path::PathBuf], tail: &[&str]) {
    let prepare = format!("prepare {kind}");
    let mut steps = vec!["wait 1500", &prepare, "wait 300", &prepare, "until prepared 30000", "edit", "until shown 20000", "wait 800", "state open"];
    steps.extend_from_slice(tail);
    common::run(root, &steps, &[]);
    let open = root.state("open");
    assert!(open["editing"] == true && open["unprepared"].as_array().is_some_and(Vec::is_empty), "the roll prepared opens: {open}");
    assert!(frames.iter().all(|f| common::sidecar(f).mode == mode), "every frame prepared as {mode:?}");
}

#[test]
fn a_slide_roll_opens_on_no_film_base_and_no_paper() {
    let root = Root::new("slides");
    let frames: Vec<_> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (k, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::pixels_tiff(f, 160, 120, |x, y| {
            let v = 0.05 + 0.8 * (x as f32 / 160.0) * (0.6 + 0.4 * y as f32 / 120.0) + 0.02 * k as f32;
            [v, 0.9 * v, 0.8 * v]
        });
    }
    prepared_as(&root, "positive", oni_settings::ConversionMode::Positive, &frames, &[]);

    let open = root.state("open");
    assert!(open["armed"].is_null() && open["editing"] == true, "a slide waits on no bare film: {open}");
    let kept = common::sidecar(&frames[0]);
    assert!(kept.print_paper.is_none(), "a slide rests on ONI Flat: {:?}", kept.print_paper);
}

#[test]
fn a_black_and_white_roll_exports_grey() {
    let root = Root::new("monochrome");
    let frames: Vec<_> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
    for f in &frames {
        oni_fixtures::tiff::pixels_tiff(f, 160, 120, |x, y| {
            let v = 0.15 + 0.7 * (x as f32 / 160.0) * (0.7 + 0.3 * y as f32 / 120.0);
            [v, 0.8 * v, 0.55 * v]
        });
    }
    let out = root.scans().parent().unwrap().join("A.jpg");
    let export = format!("export {}", out.display());
    prepared_as(&root, "bw", oni_settings::ConversionMode::Monochrome, &frames, &["pass", "wait 600", &export, "wait 300", "until exported 30000"]);

    let kept = common::sidecar(&frames[0]);
    assert!(kept.roll_reference.is_some(), "a black and white roll keeps its reference");
    let image = image::open(&out).unwrap_or_else(|e| panic!("not exported: {e}\n{}", root.said())).to_rgb8();
    let spread = image.pixels().map(|p| p.0.iter().max().unwrap() - p.0.iter().min().unwrap()).max().unwrap();
    assert!(spread <= 2, "every pixel grey, its channels at most {spread} apart");
    let (low, high) = image.pixels().fold((255, 0), |(l, h), p| (l.min(p.0[1]), h.max(p.0[1])));
    assert!(high - low > 60, "twin: a print, not a flat grey: {low} to {high}");
}

#[test]
fn a_photo_never_prepared_reached_from_the_editor_returns_to_the_gallery() {
    let root = Root::new("walk-unprepared");
    common::roll(&root, &["A.tif", "B.tif"]);
    std::fs::remove_file(root.scans().join("B.tif.json")).unwrap();
    let steps = ["wait 2000", "select 0", "edit", "until shown 20000", "walk 1", "wait 800", "state walked", "edit", "wait 800", "state asked"];
    common::run(&root, &steps, &[]);

    let walked = root.state("walked");
    assert_eq!(walked["editing"], false, "the editor gives way to the gallery");
    assert_eq!(walked["selected"], serde_json::json!([1]), "the photo reached is the one selected: {}", walked["selected"]);
    assert!(walked["notice"].is_null(), "the gallery's column says what to do, no notice: {}", walked["notice"]);
    let asked = root.state("asked");
    assert_eq!(asked["editing"], false, "twin: opened from the gallery, it opens nothing either");
    assert!(asked["notice"].is_string(), "and a notice says to prepare the roll first: {}", asked["notice"]);
}

#[test]
fn a_slide_opens_unprepared_and_its_roll_lays_one_window_its_gains_at_rest_on_oni_flat() {
    use oni_settings::{ConversionMode, PipelineSettings, sidecar};
    let root = Root::new("slide-roll");
    let frames: Vec<_> = ["A.tif", "B.tif", "C.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::plain_tiff(f, 96, 64, 0.8 - 0.1 * i as f32);
        let mut s = PipelineSettings::rest(ConversionMode::Positive, false);
        s.gains.stops = [0.2, 0.0, -0.1];
        sidecar::write(&s, f, sidecar::WriteOptions::default()).unwrap();
    }
    let steps = ["wait 2000", "select 0", "edit", "until shown 4000", "state opened", "back", "wait 500", "prepare positive", "wait 600"];
    let steps: Vec<&str> = steps.into_iter().chain(["state window", "prepare positive", "wait 5000", "state prepared"]).collect();
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("opened")["editing"], true, "a slide never prepared opens, no roll asked");
    assert_ne!(number(&root.state("opened")["values"]["filtration.red"]), 0.0, "twin: it opened on a hand's gains");
    assert_eq!(root.state("window")["window_step"], true, "Prepare goes on to the window");
    let window = common::sidecar(&frames[0]).geometry.measure_window;
    assert!(window.is_some(), "the roll's window laid");
    for f in &frames {
        let s = common::sidecar(f);
        assert_eq!((s.mode, s.roll_reference.is_none(), s.inverted_source), (ConversionMode::Positive, true, false), "{}", f.display());
        assert_eq!(s.gains.stops, [0.0; 3], "{}: its gains at rest, the hand's taken off", f.display());
        assert_eq!(s.geometry.measure_window, window, "{}: one window for the roll", f.display());
        assert!(s.print_paper.is_none(), "{}: on ONI Flat", f.display());
    }
}

#[test]
fn the_stock_picked_in_prepare_lands_on_the_photos_a_roll_they_name_and_on_a_folder_s_roll() {
    use oni_settings::{Film, PipelineSettings, sidecar};
    const STOCK: &str = "kodak-portra400";
    let prepared = |name: &str, named: bool| {
        let root = Root::new(name);
        let frames: Vec<_> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
        let film = Film::new("Holiday");
        for (i, f) in frames.iter().enumerate() {
            oni_fixtures::tiff::graded_tiff(f, 96, 64, 0.9 - 0.1 * i as f32);
            if named {
                let s = PipelineSettings { film: Some(film.clone()), ..PipelineSettings::default() };
                sidecar::write(&s, f, sidecar::WriteOptions::default()).unwrap();
            }
        }
        let steps = ["wait 2000", &format!("stock {STOCK}"), "wait 300", "prepare negative", "wait 600", "prepare negative", "until prepared 30000"];
        common::run(&root, &steps, &[]);
        let folder = oni_library::folders::roll(&oni_library::paths::canonical(&root.scans()));
        (frames.iter().map(|f| common::sidecar(f).film).collect::<Vec<_>>(), folder, film)
    };
    let (films, folder, film) = prepared("prepare-named-roll", true);
    assert!(folder.is_none(), "a roll its photos name marks no folder: {folder:?}");
    assert!(films.iter().all(|f| f.as_ref().is_some_and(|f| f.id == film.id && f.stock.as_deref() == Some(STOCK))), "each photo keeps its roll and names the stock: {films:?}");

    let (films, folder, _) = prepared("prepare-folder-roll", false);
    assert_eq!(folder.and_then(|f| f.stock).as_deref(), Some(STOCK), "twin: a folder of photos naming none is marked a roll on the stock");
    assert!(films.iter().all(Option::is_none), "and its photos name no roll of their own: {films:?}");
}

/// The sheet's field searches as it is typed, Return picking nothing; a card's key picks its stock and closes the sheet,
/// Escape closing it with nothing changed.
#[test]
fn the_stock_sheet_searches_as_typed_return_picks_nothing_and_a_card_picks_its_stock() {
    let root = Root::new("stock-sheet-return");
    let frames: Vec<_> = ["A.tif"].iter().map(|n| root.scans().join(n)).collect();
    oni_fixtures::tiff::graded_tiff(&frames[0], 96, 64, 0.8);
    let strokes = |words: &str| words.chars().map(|c| if c == ' ' { "stroke space".to_string() } else { format!("stroke {c}") }).collect::<Vec<_>>();
    let mut steps: Vec<String> = ["wait 2000", "click prepare-stock 0.5 0.5", "wait 300"].map(String::from).into();
    steps.extend(strokes("portra 4"));
    steps.extend(["wait 300", "state typed", "stroke enter", "wait 300", "state returned", "click stock-card-kodak-portra400 0.5 0.5", "wait 400"].map(String::from));
    steps.extend(["state picked", "click prepare-stock 0.5 0.5", "wait 300"].map(String::from));
    steps.extend(strokes("gold"));
    steps.extend(["wait 300", "stroke escape", "wait 300", "state escaped"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let typed = root.state("typed");
    let shown = typed["stock_menu"]["sheet"]["shown"].clone();
    assert!(shown.as_array().is_some_and(|s| s.iter().any(|id| id == "kodak-portra400")), "the words leave Portra 400: {shown}");
    let returned = root.state("returned");
    assert!(returned["stocks"]["chosen"].is_null() && returned["stock_menu"]["list"].is_string(), "Return picks nothing and keeps the sheet: {}", returned["stocks"]);
    let picked = root.state("picked");
    assert!(picked["stocks"]["chosen"] == "kodak-portra400" && picked["stock_menu"]["list"].is_null(), "twin: a card's key picks it and closes the sheet");
    let escaped = root.state("escaped");
    assert!(escaped["stocks"]["chosen"] == "kodak-portra400" && escaped["stock_menu"]["list"].is_null(), "Escape closes the sheet, nothing changed");
}

#[test]
fn a_preparation_left_at_its_window_as_the_app_quits_resumes_there_and_is_dropped_once_measured() {
    let root = Root::new("prepare-draft");
    let frames: Vec<_> = ["A.tif", "B.tif", "C.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 96, 64, 0.8 - 0.2 * i as f32);
    }
    // The window moved and the app quit at once: the close waits for the draft's write.
    common::run(&root, &["wait 2000", "prepare negative", "wait 600", "window-drag 0 30 20", "state drawn", "quit"], &[]);
    let drawn = root.state("drawn")["prepare_window"].clone();
    let proposal = serde_json::to_value(oni_settings::geometry::proposal(oni_settings::cg::Rect::UNIT, false)).unwrap();
    assert_ne!(drawn, proposal, "twin: the drag moved the window off its proposal");
    let drafts = oni_settings::prepare::read(&root.scans());
    assert_eq!(drafts.len(), 1, "one draft in the folder: {drafts:?}");
    let d = &drafts[0];
    assert_eq!((d.step.as_str(), d.film), ("window", oni_settings::ConversionMode::Negative), "the step and film on screen as the app quit");
    assert_eq!(serde_json::to_value(d.window).unwrap(), drawn, "the window drawn is in the draft");
    assert_eq!(d.frames.len(), frames.len(), "every frame of the roll is in it");

    let again = ["wait 2500", "state resumed", "click window-back 0.5 0.5", "wait 300", "state back", "prepare negative", "wait 600", "state again"];
    let steps: Vec<&str> = again.into_iter().chain(["prepare negative", "until prepared 30000"]).collect();
    common::run(&root, &steps, &[]);
    let resumed = root.state("resumed");
    assert_eq!(resumed["window_step"], true, "the next launch resumes on the window step");
    assert_eq!(resumed["prepare_window"], drawn, "with the window drawn");
    assert_eq!(resumed["prepare_step"]["demo"], true, "and its demo playing, as the step opened by a press plays it");
    assert_eq!(root.state("back")["window_step"], false, "Back shows the film step");
    assert_eq!(root.state("again")["prepare_window"], drawn, "and keeps the window drawn for the step after it");
    assert!(frames.iter().all(|f| common::sidecar(f).roll_reference.is_some()), "the roll measured on it");
    assert!(oni_settings::prepare::read(&root.scans()).is_empty(), "a roll measured keeps no draft");
}

/// PREPARE ROLL pressed twice while the frames another roll holds are read for the photo just picked goes on once, to the
/// window step; a double click's second press on the window step's key, which lies under the film step's, measures nothing.
#[test]
fn prepare_roll_pressed_twice_stops_on_the_window_step() {
    let root = Root::new("prepare-twice");
    let frames: Vec<_> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 96, 64, 0.9 - 0.1 * i as f32);
    }
    let steps = [
        "wait 2000", "select 1", "prepare negative", "prepare negative", "wait 2000", "state twice", "click prepare-roll 0.5 0.5 2", "wait 2000",
        "state doubled",
        "click prepare-roll 0.5 0.5", "until prepared 20000", "state measured",
    ];
    common::run(&root, &steps, &[]);

    let measured = |f: &std::path::PathBuf| common::sidecar(f).roll_reference.is_some();
    for n in ["twice", "doubled"] {
        let s = root.state(n);
        assert!(s["window_step"] == true && s["preparing"].is_null(), "{n}: the window step waits, nothing measured: {s}");
    }
    // Twin: one press on the window step's key measures the roll.
    assert!(frames.iter().all(measured), "{}", root.said());
}
