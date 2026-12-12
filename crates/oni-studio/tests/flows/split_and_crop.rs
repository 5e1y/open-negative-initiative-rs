//! Compare's split names the two states compared and answers the hand; Crop's Vertical is a switch, the size it keeps
//! reads on the glass, which never moves as its Reset comes and goes, and a Reset hidden at rest is out of reach.

use crate::common::{self, Root, number};

#[test]
fn two_versions_compared_name_the_split_and_the_hand_thickens_its_line() {
    let root = Root::new("split-names");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 20000",
        "compare",
        "wait 600",
        "state plain",
        "hover split 0.5 0.5",
        "wait 600",
        "state hovered",
        "compare",
        "wait 400",
        "pin",
        "wait 600",
        "set lighting.exposure 0.5",
        "wait 600",
        "pin",
        "wait 600",
        "version 0 add",
        "wait 800",
        "state versus",
        "set lighting.exposure 1",
        "wait 600",
        "state edited",
        "back",
        "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    let names = |n: &str| root.state(n)["split_names"].clone();
    assert_eq!(names("plain"), serde_json::json!(["Before", "After"]), "Compare alone names its sides Before and After");
    assert_eq!(names("versus"), serde_json::json!(["Version 2", "Version 1"]), "two versions compared are named, the earlier key on the after");
    assert_eq!(names("edited"), serde_json::json!(["Version 2", "After"]), "an edit since makes the after the After again");
    let line = |n: &str| number(&root.state(n)["probes"]["split-line"][2]);
    assert_eq!(line("plain"), 1.0, "the split's line at rest");
    assert_eq!(line("hovered"), 2.0, "twin: the line doubles under the hand");
}

#[test]
fn vertical_is_a_switch_and_the_kept_size_glass_never_moves() {
    let root = Root::new("crop-glass");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 20000",
        "tab crop",
        "wait 800",
        "state rest",
        "choose 4:3",
        "wait 800",
        "state ratio",
        "click crop-vertical 0.1 0.5",
        "wait 800",
        "state upright",
        "back",
        "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    let probe = |n: &str, id: &str| -> Vec<f64> {
        root.state(n)["probes"][id].as_array().map(|a| a.iter().map(number).collect()).unwrap_or_default()
    };
    assert!(probe("rest", "crop-vertical").is_empty(), "Free stands either way, so Vertical's switch is not laid");
    assert_eq!(probe("ratio", "crop-vertical")[3], 26.0, "Vertical is a switch a slider's row tall");
    assert_eq!(probe("ratio", "copy-crop")[3], 32.0, "twin: a flat key stands taller");
    let width = probe("ratio", "crop-vertical")[2];
    assert!(width < 170.0, "its row hugs the switch and its words, so a press across the panel beside them flips nothing: {width}");
    assert!(width > 44.0, "twin: its words count in it, past the switch's own 44 pt: {width}");
    let portrait = |n: &str| root.state(n)["geometry"]["portrait"].as_bool();
    assert_eq!((portrait("ratio"), portrait("upright")), (Some(false), Some(true)), "the switch stands the ratio upright");
    assert_ne!(root.state("rest")["geometry"]["ratio"], root.state("ratio")["geometry"]["ratio"], "twin: the ratio laid modifies the crop");
    let (rest, ratio) = (probe("rest", "crop-kept"), probe("ratio", "crop-kept"));
    assert_eq!((rest[0], rest[1]), (ratio[0], ratio[1]), "the glass stays where it was as the crop's Reset shows");
    assert_eq!(probe("rest", "copy-crop")[1], probe("ratio", "copy-crop")[1], "and the keys under it stay");
    let reset = probe("rest", "crop-reset");
    assert!(reset[0] + reset[2] <= rest[0], "the Reset is laid left of the glass at rest too: {reset:?} {rest:?}");
}

#[test]
fn the_kept_size_is_the_scan_cut_by_the_framing_turned_once() {
    let root = Root::new("crop-kept-turned");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "edit", "until shown 20000", "tab crop", "wait 800", "state rest", "choose Rotate", "wait 800", "state turned"];
    common::run(&root, &[&steps[..], &["choose 4:3", "wait 800", "state cut", "back", "wait 1500"]].concat(), &[]);

    let kept = |n: &str| root.state(n)["kept"].as_array().map(|a| a.iter().map(number).collect::<Vec<_>>()).unwrap_or_default();
    assert_eq!(kept("rest"), [96.0, 64.0], "at rest it keeps the whole scan");
    assert_eq!(kept("turned"), [64.0, 96.0], "a quarter turn stands it upright");
    assert_eq!(kept("cut"), [64.0, 48.0], "4:3 cuts the upright photo across its width");
    // Twin: the picture shown, already turned, handed as the scan is turned a second time.
    let g: oni_settings::frame::Geometry = serde_json::from_value(root.state("cut")["geometry"].clone()).unwrap();
    assert_ne!(g.kept_pixels((64.0, 96.0)), (64.0, 48.0), "the turned picture's size reads another size");
}

#[test]
fn the_crop_reset_at_rest_is_off_the_tab_walk() {
    const LAP: usize = 40;
    let root = Root::new("crop-reset-walk");
    common::roll(&root, &["A.tif"]);
    let walk = |tag: &str| (0..LAP).flat_map(|i| ["stroke tab".to_string(), "wait 60".to_string(), format!("state {tag}{i}")]).collect::<Vec<_>>();
    let open = ["wait 2000", "edit", "until shown 20000", "tab crop", "wait 800"].map(String::from);
    let (cut, close) = (["choose 4:3", "wait 800"].map(String::from), ["back", "wait 1500"].map(String::from));
    let steps = [&open[..], &walk("rest"), &cut, &walk("cut"), &close].concat();
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let held = |tag: &str| (0..LAP).map(|i| root.state(&format!("{tag}{i}"))["keyboard"]["held"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
    let (rest, cut) = (held("rest"), held("cut"));
    assert!(rest[1..].contains(&rest[0]), "the walk went round every control of the editor: {rest:?}");
    assert!(!rest.iter().any(|h| h == "crop-reset"), "at rest the hidden Reset never takes the keyboard: {rest:?}");
    assert!(cut.iter().any(|h| h == "crop-reset"), "twin: once the crop is cut its Reset is on the walk: {cut:?}");
}
