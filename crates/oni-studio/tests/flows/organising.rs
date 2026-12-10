//! The flows that organise and hand over: two photos exported into a folder with their edits, Settings opened, a
//! choice kept in the preferences, Escape closing it, a new roll, a contact sheet and exports stopped or beside.

use crate::common::{self, Root};
use std::path::Path;

/// An image's mean light, 0 to 1.
fn mean(file: &Path) -> f64 {
    let image = image::open(file).unwrap_or_else(|e| panic!("{} unreadable: {e}", file.display())).to_rgb8();
    image.pixels().map(|p| p.0.iter().map(|&v| v as f64).sum::<f64>() / 765.0).sum::<f64>() / (image.width() * image.height()) as f64
}

#[test]
fn two_photos_export_into_a_folder_with_their_edits() {
    let root = Root::new("export");
    let frames = [root.scans().join("A.tif"), root.scans().join("B.tif")];
    for f in &frames {
        oni_fixtures::tiff::linear_tiff(f, 96, 64, 0.8);
    }
    common::prepared(&frames);
    let out = root.scans().parent().unwrap().join("Out");
    std::fs::create_dir_all(&out).unwrap();
    let to = out.display().to_string();
    let steps = ["wait 2000", "edit", "wait 2500", "set lighting.exposure 1.5", "wait 1000", "back", "wait 1500", "select 0 1", &format!("export {to}"), "wait 8000", "state exported"];
    common::run(&root, &steps, &[]);

    let mut written: Vec<_> = std::fs::read_dir(&out).unwrap().flatten().map(|e| e.path()).collect();
    written.sort();
    let names: Vec<String> = written.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    assert_eq!(names.len(), 2, "one file a photo: {names:?}\n{}", root.said());
    assert!(names[0].starts_with('A') && names[1].starts_with('B'), "named after their photos: {names:?}");
    let (a, b) = (mean(&written[0]), mean(&written[1]));
    let image = image::open(&written[0]).unwrap();
    assert!(image.width() >= 64 && image.height() >= 42, "the whole frame written: {}x{}", image.width(), image.height());
    assert!(a > b + 0.05, "A, exposed 1.5 stops more, exports brighter than its twin B, the same frame at rest: {a:.3} against {b:.3}");
}

#[test]
fn settings_open_keep_a_choice_and_close_on_escape() {
    let root = Root::new("settings");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "settings", "wait 400", "state open", "click settings-page-4 0.5 0.5", "wait 300", "state about", "setting keep-zoom 0", "setting clicks 0", "wait 300",
        "keys escape", "wait 400", "state closed", "settings", "wait 300", "state again", "click settings-whats-new 0.5 0.5", "wait 400",
        "state news",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("open")["sheets"]["settings"], true, "Settings open");
    assert_eq!(root.state("open")["settings_page"], 0, "twin: on General first");
    assert_eq!(root.state("about")["settings_page"], 4, "the rail's row shows About");
    assert_eq!(root.state("again")["settings_page"], 4, "the sheet opens again where it was left");
    assert_eq!(root.state("closed")["sheets"]["settings"], false, "Escape closes it");
    let news = root.state("news");
    assert!(news["overlays"]["welcome"] == true && news["sheets"]["settings"] == false, "About's What's New replays the welcome: {news}");
    assert_eq!(root.state("again")["overlays"]["welcome"], false, "twin: no welcome before it");
    let prefs: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(root.support().join("preferences.json")).unwrap()).unwrap();
    assert_eq!(prefs[oni_engine::preferences::KEEP_ZOOM], true, "the choice kept: {prefs}");
    assert_eq!(prefs[oni_engine::preferences::SOUND_MUTED], false, "Sound's key clicks turned on: {prefs}");
}

#[test]
fn a_new_roll_moves_the_frames_chosen_with_their_sidecars() {
    let root = Root::new("new-roll");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let bytes: Vec<Vec<u8>> = frames.iter().map(|f| std::fs::read(f).unwrap()).collect();
    common::run(&root, &["wait 1500", "select 0 1", "new-roll", "wait 2500", "state after"], &[]);

    let made: Vec<_> = std::fs::read_dir(root.scans()).unwrap().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    assert_eq!(made.len(), 1, "one roll folder made beside: {made:?}\n{}", root.said());
    for (k, name) in ["A.tif", "B.tif"].iter().enumerate() {
        let moved = made[0].join(name);
        assert_eq!(std::fs::read(&moved).ok().as_ref(), Some(&bytes[k]), "{name} moved whole");
        assert!(common::sidecar(&moved).roll_reference.is_some(), "{name}'s sidecar moved with it");
        assert!(!frames[k].exists(), "{name} left the roll");
    }
    assert_eq!(std::fs::read(&frames[2]).unwrap(), bytes[2], "twin: C stays where it was");
}

#[test]
fn a_block_s_reset_lays_its_sliders_at_rest_and_leaves_the_others() {
    let root = Root::new("reset-block");
    let frames = common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 1500",
        "edit",
        "until shown 20000",
        "set lighting.exposure 1",
        "wait 600",
        "set lighting.contrast 0.3",
        "wait 600",
        "set colour.temperature 0.4",
        "wait 600",
        "reset-block Lighting",
        "wait 800",
        "back",
        "wait 600",
    ];
    common::run(&root, &steps, &[]);

    assert!(common::kept(&frames[0], "lighting.exposure").abs() < 1e-6, "Exposure back at rest");
    assert!(common::kept(&frames[0], "lighting.contrast").abs() < 1e-6, "Contrast back at rest");
    assert!((common::kept(&frames[0], "colour.temperature") - 0.4).abs() < 1e-6, "twin: Temperature, in another block, kept");
}

#[test]
fn a_contact_sheet_lays_the_selection_on_one_page() {
    let root = Root::new("contact");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let out = root.scans().parent().unwrap().join("Sheet");
    std::fs::create_dir_all(&out).unwrap();
    let export = format!("export {}", out.display());
    let steps = ["wait 2000", "select 0 1 2", "export-set as 1", &export, "wait 300", "until exported 30000"];
    common::run(&root, &steps, &[]);

    let written: Vec<_> = std::fs::read_dir(&out).unwrap().flatten().map(|e| e.path()).collect();
    assert_eq!(written.len(), 1, "one page for three photos: {written:?}\n{}", root.said());
    let page = image::open(&written[0]).unwrap();
    assert!(page.width() > 96 && page.height() > 64, "a page larger than one photo: {}x{}", page.width(), page.height());
}

#[test]
fn an_export_stopped_writes_whole_files_only() {
    let root = Root::new("stop-export");
    let names: Vec<String> = (0..8).map(|i| format!("{i}.tif")).collect();
    let frames: Vec<_> = names.iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 1200, 800, 1.0 - 0.05 * i as f32);
    }
    common::prepared(&frames);
    let (stopped, whole) = (root.scans().parent().unwrap().join("Stopped"), root.scans().parent().unwrap().join("Whole"));
    for d in [&stopped, &whole] {
        std::fs::create_dir_all(d).unwrap();
    }
    let all = format!("select {}", (0..8).map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    let (first, second) = (format!("export {}", stopped.display()), format!("export {}", whole.display()));
    let steps = ["wait 2500", &all, &first, "stop-export", "until exported 30000", &second, "wait 300", "until exported 60000"];
    common::run(&root, &steps, &[]);

    let files = |d: &std::path::Path| -> Vec<std::path::PathBuf> { std::fs::read_dir(d).unwrap().flatten().map(|e| e.path()).collect() };
    let (cut, full) = (files(&stopped), files(&whole));
    assert!(cut.len() < 8, "a stop writes fewer than the eight: {}", cut.len());
    assert!(cut.iter().all(|f| image::open(f).is_ok()), "and every file it left decodes: {cut:?}");
    assert_eq!(full.len(), 8, "twin: the same export left to run writes the eight\n{}", root.said());
}

#[test]
fn an_export_onto_a_file_oni_did_not_write_leaves_it_and_writes_beside() {
    let root = Root::new("export-clash");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let (probe, out) = (root.scans().parent().unwrap().join("Probe"), root.scans().parent().unwrap().join("Out"));
    let export = |to: &std::path::Path| ["wait 2000".to_string(), "select 0 1".into(), format!("export {}", to.display()), "wait 300".into(), "until exported 30000".into()];
    let listed = |d: &std::path::Path| {
        let mut names: Vec<String> = std::fs::read_dir(d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    };
    std::fs::create_dir_all(&probe).unwrap();
    common::run(&root, &export(&probe).iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    let names = listed(&probe);
    assert_eq!(names.len(), frames.len(), "twin: one file a photo in an empty folder: {names:?}");
    std::fs::create_dir_all(&out).unwrap();
    let theirs = out.join(&names[0]);
    std::fs::write(&theirs, b"a file another app wrote").unwrap();
    common::run(&root, &export(&out).iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    assert_eq!(std::fs::read(&theirs).unwrap(), b"a file another app wrote", "the file ONI did not write left to the byte");
    assert_eq!(listed(&out).len(), 3, "both photos written, the clashing one beside it: {:?}", listed(&out));
}

#[test]
fn a_new_roll_undone_onto_a_name_taken_meanwhile_leaves_that_file_and_says_so() {
    let root = Root::new("new-roll-taken");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let bytes = std::fs::read(&frames[1]).unwrap();
    let (scans, foreign) = (root.scans(), b"another app's A".to_vec());
    // A file named as A lands in the roll's former place once A has moved out, as another app could write it.
    let watcher = {
        let (scans, foreign) = (scans.clone(), foreign.clone());
        std::thread::spawn(move || {
            for _ in 0..400 {
                let moved = std::fs::read_dir(&scans).into_iter().flatten().flatten().any(|e| e.path().join("A.tif").exists());
                if moved {
                    return std::fs::write(scans.join("A.tif"), &foreign).is_ok();
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            false
        })
    };
    common::run(&root, &["wait 1500", "select 0 1", "new-roll", "wait 2500", "keys cmd-z", "wait 2000", "state after"], &[]);
    assert!(watcher.join().unwrap(), "A moved into the new roll, and a file took its name behind it");

    assert_eq!(std::fs::read(scans.join("A.tif")).unwrap(), foreign, "the file written meanwhile is never replaced");
    let roll = std::fs::read_dir(&scans).unwrap().flatten().map(|e| e.path()).find(|p| p.is_dir()).expect("the roll's folder kept, A still in it");
    assert!(roll.join("A.tif").exists(), "A stays in the roll it was moved to");
    assert_eq!(std::fs::read(&frames[1]).unwrap(), bytes, "twin: B, whose name is free, goes back");
    let notice = root.state("after")["notice"].as_str().unwrap_or_default().to_string();
    assert!(!notice.is_empty(), "the walk says what stayed: {}", root.said());
}

#[test]
fn a_narrow_window_folds_the_bar_s_keys_to_their_glyphs() {
    let root = Root::new("bar-fold");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 1500", "edit", "wait 1500", "size 1500 1000", "wait 800", "state wide", "size 900 700", "wait 800", "state narrow", "size 1600 1000", "wait 800", "state again"];
    common::run(&root, &steps, &[]);

    let key = |name: &str| common::number(&root.state(name)["bar_key"]);
    assert!(key("wide") > 50.0, "twin: wide, Paste All carries its word: {}", key("wide"));
    assert_eq!(key("narrow"), 48.0, "narrow, Paste All folds to its glyph");
    assert_eq!(key("again"), key("wide"), "and unfolds as the window widens");
}
