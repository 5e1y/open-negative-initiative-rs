//! The flat-field's switch keeps the mask chosen: off lays none, on lays the same mask again, in the editor's Flat-Field
//! block and in Prepare's film step alike, and a photo or a roll left off offers its mask again at the next launch.

use crate::common::{self, Root};
use serde_json::Value;

/// A flat grey picture of the empty panel beside the roll, loaded as a mask.
fn panel(root: &Root) -> std::path::PathBuf {
    let flat = root.scans().parent().unwrap().join("Flat.tif");
    oni_fixtures::tiff::pixels_tiff(&flat, 64, 48, |_, _| [0.8; 3]);
    flat
}

#[test]
fn the_editor_s_switch_keeps_the_mask_off_and_lays_it_again_on_even_after_a_relaunch() {
    let root = Root::new("flat-kept-photo");
    let flat = panel(&root);
    let photo = root.scans().join("A.tif");
    oni_fixtures::tiff::linear_tiff(&photo, 64, 48, 0.6);
    common::prepared(&[&photo]);
    let open = ["wait 1500", "edit", "until shown 20000", "tab roll"];
    let mut steps: Vec<String> = open.map(String::from).into();
    steps.extend([format!("photo-flat {}", flat.display()), "wait 2500".into(), "fold Flat-Field".into(), "wait 300".into()]);
    steps.extend(["state loaded", "click photo-flat-on 0.1 0.5", "wait 400", "state off", "back", "wait 600"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    let loaded = root.state("loaded")["flat_field"].clone();
    assert_eq!(loaded["mask"], "Custom", "the picture loaded is the photo's mask\n{}", root.said());
    let id = loaded["custom"].clone();
    assert!(id.is_string(), "a mask named by its id: {loaded}");
    let off = root.state("off")["flat_field"].clone();
    assert_eq!((off["mask"].clone(), off["custom"].clone()), ("None".into(), id.clone()), "off lays no mask and keeps it chosen");
    let kept = common::sidecar(&photo).flat_field;
    assert_eq!(kept.custom.as_ref().map(|c| Value::from(c.as_str())), Some(id.clone()), "the sidecar keeps the mask while off");
    assert!(kept.is_neutral(), "and lays none");

    // The block stays open from the launch before, as a fold is kept; the tab's slide settles before the press.
    let mut again: Vec<&str> = open.into();
    again.extend(["wait 1000", "click photo-flat-on 0.1 0.5", "wait 400", "state on"]);
    common::run(&root, &again, &[]);
    let on = root.state("on")["flat_field"].clone();
    assert_eq!(on, loaded, "on lays the same mask, amount and colour again, reopened\n{}", root.said());
    // Twin: the mask forgotten on the way back, as the switch once did, is not what on lays.
    let forgotten = serde_json::json!({ "mask": "Custom", "amount": 1.0, "temperature": loaded["temperature"], "tint": loaded["tint"] });
    assert_ne!(on, forgotten);
}

/// A photo's settings with the shipped mask laid at a dialled amount, written as its sidecar.
fn shipped(photo: &std::path::Path, prepared: bool) {
    use oni_settings::frame::{FlatField, FlatFieldMask};
    let mut s = if prepared { common::sidecar(photo) } else { oni_settings::PipelineSettings::default() };
    s.flat_field = FlatField { mask: FlatFieldMask::ValoiEasy35V1, amount: 0.5, ..FlatField::default() };
    oni_settings::sidecar::write(&s, photo, oni_settings::sidecar::WriteOptions::default()).unwrap();
}

#[test]
fn the_shipped_mask_switched_off_comes_back_on_in_the_editor_after_a_relaunch_and_in_prepare() {
    let root = Root::new("flat-kept-shipped");
    let photo = root.scans().join("A.tif");
    oni_fixtures::tiff::linear_tiff(&photo, 64, 48, 0.6);
    common::prepared(&[&photo]);
    shipped(&photo, true);
    let open = ["wait 1500", "edit", "until shown 20000", "tab roll"];
    let mut steps: Vec<&str> = open.into();
    steps.extend(["fold Flat-Field", "wait 300", "state laid", "click photo-flat-on 0.1 0.5", "wait 400", "state off", "back", "wait 600"]);
    common::run(&root, &steps, &[]);
    let laid = root.state("laid")["flat_field"].clone();
    assert_eq!((laid["mask"].clone(), laid["amount"].clone()), ("Valoi Easy35 V1".into(), 0.5.into()), "the shipped mask laid\n{}", root.said());
    let kept = common::sidecar(&photo).flat_field;
    assert!(kept.is_neutral() && kept.kept == Some(oni_settings::frame::FlatFieldMask::ValoiEasy35V1), "off keeps it in the sidecar: {kept:?}");
    let mut again: Vec<&str> = open.into();
    again.extend(["wait 1000", "click photo-flat-on 0.1 0.5", "wait 400", "state on"]);
    common::run(&root, &again, &[]);
    assert_eq!(root.state("on")["flat_field"], laid, "on lays the shipped mask again, at its amount\n{}", root.said());
    // Twin: a switch keeping a loaded mask's id alone lays one yet to choose, which this check refuses.
    assert_ne!(root.state("on")["flat_field"]["mask"], "Custom");

    // Prepare's film step on a roll whose first frame holds the shipped mask, the switch off and on.
    let roll = Root::new("flat-kept-shipped-roll");
    let frames: Vec<_> = (0..2).map(|i| roll.scans().join(format!("F{i}.tif"))).collect();
    frames.iter().for_each(|f| oni_fixtures::tiff::linear_tiff(f, 96, 64, 0.8));
    shipped(&frames[0], false);
    let steps = ["wait 2000", "select 0", "flat camera", "wait 300", "state laid", "click flat-on 0.1 0.5", "wait 300", "state off"];
    let steps: Vec<&str> = steps.into_iter().chain(["click flat-on 0.1 0.5", "wait 300", "state on"]).collect();
    common::run(&roll, &steps, &[]);
    let flat = |n: &str| roll.state(n)["prepare_step"]["flat"].clone();
    assert_eq!(flat("laid")["mask"], "Valoi Easy35 V1", "the roll takes its first frame's mask\n{}", roll.said());
    assert_eq!(flat("off")["mask"], "None");
    assert_eq!(flat("on"), flat("laid"), "on lays the shipped mask again");
}

#[test]
fn prepare_s_switch_keeps_the_roll_s_mask_off_and_lays_it_again_on_even_after_a_relaunch() {
    let root = Root::new("flat-kept-roll");
    let frames: Vec<_> = (0..3).map(|i| root.scans().join(format!("F{i}.tif"))).collect();
    frames.iter().enumerate().for_each(|(i, f)| oni_fixtures::tiff::linear_tiff(f, 96, 64, 1.0 - 0.2 * i as f32));
    let steps = ["wait 2000", "select 0", "flat camera", "flat take", "wait 1500", "state taken", "click flat-on 0.1 0.5", "wait 300", "state off"];
    let more = ["click flat-on 0.1 0.5", "wait 300", "state on", "click flat-on 0.1 0.5", "wait 300", "prepare negative", "wait 600", "quit"];
    let steps: Vec<&str> = steps.into_iter().chain(more).collect();
    common::run(&root, &steps, &[]);
    let flat = |n: &str| root.state(n)["prepare_step"]["flat"].clone();
    let taken = flat("taken");
    assert_eq!(taken["mask"], "Custom", "the frame taken is the roll's mask\n{}", root.said());
    assert!(taken["custom"].is_string(), "named by its id: {taken}");
    assert_eq!((flat("off")["mask"].clone(), flat("off")["custom"].clone()), ("None".into(), taken["custom"].clone()), "off keeps it chosen");
    assert_eq!(flat("on"), taken, "on lays the same mask again");
    // Twin: a mask yet to choose, which the switch once laid, is not the one taken.
    assert_ne!(flat("on")["custom"], Value::Null);

    // The roll left off on its window step: its draft keeps the mask, which the switch lays again at the next launch.
    let again = ["wait 2500", "state resumed", "click window-back 0.5 0.5", "wait 300", "state again", "click flat-on 0.1 0.5", "wait 300", "state relaid"];
    common::run(&root, &again, &[]);
    assert_eq!(root.state("resumed")["window_step"], true, "the roll resumes on its window step\n{}", root.said());
    assert_eq!((flat("again")["mask"].clone(), flat("again")["custom"].clone()), ("None".into(), taken["custom"].clone()), "off, as it was left");
    assert_eq!(flat("relaid"), taken, "and on lays its mask again");
}
