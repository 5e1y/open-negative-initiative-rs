//! The keyboard on the controls: Tab walks and rings them, Return presses a sheet's commit, Escape closes the help card
//! before the editor, a field entered selects its text, and a tip goes with its key or a press on it.

use crate::common::{self, Root};
use serde_json::Value;

fn bounds(state: &Value, probe: &str) -> Option<[f64; 4]> {
    let b = state["probes"].get(probe)?.as_array()?;
    Some([0, 1, 2, 3].map(|i| b[i].as_f64().unwrap_or_default()))
}

#[test]
fn tab_rings_a_control_and_escape_gives_the_keyboard_back() {
    let root = Root::new("keys-tab");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "wait 300", "state rest", "stroke tab", "wait 1300", "state first", "stroke tab", "wait 300", "state second"];
    let steps = [&steps[..], &["stroke shift-tab", "wait 300", "state back", "stroke escape", "wait 300", "state escaped"]].concat();
    common::run(&root, &steps, &[]);
    let read = |n: &str| root.state(n)["keyboard"].clone();
    assert_eq!((read("rest")["held"].clone(), read("rest")["home"].clone()), (Value::Null, true.into()), "twin: at rest the window holds it");
    let (first, second) = (read("first"), read("second"));
    assert!(first["held"].is_string() && first["ringed"] == true, "Tab hands a control the keyboard and rings it: {first}");
    assert_eq!(first["held"], "edit", "the bar's first key first");
    assert_eq!(root.state("first")["tip"], "Editor (Return)", "the key Tab rings tells its tip as under the hand");
    assert!(root.state("rest")["tip"].is_null(), "twin: no tip while the window holds the keyboard");
    assert!(second["held"].is_string() && second["held"] != first["held"], "a second Tab moves on: {second}");
    assert_eq!(read("back")["held"], first["held"], "Shift-Tab walks back");
    let escaped = read("escaped");
    assert_eq!((escaped["held"].clone(), escaped["home"].clone()), (Value::Null, true.into()), "Escape gives it back: {escaped}");
    assert_eq!(root.state("escaped")["selected"], root.state("rest")["selected"], "and does nothing else");
}

#[test]
fn return_presses_the_settings_commit_and_tab_stays_inside_the_sheet() {
    let root = Root::new("keys-sheet");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "settings", "wait 600", "state open", "hit enter", "wait 400", "state closed"];
    let walk = ["settings", "wait 600", "stroke tab", "wait 200", "state walked", "stroke tab 60", "wait 200", "state round", "stroke escape", "wait 400"];
    common::run(&root, &[&steps[..], &walk[..], &["state left"]].concat(), &[]);
    let open = root.state("open");
    assert_eq!(open["keyboard"]["held"], "settings-done", "the sheet's commit holds the keyboard: {}", open["keyboard"]);
    assert_eq!(open["keyboard"]["ringed"], false, "unringed, as Tab did not bring it");
    assert_eq!(root.state("closed")["sheets"]["settings"], false, "Return presses it: Settings closes\n{}", root.said());
    let (walked, round) = (root.state("walked"), root.state("round"));
    assert_eq!(walked["sheets"]["settings"], true, "twin: Return unpressed, Settings stands");
    assert!(walked["keyboard"]["ringed"] == true && walked["keyboard"]["held"] != "settings-done", "Tab moves it on: {}", walked["keyboard"]);
    assert!(walked["keyboard"]["in_sheet"] == true, "the sheet's own control: {}", walked["keyboard"]);
    assert!(round["keyboard"]["in_sheet"] == true && round["keyboard"]["held"].is_string(), "sixty Tabs later it is still in the sheet: {}", round["keyboard"]);
    assert_eq!(root.state("left")["sheets"]["settings"], false, "Escape from any of its controls closes the sheet");
}

/// Settings lays every page to keep its tallest height, the unseen ones hidden: Tab walks the page shown alone.
#[test]
fn tab_walks_the_settings_page_shown_and_none_hidden() {
    const LAP: usize = 24;
    let root = Root::new("keys-page");
    common::roll(&root, &["A.tif"]);
    let walk = (0..LAP).flat_map(|i| ["stroke tab".to_string(), "wait 80".to_string(), format!("state t{i}")]);
    let steps: Vec<String> = ["wait 2000", "settings", "wait 600"].map(String::from).into_iter().chain(walk).collect();
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    let held: Vec<String> = (0..LAP).map(|i| root.state(&format!("t{i}"))["keyboard"]["held"].as_str().unwrap_or("").to_string()).collect();
    let hidden = ["keep-zoom", "whole-roll", "gamut", "whole", "white", "settings-whats-new"];
    assert!(!held.iter().any(|h| hidden.contains(&h.as_str())), "no control of an unseen page takes the keyboard: {held:?}");
    // Twin: the General page's own switches are on the walk.
    assert!(held.iter().any(|h| h == "clicks") && held.iter().any(|h| h == "invite"), "General's switches are walked: {held:?}");
}

#[test]
fn escape_closes_the_help_card_before_it_leaves_the_editor() {
    let root = Root::new("keys-help");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "select 0", "edit", "until shown 4000", "tab colour", "wait 800", "hover help-Lighting 0.5 0.5", "wait 1500", "state open", "stroke escape",
        "wait 400", "state shut", "stroke escape", "wait 800", "state left",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("open")["help"], "Lighting", "the card stands open: {}", root.said());
    let shut = root.state("shut");
    assert_eq!((shut["help"].clone(), shut["editing"].clone()), (Value::Null, true.into()), "Escape closes the card alone");
    assert_eq!(root.state("left")["editing"], false, "twin: with no card, Escape leaves the editor");
}

#[test]
fn a_tip_goes_with_its_key_and_with_a_press_on_it() {
    let root = Root::new("keys-tips");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "select 0", "edit", "until shown 4000", "tab colour", "wait 800", "hover key-lighting.exposure-+ 0.5 0.5", "wait 1600", "state told", "tab crop",
        "wait 600", "state moved", "tab colour", "wait 600", "hover key-lighting.exposure-+ 0.5 0.5", "wait 1600", "click key-lighting.exposure-+ 0.5 0.5",
        "wait 600", "state pressed",
    ];
    common::run(&root, &steps, &[]);
    let told = root.state("told");
    assert!(told["tip"].is_string(), "the key's tip shows under the hand: {}", told["tip"]);
    let (tip, key) = (bounds(&told, "tip").expect("the tip laid"), bounds(&told, "key-lighting.exposure-+").expect("the key laid"));
    assert!(tip[1] + tip[3] <= key[1], "a step key's tip stands over its head: tip {tip:?}, key {key:?}");
    assert!(root.state("moved")["tip"].is_null(), "its key gone with its pane, the tip goes, the hand still: {}", root.state("moved")["tip"]);
    assert!(root.state("pressed")["tip"].is_null(), "a press hushes it: {}", root.state("pressed")["tip"]);
}

#[test]
fn a_tip_of_a_key_that_does_not_rise_lies_under_it() {
    let root = Root::new("keys-tip-under");
    common::roll(&root, &["A.tif"]);
    common::run(&root, &["wait 2000", "select 0", "hover settings 0.5 0.5", "wait 1600", "state told"], &[]);
    let told = root.state("told");
    let (tip, key) = (bounds(&told, "tip"), bounds(&told, "settings"));
    let (tip, key) = (tip.unwrap_or_else(|| panic!("a tip under the hand: {}", told["tip"])), key.expect("the key laid"));
    assert!(tip[1] >= key[1] + key[3], "twin: a bar key's tip lies under it: tip {tip:?}, key {key:?}");
}

#[test]
fn a_press_entering_a_field_selects_its_text_so_typing_replaces_it() {
    let root = Root::new("keys-field");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "select 0", "wait 300", "type Nikon F3", "wait 200", "state unentered", "click known-info-body 0.5 0.5", "wait 200", "type Nikon F3",
        "stroke enter", "wait 600", "state empty", "click known-info-body 0.5 0.5", "wait 200", "type Leica M6", "stroke enter", "wait 600", "state full",
    ];
    common::run(&root, &steps, &[("ONI_TLDB", "fake")]);
    let unentered = root.state("unentered")["roll"]["body"].clone();
    assert!(unentered.as_str().unwrap_or_default().is_empty(), "twin: typed with no field holding the keyboard, nothing lands: {unentered}");
    assert_eq!(root.state("empty")["roll"]["body"], "Nikon F3", "a press amid an empty field's placeholder then typing lays the words\n{}", root.said());
    assert_eq!(root.state("full")["roll"]["body"], "Leica M6", "entering a field holding words selects them, so typing replaces them");
}

/// A press anywhere, on a tile that swallows it included, gives the photos the keyboard Tab gave a control, its tip gone.
#[test]
fn a_press_anywhere_gives_the_keyboard_back_and_hushes_its_tip() {
    let root = Root::new("keys-press");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 2000", "select 0", "wait 300", "stroke tab", "wait 1300", "state tabbed", "click tile-1 0.5 0.5", "wait 400", "state pressed"];
    common::run(&root, &steps, &[]);
    let (tabbed, pressed) = (root.state("tabbed"), root.state("pressed"));
    assert_eq!((tabbed["keyboard"]["held"].clone(), tabbed["tip"].clone()), ("edit".into(), "Editor (Return)".into()), "twin: Tab rings EDIT, its tip told");
    let keyboard = &pressed["keyboard"];
    assert_eq!((keyboard["held"].clone(), keyboard["home"].clone()), (Value::Null, true.into()), "the press gives the photos the keyboard: {keyboard}");
    assert!(pressed["tip"].is_null(), "and takes the keyboard's tip away: {}", pressed["tip"]);
    assert_ne!(pressed["selected"], tabbed["selected"], "the press still lands on its tile");
}

/// Shift-Tab from the window reaches the panel's last control, below its fold: the panel scrolls to it.
#[test]
fn tab_scrolls_the_panel_to_the_control_it_reaches() {
    let root = Root::new("keys-reveal");
    common::roll(&root, &["A.tif"]);
    let steps = ["select 0", "edit", "until shown 4000", "tab colour", "wait 800", "state top", "stroke shift-tab", "wait 800", "state foot"];
    common::run(&root, &steps, &[]);
    let (top, foot) = (root.state("top"), root.state("foot"));
    let offset = |s: &Value| s["scrollers"]["blocks-Colour"]["offset"].as_f64().unwrap_or(-1.0);
    assert_eq!(top["scrollers"]["blocks-Colour"]["overflows"], true, "the Colour tab overflows its panel: {}", top["scrollers"]);
    assert_eq!(offset(&top), 0.0, "twin: the panel at its top");
    assert_eq!(foot["keyboard"]["ringed"], true, "Shift-Tab rings the last control: {}", foot["keyboard"]);
    assert!(offset(&foot) > 0.0, "the panel scrolled down to it: {}", foot["scrollers"]["blocks-Colour"]);
}

/// Escape closes the colour-space chooser wherever the keyboard lies, before it would leave the editor.
#[test]
fn escape_closes_the_colour_space_chooser_before_the_editor() {
    let root = Root::new("keys-chooser");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "select 0", "edit", "until shown 4000", "click profile-chip 0.5 0.5", "wait 600", "state open", "stroke tab", "wait 300", "stroke escape",
        "wait 300", "stroke escape", "wait 600", "state shut", "stroke escape", "wait 800", "state left",
    ];
    common::run(&root, &steps, &[]);
    assert!(root.state("open")["probes"]["space-chooser"].is_array(), "the chooser stands open\n{}", root.said());
    let shut = root.state("shut");
    assert!(shut["probes"]["space-chooser"].is_null() && shut["editing"] == true, "Escape closes the chooser alone: {}", shut["keyboard"]);
    assert_eq!(root.state("left")["editing"], false, "twin: with no chooser, Escape leaves the editor");
}

/// A tab bar is one stop on Tab's walk; ← and → there take the tab beside, the photos' own arrows left alone.
#[test]
fn arrows_on_a_tab_bar_take_the_tab_beside() {
    let root = Root::new("keys-tabs");
    oni_fixtures::tiff::graded_tiff(&root.scans().join("A.tif"), 96, 64, 0.9);
    let start = ["wait 2000", "select 0", "wait 600"];
    let states: Vec<String> = (0..30).map(|k| format!("state w{k}")).collect();
    let walk = states.iter().flat_map(|state| ["stroke tab", "wait 40", state.as_str()]);
    common::run(&root, &start.into_iter().chain(walk).collect::<Vec<_>>(), &[]);
    let held = |k: usize| root.state(&format!("w{k}"))["keyboard"]["held"].clone();
    let at = (0..30).find(|&k| held(k) == "film-tabs").unwrap_or_else(|| panic!("the film type's bar is on the walk: {:?}", (0..30).map(held).collect::<Vec<_>>()));

    let root = Root::new("keys-tabs-arrows");
    oni_fixtures::tiff::graded_tiff(&root.scans().join("A.tif"), 96, 64, 0.9);
    let to = format!("stroke tab {}", at + 1);
    let steps = [&start[..], &[to.as_str(), "wait 300", "state on", "stroke right", "wait 600", "state right", "stroke left", "wait 600", "state left"]].concat();
    common::run(&root, &steps, &[]);
    let (on, right, left) = (root.state("on"), root.state("right"), root.state("left"));
    assert_eq!(on["keyboard"]["held"], "film-tabs", "the walk reached the bar again");
    assert_ne!(right["prepare_film"], on["prepare_film"], "→ takes the tab beside: {}", root.said());
    assert_eq!(right["keyboard"]["held"], "film-tabs", "the bar keeps the keyboard");
    assert_eq!(right["selected"], on["selected"], "the photos' arrow is left alone");
    // Twin: ← takes back the tab first taken.
    assert_eq!(left["prepare_film"], on["prepare_film"]);
}

#[test]
fn tab_reaches_the_rating_s_medals_and_space_lays_the_one_it_rings() {
    const LAP: usize = 60;
    let root = Root::new("keys-medals");
    common::roll(&root, &["A.tif", "B.tif"]);
    let walk = (0..LAP).flat_map(|i| ["stroke tab".to_string(), "wait 60".to_string(), format!("state t{i}")]);
    let steps: Vec<String> = ["wait 2000", "select 0", "wait 300"].map(String::from).into_iter().chain(walk).collect();
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    let held: Vec<String> = (0..LAP).map(|i| root.state(&format!("t{i}"))["keyboard"]["held"].as_str().unwrap_or("").to_string()).collect();
    let at = held.iter().position(|h| h == "medal-1").unwrap_or_else(|| panic!("Gold is on the walk: {held:?}"));
    assert_eq!(held.get(at + 1).map(String::as_str), Some("medal-2"), "Silver after it: {held:?}");
    assert!(!held.iter().any(|h| h.starts_with("tile-") && h.contains("medal")), "twin: a tile's medals leave the keyboard to the grid: {held:?}");

    let pressed = Root::new("keys-medal-space");
    common::roll(&pressed, &["A.tif", "B.tif"]);
    let ringed = format!("stroke tab {}", at + 1);
    common::run(&pressed, &["wait 2000", "select 0", "wait 300", &ringed, "wait 300", "state ringed", "hit space", "wait 600", "state laid"], &[]);
    assert_eq!(pressed.state("ringed")["keyboard"]["held"], "medal-1", "{}", pressed.said());
    assert_ne!(pressed.state("ringed")["medals"]["A.tif"], "Gold", "twin: ringed, it lays nothing yet");
    assert_eq!(pressed.state("laid")["medals"]["A.tif"], "Gold", "Space lays the medal it rings\n{}", pressed.said());
}

#[test]
fn tab_reaches_a_slider_s_track_whose_arrows_step_it_a_unit_and_ten_under_shift() {
    const LAP: usize = 80;
    let opened = ["wait 2000", "select 0", "edit", "until shown 4000", "tab colour", "wait 800"];
    let root = Root::new("keys-slider-walk");
    common::roll(&root, &["A.tif", "B.tif"]);
    let walk = (0..LAP).flat_map(|i| ["stroke tab".to_string(), "wait 40".to_string(), format!("state t{i}")]);
    let steps: Vec<String> = opened.map(String::from).into_iter().chain(walk).collect();
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    let held: Vec<String> = (0..LAP).map(|i| root.state(&format!("t{i}"))["keyboard"]["held"].as_str().unwrap_or("").to_string()).collect();
    let at = held.iter().position(|h| h == "track-lighting.exposure").unwrap_or_else(|| panic!("Exposure's track is on the walk: {held:?}"));
    assert!(!held.iter().any(|h| h.starts_with("key-lighting.exposure")), "twin: its − and + are the hand's alone: {held:?}");

    let stepped = Root::new("keys-slider-arrows");
    common::roll(&stepped, &["A.tif", "B.tif"]);
    let ringed = format!("stroke tab {}", at + 1);
    let arrows = [&ringed, "wait 300", "state ringed", "stroke right", "wait 400", "state right", "stroke shift-right", "wait 400", "state shifted"];
    common::run(&stepped, &[&opened[..], &arrows[..]].concat(), &[]);
    let exposure = |n: &str| stepped.state(n)["values"]["lighting.exposure"].as_f64().unwrap_or(f64::NAN);
    assert_eq!(stepped.state("ringed")["keyboard"]["held"], "track-lighting.exposure", "{}", stepped.said());
    assert!((exposure("right") - exposure("ringed") - 0.01).abs() < 1e-4, "→ steps a unit: {} to {}", exposure("ringed"), exposure("right"));
    assert!((exposure("shifted") - exposure("right") - 0.1).abs() < 1e-4, "⇧→ ten: {} to {}", exposure("right"), exposure("shifted"));
    assert_eq!(stepped.state("shifted")["photo"], "A.tif", "twin: the arrows step the slider, never the photo shown");
}
