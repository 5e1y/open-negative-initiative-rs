use super::*;

const COLOUR: &str = "https://open-negative-initiative.com/manual/color";

#[test]
fn the_app_asks_a_page_with_app_before_its_anchor_once() {
    assert_eq!(in_app(&format!("{COLOUR}#lighting")), format!("{COLOUR}?app=1#lighting"));
    assert_eq!(in_app(&format!("{COLOUR}?app=1#lighting")), format!("{COLOUR}?app=1#lighting"), "asked once");
    assert_eq!(home(), "https://open-negative-initiative.com/manual?app=1");
    // Twin: after the anchor the site never reads it.
    assert_ne!(in_app(&format!("{COLOUR}#lighting")), format!("{COLOUR}#lighting?app=1"));
}

#[test]
fn a_page_is_asked_in_the_app_s_language() {
    let tone = format!("{COLOUR}#tone");
    assert_eq!(spoken(&tone, Language::English), tone, "English at the root");
    assert_eq!(spoken(&tone, Language::French), "https://open-negative-initiative.com/fr/manual/color#tone");
    assert_eq!(spoken(&tone, Language::Spanish), "https://open-negative-initiative.com/es/manual/color#tone");
    assert_eq!(in_app(&spoken(&tone, Language::French)), "https://open-negative-initiative.com/fr/manual/color?app=1#tone");
    // Twin: the folder stands before the path, never after it, and only on the site's own pages.
    assert_ne!(spoken(&tone, Language::French), format!("{COLOUR}/fr#tone"));
    assert_eq!(spoken("https://example.com/manual", Language::French), "https://example.com/manual");
}

#[test]
fn the_window_keeps_the_manual_and_sends_the_rest_out() {
    assert_eq!(visit(&format!("{COLOUR}?app=1#tone")), Visit::Show);
    assert_eq!(visit("https://open-negative-initiative.com/manual/roll"), Visit::InApp("https://open-negative-initiative.com/manual/roll?app=1".into()));
    assert_eq!(visit("https://open-negative-initiative.com/download"), Visit::Browser);
    assert_eq!(visit("https://example.com/a/page"), Visit::Browser);
    assert_eq!(visit("javascript:alert(1)"), Visit::Refuse);
    assert_eq!(visit("https://open-negative-initiative.com/fr/manual/tone?app=1"), Visit::Show, "a language's manual stays");
    // Twin: a path that only starts like the manual's is another page, in any language.
    assert_eq!(visit("https://open-negative-initiative.com/manualx?app=1"), Visit::Browser);
    assert_eq!(visit("https://open-negative-initiative.com/frmanual?app=1"), Visit::Browser);
    assert_eq!(visit("https://open-negative-initiative.com/de/manual?app=1"), Visit::Browser);
}
