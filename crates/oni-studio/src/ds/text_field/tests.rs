use super::{enters, fitted, floor};

#[test]
fn a_capped_field_takes_what_its_room_leaves_and_counts_characters_not_bytes() {
    let text = "é".repeat(8);
    assert_eq!(fitted(&text, &(8..8), "abcd", Some(10)), "ab", "two characters of room once eight are held");
    assert_ne!(fitted(&text, &(8..8), "abcd", Some(10)), "abc", "twin: a third character would pass the cap");
    assert_eq!(fitted(&text, &(0..4), "abcd", Some(10)), "abcd", "a selection replaced gives its own characters back");
    assert_eq!(fitted(&text, &(0..0), "éé", Some(8)), "", "a full field takes nothing more");
    assert_eq!(fitted(&text, &(0..0), "abcd", None), "abcd", "a field with no cap takes everything");
}

#[test]
fn a_selection_kept_on_a_grown_text_lands_on_a_character() {
    let text = "aé b";
    assert_eq!(floor(text, 2), 1, "inside é, the boundary before it");
    assert_ne!(floor(text, 2), 2, "twin: byte 2 splits é");
    assert_eq!(floor(text, 99), text.len(), "past the end, the end");
}

#[test]
fn a_field_the_focus_comes_back_to_keeps_its_caret_unless_another_was_entered_since() {
    let (mut body, mut lens) = (None, None);
    assert!(enters(&mut body), "first entered, it selects its words");
    assert!(!enters(&mut body), "the window come back to it: its caret kept");
    assert!(enters(&mut lens) && enters(&mut body), "another field entered since: entered anew, it selects them again");
    // Twin: a field never entered is entered anew, whatever the count.
    let mut fresh = None;
    assert!(enters(&mut fresh));
}

#[test]
fn a_field_holding_the_keyboard_lights_its_rim_inside_a_ring_rounded_as_its_face() {
    use super::lines::{Look, dressed, ring_radius};
    use crate::ds::theme::{self, c};
    use gpui::Styled;
    let edge = |look, focused| theme::on_black(|| dressed(gpui::div(), look, focused, 1).style().border_color);
    let rim = Some(theme::on_black(|| c(theme::FIELD_RIM)));
    assert_eq!((edge(Look::Box, true), edge(Look::Well, true)), (rim, rim), "the rim, not the accent, lights its edge");
    assert_ne!(edge(Look::Box, false), rim, "twin: at rest its edge is not lit");
    assert_eq!((ring_radius(Look::Box), ring_radius(Look::Well)), (Some(theme::radius_badge()), Some(theme::radius_card())));
    assert_eq!(ring_radius(Look::Read), None, "a field read takes no ring");
}
