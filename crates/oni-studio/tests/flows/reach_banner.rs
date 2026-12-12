//! A folder opened out of reach: the banner over the thumbnails the library kept of it, saying why, with the keys that
//! act on it; a folder there has none, and one the library kept no photo of shows the banner over an empty gallery.

use crate::common::{self, Root};
use serde_json::json;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A folder at `at` holding one prepared photo beside the scans' roll, opened once so the library lists it, the index
/// knows it and its thumbnail is kept, then the scans shown again.
fn listed_at(root: &Root, at: &Path) -> PathBuf {
    common::roll(root, &["A.tif"]);
    std::fs::create_dir_all(root.support()).unwrap();
    oni_library::places::Places { version: oni_library::places::VERSION, places: Vec::new() }.save(&root.support()).unwrap();
    std::fs::create_dir_all(at).unwrap();
    oni_fixtures::tiff::linear_tiff(&at.join("C.tif"), 96, 64, 0.5);
    common::prepared(&[at.join("C.tif")]);
    let (into, back) = (format!("folder {}", at.display()), format!("folder {}", root.scans().display()));
    common::run(root, &["wait 2000", &into, "wait 1500", &back, "wait 800"], &[]);
    at.to_path_buf()
}

#[test]
fn a_folder_gone_shows_its_kept_thumbnails_under_a_banner_and_forgetting_it_stays_on_it() {
    let root = Root::new("reach-gone");
    let other = listed_at(&root, &root.scans().parent().unwrap().join("Other"));
    std::fs::rename(&other, other.with_file_name("Moved")).unwrap();
    let (into, back) = (format!("folder {}", other.display()), format!("folder {}", root.scans().display()));
    let steps = [
        "wait 2000", &into, "until lead 5000", "state gone", &back, "wait 1200", "state here", &into, "wait 1500", "click reach-forget 0.5 0.5",
        "wait 1000", "state asked", "click ask-key-0 0.5 0.5", "wait 2000", "state forgotten",
    ];
    common::run(&root, &steps, &[]);
    let gone = root.state("gone");
    let banner = &gone["banner"];
    assert_eq!(banner["title"], "Folder Not Found", "{gone}\n{}", root.said());
    assert!(banner["message"].as_str().is_some_and(|m| m.starts_with("“Other” is no longer in")), "{banner}");
    assert_eq!(banner["keys"], json!(["Follow", "Locate", "Forget"]), "Follow where it went, then Locate…, then Remove from Library…");
    assert!(banner["message"].as_str().is_some_and(|m| m.ends_with("It seems to have become “Moved”.")), "its lead said: {banner}");
    assert_eq!(gone["shown_photos"], json!(["C.tif"]), "the photo the library kept of it");
    assert_eq!(banner["tiles"], 1, "its kept thumbnail shown");
    assert!(gone["notice"].is_null(), "the banner says it, no notice: {}", gone["notice"]);
    assert_eq!(gone["status"], "C.tif · 1 original missing", "the status line names the one selected and counts the originals out of reach");
    assert!(root.state("here")["banner"].is_null(), "twin: a folder there has none");
    let here = root.state("here")["status"].as_str().unwrap_or_default().to_string();
    assert!(!here.is_empty() && !here.contains("missing"), "twin: every original there, none counted missing: {here}");
    assert_eq!(root.state("asked")["ask"]["title"], "Remove “Other” from the Library?", "its key asks as the folder's menu does");
    let forgotten = root.state("forgotten");
    assert_eq!(forgotten["shown_photos"], json!([]), "it stays shown, nothing kept of it: {forgotten}\n{}", root.said());
    assert_eq!(forgotten["shown_folder"], json!(other.to_string_lossy()), "never the folder shown before it");
    assert_eq!(forgotten["banner"]["keys"], json!(["Locate"]), "twin of the banner before: nothing left to remove: {forgotten}");
    assert!(!forgotten["library"].as_array().is_some_and(|l| l.contains(&json!("Other"))), "{forgotten}");
    assert!(other.with_file_name("Moved").join("C.tif").exists(), "no file touched");
}

#[test]
fn a_folder_refused_shows_its_banner_without_keys() {
    let root = Root::new("reach-denied");
    let locked = root.scans().parent().unwrap().join("Locked");
    let other = listed_at(&root, &locked.join("Other"));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let into = format!("folder {}", other.display());
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| common::run(&root, &["wait 2000", &into, "wait 1500", "state refused"], &[])));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    ran.unwrap();
    let refused = root.state("refused");
    assert_eq!(refused["banner"]["title"], "No Access", "{refused}\n{}", root.said());
    assert!(refused["banner"]["message"].as_str().is_some_and(|m| m.contains("“Other”")), "{}", refused["banner"]);
    assert_eq!(refused["banner"]["keys"], json!([]), "twin of a folder gone: access comes back by itself, no key forgets it");
    assert_eq!(refused["shown_photos"], json!(["C.tif"]));
}

#[test]
fn a_folder_out_of_reach_the_library_kept_no_photo_of_shows_its_banner_over_an_empty_gallery() {
    let root = Root::new("reach-unknown");
    common::roll(&root, &["A.tif"]);
    let ghost = root.scans().parent().unwrap().join("Ghost");
    let place = oni_library::places::Place { path: ghost.to_string_lossy().into_owned(), volume: None, file_id: None };
    std::fs::create_dir_all(root.support()).unwrap();
    oni_library::places::Places { version: oni_library::places::VERSION, places: vec![place] }.save(&root.support()).unwrap();
    let unknown = root.scans().parent().unwrap().join("Unknown");
    let (ghost, unknown) = (format!("folder {}", ghost.display()), format!("folder {}", unknown.display()));
    // The format's sheet the library file brings on a first launch put away first, as it would cover the banner's keys.
    let steps = [
        "wait 2000", "click migration-commit 0.5 0.5", "wait 300", &unknown, "wait 800", "state unknown", &ghost, "wait 1200", "state ghost",
        "click reach-unlist 0.5 0.5", "wait 800", "state unlisted",
    ];
    common::run(&root, &steps, &[]);
    for n in ["unknown", "ghost"] {
        let state = root.state(n);
        assert_eq!(state["banner"]["title"], "Folder Not Found", "{n}: {state}\n{}", root.said());
        let said = state["banner"]["message"].as_str().unwrap_or_default();
        assert!(said.ends_with("Its settings travel with its files.") && !said.contains("thumbnails"), "{n}: no thumbnail promised: {said}");
        assert_eq!(state["shown_photos"], json!([]), "{n}: what is left of it, nothing");
        assert!(state["notice"].is_null() && state["empty"].is_null(), "{n}: the banner says it alone: {state}");
    }
    assert_eq!(root.state("unknown")["banner"]["keys"], json!(["Locate"]), "a folder the library never listed");
    assert_eq!(root.state("ghost")["banner"]["keys"], json!(["Locate", "Unlist"]), "twin: one it lists is offered Remove from Library");
    let unlisted = root.state("unlisted");
    assert_eq!(unlisted["banner"]["keys"], json!(["Locate"]), "taken off the library: {unlisted}\n{}", root.said());
    let kept = oni_library::places::Places::load(&root.support()).map(|l| l.places.into_iter().map(|p| p.path).collect::<Vec<_>>());
    assert!(kept.is_some_and(|k| !k.iter().any(|p| p.ends_with("Ghost"))), "the library file no longer lists it");
}
