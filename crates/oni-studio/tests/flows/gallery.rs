//! The gallery's flows: a medal laid from the selection or a tile's own keys, the filter and Select All under it, the tile size kept,
//! a roll prepared as a digital one, a file that cannot be decoded said on a card rather than a crash, and the editor's strip by roll.

use crate::common::{self, Root, number};

#[test]
fn a_medal_is_laid_kept_and_filtered_on() {
    let root = Root::new("medals");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "state before", "select 1", "medal 1", "wait 800", "state medalled", "filter", "wait 500", "state filtered"];
    common::run(&root, &steps, &[]);

    assert!(root.state("before")["medals"].as_object().is_none_or(|m| m.values().all(|v| v == "None")), "twin: no medal at first");
    let medalled = root.state("medalled");
    assert_eq!(medalled["medals"]["B.tif"], "Gold", "{}", medalled["medals"]);
    assert_ne!(medalled["medals"]["A.tif"], "Gold", "twin: the photo not selected keeps none");
    assert!(root.state("filtered")["filter"].is_string(), "⌃L filters on the medal");
    assert_eq!(common::loaded(&frames[1]).label, oni_settings::Medal::Gold, "the sidecar keeps the medal");
}

#[test]
fn the_filter_keeps_one_body_s_photos_and_lets_them_go_in_one_pick() {
    let root = Root::new("gear-filter");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    for (f, body) in frames.iter().zip(["Leica M6", "Nikon FM2"]) {
        let mut s = common::sidecar(f);
        s.film = Some(oni_settings::Film { camera_body: Some(body.into()), ..oni_settings::Film::new("Trip") });
        oni_settings::sidecar::write(&s, f, oni_settings::sidecar::WriteOptions::default()).unwrap();
    }
    let steps = ["wait 2000", "context filter", "state menu", "context pick 5", "wait 300", "state kept", "context filter", "context pick 5", "wait 300", "state all"];
    common::run(&root, &steps, &[]);

    let lines = root.state("menu")["popup"].clone();
    assert_eq!(lines, serde_json::json!(["All Photos", "Gold", "Silver", "Bronze", "Camera", "Leica M6", "Nikon FM2"]), "{}", root.said());
    let kept = root.state("kept");
    assert_eq!(kept["shown_photos"], serde_json::json!(["A.tif"]), "a body picked keeps its photos alone");
    assert_eq!(kept["filter_face"], "Leica M6");
    // Twin: the same line picked again lets the body go.
    assert_eq!(root.state("all")["shown_photos"], serde_json::json!(["A.tif", "B.tif"]));
}

#[test]
fn a_tile_s_own_medal_key_rates_that_photo_alone_and_a_second_press_takes_it_off() {
    let root = Root::new("tile-medals");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "select 0", "hover tile-2 0.5 0.5", "wait 300", "click tile-2-medal-2 0.5 0.5", "wait 800", "state silver",
        "hover tile-2 0.5 0.5", "click tile-2-medal-2 0.5 0.5", "wait 800", "state off",
    ];
    common::run(&root, &steps, &[]);

    let silver = root.state("silver");
    assert_eq!(silver["medals"]["C.tif"], "Silver", "the hovered tile takes the medal: {}", silver["medals"]);
    assert_ne!(silver["medals"]["A.tif"], "Silver", "twin: the selected photo is not rated");
    assert_eq!(common::loaded(&frames[2]).label, oni_settings::Medal::None, "a second press takes it off");
    assert_eq!(root.state("off")["medals"]["C.tif"], "None", "the tile shows it off");
}

#[test]
fn a_tile_s_medal_key_lays_its_medal_once_let_go_on_it() {
    let root = Root::new("tile-medal-release");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "hover tile-2 0.5 0.5", "wait 300", "hold-on tile-2-medal-2 0.5 0.5 0.5 0.5", "wait 300", "state held", "let-go", "wait 800",
        "state laid", "hover tile-1 0.5 0.5", "wait 300", "hold-on tile-1-medal-1 0.5 0.5 0.5 -4", "wait 300", "let-go", "wait 800", "state slid",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("held")["medals"]["C.tif"], "None", "a key held down lays nothing yet\n{}", root.said());
    assert_eq!(root.state("laid")["medals"]["C.tif"], "Silver", "let go on it, it lays its medal");
    assert_eq!(common::loaded(&frames[2]).label, oni_settings::Medal::Silver);
    assert_eq!(root.state("slid")["medals"]["B.tif"], "None", "a press slid off the key lays none");
    assert_eq!(common::loaded(&frames[1]).label, oni_settings::Medal::None, "and writes none");
}

#[test]
fn a_roll_never_prepared_is_prepared_as_digital_and_opens() {
    let root = Root::new("prepare");
    let frames: Vec<_> = ["A.tif", "B.tif"].iter().map(|n| root.scans().join(n)).collect();
    for f in &frames {
        oni_fixtures::tiff::plain_tiff(f, 96, 64, 0.8);
    }
    let steps = ["wait 2000", "state unprepared", "prepare digital", "wait 2500", "state prepared", "edit", "wait 3000", "state opened"];
    common::run(&root, &steps, &[]);

    assert!(oni_settings::sidecar::read(&frames[0], false).map_or(true, |l| l.settings.roll_reference.is_none()), "twin: unprepared");
    let opened = root.state("opened");
    assert_eq!(opened["editing"], true, "the prepared photo opens: {opened}");
    assert!(number(&opened["renders"]) >= 1.0, "and renders");
    for f in &frames {
        assert!(common::sidecar(f).mode.is_digital(), "{} prepared as a digital photo", f.display());
    }
}

#[test]
fn a_file_that_cannot_be_decoded_shows_a_card() {
    let root = Root::new("undecodable");
    let broken = root.scans().join("X.tif");
    std::fs::write(&broken, b"II*\0not a tiff at all").unwrap();
    common::prepared(&[&broken]);
    let steps = ["wait 2000", "edit", "wait 3000", "state failed"];
    common::run(&root, &steps, &[]);

    let failed = root.state("failed");
    assert!(failed["failure"].is_string(), "the card names the failure: {failed}");
    assert_eq!(failed["shown"], false, "no picture stands for it");
}

/// A tile that cannot be made counts as done, so the line under the card ends its count rather than stand on it.
#[test]
fn a_tile_that_cannot_be_made_ends_the_thumbnails_count() {
    let root = Root::new("tile-failed");
    common::roll(&root, &["A.tif"]);
    let broken = root.scans().join("X.tif");
    std::fs::write(&broken, b"II*\0not a tiff at all").unwrap();
    common::prepared(&[&broken]);
    common::run(&root, &["wait 4000", "state drawn"], &[]);

    let drawn = root.state("drawn");
    assert!(drawn["load_bar"].is_null(), "the count of thumbnails ends: {}", drawn["load_bar"]);
    // Twin: one tile alone stands, so the count did not end on a tile made for the broken file.
    assert_eq!(drawn["tiles"], 1, "{drawn}");
}

#[test]
fn the_gallery_zooms_by_columns() {
    let root = Root::new("zoom");
    common::roll(&root, &["A.tif", "B.tif"]);
    common::run(&root, &["wait 2000", "state first", "zoom -1", "wait 300", "state smaller", "zoom 1", "wait 300", "state again"], &[]);

    let (first, smaller, again) = (number(&root.state("first")["columns"]), number(&root.state("smaller")["columns"]), number(&root.state("again")["columns"]));
    assert!(smaller > first, "a zoom out lays more, smaller tiles: {first} → {smaller}");
    assert_eq!(again, first, "a zoom in lays the columns back");
}

#[test]
fn the_gallery_s_tile_size_outlasts_the_session() {
    let root = Root::new("zoom-kept");
    common::roll(&root, &["A.tif", "B.tif"]);
    common::run(&root, &["wait 2000", "state first", "zoom -1", "wait 300", "state smaller"], &[]);
    common::run(&root, &["wait 2000", "state relaunched"], &[]);

    let columns = |n: &str| number(&root.state(n)["columns"]);
    assert!(columns("smaller") > columns("first"), "twin: a zoom out lays more columns");
    assert_eq!(columns("relaunched"), columns("smaller"), "the next launch opens on the columns left");
}

#[test]
fn select_all_under_the_medal_filter_picks_what_it_shows_and_export_takes_them() {
    let root = Root::new("filter-select-all");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let out = root.scans().parent().unwrap().join("B.jpg");
    let export = format!("export {}", out.display());
    let steps = ["wait 2000", "keys cmd-a", "wait 300", "state all", "select 1", "medal 3", "wait 500", "filter", "wait 500", "keys cmd-a", "wait 300"];
    let steps: Vec<&str> = steps.into_iter().chain(["state filtered", &export, "wait 300", "until exported 30000"]).collect();
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("all")["selected"], serde_json::json!([0, 1, 2]), "twin: unfiltered, Select All picks every photo");
    assert_eq!(root.state("filtered")["selected"], serde_json::json!([1]), "filtered, it picks the medalled photo alone");
    assert!(out.exists(), "the export writes the photo picked");
    let written: Vec<_> = std::fs::read_dir(out.parent().unwrap()).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "jpg")).collect();
    assert_eq!(written.len(), 1, "and no other");
}

#[test]
fn a_photo_opened_or_walked_to_stands_on_its_tile_until_its_render_dissolves_over_it() {
    let root = Root::new("stand-in");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 3000", "state tiled", "edit", "state opened", "until shown 8000", "wait 600", "state landed", "walk 1", "state stepped", "wait 50", "state walked", "wait 2000", "state rested"];
    common::run(&root, &steps, &[]);

    assert_eq!(number(&root.state("tiled")["tiles"]), 3.0, "every tile drawn first");
    let opened = root.state("opened");
    assert_eq!(opened["stand_in"], "tile", "the photo opens on its tile: {}", opened["stood"]);
    let landed = root.state("landed");
    assert!(landed["stand_in"].is_null() && landed["shown"] == true, "its render dissolved over it: {landed}");
    // The canvas holds the photo open alone, the photo left kept by its walk; twin: before the walk it held A's.
    assert_eq!(landed["canvas_photo"], "A.tif", "twin: {landed}");
    assert_ne!(root.state("stepped")["canvas_photo"], "A.tif", "the photo left is no longer the canvas's own");
    // A walk in the editor stands on the tile of the photo walked to, a TIFF carrying no JPEG, never on the photo left.
    let walked = root.state("walked");
    assert_eq!((&walked["photo"], &walked["stand_in"], &walked["selected"]), (&serde_json::json!("B.tif"), &serde_json::json!("tile"), &serde_json::json!([1])), "{walked}");
    // Twin: holding the photo left, as a walk did before, would lay the opening's tile alone.
    assert_eq!(walked["stood"], serde_json::json!(["tile", "tile"]));
    let rested = root.state("rested");
    assert!(rested["stand_in"].is_null() && rested["canvas_photo"] == "B.tif", "B's render dissolved over its tile: {rested}");
}

#[test]
fn a_digital_roll_prepared_over_its_drawn_tiles_draws_none_again() {
    let root = Root::new("thumbnail-once");
    let names: Vec<String> = (0..8).map(|i| format!("P{i:03}.tif")).collect();
    for (i, n) in names.iter().enumerate() {
        oni_fixtures::tiff::plain_tiff(&root.scans().join(n), 96, 64, 0.2 + 0.07 * i as f32);
    }
    let steps = [
        "wait 3000", "state read", "prepare digital", "wait 300", "prepare digital", "until prepared 20000", "wait 4000", "state prepared",
        "edit", "until shown 8000", "set lighting.exposure 1", "wait 1500", "back", "wait 3000", "state moved",
    ];
    common::run(&root, &steps, &[]);
    let drawn = |n: &str| number(&root.state(n)["drawn"]);
    assert!(drawn("read") >= 8.0, "the read drew the folder: {}", drawn("read"));
    let again = drawn("prepared") - drawn("read");
    assert!(again <= 1.0, "a digital roll prepared over its drawn tiles draws {again} of 8 again");
    // Twin: the open photo's look moved, its tile is drawn again.
    assert!(drawn("moved") > drawn("prepared"), "an edit draws its tile again");
}

#[test]
fn every_tile_an_edit_wrote_is_drawn_again_and_a_photo_walked_from_keeps_none_stale() {
    let root = Root::new("tile-follows");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000", "edit", "until shown 8000", "wait 2500", "state opened", "set lighting.exposure 1", "wait 1500", "state exposed", "tab roll",
        "fold Per-Channel Levels", "wait 1200", "levels 0 white 0.7", "wait 1500", "state levelled", "walk 1", "until shown 8000", "wait 2500",
        "state walked", "set lighting.exposure 1", "walk 1", "until shown 8000", "wait 2500", "state left",
    ];
    common::run(&root, &steps, &[]);
    let drawn = |n: &str| number(&root.state(n)["drawn"]);
    assert_eq!(drawn("exposed") - drawn("opened"), 1.0, "the open photo's edit draws its own tile again at rest\n{}", root.said());
    assert_eq!(drawn("levelled") - drawn("exposed"), 3.0, "the roll's levels wrote its three photos, each tile drawn again");
    // Twin: a walk after the photo rested draws nothing again, so the counts above see each tile a step wrote.
    assert_eq!(drawn("walked"), drawn("levelled"), "a walk with no edit draws no tile");
    assert_eq!(drawn("left") - drawn("walked"), 1.0, "a photo walked from before it rested has its tile drawn again");
}

#[test]
fn an_empty_gallery_says_what_holds_its_photos_back() {
    let root = Root::new("empty-grid");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 2000", "state full", "filter", "wait 300", "state bronze", "trash-view", "wait 300", "state trash"];
    common::run(&root, &steps, &[]);
    // Twin: a gallery showing its photos says nothing.
    assert!(root.state("full")["empty"].is_null(), "photos shown, no empty state");
    assert_eq!(root.state("bronze")["empty"], "No Bronze Photos", "a medal no photo wears names the medal");
    assert_eq!(root.state("trash")["empty"], "ONI Trash Is Empty");
}

#[test]
fn option_command_bracket_hides_the_library_and_shows_it_again() {
    let root = Root::new("library-key");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "keys cmd-alt-[", "wait 300", "state gallery", "edit", "until shown 30000", "state shown", "keys cmd-alt-[", "wait 300", "state hidden",
        "keys cmd-alt-[", "wait 300", "state back",
    ];
    common::run(&root, &steps, &[]);
    // The gallery always lays its library: its menu line is out of reach there.
    assert_eq!(root.state("gallery")["library_hidden"], false, "twin: ⌥⌘[ hides nothing in the gallery\n{}", root.said());
    assert_eq!(root.state("shown")["editing"], true, "the editor opened");
    assert_eq!(root.state("shown")["library_hidden"], false, "twin: the library shows at first");
    assert_eq!(root.state("hidden")["library_hidden"], true, "⌥⌘[ hides it beside the photo, as its key's tip says");
    assert_eq!(root.state("back")["library_hidden"], false, "and shows it again");
}

#[test]
fn the_grid_keys_walk_rows_band_by_band_shift_selects_from_the_anchor_and_select_all_completes_the_bands() {
    let root = Root::new("grid-keys");
    let mut frames = Vec::new();
    for (roll, names) in [("Roll 1", &["A.tif", "B.tif", "C.tif", "D.tif", "E.tif"][..]), ("Roll 2", &["F.tif", "G.tif", "H.tif"][..])] {
        std::fs::create_dir_all(root.scans().join(roll)).unwrap();
        for n in names {
            let f = root.scans().join(roll).join(n);
            oni_fixtures::tiff::linear_tiff(&f, 96, 64, 0.8);
            frames.push(f);
        }
    }
    common::prepared(&frames);
    let steps = [
        "wait 2500", "select 1", "keys down", "state crossed", "keys down", "state short", "keys shift-left", "keys shift-up", "state ranged",
        "select 6", "keys cmd-a", "state band",
    ];
    common::run(&root, &steps, &[]);

    let selected = |n: &str| root.state(n)["selected"].clone();
    // Four columns, the last roll first: Roll 2 lies on row F G H (0 to 2), Roll 1 on A B C D and E (3 to 7).
    assert_eq!(selected("crossed"), serde_json::json!([4]), "a row down from G crosses into the next band in its column: {}", root.said());
    assert_eq!(selected("short"), serde_json::json!([7]), "a row down onto a short row lands on its last cell");
    assert_eq!(selected("ranged"), serde_json::json!([2, 3, 4, 5, 6, 7]), "⇧ adds from the anchor to the tile reached, up across the band");
    assert_eq!(selected("band"), serde_json::json!([3, 4, 5, 6, 7]), "⌘A completes the band the selection touches");
    // Twin: a flat jump of the columns would have landed on C, past the band's edge unseen.
    assert_ne!(selected("crossed"), serde_json::json!([5]));
}

#[test]
fn a_tile_menu_shows_out_of_reach_what_its_photos_cannot_take() {
    let root = Root::new("tile-menu-reach");
    common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = ["wait 2000", "select 0", "keys shift-right", "context tile 1", "state two", "context pick 1", "state kept", "keys escape"];
    let steps = [&steps[..], &["select 2", "context tile 2", "context pick 1", "state one"]].concat();
    common::run(&root, &steps, &[]);
    let two = root.state("two");
    assert_eq!(two["selected"], serde_json::json!([0, 1]), "the menu acts on the selection holding the tile");
    let lines: Vec<&str> = two["popup"].as_array().unwrap().iter().filter_map(|l| l.as_str()).collect();
    assert_eq!(lines.get(1..3), Some(&["Copy Settings…", "Paste Settings (2 photos)"][..]), "Copy stays in its place on two photos: {lines:?}");
    assert!(!root.state("kept")["popup"].is_null(), "Copy Settings… out of reach on two photos: choosing it keeps the menu");
    assert!(root.state("one")["popup"].is_null(), "twin: on one photo Copy Settings… acts and the menu closes");
}

#[test]
fn the_editor_s_strip_heads_each_roll_with_its_own_name_and_count_and_numbers_its_photos_on_it() {
    let root = Root::new("strip-rolls");
    let mut frames = Vec::new();
    for (roll, names) in [("Roll A", &["A.tif", "B.tif", "C.tif"][..]), ("Roll B", &["D.tif", "E.tif"][..])] {
        std::fs::create_dir_all(root.scans().join(roll)).unwrap();
        for n in names {
            let f = root.scans().join(roll).join(n);
            oni_fixtures::tiff::linear_tiff(&f, 96, 64, 0.8);
            frames.push(f);
        }
    }
    common::prepared(&frames);
    common::run(&root, &["wait 2500", "select 3", "edit", "until shown 30000", "state rolls"], &[]);
    let rolls = root.state("rolls");
    let strip = serde_json::json!([
        { "title": "Roll B", "count": 2, "photos": [["D.tif", 1], ["E.tif", 2]] },
        { "title": "Roll A", "count": 3, "photos": [["A.tif", 1], ["B.tif", 2], ["C.tif", 3]] },
    ]);
    assert_eq!(rolls["strip"], strip, "each roll under its own heading, the last first\n{}", root.said());
    assert_eq!((&rolls["photo"], &rolls["place"]), (&serde_json::json!("B.tif"), &serde_json::json!([2, 3])), "the open photo's place on its roll");

    // Twin: a roll's own folder lays one heading over all its photos.
    let one = Root::new("strip-roll");
    common::roll(&one, &["A.tif", "B.tif"]);
    common::run(&one, &["wait 2000", "select 1", "edit", "until shown 30000", "state roll"], &[]);
    let roll = one.state("roll");
    assert_eq!(roll["strip"], serde_json::json!([{ "title": "Scans", "count": 2, "photos": [["A.tif", 1], ["B.tif", 2]] }]), "{}", one.said());
    assert_eq!(roll["place"], serde_json::json!([2, 2]));
}
