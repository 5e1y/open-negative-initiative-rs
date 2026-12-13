//! A photo's opening: it stands on its preview, framed as the photo is, until its render dissolves over it; from the
//! gallery its preview flies from its tile, read ahead as a press selects it; its tile never lies on the canvas.

use crate::common::{self, Root, number};
use serde_json::json;

#[test]
fn a_photo_opened_or_walked_to_stands_on_its_preview_until_its_render_dissolves_over_it() {
    let root = Root::new("stand-in");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 3000", "state tiled", "edit", "state opened", "until standing 3000", "state standing", "until shown 8000", "wait 1200", "state landed",
        "walk 1", "state stepped", "wait 50", "state walked", "wait 2000", "state rested",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(number(&root.state("tiled")["tiles"]), 3.0, "every tile drawn first");
    // Its preview not yet read, the photo opens on an empty canvas, never on its tile.
    let opened = root.state("opened");
    assert!(opened["stand_in"].is_null() && opened["stood"] == json!([]) && opened["flight"]["armed"] == true, "{opened}");
    let standing = root.state("standing");
    assert_eq!((&standing["stand_in"], &standing["stood"]), (&json!("read"), &json!(["read"])), "then on its TIFF read small: {standing}");
    let landed = root.state("landed");
    assert!(landed["stand_in"].is_null() && landed["shown"] == true, "its render dissolved over it: {landed}");
    // The canvas holds the photo open alone, the photo left kept by its walk; twin: before the walk it held A's.
    assert_eq!(landed["canvas_photo"], "A.tif", "twin: {landed}");
    assert_ne!(root.state("stepped")["canvas_photo"], "A.tif", "the photo left is no longer the canvas's own");
    // A walk in the editor stands on the preview of the photo walked to, read ahead as a neighbour, never on the photo left.
    let walked = root.state("walked");
    assert_eq!((&walked["photo"], &walked["stand_in"], &walked["selected"]), (&json!("B.tif"), &json!("read"), &json!([1])), "{walked}");
    // Twin: holding the photo left, as a walk did before, would lay the opening's preview alone.
    assert_eq!(walked["stood"], json!(["read", "read"]));
    let rested = root.state("rested");
    assert!(rested["stand_in"].is_null() && rested["canvas_photo"] == "B.tif", "B's render dissolved over its preview: {rested}");
}

#[test]
fn from_the_gallery_the_preview_read_on_a_press_flies_from_its_tile_and_no_tile_stands_on_the_canvas() {
    let root = Root::new("flight-preview");
    common::roll(&root, &["A.tif", "B.tif", "C.tif", "D.tif", "E.tif"]);
    // B is pressed, its preview read ahead; E, among none of B's neighbours, is opened straight from the selection.
    let steps = [
        "wait 3000", "click tile-1 0.5 0.5", "wait 800", "edit", "state flying", "until shown 8000", "wait 1500", "state landed", "back", "wait 1500",
        "select 4", "edit", "state bare", "until shown 8000", "wait 1500", "state bare-landed",
    ];
    common::run(&root, &steps, &[]);

    let flying = root.state("flying");
    assert_eq!((&flying["photo"], &flying["flight"]["picture"], &flying["stood"]), (&json!("B.tif"), &json!("read"), &json!(["read"])), "{flying}");
    assert!(root.state("landed")["flight"]["picture"].is_null(), "the flight lands, the render in its place");
    // Twin: a photo whose preview is not in hand stands on nothing and flies nothing until it lands, its tile laid nowhere.
    let bare = root.state("bare");
    assert_eq!((&bare["photo"], &bare["stand_in"], &bare["flight"]["picture"]), (&json!("E.tif"), &json!(null), &json!(null)), "{bare}");
    assert_eq!(bare["flight"]["armed"], true, "it waits on its preview to fly");
    let kinds = root.state("bare-landed")["stood"].clone();
    assert!(kinds.as_array().is_some_and(|k| !k.is_empty() && k.iter().all(|k| k == "read")), "no tile ever stood: {kinds}");
}

/// The first opening after launch reads its preview before the canvas has ever been laid out, framed as the photo is.
#[test]
fn the_first_opening_stands_on_its_preview_framed_as_the_photo_is() {
    let root = Root::new("first-framed");
    let frames = common::roll(&root, &["A.tif"]);
    let mut s = common::sidecar(&frames[0]);
    s.geometry.crop = oni_settings::cg::Rect { x: 0.0, y: 0.0, width: 0.5, height: 1.0 };
    oni_settings::sidecar::write(&s, &frames[0], oni_settings::sidecar::WriteOptions::default()).unwrap();
    common::run(&root, &["wait 2000", "select 0", "edit", "until standing 3000", "state first"], &[]);

    let first = root.state("first");
    // The 96 × 64 scan cropped to its left half, read whole: never a single pixel read at an unlaid canvas's side.
    assert_eq!(first["flight"]["stand_size"], json!([48.0, 64.0]), "{first}");
    // Twin: the file's own shape, unframed, is not what it stands on.
    assert_ne!(first["flight"]["stand_size"], json!([96.0, 64.0]));
}
