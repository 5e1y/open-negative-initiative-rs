//! The window's chrome: the traffic lights centred in the bar, the canvas tools' rings over the card, nested in their keys'
//! order and never moving the photo, the mode's key as wide as its word asks, and a live resize rendering once it rests.

use crate::common::{self, Root};
use serde_json::Value;

/// A ring's inset as the state reads it, none while it is not laid.
fn inset(state: &Value, ring: usize) -> Option<f64> {
    state["chrome"]["rings"][ring]["inset"].as_f64()
}

#[test]
fn the_canvas_tools_ring_the_card_in_their_keys_order_and_never_move_its_photo() {
    let root = Root::new("rings");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "state bare",
        "click dedust 0.5 0.5",
        "wait 800",
        "state dust",
        "compare",
        "wait 800",
        "state both",
        "click dedust 0.5 0.5",
        "wait 800",
        "state compare",
    ];
    common::run(&root, &steps, &[]);
    let (bare, dust, both, compare) = (root.state("bare"), root.state("dust"), root.state("both"), root.state("compare"));
    assert!(bare["chrome"]["rings"].as_array().is_some_and(|r| r.iter().all(Value::is_null)), "no tool held, no ring: {}", bare["chrome"]);
    assert_eq!(inset(&dust, 2), Some(0.0), "De-dust's key rings the card at its edge: {}", dust["chrome"]);
    assert_eq!(dust["chrome"]["canvas"], bare["chrome"]["canvas"], "the ring lies over the card and leaves the canvas as it was");
    // Twin: the rings were laid while the canvas held still, so a ring taking room in the card would have moved it.
    assert_ne!(dust["chrome"]["rings"], bare["chrome"]["rings"]);
    assert_eq!((inset(&both, 2), inset(&both, 3)), (Some(0.0), Some(1.0)), "Compare's ring sets in under De-dust's: {}", both["chrome"]);
    assert_eq!((inset(&compare, 2), inset(&compare, 3)), (None, Some(0.0)), "De-dust let go, Compare's ring moves out: {}", compare["chrome"]);
    let lights = &bare["chrome"]["lights"];
    let (centre, room) = (lights["centre"].as_f64().unwrap_or_default(), lights["room"].as_f64().unwrap_or_default());
    assert!((centre - 32.0).abs() <= 0.5, "the traffic lights centred in the 64 pt bar: {lights}");
    // Twin: a 14 pt light laid 16 pt from the top centres at 23, which the check refuses.
    assert!((16.0 + 7.0 - 32.0_f64).abs() > 0.5);
    assert!(room > 48.0 && room < 120.0, "the bar starts past the lights: {lights}");
    let back = dust["chrome"]["mode_key"].as_f64().unwrap_or_default();
    assert!(back > 48.0 + 1.0, "BACK keeps its legend's room on either side: {back}");
    assert_eq!(dust["chrome"]["mode_key"], bare["chrome"]["mode_key"], "the mode's key holds its width");
}

#[test]
fn a_live_resize_renders_the_photo_once_it_rests() {
    let root = Root::new("resize");
    common::roll(&root, &["A.tif"]);
    let records = root.state_file("records").with_extension("jsonl");
    let mut steps: Vec<String> = ["wait 2000", "edit", "wait 2500", "zoom 1", "wait 1500"].map(String::from).to_vec();
    let first = steps.len();
    for i in 0..60 {
        let t = (i as f32 / 59.0 * std::f32::consts::PI).sin();
        let (w, h) = (1600.0 - 400.0 * t, 1000.0 - 280.0 * t);
        steps.extend([format!("size {w:.0} {h:.0}"), "wait 8".into()]);
    }
    let rested = steps.len();
    steps.extend(["wait 2000", "state rested"].map(String::from));
    let steps: Vec<&str> = steps.iter().map(String::as_str).collect();
    common::run(&root, &steps, &[("ONI_STUDIO_RECORDS", &records.to_string_lossy())]);
    let lines: Vec<Value> = std::fs::read_to_string(&records).unwrap_or_default().lines().filter_map(|l| serde_json::from_str(l).ok()).collect();
    let at = |kind: &str, seq: usize| lines.iter().find(|r| r["kind"] == kind && r["seq"] == seq as u64).and_then(|r| r["t"].as_u64());
    let (from, to) = (at("step", first).expect("the sweep began"), at("step", rested).expect("the sweep ended"));
    let values = |a: u64, b: u64| lines.iter().filter(|r| r["kind"] == "value" && r["t"].as_u64().is_some_and(|t| t > a && t < b)).count();
    // Twin: the zoom before the sweep offered its render, so the records can see one.
    assert!(values(0, from) > 0, "the zoom's render seen in the records");
    assert_eq!(values(from, to), 0, "no render while the window is resized");
    assert!(values(to, u64::MAX) >= 1, "the photo rendered again once the resize rests");
    assert!(root.state("rested")["editing"].as_bool().unwrap_or(true), "the editor stayed open");
}
