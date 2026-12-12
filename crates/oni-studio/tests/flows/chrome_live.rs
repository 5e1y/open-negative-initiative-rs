//! What the menus offer as the window changes: each item live where its gesture can act and greyed elsewhere, a sheet,
//! a question, the export surface and Prepare's window step each leaving their own, and short words on the status line.

use crate::common::{self, Root};
use serde_json::Value;

/// Each `live` step's answer, in turn.
fn lived(state: &Value) -> Vec<(String, bool)> {
    serde_json::from_value(state["live"].clone()).unwrap_or_default()
}

/// The `live` steps for `names`, in order.
fn asks(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| format!("live {n}")).collect()
}

/// The answers expected for `names`, each paired with `live`.
fn answers(names: &[(&str, bool)]) -> Vec<(String, bool)> {
    names.iter().map(|(n, l)| (n.to_string(), *l)).collect()
}

/// The steps as the run takes them.
fn steps(parts: &[&[String]]) -> Vec<String> {
    parts.iter().flat_map(|p| p.iter().cloned()).collect()
}

fn run(root: &Root, steps: &[String]) {
    common::run(root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
}

fn owned(steps: &[&str]) -> Vec<String> {
    steps.iter().map(|s| s.to_string()).collect()
}

#[test]
fn reset_and_the_editor_s_items_follow_the_open_photo() {
    let root = Root::new("live-reset");
    common::roll(&root, &["A.tif"]);
    let opening = owned(&["wait 2000", "edit", "until shown 20000", "reset", "wait 1500"]);
    let moved = owned(&["set lighting.exposure 0.6", "wait 800"]);
    run(&root, &steps(&[&opening, &asks(&["ResetSettings", "Filter"]), &moved, &asks(&["ResetSettings"]), &owned(&["state moved"])]));
    let live = lived(&root.state("moved"));
    let want = answers(&[("ResetSettings", false), ("Filter", true), ("ResetSettings", true)]);
    assert_eq!(live, want, "Reset greyed on a photo at its rest, live once it moves; the filter offered in the editor\n{}", root.said());
    // Twin: an item laid live whatever the photo holds would read the same at rest and after the move.
    assert_ne!(live[0].1, live[2].1);
}

#[test]
fn the_gallery_s_sizes_grey_at_either_end_of_its_columns() {
    let root = Root::new("live-sizes");
    common::roll(&root, &["A.tif", "B.tif"]);
    let ends = asks(&["ZoomIn", "ZoomOut"]);
    let smallest = owned(&["menu ZoomOut", "wait 200", "menu ZoomOut", "wait 200"]);
    run(&root, &steps(&[&owned(&["wait 2000", "state largest"]), &ends, &smallest, &ends, &owned(&["state smallest"])]));
    let (largest, smallest) = (root.state("largest"), root.state("smallest"));
    assert_eq!((largest["columns"].as_u64(), smallest["columns"].as_u64()), (Some(4), Some(12)), "{}", root.said());
    let want = answers(&[("ZoomIn", false), ("ZoomOut", true), ("ZoomIn", true), ("ZoomOut", false)]);
    assert_eq!(lived(&smallest), want, "the largest tiles take no Larger, the smallest no Smaller");
}

#[test]
fn show_the_selected_photo_scrolls_the_gallery_to_it() {
    let root = Root::new("live-reveal");
    let names: Vec<String> = (0..40).map(|i| format!("P{i:02}.tif")).collect();
    common::roll(&root, &names.iter().map(String::as_str).collect::<Vec<_>>());
    let last = ["wait 3000", "select 39", "wait 300", "state picked", "menu Reveal", "wait 600", "state shown"];
    run(&root, &owned(&last.into_iter().chain(["select 0", "wait 300", "menu Reveal", "wait 600", "state first"]).collect::<Vec<_>>()));
    let scroll = |n: &str| root.state(n)["gallery_scroll"].as_f64().unwrap_or_default();
    assert_eq!(scroll("picked"), 0.0, "a selection alone leaves the gallery where it stands\n{}", root.said());
    assert!(scroll("shown") > 0.0, "the item scrolls down to the last photo: {}", scroll("shown"));
    // Twin: the first photo selected, the same item scrolls back up to its band.
    assert!(scroll("first") < scroll("shown") / 10.0, "and back up to the first: {}", scroll("first"));
}

#[test]
fn ungroup_counts_and_takes_out_the_photos_standing_in_a_group() {
    let root = Root::new("live-ungroup");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    let film = oni_settings::Film::new("Trip");
    for f in &frames[..3] {
        let mut s = common::sidecar(f);
        s.film = Some(film.clone());
        oni_settings::sidecar::write(&s, f, oni_settings::sidecar::WriteOptions::default()).unwrap();
    }
    let lone = owned(&["wait 2000", "select 3", "wait 200", "live Ungroup", "state lone"]);
    let all = owned(&["select 0 1 2 3", "wait 200", "live Ungroup", "state all", "menu Ungroup", "wait 1200", "live Ungroup", "state after"]);
    run(&root, &steps(&[&lone, &all]));
    let item = |s: &Value, name: &str| s["menus"].as_array().into_iter().flatten().filter(|m| m["name"] == "Rolls").any(|m| m["items"].as_array().is_some_and(|i| i.iter().any(|i| i["name"] == name)));
    let all = root.state("all");
    assert!(item(&all, "Ungroup 3 Photos"), "the three grouped of the four selected: {}\n{}", all["menus"], root.said());
    assert!(!item(&all, "Ungroup 4 Photos"), "twin: the photo outside any group is not counted");
    assert_eq!(lived(&all), answers(&[("Ungroup", false), ("Ungroup", true)]), "greyed on a photo in no group");
    let films: Vec<bool> = frames.iter().map(|f| common::sidecar(f).film.is_some()).collect();
    assert_eq!(films, [false; 4], "the item takes the three out of their group");
    let after = root.state("after");
    assert_eq!(lived(&after)[2], ("Ungroup".to_string(), false), "the rows read again, the item darkens at once");
    assert!(!item(&after, "Ungroup 3 Photos") && item(&after, "Ungroup"), "and counts none: {}", after["menus"]);
}

#[test]
fn a_sheet_and_a_question_leave_only_what_reaches_no_photo() {
    let root = Root::new("live-covered");
    common::roll(&root, &["A.tif", "B.tif"]);
    let names = ["Export", "Filter", "CheckUpdates", "OpenSettings", "Manual"];
    let free = owned(&["wait 2000", "select 0", "wait 200"]);
    let sheet = owned(&["settings", "wait 500", "state sheet"]);
    let asked = owned(&["settings", "wait 500", "menu ResetRoll", "wait 1200", "state asked"]);
    run(&root, &steps(&[&free, &asks(&names), &sheet, &asks(&names), &asked, &asks(&names), &owned(&["state last"])]));
    let (sheet, asked) = (root.state("sheet"), root.state("asked"));
    assert_eq!(sheet["sheets"]["settings"], true, "{}", root.said());
    assert!(asked["ask"]["title"].is_string(), "Reset the Roll asks first: {}", asked["ask"]);
    let live = lived(&root.state("last"));
    let open = [true, true, true, true, true];
    let under_sheet = [false, false, true, true, true];
    let under_question = [false, false, false, true, true];
    let want: Vec<(String, bool)> = [open, under_sheet, under_question].iter().flat_map(|l| names.iter().zip(l).map(|(n, l)| (n.to_string(), *l))).collect();
    assert_eq!(live, want, "the photos' items greyed under a sheet, the app's own kept; a question keeps Settings and help alone");
}

#[test]
fn the_export_surface_and_prepare_s_window_step_keep_their_own_items() {
    let root = Root::new("live-narrow");
    common::roll(&root, &["A.tif", "B.tif"]);
    let names = ["Export", "Refresh", "Filter", "ResetSettings", "Remove"];
    let export = owned(&["wait 2000", "select 0", "export-sheet", "wait 600", "state surface"]);
    run(&root, &steps(&[&export, &asks(&names), &owned(&["state exported"])]));
    let exported = root.state("exported");
    assert_eq!(root.state("surface")["sheets"]["export"], true, "{}", root.said());
    let want = answers(&[("Export", true), ("Refresh", true), ("Filter", false), ("ResetSettings", false), ("Remove", false)]);
    assert_eq!(lived(&exported), want, "the export surface keeps its ⌘E and the folder's items");

    let root = Root::new("live-window-step");
    for (i, n) in ["A.tif", "B.tif"].iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(&root.scans().join(n), 96, 64, 0.9 - 0.1 * i as f32);
    }
    let placing = owned(&["wait 2000", "prepare negative", "wait 800", "select 0", "wait 200", "state window"]);
    run(&root, &steps(&[&placing, &asks(&names), &owned(&["state placed"])]));
    assert_eq!(root.state("window")["window_step"], true, "{}", root.said());
    let want = answers(&[("Export", false), ("Refresh", true), ("Filter", true), ("ResetSettings", false), ("Remove", false)]);
    let placed = lived(&root.state("placed"));
    assert_eq!(placed, want, "the window step keeps what leaves the photos as they are");
    // Twin: the two narrowings differ where 2.0.5's did, on the export and the filter.
    assert_ne!(placed, lived(&exported));
}

#[test]
fn a_refused_write_is_said_on_the_status_line_and_raises_no_card() {
    use std::os::unix::fs::PermissionsExt;
    let steps = ["wait 2000", "select 0", "edit", "until shown 20000", "set lighting.exposure 1", "wait 1500", "state said"];
    let root = Root::new("said-refused");
    common::roll(&root, &["A.tif"]);
    // The roll's folder takes no file: the sidecar's write is refused.
    std::fs::set_permissions(root.scans(), std::fs::Permissions::from_mode(0o555)).unwrap();
    common::run(&root, &steps, &[]);
    std::fs::set_permissions(root.scans(), std::fs::Permissions::from_mode(0o755)).unwrap();
    let said = root.state("said");
    assert!(said["said"].as_str().is_some_and(|w| !w.is_empty()), "the refusal is said on the line: {}\n{}", said["said"], root.said());
    assert!(said["notice"].is_null(), "and no card stands for it: {}", said["notice"]);
    // Twin: a write that lands says nothing.
    let root = Root::new("said-written");
    common::roll(&root, &["A.tif"]);
    common::run(&root, &steps, &[]);
    assert!(root.state("said")["said"].is_null(), "nothing said: {}", root.state("said")["said"]);
}
