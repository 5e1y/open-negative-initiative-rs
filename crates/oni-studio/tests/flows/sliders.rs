//! The editor's hands: a slider's − and + keys, Lighting's Auto key and Secret Sauce, each channel's points, De-dust's corrections through a mirror, and the
//! trash pressed on the open photo.

use crate::common::{self, Root, number};

#[test]
fn a_slider_s_keys_step_three_shown_units_each_one_undo_step() {
    let root = Root::new("slider-keys");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "state rest",
        "click key-lighting.exposure-+ 0.5 0.5",
        "wait 400",
        "state up",
        "click key-lighting.exposure-+ 0.5 0.5",
        "wait 400",
        "state twice",
        "keys cmd-z",
        "wait 400",
        "state undone",
        "click key-lighting.exposure-− 0.5 0.5",
        "wait 400",
        "state down",
    ];
    common::run(&root, &steps, &[]);

    let exposure = |n: &str| number(&root.state(n)["values"]["lighting.exposure"]);
    let rest = exposure("rest");
    assert!((exposure("up") - rest - 0.03).abs() < 1e-4, "+ moves three hundredths of a stop: {} from {rest}", exposure("up"));
    assert!((exposure("twice") - rest - 0.06).abs() < 1e-4, "twin: a second press moves as much again");
    assert!((exposure("undone") - exposure("up")).abs() < 1e-6, "one ⌘Z takes back one press");
    assert!((exposure("down") - rest).abs() < 1e-4, "− moves the same way back");
}

#[test]
fn lighting_s_auto_key_lays_the_white_point_alone_in_one_undo_step() {
    let root = Root::new("auto-lighting");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "state opened",
        "set lighting.white 0.6",
        "set lighting.exposure 0.5",
        "wait 600",
        "state hand",
        "click auto-lighting.auto-white 0.5 0.5",
        "wait 2000",
        "state auto",
        "keys cmd-z",
        "wait 400",
        "state undone",
    ];
    common::run(&root, &steps, &[]);

    let value = |n: &str, id: &str| number(&root.state(n)["values"][id]);
    let white = |n: &str| value(n, "lighting.white");
    assert!((white("hand") - white("opened")).abs() > 1e-3, "twin: the hand moved the White point off the frame's own");
    assert!((white("auto") - white("hand")).abs() > 1e-3, "the press lays the frame's reading: {} from {}", white("auto"), white("hand"));
    assert!((value("auto", "lighting.exposure") - 0.5).abs() < 1e-6, "Exposure stays where the hand left it");
    assert!((white("undone") - white("hand")).abs() < 1e-6, "one ⌘Z takes the reading back");
}

#[test]
fn a_correction_stays_on_its_scan_point_through_a_mirror_and_one_taken_off_leaves_the_others() {
    let root = Root::new("dedust-mirror");
    let frames = common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "tab de-dust",
        "wait 600",
        "stroke 0.3 0.4 0.5 0.45",
        "wait 800",
        "stroke 0.6 0.6 0.7 0.65",
        "wait 800",
        "keys enter",
        "wait 600",
        "state painted",
        "menu Mirror",
        "wait 800",
        "state mirrored",
        "tab de-dust",
        "wait 600",
        "unlay 0",
        "wait 800",
        "keys enter",
        "wait 600",
        "back",
        "wait 1000",
    ];
    let laid = |photo: &std::path::Path| -> Vec<serde_json::Value> { common::sidecar(photo).corrections.iter().map(|c| serde_json::to_value(c).unwrap()).collect() };
    common::run(&root, &steps[..12], &[]);
    let painted = laid(&frames[0]);
    let reopened: Vec<&str> = ["wait 2000", "edit", "until shown 4000"].into_iter().chain(steps[12..].iter().copied()).collect();
    common::run(&root, &reopened, &[]);

    assert_eq!(painted.len(), 2, "two strokes, two corrections");
    assert_eq!(root.state("mirrored")["geometry"]["mirrored"], true, "twin: Mirror turns the frame");
    assert_eq!(laid(&frames[0]), painted[1..], "the first taken off, the second stays on the scan point it was laid on, the mirror moving none");
}

#[test]
fn the_trash_pressed_on_the_open_photo_opens_the_next() {
    let root = Root::new("trash-editor");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "edit", "until shown 4000", "state opened", "keys cmd-backspace", "wait 1200", "state trashed"];
    common::run(&root, &steps, &[]);

    let photo = |n: &str| root.state(n)["photo"].as_str().map(String::from).unwrap_or_default();
    assert!(photo("opened").ends_with("A.tif"), "twin: A is the photo open");
    let trashed = root.state("trashed");
    assert!(trashed["editing"] == true && photo("trashed").ends_with("B.tif"), "the editor hands over to B: {trashed}");
    assert_eq!(trashed["shown_photos"], serde_json::json!(["B.tif", "C.tif"]), "A leaves the roll");
    assert!(frames[0].exists(), "its original stays where it is");
}

#[test]
fn secret_sauce_takes_a_number_typed_holds_its_ends_and_lighting_s_reset_lays_none() {
    let root = Root::new("secret-sauce");
    let frames = common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "wait 600",
        "state rest",
        "value lighting.shoulder 25",
        "state stirred",
        "wait 800",
        "state typed",
        "value lighting.shoulder -80",
        "wait 600",
        "state past",
        "reset-block Lighting",
        "wait 600",
        "state reset",
    ];
    common::run(&root, &steps, &[]);

    let sauce = |n: &str| number(&root.state(n)["values"]["lighting.shoulder"]);
    let rest = root.state("rest");
    assert!(rest["panel"].as_array().unwrap().iter().any(|id| id == "lighting.shoulder"), "a negative's Lighting shows Secret Sauce");
    assert_eq!(sauce("rest"), 0.0, "it rests at none");
    assert_eq!(sauce("typed"), 25.0, "a number typed is taken whole");
    assert_ne!(sauce("typed"), sauce("rest"), "twin: the typed value moved it");
    assert!(number(&root.state("typed")["renders"]) > number(&rest["renders"]), "and renders anew");
    let stirred = |n: &str| root.state(n)["stirred"].as_array().unwrap().iter().any(|id| id == "lighting.shoulder");
    assert!(stirred("stirred"), "the number typed lights its rail's hues");
    assert!(!stirred("typed") && !stirred("rest"), "twin: a settle later, and before it, they rest");
    assert_eq!(sauce("past"), -50.0, "one past the track lands on its end");
    assert_eq!(sauce("reset"), 0.0, "Lighting's reset lays none");
    assert_eq!(common::kept(&frames[0], "lighting.shoulder"), 0.0, "the sidecar keeps none");
}

#[test]
fn each_channel_slider_moves_its_own_value_alone_and_the_block_s_reset_clears_it() {
    let root = Root::new("channel-points");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "edit", "until shown 4000", "wait 600", "state rest", "set channels.green-mid 0.1", "wait 800", "state moved"];
    let steps: Vec<&str> = steps.into_iter().chain(["reset-block More Colour Settings", "wait 600", "state reset"]).collect();
    common::run(&root, &steps, &[]);

    let channels = |n: &str| -> Vec<(String, f64)> {
        let values = root.state(n)["values"].clone();
        values.as_object().unwrap().iter().filter(|(k, _)| k.starts_with("channels.")).map(|(k, v)| (k.clone(), number(v))).collect()
    };
    let moved = channels("moved");
    assert!(moved.iter().any(|(k, v)| k == "channels.green-mid" && (v - 0.1).abs() < 1e-6), "green mid moved: {moved:?}");
    assert!(moved.iter().filter(|(k, _)| k != "channels.green-mid").all(|(_, v)| *v == 0.0), "no other channel value moved: {moved:?}");
    assert!(!moved.iter().all(|(_, v)| *v == 0.0), "twin: one value is off its rest");
    assert!(number(&root.state("moved")["renders"]) > number(&root.state("rest")["renders"]), "the render follows");
    assert!(channels("reset").iter().all(|(_, v)| *v == 0.0), "the block's reset clears it");

    let mono = Root::new("channel-points-bw");
    let frame = mono.scans().join("A.tif");
    oni_fixtures::tiff::linear_tiff(&frame, 96, 64, 0.8);
    common::prepared(&[&frame]);
    let mut s = common::sidecar(&frame);
    s.mode = oni_settings::ConversionMode::Monochrome;
    oni_settings::sidecar::write(&s, &frame, oni_settings::sidecar::WriteOptions::default()).unwrap();
    common::run(&mono, &["wait 2000", "edit", "until shown 4000", "state opened"], &[]);
    let panel = mono.state("opened")["panel"].clone();
    let shows = |prefix: &str| panel.as_array().unwrap().iter().any(|id| id.as_str().is_some_and(|i| i.starts_with(prefix)));
    for colour in ["channels.", "colour.", "effects.chrome", "denoise.", "flat.temperature", "flat.tint"] {
        assert!(!shows(colour), "black and white shows no {colour}: {panel}");
    }
    assert!(shows("lighting.exposure") && shows("effects.vignette"), "it keeps its Lighting and its vignette: {panel}");
    assert!(rest_panel_has_channels(&root), "twin: a colour negative shows them");
}

fn rest_panel_has_channels(root: &Root) -> bool {
    root.state("rest")["panel"].as_array().unwrap().iter().any(|id| id.as_str().is_some_and(|i| i.starts_with("channels.")))
}

#[test]
fn a_drag_holds_on_rest_for_six_points_then_goes_on_without_a_jump_and_option_slows_it() {
    let root = Root::new("slider-detent");
    common::roll(&root, &["A.tif"]);
    let mut steps: Vec<String> = ["wait 2000", "edit", "until shown 4000"].map(String::from).to_vec();
    for (by, alt) in [("5", ""), ("20", ""), ("40", ""), ("40", "alt")] {
        let slid = [format!("slide lighting.exposure {by} {alt}"), "wait 400".into(), format!("state s{by}{alt}")];
        steps.extend(slid.into_iter().chain(["set lighting.exposure 0".into(), "wait 300".into()]));
    }
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let exposure = |n: &str| number(&root.state(n)["values"]["lighting.exposure"]);
    assert_eq!(exposure("s5"), 0.0, "five points of travel hold on rest");
    let (twenty, forty) = (exposure("s20"), exposure("s40"));
    assert!(twenty > 0.0, "past the detent the knob goes on");
    // Exposure's travel is even right of rest: the hand's points less the detent's six, 34 against 14.
    assert!(((forty / twenty) - 34.0 / 14.0).abs() < 0.15, "no jump on leaving rest: {twenty} {forty}");
    assert!(((forty / twenty) - 2.0).abs() > 0.2, "twin: a drag with no detent reads twice as far");
    let fine = exposure("s40alt");
    assert!((fine / forty - 0.2 * 40.0 / 34.0).abs() < 0.05, "⌥ moves a fifth as far, no detent: {fine} {forty}");
}

#[test]
fn a_scroll_along_a_slider_moves_it_as_far_as_the_hand_would_and_is_one_step() {
    let root = Root::new("slider-scroll");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "edit", "until shown 4000",
        "scroll-on lighting.exposure 1 lines", "scroll-on lighting.exposure 40 points", "wait 600", "state scrolled",
        "keys cmd-z", "wait 400", "state undone", "slide lighting.exposure 26", "wait 400", "state slid",
    ];
    common::run(&root, &steps, &[]);
    let exposure = |n: &str| number(&root.state(n)["values"]["lighting.exposure"]);
    let (scrolled, slid) = (exposure("scrolled"), exposure("slid"));
    // A wheel's line travels ten points and a trackpad's forty points ten: twenty, as a drag of 26 less its detent.
    assert!(scrolled > 0.0 && (scrolled - slid).abs() < 0.02, "{scrolled} {slid}");
    assert_eq!(exposure("undone"), 0.0, "twin: one ⌘Z takes the whole scroll back, its events one step");
}
