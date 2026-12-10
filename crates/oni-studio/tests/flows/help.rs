//! A block's "?": its card plays the block's demo over its note, and Learn more asks the manual's section on it.

use crate::common::{self, Root};

#[test]
fn a_help_mark_s_card_asks_the_manual_s_section_on_its_block() {
    let root = Root::new("help-card");
    common::roll(&root, &["A.tif"]);
    let shot = format!("shot {}", root.support().join("card.png").display());
    let steps = [
        "select 0", "edit", "until shown 1", "tab colour", "wait 1000", "click learn-more 0.5 0.5", "wait 300", "state before",
        "hover help-Lighting 0.5 0.5", "wait 1500", &shot, "click learn-more 0.5 0.5", "wait 300", "state learned",
    ];
    common::run(&root, &steps, &[]);
    assert!(root.state("before")["manual"].is_null(), "twin: no card stands before the hand rests on its mark");
    let asked = root.state("learned")["manual"].clone();
    let url = asked.as_str().unwrap_or_else(|| panic!("Learn more asks a page: {asked}\n{}", root.said()));
    assert!(url.ends_with("/manual/color?app=1#lighting"), "the Lighting section, in the app: {url}");
}
