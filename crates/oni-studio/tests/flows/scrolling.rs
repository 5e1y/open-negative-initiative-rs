//! The overlay scroller, on the panel, the library's tree and the History column: out of sight at rest, lit and
//! widened as the pointer reaches the edge, gone once it leaves, and a press on its track below the knob pages down.

use crate::common::{self, Root};
use serde_json::Value;

fn blocks(state: &Value) -> &Value {
    &state["scrollers"]["blocks-Colour"]
}

fn offset(state: &Value, key: &str) -> f64 {
    state["scrollers"][key]["offset"].as_f64().unwrap_or(-1.0)
}

#[test]
fn the_library_tree_s_scroller_reads_and_moves_the_tree_s_own_scroll() {
    let root = Root::new("scroller-tree");
    let names: Vec<String> = (0..40).map(|i| format!("F{i:02}.tif")).collect();
    common::roll(&root, &names.iter().map(String::as_str).collect::<Vec<_>>());
    let steps = [
        "wait 2000", "edit", "until shown 8000", "wait 900", "hover card 0.5 0.5", "wait 1200", "state rest", "hover archive-tree 0.99 0.5",
        "wait 400", "state near", "click archive-tree 0.99 0.97", "wait 400", "state paged",
    ];
    common::run(&root, &steps, &[]);
    let (rest, near, paged) = (root.state("rest"), root.state("near"), root.state("paged"));
    let tree = |s: &Value| s["scrollers"]["archive-tree"].clone();
    assert!(tree(&rest)["overflows"] == true && tree(&rest)["lit"] == false, "forty photos run past the column, the knob unseen: {}\n{}", rest["scrollers"], root.said());
    assert!(tree(&near)["lit"] == true && tree(&near)["wide"] == true, "on the edge it shows, widened: {}", near["scrollers"]);
    let top = |s: &Value| s["column"]["archive"]["top"].as_f64().unwrap_or(-1.0);
    assert!(offset(&paged, "archive-tree") > 100.0, "a press below the knob pages the tree down: {}", paged["scrollers"]);
    assert_eq!(top(&paged), offset(&paged, "archive-tree"), "the knob moves the tree's own scroll, one and the same");
    // Twin: before the press the tree stood at its top, so the page moved it.
    assert_ne!(top(&rest), top(&paged));
}

#[test]
fn the_history_column_s_scroller_lies_in_its_inset_off_the_keys() {
    let root = Root::new("scroller-history");
    common::roll(&root, &["A.tif"]);
    // Each move past the 0.4 s an edit joins the one before within, so each lays its own step.
    let moves: Vec<String> = (1..=32).map(|i| format!("set lighting.exposure {}", f64::from(i) * 0.05)).collect();
    let mut steps: Vec<&str> = vec!["wait 1500", "edit", "until shown 20000", "history-column", "wait 300"];
    steps.extend(moves.iter().flat_map(|m| [m.as_str(), "wait 450"]));
    steps.extend(["wait 600", "hover card 0.5 0.5", "wait 1200", "state rest", "hover history-steps 0.75 0.5", "wait 400", "state on-keys"]);
    steps.extend(["hover history-steps 0.95 0.5", "wait 400", "state near", "click history-steps 0.95 0.97", "wait 400", "state paged"]);
    common::run(&root, &steps, &[]);
    let column = |n: &str| root.state(n)["scrollers"]["history-steps"].clone();
    assert!(column("rest")["overflows"] == true && column("rest")["lit"] == false, "thirty-two steps run past the column: {}\n{}", column("rest"), root.said());
    assert!(column("near")["lit"] == true && column("near")["wide"] == true, "in the inset it shows: {}", column("near"));
    // Twin: 12 points in, on the keys, the default strip would take the pointer; the column's narrower one leaves it.
    assert_eq!(column("on-keys")["lit"], false, "on the keys the knob stays unseen: {}", column("on-keys"));
    assert!(offset(&root.state("paged"), "history-steps") > 100.0, "a press below the knob pages the steps: {}", column("paged"));
    assert_eq!(offset(&root.state("rest"), "history-steps"), 0.0, "twin: the steps stood at their top before the press");
}

#[test]
fn the_panels_scroller_shows_under_the_hand_and_pages_on_its_track() {
    let root = Root::new("scroller");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "hover card 0.5 0.5",
        "wait 1200",
        "state rest",
        "hover blocks-Colour 0.99 0.5",
        "wait 400",
        "state near",
        "hover card 0.5 0.5",
        "wait 1200",
        "state away",
        "click blocks-Colour 0.99 0.97",
        "wait 400",
        "state paged",
    ];
    common::run(&root, &steps, &[]);
    let (rest, near, away, paged) = (root.state("rest"), root.state("near"), root.state("away"), root.state("paged"));
    assert_eq!(blocks(&rest)["overflows"], true, "the Colour tab's blocks run past the panel: {}", rest["scrollers"]);
    assert_eq!(blocks(&rest)["lit"], false, "at rest the knob is out of sight: {}", rest["scrollers"]);
    assert!(blocks(&near)["lit"] == true && blocks(&near)["wide"] == true, "on the edge it shows, widened: {}", near["scrollers"]);
    assert_eq!(blocks(&away)["lit"], false, "the pointer gone, so is the knob: {}", away["scrollers"]);
    let offset = |s: &Value| blocks(s)["offset"].as_f64().unwrap_or(-1.0);
    assert!(offset(&away) == 0.0 && offset(&paged) > 100.0, "a press below the knob pages down: {} then {}", offset(&away), offset(&paged));
    // Twin: the press reached the scroller alone, so the blocks under the strip took no click and the page moved.
    assert_ne!(offset(&paged), offset(&away));
}

/// Each tab scrolls on its own: the Roll tab opens on its top while the Colour tab, left at its foot, comes back there.
#[test]
fn each_tab_comes_back_where_it_was_scrolled() {
    let root = Root::new("scroller-tabs");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "edit", "until shown 4000", "wait 500", "scroll blocks-Colour 4000", "wait 600", "state down", "tab roll", "wait 900",
        "state roll", "tab colour", "wait 900", "state back",
    ];
    common::run(&root, &steps, &[]);
    let (down, roll, back) = (root.state("down"), root.state("roll"), root.state("back"));
    assert!(offset(&down, "blocks-Colour") > 100.0, "the Colour tab scrolled to its foot: {}\n{}", down["scrollers"], root.said());
    assert_eq!(offset(&roll, "blocks-Roll"), 0.0, "the Roll tab opens on its own top: {}", roll["scrollers"]);
    assert_eq!(offset(&back, "blocks-Colour"), offset(&down, "blocks-Colour"), "back on Colour, where it was left: {}", back["scrollers"]);
    // Twin: one scroll shared by the tabs would read the same offset on both.
    assert_ne!(offset(&roll, "blocks-Roll"), offset(&back, "blocks-Colour"));
}
