//! The keys under the hand: a keycap takes the hand's veil and sinks a quarter while the pointer rests on it.

use crate::common::{self, Root};
use image::RgbaImage;

/// The bounds of the pixels two shots differ by, none where they match.
fn changed(a: &RgbaImage, b: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for (x, y, p) in a.enumerate_pixels() {
        if p != b.get_pixel(x, y) {
            let (x0, y0, x1, y1) = bounds.unwrap_or((x, y, x, y));
            bounds = Some((x0.min(x), y0.min(y), x1.max(x), y1.max(y)));
        }
    }
    bounds
}

#[test]
fn a_keycap_under_the_pointer_takes_the_hands_veil_and_nothing_else_moves() {
    let root = Root::new("keycap-hover");
    common::roll(&root, &["A.tif"]);
    let shot = |n: &str| root.support().join(format!("{n}.png"));
    let at = |n: &str| format!("shot {}", shot(n).display());
    let steps = ["wait 1500", &at("rest"), "wait 300", &at("still"), "hover add-folder 0.5 0.5", "wait 300", &at("over")];
    common::run(&root, &steps, &[]);
    let read = |n: &str| image::open(shot(n)).unwrap_or_else(|e| panic!("{n} not shot: {e}\n{}", root.said())).to_rgba8();
    let (rest, still, over) = (read("rest"), read("still"), read("over"));
    // Twin: with no hand on it, nothing on the window moves between two shots.
    assert_eq!(changed(&rest, &still), None, "the window at rest moves by itself");
    let (x0, y0, x1, y1) = changed(&still, &over).expect("the key under the pointer shows the hand");
    // The change lies on the key alone, its face lightened by the veil.
    let scale = over.width() as f32 / 1600.0;
    let (w, h) = ((x1 - x0 + 1) as f32 / scale, (y1 - y0 + 1) as f32 / scale);
    assert!(w <= 200.0 && h <= 48.0, "the hand changed a {w} × {h} pt region, more than the key");
    let light = |img: &RgbaImage| (x0..=x1).flat_map(|x| (y0..=y1).map(move |y| (x, y))).map(|(x, y)| u32::from(img.get_pixel(x, y)[1])).sum::<u32>();
    assert!(light(&over) > light(&still), "the hand's veil lightens the key's face");
}
