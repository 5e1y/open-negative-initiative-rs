//! The brand's screens: the starter and WRAPPED stand in the dark appearance's colours whatever the interface's; the
//! year's strip is pulled from frame to frame on its own clock, which a held clock reads frame by frame.

use crate::common::{self, Root};
use image::RgbaImage;
use serde_json::Value;

/// The mean grey, 0 to 255, of the element `name` laid in `state`, within `rows` points of its foot when given.
fn grey(shot: &RgbaImage, state: &Value, name: &str, rows: Option<f64>) -> f64 {
    let b = &state["probes"][name];
    let [x, y, w, h] = [0, 1, 2, 3].map(|i| b[i].as_f64().unwrap_or_else(|| panic!("{name} laid: {}", state["probes"])));
    let scale = f64::from(shot.width()) / 1600.0;
    let top = rows.map_or(y + 2.0, |r| y + h - r);
    let (xs, ys) = (((x + 2.0) * scale) as u32..((x + w - 2.0) * scale) as u32, (top * scale) as u32..((y + h - 2.0) * scale) as u32);
    let pixels: Vec<f64> = ys.flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| shot.get_pixel(x, y)).map(|p| (0..3).map(|c| f64::from(p[c])).sum::<f64>() / 3.0).collect();
    assert!(!pixels.is_empty(), "{name} lays no pixel");
    pixels.iter().sum::<f64>() / pixels.len() as f64
}

#[test]
fn the_starter_and_the_year_keep_the_dark_appearance_s_colours_in_the_light_one() {
    let root = Root::new("brand-light");
    common::roll(&root, &["A.tif"]);
    let shot = |n: &str| root.support().join(format!("{n}.png"));
    let take = |n: &str| format!("shot {}", shot(n).display());
    let (gallery, starter, wrapped) = (take("gallery"), take("starter"), take("wrapped"));
    let steps = ["wait 1500", &gallery, "state gallery", "starter", "wait 600", &starter, "state starter"];
    let steps = [&steps[..], &["wait 3500", "wrapped 0", "wait 1500", &wrapped, "state wrapped"]].concat();
    common::run(&root, &steps, &[("ONI_APPEARANCE", "light"), ("ONI_TODAY", "2026-12")]);
    let read = |n: &str| image::open(shot(n)).unwrap_or_else(|e| panic!("{n} not shot: {e}\n{}", root.said())).to_rgba8();
    // Twin: the light appearance is laid, the gallery's key light.
    let key = grey(&read("gallery"), &root.state("gallery"), "add-folder", None);
    assert!(key > 180.0, "the gallery's key in the light appearance: {key}");
    let band = grey(&read("starter"), &root.state("starter"), "starter", Some(6.0));
    assert!(band < 40.0, "the starter's band on the dark panel: {band}\n{}", root.said());
    let close = grey(&read("wrapped"), &root.state("wrapped"), "wrapped-close", None);
    assert!(close < 90.0, "the year's keys dark on its black stage: {close}");
}

#[test]
fn the_strip_is_pulled_fast_then_stopped_hard_on_its_own_clock() {
    let root = Root::new("brand-strip");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 500", "wrapped 0", "wait 1500", "wrapped-clock 160", "wrapped 1", "wait 400", "state pulling", "wrapped-clock 2000",
        "wait 400", "state pulled", "wrapped-clock run", "wrapped -1", "wrapped -1", "wait 300", "state first", "wrapped 99", "wait 300",
        "state board", "wrapped -1", "wait 300", "state back",
    ];
    common::run(&root, &steps, &[("ONI_TODAY", "2026-12")]);
    let top = |n: &str, i: usize| root.state(n)["probes"][&format!("wrapped-frame-{i}")][1].as_f64().unwrap_or_else(|| panic!("frame {i} in {n}\n{}", root.said()));
    let pitch = top("pulled", 1) - top("pulled", 0);
    // Half its time into the pull, the next frame has come most of the way; twin: an even pull would stand at half.
    let left = (top("pulling", 1) - top("pulled", 1)) / pitch;
    assert!((0.2..0.4).contains(&left), "the next frame a third of a frame from the gate: {left}");
    assert!((left - 0.5).abs() > 0.1, "an even pull would leave half a frame: {left}");
    let first = root.state("first")["wrapped"].clone();
    assert_eq!(first["at"], 0, "nothing lies before the first scene: {first}");
    let (board, back) = (root.state("board")["wrapped"].clone(), root.state("back")["wrapped"].clone());
    assert_eq!(board["board"], true, "past the last scene, every card: {board}");
    // Twin: back from the cards is the last scene, told again, not the cards kept.
    assert!(back["board"] == false && back["at"] == board["count"].as_u64().unwrap_or(0).saturating_sub(1), "back from the cards: {back}");
}

/// The mean grey, 0 to 255, of the pixel row `down` points under the top of the element `name`, across its middle half.
fn row(shot: &RgbaImage, state: &Value, name: &str, down: f64) -> f64 {
    let b = &state["probes"][name];
    let [x, y, w] = [0, 1, 2].map(|i| b[i].as_f64().unwrap_or_else(|| panic!("{name} laid: {}", state["probes"])));
    let scale = f64::from(shot.width()) / 1600.0;
    let at = ((y + down) * scale) as u32;
    let xs = ((x + w / 4.0) * scale) as u32..((x + 3.0 * w / 4.0) * scale) as u32;
    let greys: Vec<f64> = xs.map(|x| shot.get_pixel(x, at)).map(|p| (0..3).map(|c| f64::from(p[c])).sum::<f64>() / 3.0).collect();
    greys.iter().sum::<f64>() / greys.len().max(1) as f64
}

#[test]
fn the_welcome_s_keys_are_keycaps_raised_in_their_sockets() {
    let root = Root::new("brand-welcome-keys");
    common::roll(&root, &["A.tif"]);
    let shot = |n: &str| root.support().join(format!("{n}.png"));
    let take = |n: &str| format!("shot {}", shot(n).display());
    let (gift, next) = (take("gift"), take("next"));
    let steps = ["wait 500", "welcome", "wait 3400", &gift, "state gift", "keys enter", "wait 1500", "keys enter", "wait 1500", &next, "state next"];
    common::run(&root, &steps, &[("ONI_TODAY", "2026-12")]);
    let read = |n: &str| image::open(shot(n)).unwrap_or_else(|e| panic!("{n} not shot: {e}\n{}", root.said())).to_rgba8();
    for (n, key) in [("gift", "welcome-on"), ("next", "welcome-on"), ("next", "welcome-back")] {
        let (picture, state) = (read(n), root.state(n));
        let height = state["probes"][key][3].as_f64().unwrap_or(0.0);
        assert_eq!(height, 40.0, "{key} on {n} stands a keycap's height, a flat key's being 32");
        // The socket's ring dark at the key's top edge; twin: under its ring and lit wall, the key's own face.
        let (edge, face) = (row(&picture, &state, key, 0.5), row(&picture, &state, key, 6.0));
        assert!(edge < 24.0 && face > edge + 15.0, "{key} on {n}: its socket {edge}, its face {face}");
    }
}
