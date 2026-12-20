//! The tools that read or write one photo's own pixels or keeps, greyed over photos open together and saying why:
//! Crop, the Details loupe, the versions, the film base's pick and Skip; open alone, each works again.

use crate::common::{self, Root};

/// A roll of negatives prepared and waiting on its bare film.
fn awaiting(root: &Root, names: &[&str]) -> Vec<std::path::PathBuf> {
    use oni_settings::{ConversionMode, Id, PipelineSettings, frame::RollReference, sidecar};
    let frames = common::roll(root, names);
    let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
    let reference = RollReference { id: Id::new(), stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: true, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: None };
    s.roll_reference = Some(reference);
    for f in &frames {
        sidecar::write(&s, f, sidecar::WriteOptions::default()).unwrap();
    }
    frames
}

#[test]
fn crop_the_loupe_and_the_versions_grey_over_photos_together_and_say_why() {
    let root = Root::new("per-photo-tools");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    let together = [
        "wait 2000", "select 0 1", "edit", "wait 3000", "state together", "hover crop 0.5 0.5", "wait 1600", "state crop", "tab details", "wait 600",
        "hover loupe-ratio 0.5 0.5", "wait 1600", "state loupe", "click loupe-ratio 0.5 0.5", "wait 300", "state pressed", "pin", "wait 600",
    ];
    let alone = ["back", "wait 1500", "select 1", "edit", "until shown 4000", "tab details", "wait 600", "click loupe-ratio 0.5 0.5", "wait 300"];
    let alone = [&alone[..], &["state alone", "pin", "wait 600", "back", "wait 1200"]].concat();
    common::run(&root, &[&together[..], &alone].concat(), &[]);

    assert_eq!(root.state("together")["together"], true, "A and B open together\n{}", root.said());
    assert_eq!(root.state("crop")["tip"], "Select one photo to crop it", "Crop says why it is greyed");
    let (loupe, pressed, lone) = (root.state("loupe"), root.state("pressed"), root.state("alone"));
    assert_eq!(loupe["tip"], "Select one photo to see it at full resolution", "the loupe says why it is greyed");
    assert!(pressed["loupe"]["shown"].is_null(), "it shows no photo's pixels: {}", pressed["loupe"]);
    assert_eq!(pressed["loupe"]["ratio"], root.state("together")["loupe"]["ratio"], "its badge pressed changes nothing");
    // Twin: one photo open, the badge switches the ratio.
    assert_ne!(lone["loupe"]["ratio"], pressed["loupe"]["ratio"], "alone, the badge switches the ratio: {}", lone["loupe"]);
    assert!(common::loaded(&frames[0]).versions.is_empty(), "the pin keeps no version on photos together");
    assert_eq!(common::loaded(&frames[1]).versions.len(), 1, "twin: alone, the pin keeps one");
}

#[test]
fn the_film_base_waits_unarmed_over_photos_together_and_arms_on_one_photo() {
    let root = Root::new("per-photo-base");
    let frames = awaiting(&root, &["A.tif", "B.tif"]);
    let together = [
        "wait 2000", "select 0 1", "edit", "wait 3000", "state together", "click mode-film_base.pick 0.5 0.5", "wait 300", "state pressed",
        "click pass-film_base.pick 0.5 0.5", "wait 800", "hover mode-film_base.pick 0.5 0.5", "wait 1600", "state told",
    ];
    let alone = ["back", "wait 1500", "select 1", "edit", "until shown 4000", "wait 500", "state alone", "back", "wait 1200"];
    common::run(&root, &[&together[..], &alone[..]].concat(), &[]);

    let together = root.state("together");
    assert_eq!(together["together"], true, "A and B open together\n{}", root.said());
    assert!(together["armed"].is_null(), "the pick waits unarmed over photos together: {}", together["armed"]);
    assert!(root.state("pressed")["armed"].is_null(), "its key arms nothing there");
    assert_eq!(root.state("told")["tip"], "Select one photo to pick or skip its film base", "it says why");
    for f in &frames {
        let reference = common::sidecar(f).roll_reference.expect("a roll reference");
        assert!(reference.awaiting_base, "Skip pressed together leaves {} waiting on its base", f.display());
    }
    // Twin: one photo open, the roll waiting on its base arms the pick.
    assert_eq!(root.state("alone")["armed"], "film_base.pick", "alone, the pick is armed\n{}", root.said());
}
