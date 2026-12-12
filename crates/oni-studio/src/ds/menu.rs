//! A menu and the picker that drops one: the raised surface its lines lie on, each line with its check or glyph, its
//! words, its note and its chord, lit under the hand or the arrows; and the field, pill or chip a picker shows.

use crate::ds::geom::probe;
use crate::ds::icons::icon;
use crate::ds::theme::{self, c, px};
use gpui::{
    Animation, AnimationExt, AnyElement, BoxShadow, Bounds, Div, ElementId, Hsla, IntoElement, ParentElement, Pixels, SharedString, Size, Stateful,
    Styled, canvas, div, linear_color_stop, linear_gradient, point, prelude::*,
};
use std::cell::Cell;
use std::time::Duration;

/// A menu opening out of its anchor, quick enough that a line is read as it lands.
const POP: Duration = Duration::from_millis(160);
/// How long the pointer rests on a line before its submenu opens or the open one closes, as AppKit's.
pub const SUB_DELAY: Duration = Duration::from_millis(200);

/// One line of a menu: its words, the note under them and the chord after them, its glyph, a check while it holds,
/// a rule above it; out of reach it fades and nothing chooses it, and an opener shows its submenu beside it.
#[derive(Clone, Default)]
pub struct Line {
    pub words: SharedString,
    pub note: Option<SharedString>,
    pub chord: Option<SharedString>,
    pub glyph: Option<&'static str>,
    pub checked: bool,
    pub off: bool,
    pub rule: bool,
    pub opens: bool,
}

impl Line {
    pub fn new(words: impl Into<SharedString>) -> Line {
        Line { words: words.into(), ..Line::default() }
    }

    /// The line's height: a small key's, two with a note under its words.
    pub fn height(&self) -> f32 {
        if self.note.is_some() { theme::MENU_NOTED } else { theme::MINI_KEY }
    }
}

/// The room before every line's words, so they align: a check's while one holds, a glyph's or a medal's once a line
/// names one, none when no line does.
pub fn lead(lines: &[(&Line, bool)]) -> f32 {
    let room = |(l, medal): &(&Line, bool)| match (l.checked, *medal, l.glyph) {
        (_, true, _) => theme::MEDAL_SIZE,
        (_, false, Some(_)) => theme::MENU_GLYPH,
        (true, false, None) => theme::MENU_CHECK,
        _ => 0.0,
    };
    lines.iter().map(room).fold(0.0, f32::max)
}

/// The mark a line wears in its lead: its check while it holds, else its glyph in the secondary ink.
pub fn mark(line: &Line) -> Option<AnyElement> {
    match (line.checked, line.glyph) {
        (true, _) => Some(icon("check", theme::MENU_CHECK, theme::TEXT).into_any_element()),
        (false, Some(g)) => Some(icon(g, theme::MENU_GLYPH, theme::TEXT_SECONDARY).into_any_element()),
        _ => None,
    }
}

/// A line of a menu, `lit` under the hand or the arrows, its mark in a lead `lead` wide; probed as its id.
pub fn entry(id: impl Into<SharedString>, line: &Line, lead: f32, mark: Option<AnyElement>, lit: bool) -> Stateful<Div> {
    let id = id.into();
    let row = div().id(ElementId::Name(id.clone())).relative().h(px(line.height())).px(px(theme::SPACE_SM)).flex().items_center().gap(px(theme::SPACE_SM));
    let row = row.flex_none().rounded(theme::radius_track()).when(lit && !line.off, |d| d.bg(c(theme::MENU_LIT))).when(line.off, |d| d.opacity(theme::DISABLED));
    let lead = (lead > 0.0).then(|| div().w(px(lead)).flex_none().flex().items_center().justify_center().children(mark));
    let words = div().flex().flex_col().flex_1().min_w_0().child(div().whitespace_nowrap().overflow_hidden().text_ellipsis().child(line.words.clone()));
    let note = line.note.clone().map(|n| div().whitespace_nowrap().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(n));
    let chord = if line.opens { Some(SharedString::from("›")) } else { line.chord.clone() };
    let chord = chord.map(|k| div().flex_none().whitespace_nowrap().text_color(c(theme::TEXT_SECONDARY)).child(k));
    row.children(lead).child(words.children(note)).children(chord).child(probe(id.to_string()))
}

/// The rule between a menu's parts.
pub fn divider() -> Div {
    div().my(px(theme::SPACE_XS)).mx(px(theme::SPACE_SM)).h(px(1.0)).flex_none().bg(c(theme::SEPARATOR))
}

/// The raised face a menu's lines lie on: the keycap's grey, a sheen at its top and a shade at its foot, a lit edge
/// round it, a lit line under its top, and the shadow it casts.
pub fn surface(id: impl Into<SharedString>) -> Stateful<Div> {
    let fill = theme::KEYCAP;
    let ground = linear_gradient(180., linear_color_stop(mixed(fill, 1.0, theme::pick(theme::RAISE_SHEEN)), 0.), linear_color_stop(mixed(fill, 0.0, theme::RAISE_SHADE), 1.));
    let cast = BoxShadow { color: c(theme::RAISE_SHADOW), offset: point(px(0.0), px(theme::RAISE_DROP)), blur_radius: px(theme::RAISE_BLUR), spread_radius: px(0.0), inset: false };
    let lit = div().absolute().top(px(1.0)).left(px(theme::SPACE_XS)).right(px(theme::SPACE_XS)).h(px(1.0)).bg(c(theme::RAISE_LIGHT));
    let panel = div().id(ElementId::Name(id.into())).relative().flex().flex_col().p(px(theme::SPACE_XS)).rounded(theme::radius_badge());
    let panel = panel.bg(ground).border_1().border_color(c(theme::RAISE_EDGE)).shadow(vec![cast]).occlude();
    panel.font_family(theme::FAMILY).text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).child(lit)
}

/// A menu coming in, faded in on its first half: `serial` names each opening, so each plays it once.
pub fn fading(menu: impl IntoElement + Styled + 'static, serial: u64) -> impl IntoElement {
    let come = Animation::new(POP).with_easing(gpui::ease_out_quint());
    menu.with_animation(ElementId::Name(format!("menu-come-{serial}").into()), come, |m, t| m.opacity((2.0 * t).min(1.0)))
}

thread_local! {
    static VIEW: Cell<Size<Pixels>> = Cell::new(Size::default());
}

/// The window's size as the menu last saw it, which a submenu turns from.
pub fn view() -> Size<Pixels> {
    VIEW.with(Cell::get)
}

/// An invisible element that keeps the window's size for `view`.
pub fn view_probe() -> impl IntoElement {
    canvas(|_, window, _| VIEW.with(|v| v.set(window.viewport_size())), |_, (), _, _| {}).absolute().size_0()
}

/// Whether a step from `from` to `to` heads into `sub`, inside the cone from `from` to its near corners: the lines it
/// crosses on the way leave the submenu open. `turned` lays the submenu on the menu's left.
pub fn heading(from: (f32, f32), to: (f32, f32), sub: Bounds<Pixels>, turned: bool) -> bool {
    let edge = f32::from(if turned { sub.right() } else { sub.left() });
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let ux = edge - from.0;
    let (up, down) = (f32::from(sub.top()) - from.1, f32::from(sub.bottom()) - from.1);
    let toward = if turned { dx < 0.0 } else { dx > 0.0 };
    toward && (ux * dy - up * dx) * (ux * dy - down * dx) <= 0.0
}

/// The line the arrows reach from `lit` by `by` among `count`: the first or the last from none, held at the ends.
pub fn stepped(lit: Option<usize>, by: isize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match lit {
        None if by > 0 => 0,
        None => last,
        Some(i) => i.saturating_add_signed(by).min(last),
    })
}

/// How a picker shows: a field set in a column as a text field is, a pill on the canvas's ground, or a chip among the
/// mini keys of a band, in their flat face.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Field,
    Pill,
    Chip,
}

/// A face's height, padding across and gap between its words and its chevron.
fn shape(face: Face) -> (f32, f32, f32) {
    match face {
        Face::Field => (theme::WELL, theme::SPACE_MD, theme::SPACE_SM),
        Face::Pill => (theme::MINI_KEY, theme::SPACE_SM, theme::SPACE_SM),
        Face::Chip => (theme::MINI_KEY, theme::SPACE_SM, theme::SPACE_XS),
    }
}

/// A face's ground before the hand: a chip bare at rest, its flat key's face once its menu drops.
fn ground(face: Face, open: bool) -> Option<theme::Colour> {
    match face {
        Face::Field => Some(theme::CANVAS),
        Face::Pill => Some(if open { theme::HAND } else { theme::CANVAS }),
        Face::Chip => open.then_some(theme::KEYCAP),
    }
}

/// Whether the hand's veil lies over a face rather than standing in for its ground, as a pill's does.
fn veiled(face: Face) -> bool {
    face != Face::Pill
}

/// A picker naming `value`, its chevron at its end while it `drops` a menu, its face lit while `open`; probed as `id`,
/// so its menu drops under it at its width.
pub fn picker(id: impl Into<SharedString>, face: Face, value: impl Into<SharedString>, drops: bool, open: bool, enabled: bool) -> Stateful<Div> {
    faced(id.into(), face, value.into(), None, drops, open, enabled)
}

/// A chip naming `value`, its `note` after a middle dot in the secondary ink, which gives way first when its room is short.
pub fn chip(id: impl Into<SharedString>, value: impl Into<SharedString>, note: impl Into<SharedString>, open: bool, enabled: bool) -> Stateful<Div> {
    faced(id.into(), Face::Chip, value.into(), Some(note.into()), true, open, enabled)
}

fn faced(id: SharedString, face: Face, value: SharedString, note: Option<SharedString>, drops: bool, open: bool, enabled: bool) -> Stateful<Div> {
    let (height, pad, gap) = shape(face);
    let corner = match face {
        Face::Field => theme::radius_card(),
        Face::Pill => theme::radius_badge(),
        Face::Chip => theme::radius_track(),
    };
    let field = div().id(ElementId::Name(id.clone())).relative().h(px(height)).px(px(pad)).flex().items_center().gap(px(gap)).rounded(corner);
    let field = field.text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).when(!enabled, |d| d.opacity(theme::DISABLED));
    let field = field.when_some(ground(face, open), |d, g| d.bg(c(g)));
    let field = if veiled(face) {
        // The hand's veil lies over the face it lifts, as a mini key's does: a field's ground, a chip's flat key's face.
        let group = SharedString::from(format!("{id}-face"));
        let veil = div().id(ElementId::Name(group.clone())).absolute().inset_0().rounded(corner);
        let veil = veil.group_hover(group.clone(), |s| s.bg(c(theme::HAND))).group_active(group.clone(), |s| s.bg(c(theme::PRESSED)));
        let lifted = face == Face::Chip;
        field.group(group).when(enabled, |d| d.cursor_pointer().when(lifted, |d| d.hover(|s| s.bg(c(theme::KEYCAP)))).child(veil))
    } else {
        field.when(enabled, |d| d.cursor_pointer().hover(|s| s.bg(c(theme::HAND))).active(|s| s.bg(c(theme::PRESSED))))
    };
    let elided = || div().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis();
    let words = elided().when(note.is_none(), |d| d.flex_1()).child(value);
    let gloss = note.map(|n| [div().flex_none().text_color(c(theme::TEXT_SECONDARY)).child("·"), elided().flex_1().text_color(c(theme::TEXT_SECONDARY)).child(n)]);
    let chevron = (face != Face::Pill || drops).then(|| icon("chevron-down", theme::MENU_CHEVRON, theme::TEXT_SECONDARY));
    field.child(words).children(gloss.into_iter().flatten()).children(chevron).child(probe(id.to_string()))
}

/// `fill` moved `share` of the way toward white (1) or black (0), its alpha kept.
fn mixed(fill: theme::Colour, toward: f32, share: f32) -> Hsla {
    let a = theme::hex(fill.now());
    let m = |v: f32| v + (toward - v) * share;
    gpui::Rgba { r: m(a.r), g: m(a.g), b: m(a.b), a: a.a }.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Bounds, point, size};

    #[test]
    fn the_arrows_walk_the_lines_held_at_the_ends() {
        assert_eq!(stepped(None, 1, 4), Some(0), "down from none lights the first");
        assert_eq!(stepped(None, -1, 4), Some(3), "up from none lights the last");
        assert_eq!(stepped(Some(3), 1, 4), Some(3), "the last stays lit");
        assert_eq!(stepped(Some(0), -1, 4), Some(0));
        assert_eq!(stepped(Some(1), 1, 0), None, "an empty menu lights nothing");
        // Twin: a walk that wrapped round would light the first after the last.
        assert_ne!(stepped(Some(3), 1, 4), Some(0));
    }

    #[test]
    fn a_step_toward_the_submenu_keeps_it_and_one_away_does_not() {
        let sub = Bounds::new(point(gpui::px(200.0), gpui::px(40.0)), size(gpui::px(180.0), gpui::px(120.0)));
        assert!(heading((150.0, 60.0), (160.0, 64.0), sub, false), "a step right and a little down heads into it");
        assert!(!heading((150.0, 60.0), (140.0, 64.0), sub, false), "a step left leaves it");
        assert!(!heading((150.0, 60.0), (151.0, 120.0), sub, false), "a step steeply down runs past its foot");
        // Twin: turned to the left, the same step right leaves it, and one left heads in.
        let left = Bounds::new(point(gpui::px(0.0), gpui::px(40.0)), size(gpui::px(100.0), gpui::px(120.0)));
        assert!(!heading((150.0, 60.0), (160.0, 64.0), left, true));
        assert!(heading((150.0, 60.0), (140.0, 64.0), left, true));
    }

    #[test]
    fn a_chip_is_a_mini_keys_height_bare_at_rest_and_faced_while_its_menu_drops() {
        assert_eq!(shape(Face::Chip), (theme::MINI_KEY, theme::SPACE_SM, theme::SPACE_XS));
        assert_eq!(ground(Face::Chip, false), None, "bare at rest, the band showing through");
        assert_eq!(ground(Face::Chip, true), Some(theme::KEYCAP), "a flat key's face while dropped");
        // Twin: a pill keeps the canvas's ground at rest, so a chip drawn as one would not be bare.
        assert_eq!(ground(Face::Pill, false), Some(theme::CANVAS));
        assert_ne!(shape(Face::Chip), shape(Face::Pill));
    }

    #[test]
    fn a_fields_face_shows_the_hands_veil_over_it_in_either_appearance() {
        let grey = |v: u32| theme::hex(v).r * 255.0;
        let over = |veil: u32, under: f32| under + (grey(veil) - under) * theme::hex(veil).a;
        assert!(veiled(Face::Field) && veiled(Face::Chip) && !veiled(Face::Pill));
        for (rest, hand) in [(theme::CANVAS.dark, theme::HAND.dark), (theme::CANVAS.light, theme::HAND.light)] {
            let shown = over(hand, grey(rest)) - grey(rest);
            assert!(shown.abs() >= 5.0, "the hand on a field shows: {shown} on {rest:08x}");
        }
        // Twin: the veil standing in for the field's ground, over the light panel, lies under a level off its rest.
        assert!((over(theme::HAND.light, grey(theme::PANEL.light)) - grey(theme::CANVAS.light)).abs() < 1.0);
    }

    #[test]
    fn the_lead_takes_the_widest_mark_its_lines_wear() {
        let (plain, checked, glyph) = (Line::new("a"), Line { checked: true, ..Line::new("b") }, Line { glyph: Some("pencil"), ..Line::new("c") });
        assert_eq!(lead(&[(&plain, false)]), 0.0, "no mark, the words start at the edge");
        assert_eq!(lead(&[(&plain, false), (&checked, false)]), theme::MENU_CHECK);
        assert_eq!(lead(&[(&checked, false), (&glyph, false)]), theme::MENU_GLYPH);
        assert_eq!(lead(&[(&plain, true)]), theme::MEDAL_SIZE);
        // Twin: a check alone never takes a glyph's room.
        assert_ne!(lead(&[(&checked, false)]), theme::MENU_GLYPH);
    }
}
