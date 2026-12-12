//! A digital photo's Film and Paper menus show the line under the hand unwritten and write only a pick; the gallery's
//! sheet picks a roll's stock by brand and words; De-dust lays its corrections as tiles, the hand on one showing it alone.

use crate::common::{self, Root, number};
use serde_json::Value;

/// The key of the film whose name holds `name`.
fn film(name: &str) -> &'static str {
    let found = oni_settings::VirtualStock::all().into_iter().find(|v| v.name().contains(name) && v.entry().offered());
    found.map(|v| v.key()).unwrap_or_else(|| panic!("no film named {name}"))
}

fn typed(words: &str) -> Vec<String> {
    words.chars().map(|c| format!("stroke {}", if c == ' ' { "space".to_string() } else { c.to_string() })).collect()
}

#[test]
fn a_film_under_the_hand_shows_on_the_photo_unwritten_and_only_a_pick_of_another_writes() {
    let root = Root::new("film-menu");
    let photo = root.scans().join("A.tif");
    oni_fixtures::tiff::plain_tiff(&photo, 96, 64, 0.6);
    let (portra, neutral) = (film("Portra 800"), oni_settings::VirtualStock::NEUTRAL.key());
    let line = |key: &str| format!("film-stock-{key}");
    let mut steps: Vec<String> = ["wait 2000", "prepare digital", "wait 1500", "edit", "wait 3000", "state opened", "click film-change 0.5 0.5", "wait 800", "state dropped"]
        .map(String::from)
        .to_vec();
    steps.extend(typed("portra"));
    steps.extend(["wait 600".into(), "state sought".into(), format!("hover {} 0.5 0.5", line(portra)), "wait 3000".into(), "state lit".into()]);
    steps.extend(["stroke escape", "wait 2500", "state closed", "click film-change 0.5 0.5", "wait 800"].map(String::from));
    steps.extend([format!("click {} 0.5 0.5", line(neutral)), "wait 1500".into(), "state same".into()]);
    steps.extend(["click film-change 0.5 0.5".into(), "wait 800".into()]);
    steps.extend(typed("portra"));
    steps.extend(["wait 600".into(), format!("click {} 0.5 0.5", line(portra)), "wait 2500".into(), "state picked".into()]);
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let menu = |n: &str| root.state(n)["stock_menu"].clone();
    let (opened, dropped, lit) = (menu("opened"), menu("dropped"), menu("lit"));
    assert_eq!((opened["own_film"].as_str(), opened["list"].clone()), (Some(neutral), Value::Null), "a new digital photo stands on the neutral film");
    let canister = number(&root.state("opened")["probes"]["stock-canister"][3]);
    assert_eq!(canister, 32.0, "the film's canister at a kit piece's side, leaving its name the card's room");
    assert_ne!(canister, 64.0, "twin: the canister drawn large would cut the film's name short");
    assert_eq!(dropped["list"], "film.stock", "Change drops the films");
    assert!(number(&menu("sought")["laid"]) >= 1.0 && number(&menu("sought")["laid"]) < number(&dropped["laid"]), "the words leave fewer films");
    assert_eq!((lit["lit"].as_str(), lit["shown_film"].as_str()), (Some(portra), Some(portra)), "the film under the hand is what renders");
    assert_eq!((lit["own_film"].as_str(), &lit["revision"]), (Some(neutral), &dropped["revision"]), "and nothing of it is written");
    assert!(number(&root.state("lit")["renders"]) > number(&root.state("sought")["renders"]), "the lit film renders");
    let closed = menu("closed");
    assert_eq!((closed["list"].clone(), closed["shown_film"].as_str()), (Value::Null, Some(neutral)), "Escape closes the menu, the photo back on its film");
    assert!(number(&root.state("closed")["renders"]) > number(&root.state("lit")["renders"]), "its own look rendered again");
    assert_eq!(menu("same")["revision"], closed["revision"], "the film in use picked writes nothing");
    let picked = menu("picked");
    assert_eq!(picked["own_film"].as_str(), Some(portra), "another picked is the photo's film");
    assert!(number(&picked["revision"]) > number(&closed["revision"]), "twin: a pick of another writes");
    assert_eq!(common::sidecar(&photo).film().map(|f| f.stock.key()), Some(portra), "the sidecar keeps it");
}

#[test]
fn a_paper_under_the_hand_shows_on_the_photo_and_leaving_the_menu_or_escape_puts_the_photo_back() {
    let root = Root::new("paper-menu");
    oni_fixtures::tiff::plain_tiff(&root.scans().join("A.tif"), 96, 64, 0.6);
    let steps = [
        "wait 2000", "prepare digital", "wait 1500", "edit", "wait 3000", "fold Film", "fold Colour", "fold Lighting", "wait 600", "state opened",
        "click choice-tone.paper 0.5 0.5", "wait 800", "state dropped", "hover paper-none 0.5 0.5", "wait 2500", "state lit", "hover settings 0.5 0.5",
        "wait 2000", "state left",
        "keys down", "wait 1500", "state stepped", "keys escape", "wait 2000", "state closed",
    ];
    common::run(&root, &steps, &[]);

    let menu = |n: &str| root.state(n)["stock_menu"].clone();
    let own = menu("opened")["own_paper"].clone();
    assert!(own.is_string() && own != "none", "a new photo prints on a paper: {own}");
    assert_eq!(menu("dropped")["list"], "tone.paper");
    let lit = menu("lit");
    assert_eq!((lit["lit"].as_str(), lit["shown_paper"].as_str(), &lit["own_paper"]), (Some("none"), Some("none"), &own), "ONI Flat shows, unwritten");
    assert_eq!((menu("left")["lit"].clone(), &menu("left")["shown_paper"]), (Value::Null, &own), "the hand gone, no line is lit");
    let stepped = menu("stepped");
    assert!(stepped["lit"].is_string() && stepped["lit"] != own && stepped["shown_paper"] == stepped["lit"], "an arrow lights the next paper: {stepped}");
    let closed = root.state("closed");
    assert_eq!((closed["stock_menu"]["list"].clone(), &closed["stock_menu"]["shown_paper"]), (Value::Null, &own), "Escape closes the menu");
    assert_eq!((closed["editing"].as_bool(), &closed["stock_menu"]["revision"]), (Some(true), &menu("opened")["revision"]), "and stays in the editor, nothing written");
}

/// Return on the Paper menu, which has no words to search, picks the line lit and nothing while none is.
#[test]
fn return_on_the_paper_menu_picks_the_line_lit_and_nothing_while_none_is() {
    let root = Root::new("paper-return");
    oni_fixtures::tiff::plain_tiff(&root.scans().join("A.tif"), 96, 64, 0.6);
    let steps = [
        "wait 2000", "prepare digital", "wait 1500", "edit", "wait 3000", "fold Film", "fold Colour", "fold Lighting", "wait 600", "state opened",
        "click choice-tone.paper 0.5 0.5", "wait 800", "keys enter", "wait 1500", "state returned", "keys down", "wait 600", "state lit", "keys enter",
        "wait 1500", "state picked",
    ];
    common::run(&root, &steps, &[]);

    let menu = |n: &str| root.state(n)["stock_menu"].clone();
    let (own, returned) = (menu("opened")["own_paper"].clone(), menu("returned"));
    assert_eq!((&returned["own_paper"], &returned["list"]), (&own, &Value::from("tone.paper")), "no line lit, Return picks nothing");
    assert_eq!(returned["revision"], menu("opened")["revision"], "and writes nothing");
    // Twin: a line lit by an arrow is what Return picks.
    let lit = menu("lit")["lit"].clone();
    assert!(lit.is_string() && lit != own, "an arrow lights another paper: {lit}");
    assert_eq!(menu("picked")["own_paper"], lit, "Return picks the line lit");
}

#[test]
fn the_sheet_picks_a_rolls_stock_by_brand_and_words_and_done_takes_none_away() {
    let root = Root::new("stock-sheet");
    common::roll(&root, &["A.tif"]);
    let ektar = "kodak-ektar100";
    let opened = ["wait 2000", "select 0", "wait 600", "click info-stock-change 0.5 0.5", "wait 800", "state sheet"];
    let branded = ["click stock-brands 0.5 0.5", "wait 400", "state dropped", "click stock-brands-1 0.5 0.5", "wait 400", "state one"];
    let branded = [&branded[..], &["click stock-brands 0.5 0.5", "wait 400", "click stock-brands-0 0.5 0.5", "wait 400", "state every"]].concat();
    let mut steps: Vec<String> = opened.iter().chain(&branded).map(|s| s.to_string()).collect();
    steps.extend(typed("ektar"));
    steps.extend(["wait 600".into(), "state sought".into(), format!("click stock-card-{ektar} 0.5 0.5"), "wait 1200".into(), "state picked".into()]);
    steps.extend(["click info-stock-change 0.5 0.5", "wait 800", "click stock-sheet-done 0.5 0.5", "wait 600", "state done", "click info-stock-change 0.5 0.5", "wait 800"].map(String::from));
    steps.extend(["state reopened", "keys escape", "wait 600", "state closed"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let sheet = |n: &str| root.state(n)["stock_menu"]["sheet"].clone();
    let every = sheet("sheet");
    assert!(every["brand"].is_null() && number(&every["brands"]) > 1.0, "the sheet opens on every brand: {every}");
    // The brands' picker drops every brand then each; its second line shows the first brand alone.
    let dropped = sheet("dropped");
    assert!(dropped["dropped"] == true && dropped["brand"].is_null(), "the picker drops its brands, none shown yet: {dropped}");
    assert!(every["dropped"] == false && sheet("one")["dropped"] == false, "twin: closed as the sheet opens and once a line is picked");
    assert!(sheet("every")["brand"].is_null(), "the first line shows every brand again");
    let one = sheet("one");
    assert_eq!(one["brand"], every["names"][0], "the line picked names the brand shown");
    let shown = |v: &Value| v["shown"].as_array().map_or(0, Vec::len);
    assert!(shown(&one) < shown(&every) && shown(&one) > 0, "one brand shows fewer stocks");
    assert!(sheet("sought")["shown"].as_array().is_some_and(|s| s.iter().any(|id| id == ektar)), "the words leave Ektar");
    assert!(root.state("picked")["stock_menu"]["list"].is_null(), "a card's key picks and closes the sheet");
    assert!(root.state("done")["stock_menu"]["list"].is_null(), "Done closes it");
    assert_eq!(sheet("reopened")["current"], ektar, "the stock picked is the roll's, Done taking none away");
    assert!(sheet("sheet")["current"] != ektar, "twin: the roll had none of it at first");
    assert!(root.state("closed")["stock_menu"]["list"].is_null(), "Escape closes the sheet");
}

#[test]
fn de_dust_lays_its_corrections_as_tiles_and_the_hand_on_one_shows_it_alone() {
    let root = Root::new("dust-tiles");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "wait 2500", "tab de-dust", "wait 600", "stroke 0.2 0.3 0.25 0.32", "wait 800", "stroke 0.7 0.6 0.72 0.65",
        "wait 600", "until tiles 20000", "until healed 20000", "wait 300", "state tiles", "hover dust-tile-1 0.5 0.3", "wait 600", "state hovered",
        "click dust-remove-1 0.5 0.5", "wait 1200", "state removed",
    ];
    common::run(&root, &steps, &[]);

    let dust = |n: &str| root.state(n)["dust"].clone();
    let tiles = dust("tiles");
    assert_eq!((tiles["numbers"].clone(), number(&tiles["marks"])), (serde_json::json!([1, 2]), 2.0), "two corrections, numbered and ringed: {tiles}");
    assert_eq!(number(&tiles["drawn"]), 2.0, "each tile shows the dust it covers");
    let hovered = dust("hovered");
    assert_eq!((hovered["hovered"].as_u64(), number(&hovered["marks"])), (Some(1), 1.0), "the hand on a tile rings its correction alone");
    assert_eq!(number(&tiles["made"]), 2.0, "each patch made keeps where it was copied from: {tiles}");
    assert_eq!(number(&hovered["sources"]), 2.0, "the hand on a tile rings its source and draws the line to it");
    assert_eq!(number(&tiles["sources"]), 0.0, "twin: no tile under the hand, no source shown");
    assert_eq!(root.state("removed")["corrections"], 1, "its key takes it away");
    assert_eq!(dust("removed")["numbers"], serde_json::json!([1]), "the other keeps its number");
}
