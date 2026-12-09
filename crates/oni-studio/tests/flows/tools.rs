//! The editor's tools on a photo: a frame's corner dragged into a crop, a dust stroke kept on the scan, a version
//! kept, Compare split, a speck found and removed by Auto De-dust, and Escape stepping back one layer at a time (a
//! tab's own mode, as Crop's frame, staying while its tab shows).

use crate::common::{self, Root};

#[test]
fn a_crop_a_dust_stroke_and_a_version_are_kept() {
    let root = Root::new("tools");
    let frames = common::roll(&root, &["A.tif"]);
    let before = common::sidecar(&frames[0]);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "arm crop.frame",
        "wait 400",
        "state cropping",
        "frame 1 60 40",
        "wait 600",
        "arm crop.frame",
        "wait 400",
        "arm dedust.paint",
        "wait 400",
        "stroke 0.3 0.4 0.5 0.45",
        "wait 800",
        "arm dedust.paint",
        "pin",
        "wait 600",
        "compare",
        "wait 400",
        "state compared",
        "back",
        "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("cropping")["armed"], "crop.frame", "Crop armed");
    let loaded = common::loaded(&frames[0]);
    let after = loaded.settings;
    assert_ne!(after.geometry.crop, before.geometry.crop, "the corner dragged crops the frame: {:?}", after.geometry.crop);
    assert!(before.corrections.is_empty(), "twin: no stroke at first");
    assert!(!after.corrections.is_empty(), "the dust stroke kept on the scan");
    assert_eq!(loaded.versions.len(), 1, "one version kept");
    assert!(root.state("compared")["split"].is_number(), "Compare splits the canvas");
}

#[test]
fn auto_dedust_finds_a_speck_and_removes_it_in_one_correction() {
    let root = Root::new("auto-dust");
    let photo = root.scans().join("A.tif");
    oni_fixtures::tiff::pixels_tiff(&photo, 1600, 1200, |x, y| {
        let speck = (800..806).contains(&x) && (600..606).contains(&y);
        let v = 0.45 + 0.35 * x as f32 / 1600.0 + 0.05 * ((x as f32 * 0.13).sin() * (y as f32 * 0.17).cos());
        if speck { [0.0; 3] } else { [v, 0.9 * v, 0.8 * v] }
    });
    let steps = [
        "wait 2000",
        "prepare negative",
        "wait 400",
        "prepare negative",
        "until prepared 30000",
        "edit",
        "until shown 20000",
        "pass",
        "wait 1500",
        "state opened",
        "arm dedust.paint",
        "wait 300",
        "detect",
        "wait 200",
        "until dust 30000",
        "state detected",
        "remove-found",
        "wait 1500",
        "back",
        "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    let opened = root.state("opened");
    assert!(opened["editing"] == true && opened["armed"].is_null(), "the roll prepared and its base skipped: {opened}");
    assert!(root.state("detected")["dust_found"].as_u64().is_some_and(|n| n >= 1), "the speck found: {}", root.state("detected")["dust_found"]);
    assert_eq!(common::sidecar(&photo).corrections.len(), 1, "one correction laid for the speck");
}

#[test]
fn escape_closes_compare_then_disarms_then_goes_back() {
    let root = Root::new("escape");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "keys enter",
        "wait 2500",
        "state opened",
        "compare",
        "arm dedust.paint",
        "wait 300",
        "keys escape",
        "wait 300",
        "state one",
        "keys escape",
        "wait 300",
        "state two",
        "keys escape",
        "wait 600",
        "state three",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("opened")["editing"], true, "Return opens the photo");
    let one = root.state("one");
    assert!(one["split"].is_null() && one["armed"] == "dedust.paint", "the first Escape closes Compare alone: {one}");
    let two = root.state("two");
    assert!(two["armed"].is_null() && two["editing"] == true, "the second disarms De-dust's brush: {two}");
    assert_eq!(root.state("three")["editing"], false, "the third goes back to the gallery");
}
