//! The editor's tools on a photo: a frame's corner dragged into a crop, a dust stroke kept on the scan, a version
//! kept, Compare split, each found in the sidecar or the state as the hand left it.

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
