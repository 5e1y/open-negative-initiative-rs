//! The panel as 2.0.5 laid it: no Reset on a photo at rest, the notes telling what its controls leave out, a tool's
//! head stacked where its words overrun one line, its keys' tips, and a contact sheet's detail out of reach.

use crate::common::{self, Root, number};
use serde_json::Value;

fn probed(state: &Value, name: &str) -> bool {
    state["probes"].get(name).is_some()
}

fn edges(state: &Value, name: &str) -> [f64; 4] {
    let b = &state["probes"][name];
    [0, 1, 2, 3].map(|i| number(&b[i]))
}

fn resets(state: &Value) -> Vec<String> {
    state["resets"].as_array().map(|a| a.iter().filter_map(|r| r.as_str().map(String::from)).collect()).unwrap_or_default()
}

#[test]
fn a_negative_at_rest_shows_no_reset_and_its_notes_tell_what_its_controls_leave_out() {
    let root = Root::new("panel-rest");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "tab colour",
        "wait 2500",
        "state rest",
        "hover key-lighting.exposure-+ 0.5 0.5",
        "wait 1200",
        "state plus",
        "set colour.temperature 0.3",
        "wait 800",
        "state warmed",
        "set colour.cyan -0.5",
        "set colour.magenta -0.5",
        "set colour.yellow -0.5",
        "wait 800",
        "state shared",
        "pick tone.paper kodak-endura-premier",
        "wait 1500",
        "state paper",
        "set tone.compression 2.4",
        "set lighting.exposure 0.5",
        "wait 800",
        "state toned",
    ];
    common::run(&root, &steps, &[]);

    let rest = root.state("rest");
    assert!(!resets(&rest).iter().any(|b| b == "Colour" || b == "Lighting"), "at rest no Reset shows: {:?}\n{}", resets(&rest), root.said());
    assert!(resets(&root.state("warmed")).contains(&"Colour".to_string()), "twin: Temperature moved shows the Colour block's Reset");
    assert!(probed(&rest, "auto-lighting.auto-white") && rest["panel"].as_array().is_some_and(|p| p.contains(&"flat.amount".into())));
    let tip = root.state("plus")["tip"].as_str().unwrap_or_default().to_string();
    assert!(tip.starts_with("Exposure +: higher by 0.03"), "the key says how far it moves: {tip:?}");
    assert!(probed(&root.state("shared"), "told:colour.tint"), "C, M and Y moved together are told under Tint");
    assert!(!probed(&rest, "told:colour.tint"), "twin: no shared move, nothing told");
    assert!(probed(&root.state("paper"), "enlarger-filtration"), "a data sheet's paper tells its filtration\n{}", root.said());
    assert!(!probed(&rest, "enlarger-filtration"), "twin: ONI Default prints through none");
    let toned = resets(&root.state("toned"));
    assert!(!toned.contains(&"Tone".to_string()), "Tone holds no Reset, its paper and sliders moved: {toned:?}");
    assert!(toned.contains(&"Lighting".to_string()), "twin: Lighting moved alongside shows its own: {toned:?}");
}

#[test]
fn a_digital_photo_shows_no_flat_field_nor_lighting_s_auto_key() {
    let root = Root::new("panel-digital");
    oni_fixtures::tiff::plain_tiff(&root.scans().join("A.tif"), 96, 64, 0.6);
    common::run(&root, &["wait 2000", "prepare digital", "wait 1500", "edit", "until shown 4000", "tab colour", "wait 1000", "state digital"], &[]);

    let digital = root.state("digital");
    assert_eq!(digital["editing"], true, "{}", root.said());
    assert!(!probed(&digital, "auto-lighting.auto-white"), "a digital photo's white is its sensor's: no Auto key");
    let panel = digital["panel"].as_array().cloned().unwrap_or_default();
    assert!(!panel.contains(&"flat.amount".into()) && !panel.contains(&"flat.temperature".into()), "no copy stand to even: {panel:?}");
    assert!(panel.contains(&"film.grain".into()), "twin: its own film shows");
}

#[test]
fn a_tool_s_keys_say_what_they_do_and_its_head_stacks_where_its_words_overrun_a_line() {
    let root = Root::new("panel-head");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "edit", "until shown 4000", "tab crop", "wait 800", "state crop", "hover crop-done 0.5 0.5", "wait 1200", "state done",
        "hover crop-cancel 0.5 0.5", "wait 1200", "state cancel", "hover history 0.5 0.5", "wait 1200", "state history",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("done")["tip"], "Leave Crop", "{}", root.said());
    assert_eq!(root.state("cancel")["tip"], "Puts back the crop this photo had when Crop opened, and leaves.");
    assert_eq!(root.state("history")["tip"], "Show the History");
    let crop = root.state("crop");
    let (head, done) = (edges(&crop, "mode-head"), edges(&crop, "crop-done"));
    assert!((done[1] - head[1]).abs() < 1.0, "Crop's name and keys share one line: {head:?} {done:?}");

    let root = Root::new("panel-head-fr");
    common::roll(&root, &["A.tif"]);
    common::run(&root, &["wait 2000", "edit", "until shown 4000", "tab de-dust", "wait 800", "state dedust"], &[("ONI_LANGUAGE", "fr")]);
    let dedust = root.state("dedust");
    let (head, cancel, done) = (edges(&dedust, "mode-head"), edges(&dedust, "dedust-cancel"), edges(&dedust, "dedust-done"));
    assert!(done[1] > head[1] + 10.0, "twin: Dépoussiérage lies over its keys: {head:?} {done:?}\n{}", root.said());
    assert!((cancel[1] - done[1]).abs() < 1.0 && (cancel[2] - done[2]).abs() <= 1.0, "the two keys share their line: {cancel:?} {done:?}");
    assert!(cancel[2] + done[2] > head[2] - 10.0, "and fill it: {cancel:?} {done:?} in {head:?}");
}

#[test]
fn a_balance_press_says_how_many_photos_it_reaches() {
    let root = Root::new("panel-reach");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0 1", "edit", "until shown 4000", "tab colour", "wait 1000", "state two", "back", "wait 800"];
    common::run(&root, &[&steps[..], &["select 0", "edit", "until shown 4000", "tab colour", "wait 1000", "state one"]].concat(), &[]);
    assert!(probed(&root.state("two"), "balance-reach"), "two photos selected, the keys say they act on both\n{}", root.said());
    assert!(!probed(&root.state("one"), "balance-reach"), "twin: one photo, nothing said");
}

#[test]
fn a_contact_sheet_s_detail_stays_out_of_reach_its_values_kept() {
    let root = Root::new("panel-sheet");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let mut sheet = common::sidecar(&frames[0]);
    let tile = oni_settings::cg::Size { width: 32.0, height: 32.0 };
    sheet.sheet = Some(oni_settings::frame::ContactSheetGrid { columns: 3, rows: 1, frames: 3, tile, margin: 0.0, windows: None });
    oni_settings::sidecar::write(&sheet, &frames[0], oni_settings::sidecar::WriteOptions::default()).unwrap();
    let steps = [
        "wait 2000", "edit", "until shown 4000", "tab details", "wait 800", "state sheet", "click key-sharpen.amount-+ 0.5 0.5", "wait 600",
        "state pressed", "walk 1", "until shown 4000", "wait 800", "state other", "click key-sharpen.amount-+ 0.5 0.5", "wait 600", "state free",
    ];
    common::run(&root, &steps, &[]);
    let amount = |n: &str| number(&root.state(n)["values"]["sharpen.amount"]);
    assert_eq!(root.state("sheet")["photo"], "A.tif", "{}", root.said());
    assert_eq!(amount("pressed"), amount("sheet"), "on a contact sheet + reaches nothing");
    assert!(amount("free") > amount("other"), "twin: on a photo + sharpens: {} → {}", amount("other"), amount("free"));
}
