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

/// Frame `i`'s top in the state `n` wrote, none where it is not laid.
fn top(root: &Root, n: &str, i: usize) -> Option<f64> {
    root.state(n)["probes"][&format!("wrapped-frame-{i}")][1].as_f64()
}

#[test]
fn nothing_moves_the_story_while_its_cards_are_taken_and_escape_drops_them_unwritten() {
    let root = Root::new("wrapped-taking");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 500", "wrapped 0", "wait 1500", "keys space", "wrapped 1", "wait 800", "state before", "click save-all 0.5 0.5", "wait 60",
        "keys down", "keys space", "state during", "wait 4000", "state after", "click save-all 0.5 0.5", "wait 60", "keys escape",
        "wait 3000", "state dropped",
    ];
    common::run(&root, &steps, &[("ONI_TODAY", "2026-12")]);
    let (before, during, after) = (root.state("before")["wrapped"].clone(), root.state("during")["wrapped"].clone(), root.state("after")["wrapped"].clone());
    assert!(before["at"] == 1 && before["paused"] == true, "on the second scene, paused: {before}\n{}", root.said());
    assert!(during["sharing"] == true && during["at"] == 1 && during["paused"] == true, "no key moves a story taking its cards: {during}");
    assert!(after["sharing"] == false && after["at"] == 1 && after["paused"] == true, "the story back where it stood: {after}");
    assert!(after["said"].as_str().is_some_and(|s| s.contains("cards saved")), "{after}");
    // The gate shows the scene the story stands on, as before the cards; twin: the next frame stands elsewhere.
    assert_eq!(top(&root, "after", 1), top(&root, "before", 1), "the scene shown in the gate");
    assert_ne!(top(&root, "before", 2), top(&root, "before", 1));
    let folder = root.support().with_file_name("Home").join("Downloads").join("ONI Wrapped 2026");
    let cards: Vec<_> = std::fs::read_dir(&folder).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    assert_eq!(cards.len() as u64, after["count"].as_u64().unwrap_or(0), "every card written: {cards:?}");
    let card = image::open(&cards[0]).unwrap_or_else(|e| panic!("a card: {e}"));
    assert_eq!((card.width(), card.height()), (1080, 1920));
    // Escape while cards are taken closes the story and writes none of them: each file is as the first save left it.
    assert_eq!(root.state("dropped")["overlays"]["wrapped"], false);
    let written = std::fs::metadata(root.state_file("after")).and_then(|m| m.modified()).unwrap_or(std::time::SystemTime::UNIX_EPOCH);
    let later: Vec<_> = cards.iter().filter(|c| std::fs::metadata(c).and_then(|m| m.modified()).is_ok_and(|t| t > written)).collect();
    assert!(later.is_empty(), "cards written after Escape: {later:?}");
}

#[test]
fn a_year_shown_again_while_nothing_moved_is_told_unread_and_read_again_once_a_photo_moves() {
    let root = Root::new("wrapped-again");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 500", "wrapped 0", "wait 1500", "state first", "keys escape", "wait 200", "wrapped 0", "wait 1000", "state again", "keys escape",
        "select 0", "medal 1", "wait 800", "wrapped 0", "wait 1500", "state moved",
    ];
    common::run(&root, &steps, &[("ONI_TODAY", "2026-12")]);
    let reads = |n: &str| root.state(n)["wrapped"]["reads"].as_u64().unwrap_or_else(|| panic!("{n}: {}\n{}", root.state(n)["wrapped"], root.said()));
    assert_eq!(reads("first"), 1);
    assert_eq!(reads("again"), 1, "nothing moved: the year told again unread");
    assert!(root.state("again")["wrapped"]["count"].as_u64().is_some_and(|n| n >= 2), "and told: {}", root.state("again")["wrapped"]);
    // Twin: a medal given moves the rows, and the year is read again.
    assert_eq!(reads("moved"), 2);
}

#[test]
fn the_welcome_reads_ahead_the_year_its_gift_tells_which_then_comes_unread() {
    let root = Root::new("wrapped-ahead");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 500", "state launched", "welcome", "wait 1500", "state ahead", "wrapped 0", "wait 600", "state told"];
    common::run(&root, &steps, &[("ONI_TODAY", "2026-12")]);
    let reads = |n: &str| root.state(n)["wrapped"]["reads"].as_u64().unwrap_or_else(|| panic!("{n}: {}\n{}", root.state(n)["wrapped"], root.said()));
    // Twin: a scripted launch reads nothing by itself.
    assert_eq!(reads("launched"), 0);
    assert!(reads("ahead") == 1 && root.state("ahead")["overlays"]["wrapped"] == false, "read under the welcome, not shown");
    assert_eq!(reads("told"), 1, "the gift tells the year read ahead");
    assert!(root.state("told")["wrapped"]["count"].as_u64().is_some_and(|n| n >= 2), "{}", root.state("told")["wrapped"]);
}

#[test]
fn a_photo_filling_its_card_is_developed_to_the_card_s_shape_before_its_card_is_taken() {
    let root = Root::new("wrapped-developed");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = ["wait 500", "wrapped 0", "wait 2500", "state told", "click save-card 0.5 0.5", "wait 2000", "state saved"];
    common::run(&root, &steps, &[("ONI_TODAY", "2026-12")]);
    let told = root.state("told")["wrapped"].clone();
    let kinds: Vec<String> = serde_json::from_value(told["kinds"].clone()).unwrap_or_default();
    let developed: Vec<(usize, usize, u64, u64)> = serde_json::from_value(told["developed"].clone()).unwrap_or_default();
    assert!(told["owed"] == 0 && !developed.is_empty(), "every photo developed: {told}\n{}", root.said());
    let card = |i: usize| matches!(kinds[i].as_str(), "Title" | "Hero" | "Summary");
    let (filling, whole): (Vec<_>, Vec<_>) = developed.iter().partition(|(i, ..)| card(*i));
    assert!(!filling.is_empty(), "a scene fills its card: {told}");
    // A card is 1080 by 1920: its photo is cut to that shape, whole points rounded.
    assert!(filling.iter().all(|(_, _, w, h)| (w * 1920).abs_diff(h * 1080) <= 1920), "cut to the card's middle: {filling:?}");
    // Twins: none is the photo uncut, three by two as its thumbnail; a photo laid whole keeps that shape.
    assert!(filling.iter().all(|(_, _, w, h)| w * 2 != h * 3), "{filling:?}");
    assert!(whole.iter().all(|(_, _, w, h)| w * 2 == h * 3), "a print or a wall keeps the photo's shape: {told}");
    assert!(root.state("saved")["wrapped"]["said"].as_str().is_some_and(|s| s.contains("1 card saved")), "{}", root.state("saved")["wrapped"]);
}
