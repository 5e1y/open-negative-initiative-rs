//! A column folded beside the photo floats: its edge peeks out as the pointer nears the card's side, the whole column
//! slides back over the card where the pointer meets that edge, and goes back once the pointer returns to the photo.

use crate::common::{self, Root};
use serde_json::Value;

fn panel(state: &Value) -> &Value {
    &state["floating"]["panel"]
}

fn out(state: &Value) -> f64 {
    panel(state)["out"].as_f64().unwrap_or(-1.0)
}

#[test]
fn a_folded_panel_peeks_slides_back_over_the_card_and_goes_back() {
    let root = Root::new("floating");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "state beside",
        "click panel-toggle 0.5 0.5",
        "wait 600",
        "hover card 0.3 0.5",
        "wait 400",
        "state folded",
        "hover edge-panel -2 0.5",
        "wait 500",
        "state peek",
        "hover edge-panel 0.5 0.5",
        "wait 600",
        "state out",
        "hover card 0.3 0.5",
        "wait 400",
        "state back",
    ];
    common::run(&root, &steps, &[]);
    let (beside, folded, peek, revealed, back) = (root.state("beside"), root.state("folded"), root.state("peek"), root.state("out"), root.state("back"));
    assert_eq!(panel(&beside)["floats"], false, "beside the card, the panel is no float: {}", beside["floating"]);
    assert!(panel(&folded)["floats"] == true && out(&folded) == 0.0, "folded, it waits out of sight: {}", folded["floating"]);
    assert!(panel(&peek)["peeking"] == true && out(&peek) == 16.0, "near the side its edge peeks out: {}", peek["floating"]);
    assert!(panel(&revealed)["revealed"] == true && out(&revealed) == 358.0, "the pointer on the edge slides it out whole: {}", revealed["floating"]);
    assert!(panel(&back)["revealed"] == false && out(&back) == 0.0, "back on the photo, it goes at once: {}", back["floating"]);
    // Twin: the panel out whole stands well past the peek, so a column that only peeked fails the reveal.
    assert_ne!(out(&peek), out(&revealed));
}

/// The pointer meeting the panel's edge straight from the photo slides it out before it ever lies under the pointer:
/// back on the photo past it, it goes, though it never heard the pointer leave it.
#[test]
fn a_panel_met_at_its_edge_and_never_entered_goes_back_on_the_photo() {
    let root = Root::new("floating-met");
    common::roll(&root, &["A.tif", "B.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "click panel-toggle 0.5 0.5",
        "wait 600",
        "hover card 0.3 0.5",
        "wait 400",
        "hover edge-panel 0.5 0.5",
        "hover card 0.3 0.5",
        "wait 600",
        "state back",
        "hover edge-panel 0.5 0.5",
        "wait 600",
        "state stays",
    ];
    common::run(&root, &steps, &[]);
    let (back, stays) = (root.state("back"), root.state("stays"));
    assert!(panel(&back)["revealed"] == false && out(&back) == 0.0, "past it on the photo, it goes: {}", back["floating"]);
    // Twin: the same edge met with the pointer kept there slides the panel out whole.
    assert!(panel(&stays)["revealed"] == true && out(&stays) == 358.0, "{}", stays["floating"]);
}
