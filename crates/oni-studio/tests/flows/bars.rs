//! The bars around the photo: Save as Preset asks a name before it writes, the deck rises from its tab and lays a card
//! pressed, the History column's keys stand square in their column, and the status line counts an export with its Stop.

use crate::common::{self, Root, number};
use serde_json::Value;

/// A recorded element's left, top, width and height, in window points.
fn laid(state: &Value, name: &str) -> [f64; 4] {
    let b = &state["probes"][name];
    [0, 1, 2, 3].map(|i| b[i].as_f64().unwrap_or_else(|| panic!("{name} laid: {}", state["probes"])))
}

fn names(state: &Value) -> Vec<String> {
    state["presets"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(str::to_string)).collect()
}

#[test]
fn save_as_preset_writes_the_name_typed_and_cancel_writes_nothing() {
    let root = Root::new("preset-sheet");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "set lighting.contrast 0.4",
        "preset-save",
        "wait 400",
        "state asked",
        "preset-name Golden hour",
        "keys enter",
        "wait 400",
        "state saved",
        "preset-save",
        "wait 400",
        "preset-name Not kept",
        "keys escape",
        "wait 400",
        "state cancelled",
    ];
    common::run(&root, &steps, &[]);

    let asked = root.state("asked");
    assert!(asked["preset_saving"].as_str().is_some_and(|n| !n.is_empty()), "the sheet proposes a name: {}", root.said());
    assert!(names(&asked).is_empty(), "twin: nothing is written while the sheet asks");
    let saved = root.state("saved");
    assert!(saved["preset_saving"].is_null(), "Return puts the sheet away");
    assert_eq!(names(&saved), ["Golden hour"], "the preset is written under the name typed");
    let shelf = oni_core::presets::load_shelf(&root.support());
    assert_eq!(shelf.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Golden hour"], "one file, read back from the folder");
    let contrast = f64::from(oni_params::get("lighting.contrast").and_then(|p| p.slider()).expect("a slider").knob.get(&shelf[0].settings));
    assert!((contrast - 0.4).abs() < 1e-6, "on the photo's own settings: {contrast}");
    let cancelled = root.state("cancelled");
    assert!(cancelled["preset_saving"].is_null(), "Escape puts the sheet away");
    assert_eq!(names(&cancelled), ["Golden hour"], "and writes nothing");
}

#[test]
fn the_deck_rises_from_its_tab_and_a_card_pressed_lays_its_preset() {
    let root = Root::new("preset-deck");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let saving = ["wait 2000", "edit", "until shown 4000", "set lighting.contrast 0.4", "preset-save", "wait 400", "keys enter", "wait 400"];
    common::run(&root, &saving, &[]);
    let contrast = common::kept(&frames[0], "lighting.contrast");

    let steps = [
        "wait 2000", "select 1", "edit", "until shown 4000", "state closed", "click presets-tab 0.5 0.5", "wait 600", "state open",
        "click preset-0 0.5 0.8", "wait 800", "state laid", "context card 0", "wait 300", "state menu", "context pick 2", "wait 400", "state duplicated",
    ];
    common::run(&root, &steps, &[]);
    let (closed, open) = (root.state("closed"), root.state("open"));
    assert_eq!(closed["preset_deck"], false, "the deck rests closed");
    assert!(closed["probes"]["preset-0"].is_null(), "twin: no card stands while it is closed");
    assert_eq!(open["preset_deck"], true, "its tab opens it: {}", root.said());
    let ([_, tab_top, ..], [_, card_top, _, card_height]) = (laid(&open, "presets-tab"), laid(&open, "preset-0"));
    assert!(card_top + card_height <= tab_top, "the cards stand over the tab: {card_top} + {card_height} against {tab_top}");
    let laid_contrast = number(&root.state("laid")["values"]["lighting.contrast"]);
    assert!((laid_contrast - contrast).abs() < 1e-6, "a card pressed lays its contrast on B: {laid_contrast} against {contrast}");
    assert!((number(&open["values"]["lighting.contrast"]) - contrast).abs() > 1e-3, "twin: B opened on its own");

    let menu = root.state("menu");
    let lines = menu["popup"].as_array().map_or(0, Vec::len);
    assert_eq!(lines, 6, "a card's menu: Edit, Update, Duplicate, Share, Copy Preset Code, Delete: {}", menu["popup"]);
    let (before, after) = (names(&menu), names(&root.state("duplicated")));
    assert_eq!(before.len(), 1, "twin: one preset before the copy");
    assert_eq!(after, [before[0].clone(), format!("{} copy", before[0])], "Duplicate writes a copy beside it");
}

#[test]
fn the_history_column_stands_its_keys_square_newest_on_top() {
    let root = Root::new("history-keys");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 1500", "edit", "until shown 20000", "set lighting.exposure 0.5", "wait 600", "set lighting.exposure 1", "wait 600", "history-column", "wait 400", "state shown"];
    common::run(&root, &steps, &[]);

    let shown = root.state("shown");
    let probes = shown["probes"].as_object().unwrap();
    let mut keys: Vec<(u64, [f64; 4])> = probes.keys().filter_map(|n| n.strip_prefix("step-")?.parse().ok().map(|m| (m, laid(&shown, n)))).collect();
    keys.sort_by_key(|(mark, _)| *mark);
    assert_eq!(keys.len(), 2, "one key a move: {keys:?}");
    assert!(keys.iter().all(|(_, [_, _, w, h])| *w == 32.0 && *h == 32.0), "each key a 32 pt square: {keys:?}");
    let pin = laid(&shown, "history-pin");
    assert!(keys.iter().all(|(_, [x, ..])| *x == pin[0]), "in the pin's column: {keys:?} against {pin:?}");
    let ([_, older, ..], [_, newer, ..]) = (keys[0].1, keys[1].1);
    assert!(newer < older, "the newest move on top: {newer} against {older}");
    // Twin: the two keys stand apart, so the order read is no accident of one place.
    assert!((older - newer).abs() >= 32.0);
}

#[test]
fn the_status_line_counts_an_export_and_its_stop_ends_it_after_the_photo_written() {
    let root = Root::new("load-stop");
    let names: Vec<String> = (0..8).map(|i| format!("{i}.tif")).collect();
    let frames: Vec<_> = names.iter().map(|n| root.scans().join(n)).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 1200, 800, 1.0 - 0.05 * i as f32);
    }
    common::prepared(&frames);
    let out = root.scans().parent().unwrap().join("Out");
    std::fs::create_dir_all(&out).unwrap();
    let all = format!("select {}", (0..8).map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    let into = format!("export {}", out.display());
    // A drive holding each file a second, so Stop lands while the export writes, however fast the machine renders.
    let steps = ["wait 2500", "state idle", &all, &into, "slow-drive 1000", "state running", "click load-stop 0.5 0.5", "slow-drive 0", "until exported 30000", "wait 300", "state ended"];
    common::run(&root, &steps, &[]);

    assert!(root.state("idle")["load_bar"].is_null(), "twin: nothing runs, the line says its words");
    let running = root.state("running");
    let bar = &running["load_bar"];
    assert_eq!(bar["title"], "Exporting…", "the status line says the export: {}", root.said());
    assert!(bar["count"].as_str().is_some_and(|c| c.ends_with("of 8")), "and counts it: {bar}");
    let written = std::fs::read_dir(&out).unwrap().count();
    assert!(written < 8, "its Stop ends the export early: {written}");
    let ended = root.state("ended");
    assert!(ended["load_bar"].is_null() && ended["notice"].is_string(), "the line leaves, the end is said: {}", ended["notice"]);
}
