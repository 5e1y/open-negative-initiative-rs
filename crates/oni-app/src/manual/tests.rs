use super::*;
use std::path::Path;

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
fn a_mark_opens_its_own_section_by_its_place_and_subject() {
    assert_eq!(of_mark("panel/color_tab.slint", "Lighting"), format!("{COLOUR}?app=1#lighting"));
    // One subject, two marks: each its own section.
    let (column, roll) = (of_mark("info_sidebar.slint", "Film Stock"), of_mark("panel/roll_tab.slint", "Film Stock"));
    assert_eq!(column, "https://open-negative-initiative.com/manual/archive?app=1#film-stock");
    assert_eq!(roll, "https://open-negative-initiative.com/manual/roll?app=1#film-stock");
    let (window, crop) = (of_mark("prepare.slint", "Measuring Window"), of_mark("panel/crop_tab.slint", "Measuring Window"));
    assert!(window.ends_with("/manual/prepare-the-roll?app=1#measuring-window") && crop.ends_with("/manual/crop?app=1#measuring-window"));
    // A mark the table lacks opens the home; twin: a subject alone, out of its place, finds nothing.
    assert_eq!(of_mark("panel/color_tab.slint", "Lightning"), home());
    assert_eq!(of_mark("export.slint", "Lighting"), home());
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

/// The marks of the table whose file holds no mark of that place and subject.
fn unfound(marks: &[(&str, &str)]) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    marks
        .iter()
        .filter(|(source, subject)| {
            let Some(place) = source.strip_prefix(SOURCES) else { return true };
            let text = std::fs::read_to_string(root.join(source)).unwrap_or_default();
            !text.contains(&format!("place: \"{place}\"")) || !text.contains(&format!("@tr(\"{subject}\")"))
        })
        .map(|(source, subject)| format!("{source}: {subject}"))
        .collect()
}

#[test]
fn every_mark_of_the_table_stands_in_its_file() {
    let table: Vec<(&str, &str)> = marks().iter().map(|m| (m.source, m.subject)).collect();
    assert!(table.len() >= 48, "the table read whole: {} marks", table.len());
    assert!(unfound(&table).is_empty(), "marks missing from their files: {:?}", unfound(&table));
    // Twin: a subject its file never shows, or a file that names no place, is seen.
    assert_eq!(unfound(&[("crates/oni-ui/ui/panel/color_tab.slint", "Lightning")]).len(), 1);
    assert_eq!(unfound(&[("crates/oni-ui/ui/panel/parts.slint", "Lighting")]).len(), 1);
}
