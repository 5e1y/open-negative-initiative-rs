//! What the Finder and other apps do shows by itself: a folder renamed outside is followed where it went, a photo
//! copied in joins the gallery, one dropped opens; an empty folder and one gone each show what is left of them.

use crate::common::{self, Root};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Waits until the studio wrote `file`, as a step's state marks where the run stands.
fn until_written(file: &Path) {
    let start = Instant::now();
    while !file.exists() {
        assert!(start.elapsed() < Duration::from_secs(90), "{} never written", file.display());
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A roll beside the scans, one prepared photo in it, and a library file so the library writes what it learns; the
/// format's sheet that file brings on the first launch is put away by each flow's first click.
fn beside(root: &Root, name: &str) -> PathBuf {
    common::roll(root, &["A.tif"]);
    std::fs::create_dir_all(root.support()).unwrap();
    oni_library::places::Places { version: oni_library::places::VERSION, places: Vec::new() }.save(&root.support()).unwrap();
    let roll = root.scans().parent().unwrap().join(name);
    std::fs::create_dir_all(&roll).unwrap();
    oni_fixtures::tiff::linear_tiff(&roll.join("C.tif"), 96, 64, 0.5);
    common::prepared(&[roll.join("C.tif")]);
    roll
}

#[test]
fn a_folder_renamed_outside_is_followed_where_it_went_and_a_photo_copied_in_joins_it() {
    let root = Root::new("watch-follow");
    let roll = beside(&root, "Eight");
    let renamed = roll.with_file_name("Nine");
    let (before, followed) = (root.state_file("before"), root.state_file("followed"));
    let (from, to) = (roll.clone(), renamed.clone());
    // Another app at work while the studio runs: the folder renamed, then a photo copied into it.
    let other_app = std::thread::spawn(move || {
        until_written(&before);
        std::fs::rename(&from, &to).unwrap();
        until_written(&followed);
        oni_fixtures::tiff::linear_tiff(&to.join("D.tif"), 96, 64, 0.3);
        common::prepared(&[to.join("D.tif")]);
    });
    let into = format!("folder {}", roll.display());
    let steps = [
        "wait 2000", "click migration-commit 0.5 0.5", "wait 300", &into, "wait 3000", "state before", "until lead 20000", "state renamed", "click reach-follow 0.5 0.5", "wait 3000",
        "state followed", "wait 5000", "state added",
    ];
    common::run(&root, &steps, &[]);
    other_app.join().unwrap();

    let before = root.state("before");
    assert_eq!(before["photos"], json!(["C.tif"]), "{before}\n{}", root.said());
    assert!(before["banner"].is_null(), "twin: a folder there has no banner");
    let renamed_state = root.state("renamed");
    let banner = &renamed_state["banner"];
    assert_eq!(banner["title"], "Folder Not Found", "the rename seen without a hand: {renamed_state}\n{}", root.said());
    assert!(banner["message"].as_str().is_some_and(|m| m.ends_with("It seems to have become “Nine”.")), "{banner}");
    assert_eq!(banner["keys"], json!(["Follow", "Locate", "Forget"]), "Follow first, as an identity leads there");
    let after = root.state("followed");
    assert_eq!(after["shown_folder"], json!(renamed.to_string_lossy()), "the gallery followed it: {after}\n{}", root.said());
    assert!(after["banner"].is_null() && after["photos"] == json!(["C.tif"]), "{after}");
    let library = std::fs::read_to_string(oni_library::places::Places::file_path(&root.support())).unwrap_or_default();
    assert!(library.contains("Nine") && !library.contains("Eight"), "the library follows it: {library}");
    let added = root.state("added");
    assert_eq!(added["photos"], json!(["C.tif", "D.tif"]), "a photo copied in joins without a hand: {added}\n{}", root.said());
}

#[test]
fn an_empty_folder_shows_an_empty_gallery_and_one_gone_the_library_never_kept_shows_its_banner() {
    let root = Root::new("watch-empty");
    let roll = beside(&root, "Eight");
    let (empty, gone) = (roll.with_file_name("Empty"), roll.with_file_name("Gone"));
    std::fs::create_dir(&empty).unwrap();
    let (to_empty, to_gone, to_roll) = (format!("folder {}", empty.display()), format!("folder {}", gone.display()), format!("folder {}", roll.display()));
    let steps = [
        "wait 2000", "click migration-commit 0.5 0.5", "wait 300", &to_empty, "wait 1200", "state empty", &to_gone, "wait 1200", "state gone", &to_roll,
        "wait 1500", "edit", "wait 800", "state open",
    ];
    common::run(&root, &steps, &[]);

    let empty_state = root.state("empty");
    assert_eq!(empty_state["photos"], json!([]), "{empty_state}\n{}", root.said());
    assert_eq!((empty_state["empty"].as_str(), empty_state["selected"].clone()), (Some("No Photos"), json!([])), "nothing selected, nothing shown");
    assert!(empty_state["banner"].is_null(), "a folder there has no banner");
    let gone_state = root.state("gone");
    let banner = &gone_state["banner"];
    assert_eq!(banner["title"], "Folder Not Found", "{gone_state}\n{}", root.said());
    let said = banner["message"].as_str().unwrap_or_default();
    assert!(said.ends_with("Its settings travel with its files.") && !said.contains("thumbnails"), "no thumbnail promised: {banner}");
    assert_eq!(banner["keys"], json!(["Locate"]), "twin: a folder the library never kept offers nothing to remove");
    assert!(gone_state["empty"].is_null() && gone_state["notice"].is_null(), "the banner says it alone: {gone_state}");
    assert!(!gone_state["library"].as_array().is_some_and(|l| l.contains(&json!("Gone"))), "a folder gone joins no library");
    let open = root.state("open");
    assert_eq!((open["editing"].as_bool(), open["photo"].as_str()), (Some(true), Some("C.tif")), "a folder with photos opens as ever: {open}");
}

#[test]
fn a_first_launch_makes_the_library_so_a_folder_renamed_outside_is_found_where_it_went() {
    let root = Root::new("watch-first");
    common::roll(&root, &["A.tif"]);
    let roll = root.scans().parent().unwrap().join("Eight");
    std::fs::create_dir_all(&roll).unwrap();
    oni_fixtures::tiff::linear_tiff(&roll.join("C.tif"), 96, 64, 0.5);
    common::prepared(&[roll.join("C.tif")]);
    let library = oni_library::places::Places::file_path(&root.support());
    assert!(!library.exists(), "a first launch finds no library");
    let (before, from, to) = (root.state_file("before"), roll.clone(), roll.with_file_name("Nine"));
    let other_app = std::thread::spawn(move || {
        until_written(&before);
        std::fs::rename(&from, &to).unwrap();
    });
    let into = format!("folder {}", roll.display());
    common::run(&root, &["wait 2000", &into, "wait 3000", "state before", "until lead 20000", "state renamed"], &[]);
    other_app.join().unwrap();

    let before = root.state("before");
    assert!(before["banner"].is_null() && before["photos"] == json!(["C.tif"]), "twin: the folder there has no banner: {before}");
    let made = std::fs::read_to_string(&library).unwrap_or_default();
    assert!(made.contains("Eight") && made.contains("fileId"), "the library made lists the folder opened with its identity: {made}\n{}", root.said());
    let banner = &root.state("renamed")["banner"];
    assert!(banner["message"].as_str().is_some_and(|m| m.ends_with("It seems to have become “Nine”.")), "found where it went: {banner}\n{}", root.said());
    assert_eq!(banner["keys"], json!(["Follow", "Locate", "Forget"]), "Follow first, as the identity the library made leads there");
}

#[test]
fn forgetting_a_folder_that_holds_the_one_opened_last_reads_it_again_and_shows_nothing_kept() {
    let root = Root::new("watch-forget");
    common::roll(&root, &["A.tif"]);
    std::fs::create_dir_all(root.support()).unwrap();
    oni_library::places::Places { version: oni_library::places::VERSION, places: Vec::new() }.save(&root.support()).unwrap();
    let inner = root.scans().join("Eight");
    std::fs::create_dir_all(&inner).unwrap();
    oni_fixtures::tiff::linear_tiff(&inner.join("C.tif"), 96, 64, 0.5);
    common::prepared(&[inner.join("C.tif")]);
    common::run(&root, &["wait 2000", &format!("folder {}", inner.display()), "wait 1500"], &[]);
    let moved = root.scans().with_file_name("Moved");
    std::fs::rename(root.scans(), &moved).unwrap();
    let steps = ["until lead 5000", "state gone", "click reach-forget 0.5 0.5", "wait 1000", "click ask-key-0 0.5 0.5", "wait 2500", "state forgotten"];
    common::run(&root, &steps, &[]);

    let gone = root.state("gone");
    assert_eq!(gone["banner"]["keys"], json!(["Follow", "Locate", "Forget"]), "its identity leads where it went: {gone}\n{}", root.said());
    assert_eq!(gone["shown_photos"].as_array().map(Vec::len), Some(2), "both photos kept of it: {gone}");
    let forgotten = root.state("forgotten");
    assert_eq!(forgotten["shown_photos"], json!([]), "no thumbnail of what was forgotten stays: {forgotten}\n{}", root.said());
    let banner = &forgotten["banner"];
    assert!(banner["message"].as_str().is_some_and(|m| m.ends_with("Its settings travel with its files.")), "no lead said: {banner}");
    assert_eq!(banner["keys"], json!(["Locate"]), "twin of the banner before: no identity left to follow, nothing left to remove");
    assert!(moved.join("Eight/C.tif").exists() && moved.join("A.tif").exists(), "no file touched");
}

#[test]
fn a_photo_dropped_from_the_finder_opens_in_the_editor_and_a_drop_under_a_sheet_or_at_the_home_s_top_opens_nothing() {
    let root = Root::new("drop");
    let roll = beside(&root, "Eight");
    oni_fixtures::tiff::linear_tiff(&roll.join("E.tif"), 96, 64, 0.4);
    common::prepared(&[roll.join("E.tif")]);
    // The launch's home, where a file at the top opens nothing: a folder of scans lies inside it.
    let top = root.scans().with_file_name("Home").join("top.tif");
    std::fs::create_dir_all(top.parent().unwrap()).unwrap();
    oni_fixtures::tiff::linear_tiff(&top, 96, 64, 0.4);
    let (photo, other) = (roll.join("E.tif"), root.scans().join("A.tif"));
    let (both, under, wide) = (format!("finder {} {}", photo.display(), other.display()), format!("finder {}", other.display()), format!("finder {}", top.display()));
    let steps = [
        "wait 2000", "click migration-commit 0.5 0.5", "wait 300", &both, "wait 2500", "state dropped", "back", "wait 600", "export-sheet",
        "wait 600", &under, "wait 800", "state waited", "export-sheet", "wait 600", &wide, "wait 1200", "state wide",
    ];
    common::run(&root, &steps, &[]);

    let dropped = root.state("dropped");
    assert_eq!((dropped["editing"].as_bool(), dropped["photo"].as_str()), (Some(true), Some("E.tif")), "{dropped}\n{}", root.said());
    assert_eq!(dropped["photos"], json!(["C.tif", "E.tif"]), "the photo's folder opened");
    assert!(dropped["notice"].as_str().is_some_and(|n| n.contains("One item from another folder was left out")), "{}", dropped["notice"]);
    let waited = root.state("waited");
    assert!(waited["notice"].as_str().is_some_and(|n| n.contains("Go back to the gallery to open these files.")), "{waited}");
    assert_eq!(waited["photos"], json!(["C.tif", "E.tif"]), "twin: under a sheet the drop opens nothing");
    let wide = root.state("wide");
    assert!(wide["notice"].as_str().is_some_and(|n| n.contains("is a whole disk or the home folder")), "{}\n{}", wide["notice"], root.said());
    assert_eq!(wide["photos"], json!(["C.tif", "E.tif"]), "the home is never read for one file");
}

#[test]
fn a_launch_lays_its_window_before_its_folder_s_read_lands() {
    let root = Root::new("launch-read");
    common::roll(&root, &["A.tif", "B.tif"]);
    let records = root.state_file("records");
    common::run(&root, &["wait 300"], &[("ONI_STUDIO_RECORDS", &records.to_string_lossy())]);
    let text = std::fs::read_to_string(&records).unwrap_or_default();
    let lines: Vec<serde_json::Value> = text.lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let first = |kind: &str| lines.iter().position(|r| r["kind"] == kind);
    let landed = first("landed").unwrap_or_else(|| panic!("the launch's read landed: {text}\n{}", root.said()));
    assert_eq!(lines[landed]["seq"], 2, "its two photos laid by the read");
    // Twin: a listing on the interface thread lays the window only once it is done.
    assert!(first("build").is_some_and(|b| b < landed), "the window laid before the read landed: {text}");
}

#[test]
fn a_photo_copied_in_under_the_editor_joins_its_strip_and_a_read_landing_after_a_walk_keeps_the_photo_walked_to() {
    let root = Root::new("watch-editor");
    let roll = beside(&root, "Eight");
    oni_fixtures::tiff::linear_tiff(&roll.join("E.tif"), 96, 64, 0.4);
    common::prepared(&[roll.join("E.tif")]);
    let (editing, to) = (root.state_file("editing"), roll.clone());
    let other_app = std::thread::spawn(move || {
        until_written(&editing);
        oni_fixtures::tiff::linear_tiff(&to.join("D.tif"), 96, 64, 0.3);
        common::prepared(&[to.join("D.tif")]);
    });
    let into = format!("folder {}", roll.display());
    // Refresh reads the folder again under the editor, and the walk lands before that read does.
    let steps = [
        "wait 2000", "click migration-commit 0.5 0.5", "wait 300", &into, "wait 1500", "select 0", "edit", "wait 800", "state editing", "wait 5000",
        "state joined", "menu Refresh", "walk 1", "wait 2500", "state walked", "medal 1", "wait 1500",
    ];
    common::run(&root, &steps, &[]);
    other_app.join().unwrap();

    assert_eq!(root.state("editing")["photos"], json!(["C.tif", "E.tif"]), "{}", root.said());
    let joined = root.state("joined");
    assert_eq!(joined["photos"], json!(["C.tif", "D.tif", "E.tif"]), "the strip follows the folder under the editor: {joined}\n{}", root.said());
    assert_eq!((joined["editing"].as_bool(), joined["photo"].as_str()), (Some(true), Some("C.tif")), "the photo open stays: {joined}");
    let walked = root.state("walked");
    assert_eq!((walked["editing"].as_bool(), walked["photo"].as_str()), (Some(true), Some("D.tif")), "the read keeps the photo walked to: {walked}");
    assert_eq!(common::loaded(&roll.join("D.tif")).label, oni_settings::Medal::Gold, "the medal goes to the photo shown");
    assert_ne!(common::loaded(&roll.join("C.tif")).label, oni_settings::Medal::Gold, "twin: never to the photo shown when the read began");
}

#[test]
fn a_read_landing_after_the_oni_trash_opened_leaves_it_open() {
    let root = Root::new("watch-trash");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "menu Refresh", "trash-view", "wait 1500", "state trash", "trash-view", "wait 300", "menu Refresh", "wait 1500", "state folder"];
    common::run(&root, &steps, &[]);
    let trash = root.state("trash");
    assert_eq!(trash["trash_open"], json!(true), "a read asked before the ONI Trash opened never closes it: {trash}\n{}", root.said());
    let folder = root.state("folder");
    assert_eq!((folder["trash_open"].clone(), folder["photos"].clone()), (json!(false), json!(["A.tif", "B.tif"])), "twin: shown as a folder, it lands: {folder}");
}

#[test]
fn a_folder_back_at_its_place_is_watched_again_once_it_is_opened() {
    let root = Root::new("watch-back");
    let roll = beside(&root, "Eight");
    let away = roll.with_file_name("Eightx");
    std::fs::rename(&roll, &away).unwrap();
    let (gone, back, to) = (root.state_file("gone"), root.state_file("back"), roll.clone());
    let other_app = std::thread::spawn(move || {
        until_written(&gone);
        std::fs::rename(&away, &to).unwrap();
        until_written(&back);
        oni_fixtures::tiff::linear_tiff(&to.join("D.tif"), 96, 64, 0.3);
        common::prepared(&[to.join("D.tif")]);
    });
    let into = format!("folder {}", roll.display());
    let steps = [
        "wait 2000", "click migration-commit 0.5 0.5", "wait 300", &into, "wait 1500", "state gone", "wait 1000", &into, "wait 1500", "state back", "wait 5000",
        "state added",
    ];
    common::run(&root, &steps, &[]);
    other_app.join().unwrap();
    assert_eq!(root.state("gone")["banner"]["title"], "Folder Not Found", "{}", root.said());
    assert_eq!(root.state("back")["photos"], json!(["C.tif"]), "{}", root.said());
    let added = root.state("added");
    assert_eq!(added["photos"], json!(["C.tif", "D.tif"]), "a watch asked while it was away is asked again: {added}\n{}", root.said());
}

#[test]
fn a_drop_under_settings_veil_says_why_it_opens_nothing() {
    let root = Root::new("drop-veil");
    let roll = beside(&root, "Eight");
    let photo = format!("finder {}", roll.join("C.tif").display());
    common::run(&root, &["wait 2000", "click migration-commit 0.5 0.5", "wait 300", "settings", "wait 600", &photo, "wait 800", "state veiled"], &[]);
    let veiled = root.state("veiled");
    assert!(veiled["notice"].as_str().is_some_and(|n| n.contains("Go back to the gallery to open these files.")), "under Settings' veil: {veiled}\n{}", root.said());
    assert_eq!(veiled["photos"], json!(["A.tif"]), "nothing opened under it");
}

#[test]
fn a_drop_after_a_key_opens_as_one_after_the_pointer_does() {
    let root = Root::new("drop-key");
    let roll = beside(&root, "Eight");
    let photo = format!("finder {}", roll.join("C.tif").display());
    common::run(&root, &["wait 2000", "click migration-commit 0.5 0.5", "wait 300", "stroke right", &photo, "wait 2500", "state keyed"], &[]);
    let keyed = root.state("keyed");
    assert_eq!((keyed["editing"].as_bool(), keyed["photo"].as_str()), (Some(true), Some("C.tif")), "a key pressed last takes no drop: {keyed}\n{}", root.said());
}

#[test]
fn refresh_says_what_moved_and_nothing_when_nothing_did() {
    let root = Root::new("refresh");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let (quiet, scans) = (root.state_file("same"), root.scans());
    let other_app = std::thread::spawn(move || {
        until_written(&quiet);
        for name in ["D.tif", "E.tif"] {
            oni_fixtures::tiff::linear_tiff(&scans.join(name), 96, 64, 0.3);
        }
        std::fs::remove_file(&frames[2]).unwrap();
    });
    // Refresh asked within the watch's quiet, so its own read is the one that sees the change.
    let steps = ["wait 2000", "menu Refresh", "wait 1200", "state same", "wait 250", "menu Refresh", "wait 1500", "state moved"];
    common::run(&root, &steps, &[]);
    other_app.join().unwrap();
    let same = root.state("same");
    assert_eq!(same["notice"], json!("Refresh\nNothing changed."), "{same}\n{}", root.said());
    let moved = root.state("moved");
    assert_eq!(moved["notice"], json!("Refresh\n2 photos added. 1 photo no longer in the folder."), "twin: {moved}");
    assert_eq!(moved["photos"], json!(["A.tif", "B.tif", "D.tif", "E.tif"]));
}

#[test]
fn the_folder_asked_last_is_the_one_the_next_launch_shows_even_empty() {
    let root = Root::new("opened-last");
    common::roll(&root, &["A.tif"]);
    let empty = root.scans().with_file_name("Thirteen");
    std::fs::create_dir_all(&empty).unwrap();
    common::run(&root, &["wait 2000", &format!("folder {}", empty.display()), "wait 1200", "state first"], &[]);
    common::run_bare(&root, &["wait 2500", "state second"]);
    let first = root.state("first");
    assert_eq!(first["photos"], json!([]), "{first}\n{}", root.said());
    let second = root.state("second");
    assert_eq!(second["shown_folder"], json!(empty.to_string_lossy()), "never the folder that last showed photos: {second}\n{}", root.said());
}

#[test]
fn a_photo_copied_in_while_an_export_runs_joins_once_it_ends() {
    let root = Root::new("watch-export");
    common::roll(&root, &["A.tif", "B.tif"]);
    let (exporting, scans) = (root.state_file("exporting"), root.scans());
    let other_app = std::thread::spawn(move || {
        until_written(&exporting);
        oni_fixtures::tiff::linear_tiff(&scans.join("D.tif"), 96, 64, 0.3);
        common::prepared(&[scans.join("D.tif")]);
    });
    let export = format!("export {}", root.scans().with_file_name("Out").display());
    // The drive held, so the export outlasts the watch's quiet and the change comes while it runs.
    let steps = [
        "wait 2000", "slow-drive 4000", &export, "wait 100", "state exporting", "wait 2500", "state held", "slow-drive 0", "until exported 30000", "wait 2500",
        "state after",
    ];
    common::run(&root, &steps, &[]);
    other_app.join().unwrap();
    let held = root.state("held");
    assert_eq!(held["photos"], json!(["A.tif", "B.tif"]), "the export holds the gallery as it runs: {held}\n{}", root.said());
    let after = root.state("after");
    assert_eq!(after["photos"], json!(["A.tif", "B.tif", "D.tif"]), "twin: the change it held is read as it ends: {after}\n{}", root.said());
}
