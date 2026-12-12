use super::{fitted, floor};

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
