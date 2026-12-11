//! A digital roll: shot on the neutral film, its grain, shooting exposure, lens and a black and white film; the gallery
//! walked with the arrows; a preset saved on one photo and laid on others; a paste laid on the roll.

use crate::common::{self, Root, number};

fn digital_roll(root: &Root, names: &[&str]) -> Vec<std::path::PathBuf> {
    let frames: Vec<_> = names.iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::plain_tiff(f, 96, 64, 0.9 - 0.1 * i as f32);
    }
    frames
}

#[test]
fn a_digital_photo_takes_more_grain_and_keeps_it() {
    let root = Root::new("digital");
    let frames = digital_roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "prepare digital", "wait 1500", "edit", "wait 3000", "state opened", "set film.grain 0.6", "wait 2500", "state grained", "back", "wait 1500"];
    common::run(&root, &steps, &[]);

    let opened = root.state("opened");
    let rest = number(&opened["values"]["film.grain"]);
    assert!(number(&opened["renders"]) >= 1.0, "the digital photo renders");
    let grained = root.state("grained");
    let grain = number(&grained["values"]["film.grain"]);
    assert!(grain > rest, "the grain moved up a notch or more: {rest} → {grain}");
    assert!(number(&grained["renders"]) > number(&opened["renders"]), "the film shot again renders");
    assert!((common::kept(&frames[0], "film.grain") - grain).abs() < 1e-6, "the sidecar keeps the grain laid");
}

#[test]
fn a_digital_photo_s_next_notch_is_scanned_ahead_and_100_percent_drawn_on_its_full_scan_once_the_hand_rests() {
    let root = Root::new("digital-ahead");
    // Past the preview's 2000 pixels, so 100 % reads past the preview's scan.
    oni_fixtures::tiff::plain_tiff(&root.scans().join("A.tif"), 2400, 1600, 0.6);
    let steps = [
        "wait 2000",
        "prepare digital",
        "wait 1500",
        "edit",
        "until shown 4000",
        "wait 3000",
        "state fit",
        "click key-film.grain-+ 0.5 0.5",
        "wait 1000",
        "state notched",
        "set film.grain 0",
        "wait 1000",
        "state far",
        "hundred",
        "wait 4000",
        "state sharp",
    ];
    common::run(&root, &steps, &[]);
    let scans = |n: &str| root.state(n)["scans"].clone();
    let made = |n: &str| number(&scans(n)["made"]);
    assert_eq!(scans("fit")["provisional"], false, "at fit the preview's scan is the picture's own");
    let grain = |n: &str| number(&root.state(n)["values"]["film.grain"]);
    assert!(grain("notched") > grain("fit"), "+ moves the grain a notch");
    assert_eq!(made("notched"), made("fit"), "the notch beside lands on the scan made ahead of the hand");
    assert!(made("far") > made("notched"), "twin: a level three notches away is scanned anew");
    assert!(made("sharp") > made("far"), "the full scan is made: {} → {}", scans("far"), scans("sharp"));
    assert_eq!(scans("sharp")["provisional"], false, "twin: 100 % no longer stands on the preview's scan");
}

#[test]
fn the_arrows_walk_the_gallery_and_shift_widens_the_selection() {
    let root = Root::new("arrows");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "state first", "keys right", "wait 200", "state right", "keys shift-right", "wait 200", "state widened", "keys left", "wait 200", "state back"];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("first")["index"], 0);
    let right = root.state("right");
    assert_eq!((right["index"].clone(), right["selected"].clone()), (1.into(), serde_json::json!([1])), "→ selects the next photo alone");
    assert_eq!(root.state("widened")["selected"], serde_json::json!([1, 2]), "⇧→ widens the selection");
    assert_eq!(root.state("back")["selected"], serde_json::json!([1]), "← alone selects one photo again");
}

#[test]
fn a_preset_saved_on_one_photo_lays_its_look_on_another() {
    let root = Root::new("presets");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "edit", "wait 2500", "set lighting.contrast 0.4", "wait 800", "state shelf", "preset-save", "wait 400", "keys enter", "wait 800", "state saved"];
    common::run(&root, &steps, &[]);
    let names = |state: &serde_json::Value| -> Vec<String> { state["presets"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(str::to_string)).collect() };
    let (before, saved) = (names(&root.state("shelf")), root.state("saved"));
    let at = names(&saved).iter().position(|n| !before.contains(n)).expect("the preset saved shows on the shelf");
    let files = std::fs::read_dir(oni_core::presets::directory(&root.support())).map_or(0, |d| d.count());
    assert!(files >= 1, "the preset written in the support folder");

    let contrast = number(&saved["values"]["lighting.contrast"]);
    common::run(&root, &["wait 2000", "select 1", "edit", "wait 2500", "state before", &format!("preset {at}"), "wait 1500", "state laid", "back", "wait 1500"], &[]);
    assert!((number(&root.state("before")["values"]["lighting.contrast"]) - contrast).abs() > 1e-3, "twin: B opens on its own contrast");
    assert!((number(&root.state("laid")["values"]["lighting.contrast"]) - contrast).abs() < 1e-6, "the preset lays A's contrast on B");
    assert!((common::kept(&frames[1], "lighting.contrast") - contrast).abs() < 1e-6, "and B's sidecar keeps it");
}

#[test]
fn a_paste_on_the_roll_reaches_every_photo() {
    let root = Root::new("paste-roll");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "edit", "wait 2500", "set lighting.exposure 0.6", "wait 800", "copy", "keys cmd-alt-v", "wait 1500", "back", "wait 1500"];
    common::run(&root, &steps, &[]);

    for f in &frames {
        assert!((common::kept(f, "lighting.exposure") - 0.6).abs() < 1e-6, "{} takes the paste", f.display());
    }
}

#[test]
fn a_preset_laid_on_two_photos_is_one_step_back_and_forth() {
    let root = Root::new("preset-step");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "edit", "until shown 4000", "set lighting.contrast 0.4", "state shelf", "preset-save", "wait 400", "keys enter", "wait 500", "state saved"];
    common::run(&root, &steps, &[]);
    let names = |state: &serde_json::Value| -> Vec<String> { state["presets"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(str::to_string)).collect() };
    let at = names(&root.state("saved")).iter().position(|n| !names(&root.state("shelf")).contains(n)).expect("the preset saved shows on the shelf");
    let contrast = number(&root.state("saved")["values"]["lighting.contrast"]);
    let rest = common::kept(&frames[1], "lighting.contrast");
    assert!((rest - contrast).abs() > 1e-3, "twin: B rests on its own contrast");

    let laid = format!("preset {at}");
    common::run(&root, &["wait 2000", "select 1 2", &laid, "wait 300", "keys cmd-z", "wait 300"], &[]);
    for f in &frames[1..] {
        assert!((common::kept(f, "lighting.contrast") - rest).abs() < 1e-6, "one ⌘Z takes the preset off both photos");
    }
    common::run(&root, &["wait 2000", "select 1 2", &laid, "wait 300", "keys cmd-z", "wait 300", "keys cmd-shift-z", "wait 300"], &[]);
    for f in &frames[1..] {
        assert!((common::kept(f, "lighting.contrast") - contrast).abs() < 1e-6, "one ⇧⌘Z lays it on both again");
    }
}

#[test]
fn a_digital_photo_opens_on_the_neutral_film_and_its_shooting_exposure_moves_the_film_alone() {
    let root = Root::new("virtual-film");
    let frames = digital_roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "prepare digital", "wait 1500", "edit", "until shown 4000", "wait 600", "state opened", "set film.exposure 1", "wait 1500", "state exposed"];
    common::run(&root, &steps, &[]);

    let film = common::sidecar(&frames[0]).film().expect("a digital photo is shot on a film");
    assert_eq!((film.stock, film.exposure), (oni_settings::VirtualStock::NEUTRAL, 1.0), "the neutral film, its shooting exposure kept");
    let (opened, exposed) = (root.state("opened"), root.state("exposed"));
    assert_eq!(number(&opened["values"]["film.exposure"]), 0.0, "it opens at rest");
    assert!(number(&exposed["renders"]) > number(&opened["renders"]), "the film shot again renders");
    for id in ["lighting.exposure", "lighting.black", "lighting.white"] {
        assert_eq!(opened["values"][id], exposed["values"][id], "{id} stays: the shooting exposure moves the film alone");
    }

    let negative = Root::new("virtual-film-negative");
    common::roll(&negative, &["A.tif"]);
    common::run(&negative, &["wait 2000", "edit", "until shown 4000", "state opened"], &[]);
    let panel = |root: &Root| root.state("opened")["panel"].as_array().is_some_and(|p| p.iter().any(|id| id == "film.exposure"));
    assert!(panel(&root), "the panel shows the shooting exposure");
    assert!(!panel(&negative), "twin: a negative shoots on no virtual film");
}

#[test]
fn a_black_and_white_film_picked_hides_the_colour_tools_and_one_undo_takes_the_colour_film_back() {
    let root = Root::new("bw-film");
    let frames = digital_roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "prepare digital",
        "wait 1500",
        "edit",
        "until shown 4000",
        "wait 600",
        "state colour",
        "pick film.stock ilford-hp5-plus",
        "wait 1500",
        "state silver",
        "keys cmd-z",
        "wait 1500",
        "state undone",
    ];
    common::run(&root, &steps, &[]);

    let shows = |n: &str, id: &str| root.state(n)["panel"].as_array().unwrap().iter().any(|p| p == id);
    assert!(shows("colour", "colour.temperature"), "twin: the neutral film shows its colour");
    assert!(!shows("silver", "colour.temperature") && !shows("silver", "colour.saturation"), "a black and white film shows no colour tool");
    assert!(shows("silver", "lighting.exposure") && shows("silver", "film.grain"), "its Lighting and its film stay");
    assert!(number(&root.state("silver")["renders"]) > number(&root.state("colour")["renders"]), "the film picked renders");
    assert!(shows("undone", "colour.temperature"), "one undo shows the colour again");
    let film = common::sidecar(&frames[0]).film().expect("a film");
    assert_eq!(film.stock, oni_settings::VirtualStock::NEUTRAL, "and takes the colour film back");
}

#[test]
fn a_lens_correction_on_a_digital_photo_is_kept_and_rendered_and_a_negative_shows_no_lens() {
    let root = Root::new("lens");
    let frames = digital_roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "prepare digital", "wait 1500", "edit", "until shown 4000", "wait 600", "state opened", "set lens.distortion 20", "wait 1500", "state corrected"];
    common::run(&root, &steps, &[]);

    let shows = |root: &Root, n: &str| root.state(n)["panel"].as_array().unwrap().iter().any(|p| p.as_str().is_some_and(|p| p.starts_with("lens.")));
    assert!(shows(&root, "opened"), "a digital photo shows its lens");
    assert!(number(&root.state("corrected")["renders"]) > number(&root.state("opened")["renders"]), "the correction renders");
    assert_eq!(common::kept(&frames[0], "lens.distortion"), 20.0, "and is kept");

    let negative = Root::new("lens-negative");
    common::roll(&negative, &["A.tif"]);
    common::run(&negative, &["wait 2000", "edit", "until shown 4000", "state opened"], &[]);
    assert!(!shows(&negative, "opened"), "twin: a negative shows no lens");
}

#[test]
fn a_notched_slider_s_keys_move_one_notch_and_a_number_typed_lands_on_the_nearest() {
    let root = Root::new("notches");
    digital_roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "prepare digital",
        "wait 1500",
        "edit",
        "until shown 4000",
        "wait 600",
        "state rest",
        "click key-film.exposure-+ 0.5 0.5",
        "wait 400",
        "state up",
        "click key-film.exposure-− 0.5 0.5",
        "wait 300",
        "click key-film.exposure-− 0.5 0.5",
        "wait 400",
        "state down",
        "value film.exposure 0.4",
        "wait 400",
        "state typed",
    ];
    common::run(&root, &steps, &[]);

    let levels = oni_settings::effect_levels::exposure();
    let at = |n: &str| number(&root.state(n)["values"]["film.exposure"]) as f32;
    let notch = |v: f32| levels.iter().position(|l| (l - v).abs() < 1e-5);
    let rest = notch(at("rest")).expect("the rest is a notch");
    assert_eq!(notch(at("up")), Some(rest + 1), "+ moves one notch up: {}", at("up"));
    assert_eq!(notch(at("down")), Some(rest - 1), "two − move two notches down: {}", at("down"));
    assert_eq!(at("typed"), levels[oni_settings::effect_levels::nearest(&levels, 0.4)], "a number typed lands on the nearest notch");
    assert_ne!(at("typed"), 0.4, "twin: never between two notches");
}

/// Gold 200's file as a stock of the person's own named `name`, lit at `balance`, its reference left out.
fn mine(name: &str, balance: &str) -> Vec<u8> {
    let bytes = oni_settings::stocks::shipped_files().iter().find(|(n, _)| *n == "kodak-gold200.json").map(|(_, b)| *b).unwrap();
    let mut v: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    v["key"] = "kodak-gold200-mine".into();
    v["name"] = name.into();
    let film = v["film"].as_object_mut().unwrap();
    film.insert("key".into(), "kodak-gold-200-mine".into());
    film.insert("dyes".into(), "kodak-gold-200".into());
    film.insert("balance".into(), balance.into());
    film.remove("aliases");
    film.remove("reference");
    serde_json::to_vec_pretty(&v).unwrap()
}

#[test]
fn a_stock_file_dropped_edited_broken_and_removed_while_the_studio_runs_is_followed() {
    let root = Root::new("stock-files");
    digital_roll(&root, &["A.tif"]);
    let folder = root.support().join("Stocks");
    // Each change made once the studio has said the state before it, written whole beside the file then renamed in.
    let changes: Vec<(&str, Option<Vec<u8>>)> = vec![
        ("before", Some(mine("Kodak Gold 200 (Mine)", "daylight"))),
        ("picked", Some(mine("Kodak Gold 200 (Edited)", "tungsten"))),
        ("edited", Some(b"{\"oni\": \"film\", \"format\": 1,".to_vec())),
        ("broken", None),
    ];
    let flags: Vec<_> = changes.iter().map(|(n, _)| root.state_file(n)).collect();
    let writer = std::thread::spawn(move || {
        for ((_, bytes), flag) in changes.into_iter().zip(flags) {
            while !flag.exists() {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            match bytes {
                Some(b) => {
                    std::fs::write(folder.join(".mine.json.part"), b).unwrap();
                    std::fs::rename(folder.join(".mine.json.part"), folder.join("mine.json")).unwrap();
                }
                None => std::fs::remove_file(folder.join("mine.json")).unwrap(),
            }
        }
    });
    let steps = [
        "wait 2000", "prepare digital", "wait 1500", "edit", "until shown 8000", "wait 600", "state before", "wait 3000", "state dropped",
        "pick film.stock kodak-gold-200-mine", "wait 2500", "state picked", "wait 3000", "state edited", "wait 3000", "state broken",
        "wait 3000", "state removed",
    ];
    common::run(&root, &steps, &[]);
    writer.join().unwrap();

    let listed = |n: &str, name: &str| root.state(n)["films"].as_array().unwrap().iter().any(|f| f == name);
    assert!(!listed("before", "Kodak Gold 200 (Mine)"), "twin: no stock of the person's before its file");
    assert!(listed("dropped", "Kodak Gold 200 (Mine)"), "the dropped file's stock is offered");
    let (picked, edited) = (root.state("picked"), root.state("edited"));
    assert_eq!(picked["film"], "Kodak Gold 200 (Mine)", "the pick shot the photo on it");
    assert_eq!(edited["film"], "Kodak Gold 200 (Edited)", "the edit's name follows");
    assert!(!listed("edited", "Kodak Gold 200 (Mine)"), "the name before is gone");
    assert!(number(&edited["renders"]) > number(&picked["renders"]), "the photo rendered again on the edit");
    let broken = root.state("broken");
    let notice = broken["notice"].as_str().unwrap_or_default();
    assert!(notice.contains("mine.json") && notice.contains("stays in use"), "the broken file told: {notice}");
    assert_eq!(broken["film"], "Kodak Gold 200 (Edited)", "the last version that read stays");
    let removed = root.state("removed");
    assert_eq!(removed["film"], "kodak-gold-200-mine (file missing)", "the removal names the key missing");
    assert!(number(&removed["renders"]) > number(&broken["renders"]), "the photo rendered again on the default stock");
}

/// A digital roll's frames written, Prepare is free again: the next roll's film step answers.
#[test]
fn a_digital_roll_written_leaves_prepare_free() {
    let root = Root::new("digital-written");
    digital_roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "slow-drive 1500", "prepare digital", "wait 400", "state writing", "slow-drive 0", "wait 5000", "state written"];
    common::run(&root, &steps, &[]);

    // Twin: while its frames are written, the roll's Prepare stands busy.
    assert_eq!(root.state("writing")["prepare"]["writing"], true, "the frames written off this thread");
    let written = root.state("written");
    assert_eq!(written["prepare"]["writing"], false, "the writing over, Prepare is free: {}", written["prepare"]);
}
