//! What passes over the window: a notice at the bottom right of its view for its stay, a tip a second after the hand
//! rests on a key at its foot, a help card left of its mark's column, and tabs whose words never move as the pill slides.

use crate::common::{self, Root};
use serde_json::Value;

/// A recorded element's left, top, right and bottom, in window points.
fn edges(state: &Value, name: &str) -> [f64; 4] {
    let b = &state["probes"][name];
    let n = |i: usize| b[i].as_f64().unwrap_or_else(|| panic!("{name} laid: {}", state["probes"]));
    [n(0), n(1), n(0) + n(2), n(1) + n(3)]
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1.0
}

#[test]
fn a_notice_rests_at_its_view_s_bottom_right_and_leaves_after_its_stay() {
    let root = Root::new("notice-life");
    // A photo of a roll never prepared: Edit says to prepare it first, in a notice.
    std::fs::create_dir_all(root.scans()).unwrap();
    oni_fixtures::tiff::linear_tiff(&root.scans().join("A.tif"), 96, 64, 0.8);
    common::run(&root, &["wait 2000", "edit", "wait 600", "state come", "wait 4000", "state half", "wait 4500", "state left"], &[]);

    let come = root.state("come");
    assert!(come["notice"].is_string(), "the notice stands: {}", root.said());
    let ([.., right, bottom], [.., r, b]) = (edges(&come, "card"), edges(&come, "notice"));
    assert!(near(right - r, 24.0) && near(bottom - b, 24.0), "24 pt in from the view's bottom right: {:?}", (right - r, bottom - b));
    assert!(root.state("half")["notice"].is_string(), "halfway through its stay it still stands");
    // Twin: past its stay, unread, it is gone.
    assert!(root.state("left")["notice"].is_null(), "gone after its stay: {}", root.state("left")["notice"]);
}

#[test]
fn a_tip_waits_a_second_under_the_hand_then_stands_at_its_key_s_foot() {
    let root = Root::new("tip-wait");
    common::roll(&root, &["A.tif"]);
    common::run(&root, &["wait 2000", "hover settings 0.5 0.5", "wait 500", "state early", "wait 900", "state shown"], &[]);

    // Twin: the hand has not rested long enough yet.
    assert!(root.state("early")["tip"].is_null(), "no tip half a second in");
    let shown = root.state("shown");
    assert_eq!(shown["tip"], "Settings", "the key's words a second in");
    let ([x, .., bottom], [tx, ty, ..]) = (edges(&shown, "settings"), edges(&shown, "tip"));
    assert!(near(tx, x) && near(ty, bottom + 4.0), "at the key's left edge, 4 pt under its foot: {:?}", (tx - x, ty - bottom));
}

#[test]
fn a_help_card_stands_left_of_its_mark_s_column_and_waits_for_the_hand_crossing() {
    let root = Root::new("help-place");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "select 0", "edit", "until shown 4000", "tab colour", "wait 1000", "state before", "hover help-Lighting 0.5 0.5", "wait 600",
        "state open", "hover settings 0.5 0.5", "wait 150", "state crossing", "wait 800", "state closed",
    ];
    common::run(&root, &steps, &[]);

    assert!(root.state("before")["help"].is_null(), "twin: no card before the hand reaches its mark");
    let open = root.state("open");
    assert_eq!(open["help"], "Lighting", "the mark's card opens at once: {}", root.said());
    let ([_, top, right, bottom], [_, ct, cr, cb], [mark_x, ..]) = (edges(&open, "card"), edges(&open, "help-card"), edges(&open, "help-Lighting"));
    assert!(near(cr, right.min(mark_x) - 8.0), "8 pt left of its mark's column: {cr} against {right}");
    assert!(ct >= top + 7.0 && cb <= bottom - 7.0, "inside the canvas: {:?}", (ct, cb, top, bottom));
    assert_eq!(root.state("crossing")["help"], "Lighting", "it waits for the hand crossing to it");
    assert!(root.state("closed")["help"].is_null(), "the hand gone, it closes");
}

#[test]
fn a_new_film_type_slides_the_pill_and_moves_no_tab() {
    let root = Root::new("tabs-still");
    let a = root.scans().join("A.tif");
    oni_fixtures::tiff::graded_tiff(&a, 96, 64, 0.9);
    common::run(&root, &["wait 2000", "select 0", "wait 600", "state before", "click film-2 0.5 0.5", "wait 600", "state after"], &[]);

    let (before, after) = (root.state("before"), root.state("after"));
    // Twin: the press took another film type, so a tab that did not move is not a press that did nothing.
    assert_ne!(before["prepare_film"], after["prepare_film"], "the press takes another type: {}", root.said());
    for i in 0..4 {
        let tab = format!("film-{i}");
        assert_eq!(edges(&before, &tab), edges(&after, &tab), "{tab} stays where it was");
    }
}
