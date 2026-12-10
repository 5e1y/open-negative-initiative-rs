//! WRAPPED's story: December's year marked shown once told, its card copied without the person's clipboard, every card
//! laid out past the last scene, one picked there saved alone.

use crate::common::{self, Root};

#[test]
fn the_year_told_is_december_s_offer_made_and_its_cards_are_copied_laid_out_and_saved_one_by_one() {
    let root = Root::new("wrapped-story");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 500", "wrapped 0", "wait 1500", "state open", "click copy-card 0.5 0.5", "wait 1500", "state copied",
        "wrapped 99", "wait 500", "state board", "click wrapped-card-1 0.5 0.5", "wait 2000", "state saved",
        "wrapped 1", "wait 300", "state closed",
    ];
    common::run(&root, &steps, &[("ONI_TODAY", "2026-12")]);
    let shown = oni_engine::preferences::Preferences::load(&root.support()).value(oni_engine::year::SHOWN_YEAR_KEY).and_then(serde_json::Value::as_i64);
    assert_eq!(shown, Some(2026), "the year told in its December is the offer made, not offered again at a launch");
    let open = root.state("open")["wrapped"].clone();
    assert!(open["count"].as_u64().is_some_and(|n| n >= 2) && open["copied"].is_null(), "the story told, nothing copied yet: {open}\n{}", root.said());
    let copied = root.state("copied")["wrapped"].clone();
    assert_eq!(copied["copied"], 0, "the scene shown's card copied: {copied}");
    assert!(copied["said"].as_str().is_some_and(|s| s.contains("paste")), "said as it goes: {copied}");
    let board = root.state("board")["wrapped"].clone();
    assert_eq!(board["board"], true, "past the last scene every card is laid out: {board}");
    let saved = root.state("saved")["wrapped"].clone();
    assert!(saved["board"] == true && saved["said"].as_str().is_some_and(|s| s.contains("1 card saved")), "one card picked, saved alone: {saved}");
    assert_eq!(root.state("closed")["overlays"]["wrapped"], false, "past the cards the story closes");
}

#[test]
fn a_year_out_of_its_december_is_not_marked_shown() {
    let root = Root::new("wrapped-november");
    common::roll(&root, &["A.tif"]);
    common::run(&root, &["wait 500", "wrapped 0", "wait 1000", "state open"], &[("ONI_TODAY", "2026-11")]);
    let shown = oni_engine::preferences::Preferences::load(&root.support()).value(oni_engine::year::SHOWN_YEAR_KEY).cloned();
    assert!(root.state("open")["overlays"]["wrapped"] == true && shown.is_none(), "twin: November shows the year and makes no offer: {shown:?}");
}
