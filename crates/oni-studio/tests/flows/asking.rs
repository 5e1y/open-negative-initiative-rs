//! The questions ONI asks on its own sheets, answered by their keys, and the export's card: a line per photo, its
//! key naming what it writes, its warning on 8-bit sources.

use crate::common::{self, Root};
use serde_json::{Value, json};

/// The names the export's lines show in `state`, in their order.
fn names(state: &Value) -> Vec<Value> {
    state["export"]["lines"]["rows"].as_array().cloned().unwrap_or_default().iter().map(|r| r["name"].clone()).collect()
}

/// A quit that would lose settings asks on ONI's sheet: Escape and Return keep the app, the sheet holding every chord
/// meanwhile, and its Quit Anyway alone quits.
#[test]
fn a_quit_that_would_lose_settings_asks_on_oni_s_sheet_and_only_its_key_quits() {
    use std::os::unix::fs::PermissionsExt;
    let root = Root::new("ask-quit");
    common::roll(&root, &["A.tif"]);
    let asked = ["close ask", "wait 400"];
    let opening = ["wait 2000", "edit", "until shown 4000", "set lighting.exposure 1", "wait 1500"];
    let chord = ["state asked", "keys cmd-e", "wait 200", "state chord", "keys escape", "wait 200", "state escaped"];
    let export = ["keys cmd-e", "wait 300", "state export", "keys escape", "wait 300"];
    let enter = ["keys enter", "wait 200", "state returned"];
    let quits = ["click ask-key-0 0.5 0.5", "wait 1500", "state after"];
    let steps: Vec<&str> = opening.into_iter().chain(asked).chain(chord).chain(export).chain(asked).chain(enter).chain(asked).chain(quits).collect();
    // The roll's folder takes no file: the sidecar's write is refused.
    std::fs::set_permissions(root.scans(), std::fs::Permissions::from_mode(0o555)).unwrap();
    common::run(&root, &steps, &[]);
    std::fs::set_permissions(root.scans(), std::fs::Permissions::from_mode(0o755)).unwrap();

    let asked = root.state("asked");
    assert_eq!(asked["ask"]["title"], "Your latest settings could not be saved", "{}", root.said());
    assert_eq!(asked["ask"]["keys"], json!(["Quit Anyway", "Cancel"]), "Quit Anyway, then Cancel, the default");
    let chord = root.state("chord");
    assert_eq!(chord["ask"]["title"], asked["ask"]["title"], "a chord leaves the question standing");
    assert_eq!(chord["sheets"]["export"], false, "and reaches nothing behind it");
    assert_eq!(root.state("escaped")["ask"], Value::Null, "Escape is Cancel");
    // Twin: the question gone, the same chord opens the export.
    assert_eq!(root.state("export")["sheets"]["export"], true, "⌘E opens the export once nothing asks");
    assert_eq!(root.state("returned")["ask"], Value::Null, "Return answers Cancel and the app stays: {}", root.said());
    assert!(!root.state_file("after").exists(), "Quit Anyway quits\n{}", root.said());
}

/// The export from the gallery lays a line per photo, its key counting them, and each line's typing reaches its own
/// photo's file and sidecar alone.
#[test]
fn the_export_lays_a_line_per_photo_and_each_line_s_typing_reaches_its_own_photo() {
    let root = Root::new("export-lines");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let out = root.scans().parent().unwrap().join("Out");
    let export = format!("export {}", out.display());
    let opened = ["wait 2000", "select 0", "export-sheet", "wait 800", "state one", "export-sheet", "select 0 1 2", "export-sheet", "wait 800"];
    let typed = ["state opened", "export-set line 1", "export-set camera Leica M6", "wait 200", "state typed"];
    let written = [export.as_str(), "wait 300", "until exported 30000", "state done"];
    let steps: Vec<&str> = opened.into_iter().chain(typed).chain(written).collect();
    common::run(&root, &steps, &[]);

    let one = root.state("one");
    assert_eq!((names(&one), &one["export"]["lines"]["key"]), (vec![json!("A")], &json!("EXPORT")), "one photo, one line\n{}", root.said());
    let opened = root.state("opened");
    assert_eq!(names(&opened), vec![json!("A"), json!("B"), json!("C")], "a line per photo selected\n{}", root.said());
    assert_eq!(opened["export"]["lines"]["key"], "EXPORT 3 PHOTOS");
    let rows = root.state("typed")["export"]["lines"]["rows"].clone();
    assert_eq!(rows[1]["camera"], "Leica M6", "the camera typed on the second line: {rows}");
    assert_ne!(rows[0]["camera"], "Leica M6", "twin: the first line keeps its own: {rows}");
    assert_eq!(root.state("done")["sheets"]["export"], false, "the card closes as the files are written");
    let files = std::fs::read_dir(&out).map(|d| d.count()).unwrap_or_default();
    assert_eq!(files, 3, "a file per line\n{}", root.said());
    let camera = |i: usize| common::loaded(&frames[i]).exif.camera;
    assert_eq!(camera(1).as_deref(), Some("Leica M6"), "B's sidecar keeps the camera typed on its line");
    assert_ne!(camera(0).as_deref(), Some("Leica M6"), "twin: A's never takes B's line");
}

/// The key reads EXPORT CONTACT SHEET on a contact sheet, and the card warns of the 8-bit sources among the photos.
#[test]
fn the_key_names_a_contact_sheet_and_the_card_counts_the_8_bit_sources() {
    let root = Root::new("export-low");
    common::roll(&root, &["A.tif", "B.tif"]);
    let jpeg = root.scans().join("C.jpg");
    image::RgbImage::from_fn(96, 64, |x, y| image::Rgb([(x * 2) as u8, (y * 3) as u8, 128])).save(&jpeg).unwrap();
    common::prepared(&[&jpeg]);
    let tiffs = ["wait 2000", "select 0 1", "export-sheet", "wait 800", "state tiffs", "export-set as 1", "wait 200", "state sheet", "export-sheet"];
    let mixed = ["select 0 1 2", "export-sheet", "wait 800", "state mixed", "export-sheet", "select 2", "export-sheet", "wait 800", "state lone"];
    let steps: Vec<&str> = tiffs.into_iter().chain(mixed).collect();
    common::run(&root, &steps, &[]);

    let tiffs = root.state("tiffs")["export"]["lines"].clone();
    assert_eq!((&tiffs["key"], &tiffs["low"]), (&json!("EXPORT 2 PHOTOS"), &json!("")), "16-bit sources, no warning\n{}", root.said());
    assert_eq!(root.state("sheet")["export"]["lines"]["key"], "EXPORT CONTACT SHEET", "a contact sheet is one file");
    let mixed = root.state("mixed")["export"]["lines"].clone();
    assert_eq!(mixed["low"], "1 of 3 sources are 8-bit: their shadows may band once inverted", "{}", root.said());
    assert_eq!(mixed["key"], "EXPORT 3 PHOTOS", "the card opened again lays files, never the sheet chosen before");
    assert_eq!(root.state("lone")["export"]["lines"]["low"], "8-bit source: shadows may band once inverted");
}
