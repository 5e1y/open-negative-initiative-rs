//! The gallery as a hand picks in it: ⌘ and ⇧ presses and arrows, the ONI Trash's tiles and ground, the status line's
//! words and seal, the grid's knob, the flight back into a tile, the Info column's stock and the gallery with no folder.

use crate::common::{self, Root, number};
use serde_json::{Value, json};

fn probed(state: &Value, name: &str) -> bool {
    !state["probes"][name].is_null()
}

#[test]
fn a_command_press_takes_a_photo_out_down_to_none_and_a_shift_press_adds_the_run_from_the_anchor() {
    let root = Root::new("picks");
    common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif", "E.tif"]);
    let steps = [
        "wait 2000", "tap 0", "tap 3 cmd", "tap 2 shift", "state added", "tap 0 cmd", "tap 2 cmd", "tap 3 cmd", "wait 300", "state emptied",
        "tap 0", "keys shift-right", "keys shift-right", "keys shift-left", "state shrunk",
    ];
    common::run(&root, &steps, &[]);

    let selected = |n: &str| root.state(n)["selected"].clone();
    assert_eq!(selected("added"), json!([0, 2, 3]), "⇧ adds the run from the photo ⌘ last pressed, keeping the first pick: {}", root.said());
    // Twin: a run in place of the selection drops the photo picked first.
    assert_ne!(selected("added"), json!([2, 3]));
    let emptied = root.state("emptied");
    assert_eq!(emptied["selected"], json!([]), "⌘ takes the last photo out too, leaving none");
    assert_eq!(emptied["side"], "Info", "no press on the ground, so the roll's column stays");
    assert_eq!(selected("shrunk"), json!([0, 1]), "⇧← after ⇧→→ gives back the tile walked past");
    // Twin: a run grown from what was selected would keep it.
    assert_ne!(selected("shrunk"), json!([0, 1, 2]));
}

#[test]
fn the_keys_stand_on_the_photo_a_shift_press_reached() {
    let root = Root::new("picks-cursor");
    common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif", "E.tif", "F.tif", "G.tif", "H.tif"]);
    let steps = [
        "wait 2000", "tap 1", "tap 5 shift", "state run", "keys shift-right", "state widened", "tap 1", "tap 5 shift", "keys enter", "wait 800",
        "state opened",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("run")["selected"], json!([1, 2, 3, 4, 5]), "{}", root.said());
    assert_eq!(root.state("widened")["selected"], json!([1, 2, 3, 4, 5, 6]), "⇧→ grows the run on from the photo ⇧ pressed");
    // Twin: walking on from the anchor would leave it and the tile beside it.
    assert_ne!(root.state("widened")["selected"], json!([1, 2]));
    let opened = root.state("opened");
    let run = json!(["B.tif", "C.tif", "D.tif", "E.tif", "F.tif"]);
    assert_eq!((opened["editing"].clone(), opened["open"].clone()), (json!(true), run), "Return opens the run up to the photo ⇧ pressed");
    assert_ne!(opened["open"], json!(["B.tif"]), "twin: not the anchor alone");
}

#[test]
fn a_photo_taken_out_with_command_is_never_the_one_return_opens() {
    let root = Root::new("picks-out");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "tap 0", "tap 2 cmd", "state both", "tap 2 cmd", "state out", "keys enter", "until shown 6000", "state opened"];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("both")["photo"], json!("C.tif"), "the photo ⌘ took in is the one to open: {}", root.said());
    let out = root.state("out");
    assert_eq!((out["selected"].clone(), out["photo"].clone()), (json!([0]), json!("A.tif")), "taken out, the first picked is");
    let opened = root.state("opened");
    assert_eq!((opened["editing"].clone(), opened["photo"].clone(), opened["together"].clone()), (json!(true), json!("A.tif"), json!(false)));
    // Twin: the photo ⌘ pressed last, though no longer picked, opened beside what is.
    assert_ne!(opened["photo"], json!("C.tif"));
}

#[test]
fn a_press_on_the_ground_lets_the_anchor_go_and_an_arrow_at_the_edge_changes_nothing() {
    let root = Root::new("picks-ground");
    common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif", "E.tif"]);
    let steps = [
        "wait 2000", "tap 1", "click gallery 0.5 0.99", "wait 300", "state ground", "tap 3 shift", "state alone", "tap 4", "keys cmd-a", "keys right",
        "state right", "keys shift-down", "state down", "tap 0", "keys cmd-a", "keys up", "state up",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("ground")["selected"], json!([]), "{}", root.said());
    assert_eq!(root.state("alone")["selected"], json!([3]), "⇧ after a press on the ground picks the photo alone");
    // Twin: a run from the photo pressed before the ground.
    assert_ne!(root.state("alone")["selected"], json!([1, 2, 3]));
    let all = json!([0, 1, 2, 3, 4]);
    assert_eq!(root.state("right")["selected"], all, "→ from the last photo reaches none and keeps every photo selected");
    assert_eq!(root.state("down")["selected"], all, "⇧↓ on the last row too");
    assert_eq!(root.state("up")["selected"], all, "↑ on the first row too");
    // Twin: a step that reached no other tile would have narrowed the selection to the one at the edge.
    assert_ne!(root.state("right")["selected"], json!([4]));
}

#[test]
fn the_oni_trash_opens_no_photo_keeps_its_column_and_counts_what_it_holds() {
    let root = Root::new("trash-picks");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "keys cmd-backspace", "wait 800", "trash-view", "wait 400", "state trash", "tap 0", "wait 300", "state picked",
        "click tile-0 0.5 0.5 2", "wait 600", "state opened", "click gallery 0.5 0.99", "wait 300", "state ground", "trash-view", "wait 400",
        "tap 1", "wait 300", "state folder", "click gallery 0.5 0.99", "wait 300", "state folder-ground", "click tile-1 0.5 0.5 2", "wait 800",
        "state folder-opened",
    ];
    common::run(&root, &steps, &[]);

    let trash = root.state("trash");
    assert_eq!(trash["status"], "1 photo in the ONI Trash", "{}", root.said());
    let picked = root.state("picked");
    assert_eq!(picked["status"], "1 selected", "a photo picked in the ONI Trash is counted, not named");
    assert!(!probed(&picked, "medal-1"), "no medal is given in the ONI Trash");
    assert!(probed(&root.state("folder"), "medal-1"), "twin: a photo picked in its folder takes one");
    assert_eq!(root.state("opened")["editing"], false, "a double click opens no photo of the ONI Trash");
    assert_eq!(root.state("folder-opened")["editing"], true, "twin: in its folder it does");
    assert_eq!(root.state("ground")["side"], "Trash", "a press on its ground keeps the ONI Trash's column");
    assert_eq!(root.state("folder-ground")["side"], "Kit", "twin: in a folder the Kit takes the roll's");
}

#[test]
fn the_status_line_seals_the_rgb_lead_it_names_alone() {
    let root = Root::new("status-seal");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let mut s = common::sidecar(&frames[0]);
    s.rgb_passes = Some(oni_settings::frame::RgbPasses { red: "R.tif".into(), green: "G.tif".into(), blue: "B.tif".into(), registration: None });
    oni_settings::sidecar::write(&s, &frames[0], oni_settings::sidecar::WriteOptions::default()).unwrap();
    let steps = ["wait 2500", "select 0", "wait 300", "state lead", "select 1", "wait 300", "state other", "select 0 1", "wait 300", "state both"];
    common::run(&root, &steps, &[]);
    assert!(probed(&root.state("lead"), "status-seal"), "the lead picked alone shows its seal on the line: {}", root.said());
    // Twins: a frame leading none, and two picked, show none.
    assert!(!probed(&root.state("other"), "status-seal"));
    assert!(!probed(&root.state("both"), "status-seal"));
}

#[test]
fn the_grid_s_knob_lights_at_its_edge_and_a_press_on_its_track_pages_the_grid() {
    let root = Root::new("grid-knob");
    let names: Vec<String> = (0..40).map(|i| format!("F{i:02}.tif")).collect();
    common::roll(&root, &names.iter().map(String::as_str).collect::<Vec<_>>());
    let steps = [
        "wait 2500", "hover card 0.5 0.5", "wait 1200", "state rest", "hover gallery 0.995 0.5", "wait 400", "state near", "click gallery 0.995 0.97",
        "wait 400", "state paged",
    ];
    common::run(&root, &steps, &[]);
    let knob = |n: &str| root.state(n)["scrollers"]["gallery-grid"].clone();
    assert!(knob("rest")["overflows"] == true && knob("rest")["lit"] == false, "forty photos run past the grid, the knob unseen: {}\n{}", knob("rest"), root.said());
    assert_eq!(knob("near")["lit"], true, "at the grid's edge it shows: {}", knob("near"));
    let paged = root.state("paged");
    assert!(number(&knob("paged")["offset"]) > 100.0, "a press below the knob pages the grid down: {}", knob("paged"));
    assert_eq!(number(&paged["grid_scroll"]), number(&knob("paged")["offset"]), "the knob moves the grid's own scroll");
    // Twin: before the press the grid stood at its top.
    assert_eq!(number(&root.state("rest")["grid_scroll"]), 0.0);
}

#[test]
fn leaving_the_editor_flies_the_photo_back_into_its_tile() {
    let root = Root::new("homing");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    // The flight is read as it leaves, so a busy machine's slow frames cannot land it first.
    let steps = ["wait 3000", "select 1", "edit", "until shown 30000", "wait 600", "state editing", "back", "state flying", "wait 1500", "state landed"];
    common::run(&root, &steps, &[]);
    let flying = root.state("flying");
    assert_eq!((&flying["homing"], &flying["homing_picture"]), (&serde_json::json!(1), &serde_json::json!("render")), "the photo left flies into its own tile: {}", root.said());
    assert!(root.state("landed")["homing"].is_null(), "and lands, its tile drawn again");
    // Twin: nothing flies while the editor stands.
    assert!(root.state("editing")["homing"].is_null());

    // Left before its render lands, the photo flies home on the preview the canvas shows.
    let early = Root::new("homing-preview");
    common::roll(&early, &["A.tif", "B.tif", "C.tif"]);
    common::run(&early, &["wait 3000", "click tile-1 0.5 0.5", "wait 800", "edit", "back", "state flying"], &[]);
    assert_eq!(early.state("flying")["homing_picture"], "preview", "{}", early.said());
}

/// A render landed while the photo flew from its tile is painted once the flight lands, though nothing lands after it.
#[test]
fn a_render_landed_under_the_flight_from_its_tile_is_painted_once_it_lands() {
    let root = Root::new("flight-paint");
    common::roll(&root, &["A.tif"]);
    let records = root.state_file("records").with_extension("jsonl");
    // Opened again, its negative kept on the GPU, the photo's render lands within the flight: 150 ms of cross-fade from
    // its tile, then 420 ms of travel.
    let steps = ["wait 2000", "edit", "until shown 30000", "wait 800", "back", "wait 1500", "edit", "wait 1500"];
    common::run(&root, &steps, &[("ONI_STUDIO_RECORDS", &records.to_string_lossy())]);
    let lines: Vec<Value> = std::fs::read_to_string(&records).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let t = |r: &Value| r["t"].as_u64().unwrap_or_default();
    let opened = lines.iter().find(|r| r["kind"] == "step" && r["seq"] == 6).map(t).expect("opened again");
    let lands = opened + 570_000_000;
    let last = lines.iter().rfind(|r| r["kind"] == "landed" && t(r) > opened).expect("a render landed");
    assert!(t(last) < lands, "the last render landed under the flight, {} ms in", (t(last) - opened) / 1_000_000);
    let frames: Vec<u64> = lines.iter().filter(|r| r["kind"] == "frame" && r["seq"] == last["seq"]).map(t).collect();
    // Twin: the flight hides the canvas's own picture, so none of its frames is painted before the flight lands.
    assert!(frames.iter().all(|&f| f > lands), "{frames:?}");
    assert!(!frames.is_empty(), "the render is painted once the flight lands: {}", root.said());
}

#[test]
fn a_stock_picked_in_info_names_its_dyes_on_the_frames_and_a_digital_roll_names_no_stock() {
    let root = Root::new("info-stock");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let before = common::sidecar(&frames[1]).dye_set;
    common::run(&root, &["wait 2000", "select 0", "wait 400", "state info", "info stock kodak-portra", "wait 1000", "state stocked"], &[]);
    assert!(probed(&root.state("info"), "info.stock"), "a negative roll's Info names its stock: {}", root.said());
    let portra = oni_settings::DyeSet::of("kodak-portra-400");
    assert!(frames.iter().all(|f| common::sidecar(f).dye_set == portra), "every frame takes the stock's dyes, as Prepare writes them");
    assert_ne!(before, portra, "twin: the frames held other dyes before");

    let digital = Root::new("info-digital");
    for n in ["P0.tif", "P1.tif"] {
        oni_fixtures::tiff::plain_tiff(&digital.scans().join(n), 96, 64, 0.4);
    }
    common::run(&digital, &["wait 2500", "prepare digital", "wait 300", "prepare digital", "until prepared 20000", "wait 1000"], &[]);
    // The roll read as digital, at the next launch.
    common::run(&digital, &["wait 2500", "select 0", "wait 600", "state digital"], &[]);
    let shown = digital.state("digital");
    assert!(!probed(&shown, "info.stock"), "a digital roll names no film stock: {}", digital.said());
    assert!(probed(&shown, "info.date"), "twin: its Info shows the rest: side {}, editing {}", shown["side"], shown["editing"]);
}

#[test]
fn a_tile_s_menu_opened_outside_the_selection_stands_the_keys_on_it() {
    let root = Root::new("picks-menu-cursor");
    common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif"]);
    common::run(&root, &["wait 2000", "tap 1", "state tapped", "context tile 3", "wait 300", "state menu", "keys escape", "keys left", "state walked"], &[]);
    assert_eq!(root.state("tapped")["cursor"], json!(1), "a press stands the keys on its tile\n{}", root.said());
    let menu = root.state("menu");
    assert_eq!((menu["selected"].clone(), menu["cursor"].clone()), (json!([3]), json!(3)), "the tile pressed alone selected, ringed: {}", root.said());
    // Twin: the keys left on the tile the selection let go would ring none.
    assert_ne!(menu["cursor"], Value::Null);
    assert_eq!(root.state("walked")["selected"], json!([2]), "← walks on from it");
}
