//! My Kit as Slint laid it, against the simulated The Lens DB: the offer and its pair, the browser awaited, the column
//! credited, the sheet's answers two to a row beside the Kit, a card's More walked by the keys, a block sliding shut, its
//! title held over the list.

use crate::common::{self, Root};
use serde_json::Value;

/// A probe's bounds, `[x, y, w, h]`, none where the frame laid none.
fn laid(state: &Value, name: &str) -> Option<[f64; 4]> {
    let b = state["probes"][name].as_array()?;
    Some(std::array::from_fn(|i| b[i].as_f64().unwrap_or(f64::NAN)))
}

#[test]
fn the_kit_is_offered_credited_searched_two_to_a_row_and_its_cards_drop_their_more() {
    let root = Root::new("kit-cards");
    common::roll(&root, &["A.tif"]);
    let takes: Vec<String> = (0..7).map(|i| format!("kit take {i}")).collect();
    // A press on the grid's ground picks no photo, and the Kit takes the roll's column.
    let mut steps = vec!["wait 2000", "click gallery 0.9 0.9", "wait 300", "state out", "kit connect", "wait 500", "state waiting", "kit approve", "wait 2500", "state in"];
    steps.extend(["kit search 0", "kit type nikon", "wait 2500", "state found"]);
    steps.extend(takes.iter().map(String::as_str));
    steps.extend(["wait 300", "scroll kit-sheet-list 300", "wait 300", "state scrolled", "kit done", "wait 2500"]);
    steps.extend(["click kit-body-0-more 0.5 0.5", "wait 400", "state more", "click kit-body-0-more-0 0.5 0.5", "wait 400", "state preferred"]);
    steps.extend(["click kit-bodies-head 0.5 0.5", "wait 120", "state folding", "wait 900", "state folded"]);
    steps.extend(["click kit-lens-0-more 0.5 0.5", "wait 400", "stroke down", "stroke enter", "wait 400", "state keyed"]);
    steps.extend(["click kit-lens-0-more 0.5 0.5", "wait 400", "stroke down", "stroke escape", "wait 400", "state escaped"]);
    steps.extend(["click kit-lens-0-more 0.5 0.5", "wait 400", "kit search 0", "wait 600", "state searching", "kit done", "wait 500"]);
    common::run(&root, &steps, &[("ONI_TLDB", "fake")]);
    let said = root.said();

    let out = root.state("out");
    assert!(laid(&out, "tldb-pair").is_some() && laid(&out, "kit-connect").is_some(), "signed out, the pair over Connect\n{said}");
    let waiting = root.state("waiting");
    assert!(laid(&waiting, "kit-waiting-mark").is_some() && laid(&waiting, "kit-cancel-sign-in").is_some(), "the browser awaited\n{said}");
    let signed = root.state("in");
    assert!(laid(&signed, "kit-credit").is_some() && laid(&signed, "kit-search").is_some(), "the column credited, Search Gear under it");
    assert!(laid(&signed, "tldb-pair").is_none(), "twin: no offer once signed in");

    let found = root.state("found");
    let (a, b) = (laid(&found, "kit-answer-0").expect("a first answer"), laid(&found, "kit-answer-1").expect("a second answer"));
    assert!((a[1] - b[1]).abs() < 1.0 && b[0] > a[0] + a[2], "two answers to a row: {a:?} {b:?}");
    let column = laid(&found, "kit-sheet-credit").expect("the Kit's column beside the search");
    assert!(column[0] > b[0] + b[2], "the column right of the answers: {column:?}");
    assert!(laid(&found, "kit-sheet-mark").is_some() && laid(&found, "kit-suggest-foot").is_some(), "the credit and Suggest at the foot");
    assert!(laid(&found, "kit-sheet-held").is_none(), "twin: no title held while the list rests at its top");
    assert!(laid(&root.state("scrolled"), "kit-sheet-held").is_some(), "a title held once the list moves\n{said}");

    let more = root.state("more");
    let (key, menu) = (laid(&more, "kit-body-0-more").expect("a card's More"), laid(&more, "kit-body-0-more-menu").expect("its menu"));
    assert!((menu[0] + menu[2] - key[0] - key[2]).abs() <= 1.0 && menu[1] >= key[1] + key[3], "dropped under More, right edges aligned");
    assert!(menu[0] < key[0], "twin: the menu is not laid from More's left edge: {menu:?} {key:?}");
    let preferred = root.state("preferred");
    assert!(laid(&preferred, "kit-body-0-more-menu").is_none(), "a line chosen closes the menu");
    let collection: Value = serde_json::from_str(&std::fs::read_to_string(root.support().join("collection.json")).unwrap()).unwrap();
    assert_eq!(collection["default_body"], preferred["kit"]["bodies"][0], "Set as Default made the first body the default");

    let (folding, folded) = (root.state("folding"), root.state("folded"));
    assert!(laid(&folded, "kit-body-0").is_none() && laid(&preferred, "kit-body-0").is_some(), "the bodies' title folds their cards away");
    assert!(laid(&folded, "kit-lens-0").is_some(), "twin: the lenses stay open");
    let lenses = |state: &Value| laid(state, "kit-lenses-head").expect("the lenses' title")[1];
    let (open, sliding, shut) = (lenses(&preferred), lenses(&folding), lenses(&folded));
    assert!(sliding < open && sliding > shut, "the bodies slide shut, the lenses rising through: {open} {sliding} {shut}");
    // Twin: a block dropped at once would have the lenses at their place shut already.
    assert_ne!(sliding, shut);

    let (keyed, escaped) = (root.state("keyed"), root.state("escaped"));
    assert!(laid(&keyed, "kit-lens-0-more-menu").is_none() && laid(&escaped, "kit-lens-0-more-menu").is_none(), "Return and Escape close the menu");
    assert_eq!(keyed["editing"], false, "Return stayed the menu's, no photo opened under it");
    let collection: Value = serde_json::from_str(&std::fs::read_to_string(root.support().join("collection.json")).unwrap()).unwrap();
    assert_eq!(collection["default_lens"], keyed["kit"]["lenses"][0], "↓ then Return chose Set as Default\n{said}");
    // Twin: Escape on the lit Remove Default chose nothing, the default kept.
    assert_ne!(collection["default_lens"], Value::Null);
    assert!(laid(&root.state("searching"), "kit-lens-0-more-menu").is_none(), "a More dropped in the column is gone once the sheet opens");
}

#[test]
fn the_lens_db_gift_offers_connect_then_waits_on_the_browser() {
    let root = Root::new("kit-gift");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 500", "welcome", "wait 3400", "keys escape", "wait 300", "keys enter", "wait 1500", "keys enter", "wait 1500", "keys enter",
        "wait 2000", "state gift",
        "kit connect", "wait 500", "state waiting",
    ];
    common::run(&root, &steps, &[("ONI_TODAY", "2026-12"), ("ONI_TLDB", "fake")]);
    let (gift, waiting) = (root.state("gift"), root.state("waiting"));
    assert!(laid(&gift, "welcome-kit-connect").is_some(), "the gift's Connect keycap\n{}", root.said());
    assert!(laid(&gift, "welcome-kit-cancel").is_none(), "twin: no Cancel before a sign-in runs");
    assert!(laid(&waiting, "welcome-kit-cancel").is_some() && laid(&waiting, "welcome-kit-connect").is_none(), "the browser awaited, Cancel offered");
}
