//! The editor's own controls under the hand and the keys: a pane's own sliders step, scroll and take a typed value as a
//! parameter's do, a row of tabs is one stop of Tab's walk whose arrows take the tab beside, De-dust's keys tell what they
//! do, and the ratio chosen on one photo is handed to the next one Crop opens on.

use crate::common::{self, Root};

/// The figure an own slider's readout shows in the state `name` wrote.
fn own(root: &Root, name: &str, id: &str) -> f64 {
    let readout = root.state(name)["own"][id].as_str().unwrap_or_default().to_string();
    readout.trim_end_matches(|c: char| !c.is_ascii_digit()).trim_start_matches(|c: char| !(c.is_ascii_digit() || c == '-' || c == '+')).parse().unwrap_or(f64::NAN)
}

/// The control Tab rings at each of `lap` strokes from the pane `opened` lays.
fn walked(name: &str, opened: &[&str], lap: usize) -> Vec<String> {
    let root = Root::new(name);
    common::roll(&root, &["A.tif", "B.tif"]);
    let walk = (0..lap).flat_map(|i| ["stroke tab".to_string(), "wait 40".to_string(), format!("state t{i}")]);
    let steps: Vec<String> = opened.iter().map(|s| s.to_string()).chain(walk).collect();
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    (0..lap).map(|i| root.state(&format!("t{i}"))["keyboard"]["held"].as_str().unwrap_or("").to_string()).collect()
}

#[test]
fn de_dust_s_own_sliders_step_by_their_keys_take_a_typed_value_and_tell_their_step() {
    let root = Root::new("hands-own-sliders");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 4000", "tab de-dust", "wait 800", "state opened", "click key-dedust.sensitivity-+ 0.5 0.5",
        "wait 300", "state pressed", "click key-dedust.brush-− 0.5 0.5", "wait 300", "state shrunk", "value dedust.sensitivity 40", "wait 300",
        "state typed", "scroll-on dedust.brush 40 points", "wait 600", "state scrolled", "hover key-dedust.brush-+ 0.5 0.5", "wait 1600", "state told",
        "hover dedust-detect 0.5 0.5", "wait 1600", "state detect",
    ];
    common::run(&root, &steps, &[]);
    let (sense, brush) = (|n: &str| own(&root, n, "dedust.sensitivity"), |n: &str| own(&root, n, "dedust.brush"));
    assert_eq!(sense("pressed") - sense("opened"), 3.0, "+ moves three percent\n{}", root.said());
    assert_eq!(brush("opened") - brush("shrunk"), 3.0, "− three pixels, never the bracket's four");
    assert_eq!(sense("typed"), 40.0, "a value typed lands as typed");
    assert!(brush("scrolled") != brush("shrunk") && brush("scrolled").is_finite(), "a scroll along the rail moves it: {}", brush("scrolled"));
    assert_eq!(root.state("told")["tip"], "Brush size +: higher by 3 px", "its key tells its step");
    assert!(root.state("opened")["tip"].is_null(), "twin: no tip before the hand comes");
    let detect = root.state("detect")["tip"].as_str().unwrap_or_default().to_string();
    assert!(detect.starts_with("Reads this photo for dust"), "DETECT tells what it reads: {detect}");
}

#[test]
fn a_double_click_on_an_own_slider_s_rail_lays_its_rest() {
    let root = Root::new("hands-own-rest");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 4000", "tab de-dust", "wait 800", "click track:dedust.sensitivity 0.8 0.5", "wait 300",
        "state pressed", "click track:dedust.sensitivity 0.8 0.5 2", "wait 300", "state rested", "click track:dedust.brush 0.8 0.5", "wait 300",
        "state grown", "click track:dedust.brush 0.8 0.5 2", "wait 300", "state brush",
    ];
    common::run(&root, &steps, &[]);
    let (sense, brush) = (|n: &str| own(&root, n, "dedust.sensitivity"), |n: &str| own(&root, n, "dedust.brush"));
    assert_eq!(sense("rested"), 0.0, "a double click lays no Sensitivity\n{}", root.said());
    assert_eq!(brush("brush"), 12.0, "and the brush's first 12 px");
    // Twins: a single click lands the knob under the pointer, far from either rest.
    assert!(sense("pressed") > 50.0 && brush("grown") > 50.0, "{} {}", sense("pressed"), brush("grown"));
}

#[test]
fn tab_reaches_an_own_slider_whose_arrows_step_it_a_unit_and_ten_under_shift() {
    let opened = ["wait 2000", "select 0", "edit", "until shown 4000", "tab de-dust", "wait 800"];
    let held = walked("hands-own-walk", &opened, 40);
    let at = held.iter().position(|h| h == "track-dedust.sensitivity").unwrap_or_else(|| panic!("Sensitivity's track is on the walk: {held:?}"));
    assert!(held.iter().any(|h| h == "track-dedust.brush"), "and the brush's: {held:?}");

    let root = Root::new("hands-own-arrows");
    common::roll(&root, &["A.tif", "B.tif"]);
    let ringed = format!("stroke tab {}", at + 1);
    let arrows = [&ringed, "wait 300", "state ringed", "stroke right", "wait 300", "state right", "stroke shift-right", "wait 300", "state shifted"];
    common::run(&root, &[&opened[..], &arrows[..]].concat(), &[]);
    let sense = |n: &str| own(&root, n, "dedust.sensitivity");
    assert_eq!(root.state("ringed")["keyboard"]["held"], "track-dedust.sensitivity", "{}", root.said());
    assert_eq!(sense("right") - sense("ringed"), 1.0, "→ a percent");
    assert_eq!(sense("shifted") - sense("right"), 10.0, "⇧→ ten");
    assert_eq!(root.state("shifted")["photo"], "A.tif", "twin: the arrows step the slider, never the photo shown");
}

#[test]
fn the_panel_s_tabs_are_one_stop_whose_arrows_take_the_tab_beside() {
    let opened = ["wait 2000", "select 0", "edit", "until shown 4000", "tab colour", "wait 800"];
    let held = walked("hands-tabs-walk", &opened, 40);
    let at = held.iter().position(|h| h == "panel-tabs").unwrap_or_else(|| panic!("the tabs are on the walk: {held:?}"));
    assert!(!held.iter().any(|h| h.starts_with("tab-")), "one stop, never a tab each: {held:?}");

    let root = Root::new("hands-tabs-arrows");
    common::roll(&root, &["A.tif", "B.tif"]);
    let ringed = format!("stroke tab {}", at + 1);
    let arrows = [&ringed, "wait 300", "stroke right", "wait 400", "state right", "stroke left", "stroke left", "wait 400", "state roll", "stroke left", "wait 400", "state end"];
    common::run(&root, &[&opened[..], &arrows[..]].concat(), &[]);
    let tab = |n: &str| root.state(n)["tab"].clone();
    assert_eq!(tab("right"), "Details", "→ takes the tab after Colour\n{}", root.said());
    assert_eq!(tab("roll"), "Roll", "← twice, the first");
    assert_eq!(tab("end"), "Roll", "none past the end");
    assert_eq!(root.state("end")["photo"], "A.tif", "twin: the arrows never walk the photos");
}

#[test]
fn a_ratio_chosen_is_handed_to_the_next_photo_crop_opens_on_and_cancel_takes_it_back() {
    let root = Root::new("hands-ratio-kept");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 4000", "tab crop", "wait 600", "choose 4:3", "wait 600", "state chosen", "click crop-done 0.5 0.5",
        "wait 600", "walk 1", "until shown 4000", "wait 1500", "state before", "tab crop", "wait 800", "state handed", "click crop-cancel 0.5 0.5",
        "wait 800", "state cancelled",
    ];
    common::run(&root, &steps, &[]);
    let ratio = |n: &str| root.state(n)["geometry"]["ratio"].clone();
    assert!(!ratio("chosen").is_null(), "A takes 4:3\n{}", root.said());
    assert_eq!(root.state("handed")["photo"], "B.tif");
    assert_eq!(ratio("handed"), ratio("chosen"), "B takes the ratio chosen on A as Crop opens");
    assert_ne!(ratio("before"), ratio("chosen"), "twin: B stood on its own framing before");
    assert_eq!(ratio("cancelled"), ratio("before"), "Cancel puts B's framing back");
}
