//! Frames edited together and the pictures beside the canvas: the status line counts the frames together and Compare
//! splits their sheet; the export's lines and the Prepare window's card show each photo rendered at their own size.

use crate::common::{self, Root};
use serde_json::Value;
use std::path::PathBuf;

/// The long side of the gallery's tiles, which a picture rendered at its room's size passes.
const TILE: i64 = 320;

/// `names` written in the roll as LinearRaw TIFFs larger than a tile, prepared or not.
fn large(root: &Root, names: &[&str], prepared: bool) -> Vec<PathBuf> {
    let frames: Vec<PathBuf> = names.iter().map(|n| root.scans().join(n)).collect();
    frames.iter().for_each(|f| oni_fixtures::tiff::linear_tiff(f, 1200, 800, 0.8));
    if prepared {
        common::prepared(&frames);
    }
    frames
}

/// The long side of the picture kept for `name`, none before it lands.
fn picture(state: &Value, name: &str) -> Option<i64> {
    let kept = state["pictures"].as_array()?.iter().find(|p| p[0].as_str().is_some_and(|p| p.ends_with(name)))?.clone();
    Some(kept[1][0].as_i64()?.max(kept[1][1].as_i64()?))
}

#[test]
fn frames_together_are_counted_on_the_status_line_and_compared_from_the_bar() {
    let root = Root::new("sheet-together");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0 1", "edit", "until shown 8000", "wait 1500", "state joined", "click compare 0.5 0.5", "wait 1200", "state compared", "back",
        "wait 800", "select 0", "edit", "until shown 8000", "wait 800", "state alone",
    ];
    common::run(&root, &steps, &[]);

    let joined = root.state("joined");
    assert_eq!((joined["together"].clone(), joined["status"].clone()), (Value::Bool(true), Value::from("2 frames together")), "{joined}");
    assert!(joined["load_bar"].is_null(), "every frame decoded, nothing left to count: {}", joined["load_bar"]);
    assert_eq!(joined["probes"]["profile-chip"][3], 24.0, "the colour-space chip as tall as the band's mini keys");
    let compared = root.state("compared");
    assert!(compared["together"] == true && !compared["split"].is_null(), "the bar's Compare splits the frames together: {}", compared["split"]);
    // Twin: one photo open says its own words, no count of frames together.
    let alone = root.state("alone");
    assert!(alone["together"] == false && alone["status"] != "2 frames together", "{}", alone["status"]);
}

/// A frame whose file cannot be decoded settles the frames together: the load bar ends and the frame is read once, not
/// at every render of the sheet.
#[test]
fn a_frame_together_that_cannot_be_decoded_ends_the_load_bar() {
    let root = Root::new("sheet-together-broken");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    std::fs::write(&frames[2], b"no image").unwrap();
    let steps = ["wait 2000", "select 0 1 2", "edit", "until shown 8000", "wait 2500", "state joined"];
    common::run(&root, &steps, &[]);

    let joined = root.state("joined");
    assert_eq!(joined["together"], true, "{}", root.said());
    assert!(joined["load_bar"].is_null(), "every frame settled, the broken one included: {}", joined["load_bar"]);
    // Twin: the broken frame was tried, so the bar's end is its failure kept, not a frame never read.
    let said = std::fs::read_to_string(root.support().with_file_name("stderr.txt")).unwrap_or_default();
    assert_eq!(said.matches("a frame together:").count(), 1, "the broken frame decoded once: {}", root.said());
}

#[test]
fn the_export_lines_show_each_photo_rendered_at_their_size() {
    let root = Root::new("sheet-export-lines");
    large(&root, &["A.tif", "B.tif"], true);
    let steps = ["wait 2500", "select 0 1", "export-sheet", "wait 5000", "state lines"];
    common::run(&root, &steps, &[]);

    let lines = root.state("lines");
    for name in ["A.tif", "B.tif"] {
        let side = picture(&lines, name).unwrap_or_else(|| panic!("{name} drawn at its line's size: {}\n{}", lines["pictures"], root.said()));
        // Twin: the gallery's tile laid in the line stays at a tile's side.
        assert!(side > TILE && side <= 1600, "{name} rendered past a tile's side, under the export's preview: {side}");
    }
}

#[test]
fn the_prepare_window_card_shows_its_frame_rendered_at_the_cards_size() {
    let root = Root::new("sheet-window-card");
    large(&root, &["A.tif", "B.tif"], false);
    let shot = format!("shot {}", root.support().join("window.png").display());
    let steps = ["wait 2500", "prepare negative", "wait 5000", "state window", &shot];
    common::run(&root, &steps, &[]);

    let window = root.state("window");
    assert_eq!(window["window_step"], true, "Prepare goes on to the window");
    let side = picture(&window, "A.tif").unwrap_or_else(|| panic!("the card's frame drawn at its size: {}\n{}", window["pictures"], root.said()));
    // Twin: the tile stretched over the card keeps a tile's side.
    assert!(side > TILE, "the card's frame rendered past a tile's side: {side}");
    assert!(picture(&window, "B.tif").is_none(), "the frame not shown is not drawn: {}", window["pictures"]);
    // The scan's bright frame stays bright: Prepare reads it framed, never inverted as its export would print it.
    let grey = centre_grey(&root, "window", &window, "prepare-card");
    assert!(grey > 160.0, "the card shows the scan uninverted, its frame light: {grey}");
}

/// The open photo's export line shows the render its export writes, the whole frame at the line's size, as any other
/// line does.
#[test]
fn the_open_photos_export_line_shows_its_render_at_its_size() {
    let root = Root::new("sheet-export-open");
    large(&root, &["A.tif"], true);
    let steps = ["wait 2500", "select 0", "edit", "until shown 8000", "wait 800", "export-sheet", "wait 5000", "state line"];
    common::run(&root, &steps, &[]);

    let line = root.state("line");
    let side = picture(&line, "A.tif").unwrap_or_else(|| panic!("the open photo's line drawn at its size: {}\n{}", line["pictures"], root.said()));
    // Twin: a tile laid in the line stays at a tile's side.
    assert!(side > TILE && side <= 1600, "rendered past a tile's side, under the export's preview: {side}");
}

/// The editor exports the frames together as the gallery's selection: a line each, or one contact sheet at the sheet's
/// size, never the open frame alone sized as the sheet it lands on.
#[test]
fn the_frames_together_export_from_the_editor_each_on_its_line_or_on_one_sheet() {
    let root = Root::new("sheet-export-together");
    large(&root, &["A.tif", "B.tif", "C.tif"], true);
    let steps = [
        "wait 2500", "select 0 1 2", "edit", "until shown 8000", "wait 1500", "export-sheet", "wait 2500", "state apart", "export-set as 1", "wait 3000",
        "state sheet", "export-sheet", "wait 800", "back", "wait 1000", "select 0", "edit", "until shown 8000", "wait 800", "export-sheet", "wait 2500",
        "state alone",
    ];
    common::run(&root, &steps, &[]);

    let rows = |s: &Value| s["export"]["lines"]["rows"].as_array().map_or(0, Vec::len);
    let apart = root.state("apart");
    assert_eq!(rows(&apart), 3, "every frame together on its line: {}\n{}", apart["export"], root.said());
    let sheet = root.state("sheet");
    let size = sheet["export"]["lines"]["sheet"].as_array().and_then(|s| Some((s.first()?.as_f64()?, s.get(1)?.as_f64()?)));
    assert!(size.is_some_and(|(w, h)| w > 2.0 * h), "one sheet, its frames side by side: {}", sheet["export"]["lines"]);
    // Twin: one photo open exports itself alone, no sheet offered.
    let alone = root.state("alone");
    assert!(rows(&alone) == 1 && alone["export"]["lines"]["sheet"].is_null(), "{}", alone["export"]["lines"]);
}

/// A list longer than the pictures kept asks only the lines it shows, so its pictures settle: a line out of sight is
/// never drawn, and none is drawn again while the list rests.
#[test]
fn a_long_export_list_draws_only_the_lines_it_shows_and_settles() {
    let root = Root::new("sheet-export-long");
    let names: Vec<String> = (0..18).map(|i| format!("F{i:02}.tif")).collect();
    large(&root, &names.iter().map(String::as_str).collect::<Vec<_>>(), true);
    let all = format!("select {}", (0..names.len()).map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    let steps = ["wait 3000", &all, "export-sheet", "wait 6000", "state settled", "wait 2500", "state rested"];
    common::run(&root, &steps, &[]);

    let kept = |state: &Value| {
        let mut kept: Vec<String> = state["pictures"].as_array().into_iter().flatten().map(Value::to_string).collect();
        kept.sort();
        kept
    };
    let (settled, rested) = (root.state("settled"), root.state("rested"));
    assert!(picture(&settled, "F00.tif").is_some(), "the first line drawn: {}\n{}", settled["pictures"], root.said());
    assert!(picture(&settled, "F17.tif").is_none(), "the last line, out of sight, never drawn: {}", settled["pictures"]);
    // Twin: a list asking every line evicts and draws again what it keeps, so its pictures never rest.
    assert_eq!(kept(&settled), kept(&rested), "nothing drawn again while the list rests");
}

/// The mean grey, 0 to 255, of the middle fifth of the element `name` laid in `state`, on the shot `shot` taken with it.
fn centre_grey(root: &Root, shot: &str, state: &Value, name: &str) -> f64 {
    let shot = image::open(root.support().join(format!("{shot}.png"))).unwrap_or_else(|e| panic!("{shot} not shot: {e}\n{}", root.said())).to_rgba8();
    let b = &state["probes"][name];
    let [x, y, w, h] = [0, 1, 2, 3].map(|i| b[i].as_f64().unwrap_or_else(|| panic!("{name} laid: {}", state["probes"])));
    let scale = f64::from(shot.width()) / 1600.0;
    let span = |from: f64, to: f64| ((from * scale).round() as u32)..((to * scale).round() as u32);
    let (xs, ys) = (span(x + 0.4 * w, x + 0.6 * w), span(y + 0.4 * h, y + 0.6 * h));
    let pixels: Vec<f64> = ys.flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| shot.get_pixel(x, y)).map(|p| (0..3).map(|c| f64::from(p[c])).sum::<f64>() / 3.0).collect();
    assert!(!pixels.is_empty(), "{name} lays no pixel");
    pixels.iter().sum::<f64>() / pixels.len() as f64
}

/// The colour-space chip stands between the band's library key and its zoom, a gap off each, however narrow the window.
#[test]
fn the_colour_space_chip_narrows_between_the_band_s_keys() {
    let root = Root::new("chip-room");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "edit", "until shown 8000", "wait 800", "state wide", "size 760 700", "wait 1200", "state narrow"];
    common::run(&root, &steps, &[]);
    let edges = |state: &Value, name: &str| {
        let b = &state["probes"][name];
        let n = |i: usize| b[i].as_f64().unwrap_or_else(|| panic!("{name} laid: {}", state["probes"]));
        (n(0), n(0) + n(2))
    };
    let (wide, narrow) = (root.state("wide"), root.state("narrow"));
    let ((chip_left, chip_right), (_, key), (zoom, _)) = (edges(&narrow, "profile-chip"), edges(&narrow, "library-toggle"), edges(&narrow, "canvas-zoom"));
    assert!(chip_left >= key + 8.0 && chip_right <= zoom - 8.0, "the chip keeps a gap off both keys: {:?}", (key, chip_left, chip_right, zoom));
    let width = |state: &Value| edges(state, "profile-chip").1 - edges(state, "profile-chip").0;
    assert!(width(&wide) > width(&narrow), "twin: with room the chip takes its own width: {} against {}", width(&wide), width(&narrow));
}
