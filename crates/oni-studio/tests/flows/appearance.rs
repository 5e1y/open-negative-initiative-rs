//! The light appearance: the panel, the keycaps and the sliders' knobs take its light faces, where the dark one lays
//! them near black.

use crate::common::{self, Root};
use image::RgbaImage;
use serde_json::Value;

/// The gallery's shot and state, then the editor's, in `appearance`.
fn taken(appearance: &str) -> [(RgbaImage, Value); 2] {
    let root = Root::new(&format!("appearance-{appearance}"));
    common::roll(&root, &["A.tif"]);
    let shot = |n: &str| root.support().join(format!("{n}.png"));
    let (gallery, editor) = (format!("shot {}", shot("gallery").display()), format!("shot {}", shot("editor").display()));
    let steps = ["wait 1500", &gallery, "state gallery", "edit", "until shown 4000", "wait 800", &editor, "state editor"];
    common::run(&root, &steps, &[("ONI_APPEARANCE", appearance)]);
    let read = |n: &str| image::open(shot(n)).unwrap_or_else(|e| panic!("{n} not shot: {e}\n{}", root.said())).to_rgba8();
    [(read("gallery"), root.state("gallery")), (read("editor"), root.state("editor"))]
}

/// The mean grey, 0 to 255, of the element `name` laid in `state`, `inset` points in from its edges.
fn mean((shot, state): &(RgbaImage, Value), name: &str, inset: f64) -> f64 {
    let b = &state["probes"][name];
    let [x, y, w, h] = [0, 1, 2, 3].map(|i| b[i].as_f64().unwrap_or_else(|| panic!("{name} laid: {}", state["probes"])));
    let scale = f64::from(shot.width()) / 1600.0;
    let span = |from: f64, to: f64| ((from * scale).round() as u32)..((to * scale).round() as u32);
    let (xs, ys) = (span(x + inset, x + w - inset), span(y + inset, y + h - inset));
    let pixels: Vec<f64> = ys.flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| shot.get_pixel(x, y)).map(|p| (0..3).map(|c| f64::from(p[c])).sum::<f64>() / 3.0).collect();
    assert!(!pixels.is_empty(), "{name} lays no pixel inside {inset} pt");
    pixels.iter().sum::<f64>() / pixels.len() as f64
}

/// The gallery's keycap, the panel's ground beside the History key and Exposure's knob, as greys.
fn faces(shots: &[(RgbaImage, Value); 2]) -> [f64; 3] {
    [mean(&shots[0], "add-folder", 4.0), mean(&shots[1], "history", 1.0), mean(&shots[1], "knob:lighting.exposure", 1.0)]
}

fn lit(faces: [f64; 3]) -> bool {
    faces.iter().all(|&g| g > 180.0)
}

#[test]
fn the_light_appearance_lays_light_panels_keys_and_knobs() {
    let light = faces(&taken("light"));
    assert!(lit(light), "the light appearance's key, panel and knob: {light:?}");
    // Twin: the dark appearance lays the same faces near black.
    let dark = faces(&taken("dark"));
    assert!(!lit(dark) && dark.iter().all(|&g| g < 90.0), "the dark appearance's key, panel and knob: {dark:?}");
}
