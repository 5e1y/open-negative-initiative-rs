//! Per-Channel Levels by hand: a handle taken where it stands moves by the pointer's travel, ⌥ finer, a scroll along
//! the track moves it too, frames shown together each move from their own window, and the block's reset rests each.

use crate::common::{self, Root, number};
use oni_settings::ConversionMode;
use oni_settings::levels::LevelsChannel;
use serde_json::Value;
use std::path::PathBuf;

/// The track's width in points: the panel's less its block's margins and half a knob either side.
const TRACK: f64 = 288.0;
/// A digital roll prepared, so each photo keeps its own windows.
const PREPARED: [&str; 5] = ["wait 1500", "prepare digital", "wait 300", "prepare digital", "until prepared 20000"];

/// Warm digital photos in the root's scans, each a ramp from dark to light.
fn warm(root: &Root, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| {
        let photo = root.scans().join(name);
        oni_fixtures::tiff::pixels_tiff(&photo, 120, 80, |x, _| {
            let v = 0.1 + 0.7 * x as f32 / 120.0;
            [v, 0.75 * v, 0.45 * v]
        });
        photo
    }).collect()
}

/// Where the red window's `end` of the levels a state read stands on the track.
fn at(levels: &Value, end: &str, mode: ConversionMode) -> f64 {
    f64::from(LevelsChannel::Red.position_of_value(number(&levels["red"][end]) as f32, mode))
}

#[test]
fn a_levels_handle_moves_by_the_pointer_s_travel_and_a_press_in_place_leaves_it() {
    let root = Root::new("levels-hand");
    let photo = warm(&root, &["A.tif"]).remove(0);
    let hand = [
        "edit", "until shown 20000", "tab roll", "fold Per-Channel Levels", "wait 1500",
        "levels 0 white 0.7", "levels 0 black 0.3", "wait 1200", "state laid",
        "slide levels-white -20", "wait 600", "state slid",
        "slide levels-white 20 alt", "wait 600", "state fine",
        "click knob:levels-black 0.95 0.5", "wait 600", "state pressed",
        "scroll-on levels-white 2 lines", "wait 800", "state scrolled",
        "back", "wait 600",
    ];
    let steps: Vec<&str> = PREPARED.into_iter().chain(hand).collect();
    common::run(&root, &steps, &[]);
    let mode = common::sidecar(&photo).mode;
    let levels = |n: &str| root.state(n)["levels"].clone();
    let (laid, slid, fine, pressed, scrolled) = (levels("laid"), levels("slid"), levels("fine"), levels("pressed"), levels("scrolled"));
    assert!((at(&laid, "white", mode) - 0.7).abs() < 1e-4 && (at(&laid, "black", mode) - 0.3).abs() < 1e-4, "laid: {laid}");
    let moved = at(&slid, "white", mode) - at(&laid, "white", mode);
    assert!((moved + 20.0 / TRACK).abs() < 1e-4, "twenty points left move the white twenty points: {moved}");
    let finer = at(&fine, "white", mode) - at(&slid, "white", mode);
    assert!((finer - 4.0 / TRACK).abs() < 1e-4, "⌥ moves it a fifth as far: {finer}");
    assert_eq!(pressed["red"]["black"], fine["red"]["black"], "a press beside the black's centre, let go in place, leaves it");
    // Twin: a press read as the track's own place would have laid the black under the pointer, nine points right.
    let jumped = at(&fine, "black", mode) + 9.0 / TRACK;
    assert!((at(&pressed, "black", mode) - jumped).abs() > 0.02);
    let rolled = at(&scrolled, "white", mode) - at(&pressed, "white", mode);
    assert!((rolled - 20.0 / TRACK).abs() < 1e-4, "two lines of a wheel move the handle under it twenty points: {rolled}");
    assert_eq!(scrolled["red"]["black"], pressed["red"]["black"], "twin: the black away from the pointer stays");
}

/// Two slides in the root's scans, each owning its windows, their red whites laid at `whites` of the track.
fn slides(root: &Root, whites: [Option<f32>; 2]) -> Vec<PathBuf> {
    use oni_settings::{PipelineSettings, sidecar};
    let frames: Vec<PathBuf> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
    for (f, white) in frames.iter().zip(whites) {
        oni_fixtures::tiff::plain_tiff(f, 96, 64, 0.6);
        let mut s = PipelineSettings::rest(ConversionMode::Positive, false);
        s.levels = oni_params::levels::resting(&s);
        if let Some(at) = white {
            s.levels.red.white = LevelsChannel::Red.value_at_position(at, s.mode);
        }
        sidecar::write(&s, f, sidecar::WriteOptions::default()).unwrap();
    }
    frames
}

/// Two slides opened together, the blocks over the levels folded so its track lies in the window.
const TOGETHER: [&str; 9] = [
    "wait 2000", "select 0 1", "edit", "wait 3000", "tab roll", "fold Prepared Roll", "fold Film Type", "fold Film Stock", "fold Per-Channel Levels",
];

#[test]
fn slides_together_each_move_by_the_hand_s_distance_from_their_own_white() {
    let root = Root::new("levels-together");
    let frames = slides(&root, [Some(0.7), Some(0.5)]);
    let before: Vec<f32> = frames.iter().map(|f| common::sidecar(f).levels.red.white).collect();
    let steps: Vec<&str> = TOGETHER.into_iter().chain(["wait 1200", "state together", "slide levels-white -20", "wait 800", "back", "wait 1500"]).collect();
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("together")["together"], true, "the two slides are shown together");
    let after: Vec<f32> = frames.iter().map(|f| common::sidecar(f).levels.red.white).collect();
    let mode = common::sidecar(&frames[0]).mode;
    let by = f64::from(LevelsChannel::Red.position_of_value(after[0], mode) - LevelsChannel::Red.position_of_value(before[0], mode));
    assert!((by + 20.0 / TRACK).abs() < 1e-4, "the open slide's white moved twenty points: {by}");
    assert!(((after[1] - before[1]) - (after[0] - before[0])).abs() < 1e-5, "B moves from its own white as far: {before:?} {after:?}");
    // Twin: the open slide's own white laid on both would have left them equal.
    assert!((after[0] - after[1]).abs() > 0.1, "each keeps its own offset: {after:?}");
}

#[test]
fn the_levels_count_every_frame_shown_together() {
    let root = Root::new("levels-count");
    slides(&root, [None, None]);
    let steps: Vec<&str> = TOGETHER.into_iter().chain(["wait 3000", "state together", "keys cmd-a", "until shown 6000", "wait 2000", "state alone", "back", "wait 600"]).collect();
    common::run(&root, &steps, &[]);

    let (together, alone) = (root.state("together"), root.state("alone"));
    assert!(together["together"] == true && alone["together"] == false, "{}", root.said());
    let (both, one) = (number(&together["levels_count"]), number(&alone["levels_count"]));
    assert!(one > 0.0 && (both - 2.0 * one).abs() < 1e-3 * one, "two frames of one size count twice one: {both} {one}");
    // Twin: the open frame's count alone is not the sheet's.
    assert!((both - one).abs() > 0.5 * one);
}

#[test]
fn the_block_s_reset_rests_each_slide_together_on_its_own_rest() {
    let root = Root::new("levels-reset-together");
    let frames = slides(&root, [None, Some(0.5)]);
    let off = common::sidecar(&frames[1]);
    assert_ne!(off.levels, oni_params::levels::resting(&off), "twin: B stands off its rest, the open A on it");
    let reset = ["wait 1200", "state beside", "reset-block Per-Channel Levels", "wait 1000", "state rested", "back", "wait 1500"];
    let steps: Vec<&str> = TOGETHER.into_iter().chain(reset).collect();
    common::run(&root, &steps, &[]);
    let resets = |state: &str| root.state(state)["resets"].to_string();
    assert_eq!(resets("beside"), r#"["Per-Channel Levels"]"#, "Levels' key alone shows while B beside stands off its rest there");
    assert_eq!(resets("rested"), "[]", "twin: every frame at rest, it goes");
    for frame in &frames {
        let s = common::sidecar(frame);
        assert_eq!(s.levels, oni_params::levels::resting(&s), "{} rests on its own rest", frame.display());
    }
}

#[test]
fn an_eight_bit_source_is_flagged_under_the_levels_and_a_deeper_one_not() {
    let root = Root::new("levels-eight-bit");
    let jpeg = root.scans().join("A.jpg");
    image::RgbImage::from_fn(96, 64, |x, y| image::Rgb([(x * 2) as u8, (y * 3) as u8, 128])).save(&jpeg).unwrap();
    warm(&root, &["B.tif"]);
    // The roll prepared lands in the editor on its first photo, A, which walks to B.
    let edited = ["until editing 20000", "until shown 20000", "state jpeg", "walk 1", "until shown 20000", "wait 800", "state tiff"];
    let steps: Vec<&str> = PREPARED.into_iter().chain(edited).collect();
    common::run(&root, &steps, &[]);
    let (jpeg, tiff) = (root.state("jpeg"), root.state("tiff"));
    assert!(jpeg["photo"] == "A.jpg" && tiff["photo"] == "B.tif" && tiff["together"] == false, "each alone: {tiff}");
    assert_eq!(jpeg["low_precision"], true, "a JPEG's 256 levels a channel are flagged");
    assert_eq!(tiff["low_precision"], false, "twin: a 16-bit TIFF is not");
}
