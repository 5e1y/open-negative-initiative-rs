//! What the port brought back: Pass order's chips carried along their hollow, the stock menu keeping its line in view, the
//! presets editor's foot, the Prepared Roll's keycaps, a tile's seal still under the hand and the panel scrolled by a script.

use crate::common::{self, Root, number};
use image::RgbaImage;
use serde_json::Value;

/// How many pixels two shots of a 1600-point window differ by, within the probe `b` grown `by` points each side.
fn differing(a: &RgbaImage, z: &RgbaImage, b: &Value, by: f64) -> usize {
    let scale = f64::from(a.width()) / 1600.0;
    let at = |i: usize, by: f64| ((number(&b[i]) + by) * scale) as u32;
    let (x0, y0, w, h) = (at(0, -by), at(1, -by), at(2, 2.0 * by), at(3, 2.0 * by));
    (x0..x0 + w).flat_map(|x| (y0..y0 + h).map(move |y| (x, y))).filter(|&(x, y)| a.get_pixel(x, y) != z.get_pixel(x, y)).count()
}

/// The probe `name`'s top and bottom, as the state laid it.
fn span(state: &Value, name: &str) -> Option<(f64, f64)> {
    let b = state["probes"][name].as_array()?;
    Some((b[1].as_f64()?, b[1].as_f64()? + b[3].as_f64()?))
}

/// Whether the probe `name` lies whole inside the probe `view`.
fn inside(state: &Value, name: &str, view: &str) -> bool {
    match (span(state, name), span(state, view)) {
        (Some((top, foot)), Some((v_top, v_foot))) => top >= v_top - 0.5 && foot <= v_foot + 0.5,
        _ => false,
    }
}

#[test]
fn a_pass_dragged_along_the_hollow_lands_where_it_is_let_go_and_a_short_drag_moves_nothing() {
    let root = Root::new("pass-reorder");
    for n in ["F1.tif", "F2.tif", "F3.tif"] {
        oni_fixtures::tiff::linear_tiff(&root.scans().join(n), 96, 64, 0.6);
    }
    let steps = [
        "wait 2000", "select 0", "wait 300", "flat passes", "wait 2000", "state read", "drag-on pass-reorder 0.15 0.5 0.85 0.5", "wait 600", "state moved",
        "drag-on pass-reorder 0.5 0.5 0.6 0.5", "wait 600", "state short",
    ];
    common::run(&root, &steps, &[]);

    let order = |n: &str| root.state(n)["prepare"]["order"].as_str().map(str::to_string);
    let read = root.state("read");
    assert!((0..3).all(|i| read["probes"][format!("pass-chip-{i}")].is_array()), "a chip for each band: {}\n{}", read["probes"], root.said());
    // Three files of one light read no order of their own, the roll resting on the first one, blue first.
    let bands: Vec<String> = order("read").unwrap_or_else(|| "B G R".into()).split(' ').map(str::to_string).collect();
    let carried = format!("{} {} {}", bands[1], bands[2], bands[0]);
    assert_eq!(order("moved"), Some(carried.clone()), "the first band carried to the end lands there, the others stepping aside");
    // Twin: a drag shorter than half a chip leaves the band where it was.
    assert_eq!(order("short"), Some(carried));
}

#[test]
fn a_chip_held_lives_no_longer_than_its_hollow_and_moves_nothing_under_it() {
    let root = Root::new("pass-held");
    for n in ["F1.tif", "F2.tif", "F3.tif"] {
        oni_fixtures::tiff::linear_tiff(&root.scans().join(n), 96, 64, 0.6);
    }
    // The button held while the hollow goes, let go elsewhere, then a pointer moving free over the hollow come back.
    let steps = [
        "wait 2000", "select 0", "wait 300", "flat passes", "wait 2000", "state read", "hold-on pass-reorder 0.15 0.5 0.85 0.5", "wait 300",
        "state held", "flat camera", "wait 500", "let-go", "wait 300", "flat passes", "wait 1000", "hover pass-reorder 0.5 0.5", "wait 500",
        "state stray", "drag-on pass-reorder 0.15 0.5 0.85 0.5", "wait 600", "state moved",
    ];
    common::run(&root, &steps, &[]);

    let order = |n: &str| root.state(n)["prepare"]["order"].as_str().map(str::to_string);
    let probe = |n: &str, p: &str, i: usize| number(&root.state(n)["probes"][p][i]);
    let travel = probe("held", "pass-chip-0", 0) - probe("read", "pass-chip-0", 0);
    assert!(travel > probe("read", "pass-chip-0", 2), "the chip held follows the hand: {travel}\n{}", root.said());
    let (read, held) = (probe("read", "pass-shift", 1), probe("held", "pass-shift", 1));
    assert_eq!(held, read, "nothing under the hollow moves while a chip is carried");
    // Twin: one gap more under the hollow, as a follower laid in the column's flow put there, is another place.
    assert_ne!(held, read + 8.0);
    assert_eq!(order("stray"), order("read"), "a hold gone with its hollow lands no move on a pointer moving free");
    // Twin: the same drag let go moves the first band to the end.
    let bands: Vec<String> = order("read").unwrap_or_else(|| "B G R".into()).split(' ').map(str::to_string).collect();
    assert_eq!(order("moved"), Some(format!("{} {} {}", bands[1], bands[2], bands[0])));
}

#[test]
fn a_tile_s_seal_stays_still_under_the_hand() {
    let root = Root::new("seal-still");
    let frames = common::roll(&root, &["A.tif"]);
    let mut s = common::sidecar(&frames[0]);
    s.rgb_passes = Some(oni_settings::frame::RgbPasses { red: "R.tif".into(), green: "G.tif".into(), blue: "B.tif".into(), registration: None });
    oni_settings::sidecar::write(&s, &frames[0], oni_settings::sidecar::WriteOptions::default()).unwrap();
    let shot = |n: &str| root.support().join(format!("{n}.png"));
    let at = |n: &str| format!("shot {}", shot(n).display());
    // The seal lies 8 points in from the tile's bottom right corner, 20 high; the tile's tip says its pass is gone.
    let steps = [
        "wait 2500", "hover card 0.5 0.99", "wait 300", &at("away"), "hover tile-0 0.5 0.4", "wait 1500", &at("tile"), "hover tile-0 0.9 0.88", "wait 300",
        &at("seal"), "state on",
    ];
    common::run(&root, &steps, &[]);

    let on = root.state("on");
    assert_eq!(on["tip"], "Its red pass \u{201c}R.tif\u{201d} is missing beside it.", "the hand rests on the seal\n{}", root.said());
    let read = |n: &str| image::open(shot(n)).unwrap_or_else(|e| panic!("{n} not shot: {e}\n{}", root.said())).to_rgba8();
    let tile = &on["probes"]["tile-0"];
    assert_eq!(differing(&read("tile"), &read("seal"), tile, 8.0), 0, "no light crosses the seal as the hand comes onto it, its tip kept");
    // Twin: the hand come onto the tile, its ring and its tip, is seen.
    assert!(differing(&read("away"), &read("tile"), tile, 48.0) > 0);
}

#[test]
fn the_prepared_roll_s_include_and_move_are_keycaps() {
    let root = Root::new("roll-keycaps");
    common::roll(&root, &["A1.tif", "A2.tif"]);
    oni_fixtures::tiff::linear_tiff(&root.scans().join("A3.tif"), 96, 64, 0.8);
    common::run(&root, &["wait 2500", "select 0", "edit", "until shown 20000", "wait 300", "tab roll", "wait 500", "state roll"], &[]);

    let probes = &root.state("roll")["probes"];
    for key in ["join-roll", "roll-moved"] {
        let high = number(&probes[key][3]);
        assert_eq!(high, 40.0, "{key} stands a keycap's height: {}\n{}", probes[key], root.said());
        // Twin: a flat button's 32 points is another height.
        assert_ne!(high, 32.0);
    }
}

#[test]
fn the_film_menu_opens_from_its_top_keeps_the_line_an_arrow_lights_in_view_and_reopens_on_the_film_in_use() {
    let root = Root::new("film-reveal");
    oni_fixtures::tiff::plain_tiff(&root.scans().join("A.tif"), 96, 64, 0.6);
    let mut steps: Vec<String> = ["wait 2000", "prepare digital", "wait 1500", "edit", "wait 3000", "click film-change 0.5 0.5", "wait 800", "state top"].map(String::from).to_vec();
    steps.extend(["stroke down 40", "wait 800", "state walked", "stroke enter", "wait 2500", "state closed", "click film-change 0.5 0.5", "wait 800", "state reopened"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let offset = |n: &str| number(&root.state(n)["scrollers"]["film-stocks"]["offset"]);
    let line = |key: &Value| format!("film-stock-{}", key.as_str().unwrap_or_default());
    let top = root.state("top");
    let neutral = Value::from(oni_settings::VirtualStock::NEUTRAL.key());
    assert_eq!(offset("top"), 0.0, "the menu opens from its top\n{}", root.said());
    assert!(inside(&top, &line(&neutral), "film-stocks"), "the film in use shows: {}", top["probes"]);
    let walked = root.state("walked");
    let lit = walked["stock_menu"]["lit"].clone();
    assert!(offset("walked") > 0.0 && inside(&walked, &line(&lit), "film-stocks"), "the line lit is brought into view: {lit}");
    // Twin: the first line, scrolled past, lies outside the list's view.
    assert!(!inside(&walked, &line(&neutral), "film-stocks"), "the first film scrolled out of view");
    let closed = root.state("closed");
    let laid = |v: &Value, name: &str| v["probes"][name].is_array();
    assert!(!laid(&closed, &line(&lit)) && !laid(&closed, "film-stocks"), "a closed menu leaves no line laid: {}", closed["probes"]);
    assert_eq!(closed["stock_menu"]["own_film"], lit, "Return picked the film lit");
    let reopened = root.state("reopened");
    assert!(offset("reopened") > 0.0 && inside(&reopened, &line(&lit), "film-stocks"), "it reopens on the film in use");
}

#[test]
fn delete_in_the_presets_editor_asks_on_the_sheet_and_cancel_keeps_the_preset() {
    let root = Root::new("preset-delete-ask");
    common::roll(&root, &["A.tif"]);
    let shot = |n: &str| root.support().join(format!("{n}.png"));
    let at = |n: &str| format!("shot {}", shot(n).display());
    let steps = [
        "wait 2000", "edit", "until shown 4000", "set lighting.contrast 0.4", "preset-save", "wait 400", "preset-name Golden hour", "keys enter",
        "wait 400", "presets", "wait 800", "state open", &at("still"), "hover preset-delete 0.5 0.5", "wait 300", &at("reached"),
        "hover preset-share 0.5 0.5", "wait 1300", "state untold", "hover preset-code 0.5 0.5", "wait 1300", "state told",
        "click preset-delete 0.5 0.5", "wait 600", "state asked", "click ask-cancel 0.5 0.5", "wait 600", "state kept",
    ];
    common::run(&root, &steps, &[]);

    // Delete's word turns red while the hand reaches it, and only then.
    let read = |n: &str| image::open(shot(n)).unwrap_or_else(|e| panic!("{n} not shot: {e}\n{}", root.said())).to_rgba8();
    let key = root.state("open")["probes"]["preset-delete"].clone();
    let red = |img: &RgbaImage| {
        let scale = f64::from(img.width()) / 1600.0;
        let at = |i: usize| (number(&key[i]) * scale) as u32;
        let pixels = (at(0)..at(0) + at(2)).flat_map(|x| (at(1)..at(1) + at(3)).map(move |y| (x, y)));
        pixels.filter(|&(x, y)| matches!(img.get_pixel(x, y).0, [r, g, b, _] if r > 200 && g < 140 && b < 140)).count()
    };
    assert!(red(&read("reached")) > 0, "Delete reached shows its danger");
    // Twin: at rest it shows none.
    assert_eq!(red(&read("still")), 0);
    assert_eq!(root.state("told")["tip"], "Copies the preset as one line of text, to paste in a message.");
    // Twin: a key that tells nothing shows no tip.
    assert!(root.state("untold")["tip"].is_null(), "{}", root.state("untold")["tip"]);

    let open = root.state("open");
    assert!(open["ask"].is_null(), "the editor opens asking nothing\n{}", root.said());
    let right = |b: &Value| number(&b[0]) + number(&b[2]);
    let (card, fields) = (&open["probes"]["presets-card"], open["probes"]["preset-fields"].clone());
    assert!(fields.is_array() && right(&fields) <= right(card) + 0.5, "the fields end inside the card: {fields} in {card}");
    // Twin: a column as wide as the card, beside the list, passes its edge.
    let mut wide = fields.clone();
    wide[2] = card[2].clone();
    assert!(right(&wide) > right(card) + 0.5);
    let asked = root.state("asked");
    assert_eq!(asked["ask"]["title"], "Delete the Preset \u{201c}Golden hour\u{201d}?", "Delete asks on the sheet: {}", asked["ask"]);
    assert_eq!(asked["ask"]["keys"], serde_json::json!(["Cancel", "Delete"]));
    assert!(asked["probes"]["preset-cancel"].is_null(), "no question stands over the editor's keys");
    let kept = root.state("kept");
    assert!(kept["ask"].is_null(), "Cancel puts the sheet away");
    assert_eq!(kept["presets"], serde_json::json!(["Golden hour"]), "and keeps the preset");
    assert_eq!(oni_core::presets::load_shelf(&root.support()).len(), 1, "its file untouched");
}

#[test]
fn a_script_scrolls_the_panel_down_to_its_last_blocks_and_back() {
    let root = Root::new("panel-scroll");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "edit", "until shown 4000", "wait 500", "state top", "scroll blocks-Colour 4000", "wait 600", "state foot", "scroll blocks-Colour -4000", "wait 600", "state back"];
    common::run(&root, &steps, &[]);

    let offset = |n: &str| number(&root.state(n)["scrollers"]["blocks-Colour"]["offset"]);
    assert_eq!(offset("top"), 0.0, "the panel opens on its top\n{}", root.said());
    assert!(root.state("top")["scrollers"]["blocks-Colour"]["overflows"] == true, "its blocks pass the window's foot");
    assert!(offset("foot") > 0.0, "the wheel takes it down");
    // Twin: turned back, it stands on its top again.
    assert_eq!(offset("back"), 0.0);
}
