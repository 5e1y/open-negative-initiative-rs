//! The palette's table: every surface and ink takes a light value of its own, Slint's, and every colour over a photo,
//! on an instrument's glass or in a file keeps its value in both appearances.

use super::*;

/// The names the light appearance lays anew.
const THEMED: [(&str, Colour); 46] = [
    ("CANVAS", CANVAS),
    ("PANEL", PANEL),
    ("KEYCAP", KEYCAP),
    ("TILE", TILE),
    ("PILL", PILL),
    ("SEPARATOR", SEPARATOR),
    ("TRACK", TRACK),
    ("TEXT", TEXT),
    ("TEXT_SECONDARY", TEXT_SECONDARY),
    ("TEXT_TERTIARY", TEXT_TERTIARY),
    ("SELECTED", SELECTED),
    ("ACCENT", ACCENT),
    ("SELECTION", SELECTION),
    ("WARNING", WARNING),
    ("AWAITED", AWAITED),
    ("DESTRUCTIVE", DESTRUCTIVE),
    ("HAND", HAND),
    ("PRESSED", PRESSED),
    ("ON_FACE", ON_FACE),
    ("FLAT", FLAT),
    ("FACE", FACE),
    ("LATCH", LATCH),
    ("READOUT", READOUT),
    ("SHEET_SCRIM", SHEET_SCRIM),
    ("TIP", TIP),
    ("SOCKET", SOCKET),
    ("RAIL", RAIL),
    ("RAIL_LIT", RAIL_LIT),
    ("TRACK_EDGE", TRACK_EDGE),
    ("WELL_LIP", WELL_LIP.0),
    ("WELL_EDGE", WELL_EDGE),
    ("TABS_SHADE", TABS_SHADE),
    ("NOTCH_INK", NOTCH_INK),
    ("RAISE_EDGE", RAISE_EDGE),
    ("RAISE_LIGHT", RAISE_LIGHT),
    ("RAISE_SHADOW", RAISE_SHADOW),
    ("PLOT_GRID", PLOT_GRID),
    ("MARKER", MARKER),
    ("SCROLL_INK", SCROLL_INK),
    ("CHANNEL_RED", CHANNEL_RED),
    ("CHANNEL_GREEN", CHANNEL_GREEN),
    ("CHANNEL_CYAN", CHANNEL_CYAN),
    ("CHANNEL_YELLOW", CHANNEL_YELLOW),
    ("SHEET", SHEET),
    ("BASE", BASE),
    ("CROP", CROP),
];

/// The names that keep their value: over a photo, on an instrument's black glass or metal, struck on a medal.
const KEPT: [(&str, Colour); 24] = [
    ("SCREEN", SCREEN),
    ("LCD_INK", LCD_INK),
    ("DIAL_FACE", DIAL_FACE),
    ("DIAL_EDGE", DIAL_EDGE),
    ("DIAL_PRIMARY", DIAL_PRIMARY),
    ("DIAL_INK", DIAL_INK),
    ("SCANLINE", SCANLINE),
    ("SCRIM", SCRIM),
    ("FRAME", FRAME),
    ("GUIDE", GUIDE),
    ("CONTRAST_EDGE", CONTRAST_EDGE),
    ("CONTRAST_IDLE", CONTRAST_IDLE),
    ("CROP_SCRIM", CROP_SCRIM),
    ("WINDOW_INK", WINDOW_INK),
    ("BRUSH_FILL", BRUSH_FILL),
    ("MARK_BADGE", MARK_BADGE),
    ("SHARPEN", SHARPEN),
    ("PRESET_HINT", PRESET_HINT),
    ("MEDAL_INK", MEDAL_INK),
    ("ON_AWAITED", ON_AWAITED),
    ("CHANNEL_MAGENTA", CHANNEL_MAGENTA),
    ("WHITE", WHITE),
    ("BLACK", BLACK),
    ("METAL", METAL.0),
];

/// Slint's light values, `tokens.slint`, `theme.slint` and its styles', one per name.
const SLINT: [(&str, Colour, u32); 31] = [
    ("CANVAS", CANVAS, 0xebebebff),
    ("PANEL", PANEL, 0xf5f5f5ff),
    ("KEYCAP", KEYCAP, 0xffffffff),
    ("TILE", TILE, 0xe0e0e0ff),
    ("PILL", PILL, 0xffffffff),
    ("TEXT", TEXT, 0x1b1b1bff),
    ("TEXT_TERTIARY", TEXT_TERTIARY, 0x00000091),
    ("ACCENT", ACCENT, 0x007affff),
    ("AWAITED", AWAITED, 0xff9500ff),
    ("WARNING", WARNING, 0xb05600ff),
    ("DESTRUCTIVE", DESTRUCTIVE, 0xc4262eff),
    ("HAND", HAND, 0x0000000a),
    ("PRESSED", PRESSED, 0x00000017),
    ("FLAT", FLAT, 0xecececff),
    ("FACE", FACE, 0xecececff),
    ("ON_FACE", ON_FACE, 0xd6d6d6ff),
    ("LATCH", LATCH, 0x34c759ff),
    ("SELECTION", SELECTION, 0xb3d7ffff),
    ("READOUT", READOUT, 0xebebebff),
    ("SHEET_SCRIM", SHEET_SCRIM, 0x00000047),
    ("SOCKET", SOCKET, 0x00000026),
    ("RAIL", RAIL, 0x00000021),
    ("RAIL_LIT", RAIL_LIT, 0x00000047),
    ("RAISE_EDGE", RAISE_EDGE, 0x00000014),
    ("RAISE_SHADOW", RAISE_SHADOW, 0x0000001a),
    ("SHEET", SHEET, 0xc7690eff),
    ("BASE", BASE, 0xc76c00ff),
    ("CROP", CROP, 0x17937cff),
    ("DUST", DUST, 0x8e6fdfff),
    ("COMPARE", COMPARE, 0xd15791ff),
    ("CHANNEL_CYAN", CHANNEL_CYAN, 0x32ade6ff),
];

fn themed((name, colour): (&str, Colour)) -> Result<(), String> {
    (colour.light != colour.dark).then_some(()).ok_or(format!("{name} keeps its dark {:08x} in the light appearance", colour.dark))
}

fn kept((name, colour): (&str, Colour)) -> Result<(), String> {
    (colour.light == colour.dark).then_some(()).ok_or(format!("{name} turns {:08x} in the light appearance", colour.light))
}

fn slints((name, colour, light): (&str, Colour, u32)) -> Result<(), String> {
    (colour.light == light).then_some(()).ok_or(format!("{name} lays {:08x} in light where Slint laid {light:08x}", colour.light))
}

#[test]
fn every_surface_and_ink_takes_its_light_value_and_every_instrument_keeps_its_own() {
    THEMED.into_iter().try_for_each(themed).unwrap();
    KEPT.into_iter().try_for_each(kept).unwrap();
    // Twins: a panel left dark in light and an LCD ink turned green on its dark glass fail the table.
    assert!(themed(("PANEL", Colour::fixed(PANEL.dark))).is_err());
    assert!(kept(("LCD_INK", Colour::new(LCD_INK.dark, 0x34c759ff))).is_err());
}

#[test]
fn the_light_values_are_slints() {
    SLINT.into_iter().try_for_each(slints).unwrap();
    // Twin: the second accent's orange laid as the warning's words, under AA's 4.5:1 on the panel, fails.
    assert!(slints(("WARNING", Colour::new(WARNING.dark, 0xff9500ff), 0xb05600ff)).is_err());
}

/// The lines that lay a mark over the photo, each found once by its words: a ring, a guide, a badge and its ink.
const OVER_PHOTO: [(&str, &str, &str); 12] = [
    ("dedust/marks.rs", include_str!("../../editor/tools/dedust/marks.rs"), "rounded_full().border_1().border_color("),
    ("dedust/marks.rs", include_str!("../../editor/tools/dedust/marks.rs"), "dash: Some(theme::SOURCE_DASH)"),
    ("compare.rs", include_str!("../../editor/tools/compare.rs"), "let (thick, ink) = if held"),
    ("compare.rs", include_str!("../../editor/tools/compare.rs"), "group_hover(\"split\""),
    ("details_band.rs", include_str!("../../editor/panel/details_band.rs"), "let badge = badge.flex()"),
    ("marks.rs", include_str!("../marks.rs"), "disc.child(icon("),
    ("marks.rs", include_str!("../marks.rs"), "tag.bg(c(OVERLAY))"),
    ("marks.rs", include_str!("../marks.rs"), "let edge = div().absolute().inset(px(STROKE))"),
    ("marks.rs", include_str!("../marks.rs"), "div().absolute().inset_0().rounded(theme::radius_card()).border_2()"),
    ("presets/deck.rs", include_str!("../../presets/deck.rs"), "bg(c(theme::PRESET_HINT))"),
    ("presets/deck.rs", include_str!("../../presets/deck.rs"), "whitespace_nowrap().child(words)"),
    ("library/column.rs", include_str!("../../library/column.rs"), "picture.when(open"),
];

/// The names the light appearance lays anew that `line` lays.
fn themed_in(line: &str) -> Vec<&str> {
    let named = line.split("theme::").skip(1).map(|rest| rest.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).next().unwrap_or(""));
    named.filter(|n| THEMED.iter().any(|(name, _)| name == n)).collect()
}

fn over_photo((file, source, words): (&str, &str, &str)) -> Result<(), String> {
    let lines: Vec<&str> = source.lines().filter(|l| l.contains(words)).collect();
    let [line] = lines[..] else { return Err(format!("{file}: {} lines lay {words:?}", lines.len())) };
    let themed = themed_in(line);
    themed.is_empty().then_some(()).ok_or(format!("{file} lays {themed:?} over the photo: {}", line.trim()))
}

#[test]
fn every_mark_over_the_photo_keeps_its_look_in_both_appearances() {
    OVER_PHOTO.into_iter().try_for_each(over_photo).unwrap();
    // Twins: a ring in the warning's words' ink and a badge's words in the panel's text fail.
    assert!(over_photo(("ring", ".border_1().border_color(c(theme::WARNING))", "border_1()")).is_err());
    assert!(over_photo(("tag", "tag.bg(c(OVERLAY)).text_color(c(theme::TEXT))", "tag.bg")).is_err());
}

#[test]
fn a_black_stage_lays_the_dark_values_whatever_the_interface() {
    assert_eq!(on_white(|| c(PANEL)), hex(PANEL.light).into());
    assert_eq!(on_white(|| on_black(|| c(PANEL))), hex(PANEL.dark).into(), "the stage holds the dark appearance");
    // Twin: once the stage is laid, the appearance around it comes back.
    assert_eq!(on_white(|| (on_black(|| ()), c(PANEL)).1), hex(PANEL.light).into());
}
