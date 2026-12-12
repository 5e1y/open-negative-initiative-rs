//! The studio's design system: a few parts on `theme`'s tokens, from which every screen is built. A key, a row of
//! segments, a switch, a setting and its words; anything else is laid from them.

pub mod theme;
pub mod icons;
pub mod rail;
pub mod plot;
pub mod text_field;
pub mod known_field;
pub mod dropdown;
pub mod geom;
pub mod frame;
pub mod canisters;
pub mod marks;
pub mod menu;
pub mod tabs;
pub mod notice;
pub mod tip;
pub mod motion;
pub mod keycap;
pub mod switch;
pub mod fold;
pub mod scroller;
pub mod ask;

pub use tabs::{segment, segmented, tabs};
pub use tip::{Told, told_last};
pub use keycap::{Height, Tone, button, button_group, cap, key, key_as, key_when, mini, plate, small_key};
pub use switch::switch;
pub use scroller::scrolled;

use crate::ds::geom::probe;
use crate::ds::icons::icon;
use crate::ds::theme::c;
use gpui::{
    Div, FontWeight, InteractiveElement, IntoElement, ParentElement,
    SharedString, Stateful, StatefulInteractiveElement, Styled, div, linear_color_stop, linear_gradient,
    prelude::FluentBuilder,
};
use crate::ds::theme::px;
use gpui::AnyElement;
use std::cell::RefCell;

/// A latch's lamp: dark on its glass, lit while what it latches holds.
pub fn lamp(lit: bool) -> Div {
    let ink = if lit { theme::LATCH } else { theme::TEXT_SECONDARY };
    div().flex_none().size(px(theme::LAMP)).rounded_full().bg(c(if lit { theme::LATCH } else { theme::SCREEN })).border_1().border_color(c(ink))
}

/// A figure the app reports of itself, on the glass every reported figure reads on, dark in either appearance.
pub fn readout(text: impl Into<SharedString>) -> Div {
    let glass = div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XXS)).rounded(theme::radius_track()).bg(c(theme::SCREEN));
    let glass = glass.font_family(theme::FAMILY).text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE));
    glass.text_color(c(theme::LCD_INK)).child(text.into())
}

/// A key of the window's bar: its glyph over its word on no face, the hand's veil under the pointer, lit while on.
pub fn bar_key(id: impl Into<SharedString>, glyph: &str, word: impl Into<SharedString>, enabled: bool, on: bool) -> Stateful<Div> {
    bar_key_inked(id, glyph, word, enabled, on, theme::SELECTED)
}

/// A bar key whose glyph and word take `ink` under the hand, a light red for one that removes.
pub fn bar_key_inked(id: impl Into<SharedString>, glyph: &str, word: impl Into<SharedString>, enabled: bool, on: bool, ink: theme::Colour) -> Stateful<Div> {
    let id = id.into();
    let key = div().id(id.clone()).relative().h(px(theme::BAR_KEY)).min_w(px(theme::BAR_KEY)).px(px(6.0)).flex().flex_col().items_center().justify_center();
    let face = div().flex().flex_col().items_center().gap(px(theme::SPACE_XXS)).when(!enabled, |d| d.opacity(theme::DISABLED));
    let glyph = icon(glyph, theme::ICON, theme::SELECTED).when(enabled, |g| g.group_hover(id.clone(), move |s| s.text_color(c(ink))));
    let word: SharedString = word.into();
    let words = (!word.is_empty()).then(|| div().text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::SEMIBOLD).child(word.clone()));
    let face = face.child(glyph).children(words);
    let key = key.group(id.clone()).rounded(theme::radius_badge()).text_color(c(theme::SELECTED)).when(on, |d| d.bg(c(theme::ON_FACE)));
    // Held down by the hand or by Return, for its hold at least, a step firmer than under the pointer.
    let held = keycap::touch(&id, enabled).held;
    let veil = if held { theme::PRESSED } else { theme::HAND };
    let key = key.when(enabled && !on, |d| d.cursor_pointer().hover(move |s| s.bg(c(veil)).text_color(c(ink))).when(held, |d| d.bg(c(veil))));
    let key = key.role(gpui::Role::Button).when(!word.is_empty(), |d| d.aria_label(word.clone())).child(face).child(probe(id.to_string()));
    if enabled { keycap::focus::tabbed(key.child(keycap::sense(id.clone(), true)), &id, theme::radius_badge(), false, true) } else { key }
}

/// The bar's rule between its groups.
pub fn rule() -> Div {
    div().w(px(1.0)).h(px(32.0)).flex_none().bg(c(theme::SEPARATOR))
}

/// A flat button, a few words on a quiet face the width of its row, lit while what it says holds.
pub fn flat(id: impl Into<SharedString>, glyph: Option<&str>, word: impl Into<SharedString>, on: bool, enabled: bool) -> Stateful<Div> {
    let id = id.into();
    let (face, veil) = flat_layers(on, keycap::touch(&id, enabled));
    let key = div().id(id.clone()).relative().h(px(32.0)).px(px(theme::SPACE_SM)).flex().items_center().justify_center().gap(px(theme::SPACE_XS));
    let veil = veil.map(|v| div().absolute().inset_0().rounded(theme::radius_badge()).bg(c(v)));
    let key = key.rounded(theme::radius_badge()).bg(c(face)).children(veil).children(glyph.map(|g| icon(g, theme::ICON, theme::TEXT)));
    let key = key.text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).when(!enabled, |d| d.opacity(theme::DISABLED));
    let word: SharedString = word.into();
    let key = key.role(gpui::Role::Button).aria_label(word.clone()).whitespace_nowrap().child(word).child(probe(id.to_string()));
    match enabled {
        true => keycap::focus::tabbed(key.cursor_pointer().child(keycap::sense(id.clone(), true)), &id, theme::radius_badge(), false, true),
        false => key,
    }
}

/// A flat key's face, lit while on, and the hand's veil laid over it, so a key on stays lit under the hand.
fn flat_layers(on: bool, touch: keycap::Touch) -> (theme::Colour, Option<theme::Colour>) {
    (if on { theme::ON_FACE } else { theme::FLAT }, touch.veil())
}

/// A block's head: its fold's chevron and its title, the help mark and what it holds at its right laid by its owner.
pub fn section_head(id: impl Into<SharedString>, title: impl Into<SharedString>, open: Option<bool>) -> Stateful<Div> {
    let (id, title): (SharedString, SharedString) = (id.into(), title.into());
    let fold = open.map(|o| fold::turning(&id, o, oni_i18n::tr(if o { "Hide {}" } else { "Show {}" }).replacen("{}", &title, 1)));
    let head = div().id(id).flex().items_center().gap(px(theme::SPACE_SM)).min_h(px(theme::MINI_KEY));
    head.when(open.is_some(), |d| d.cursor_pointer()).children(fold).child(engraved(title))
}

/// A block's title engraved as a camera's marking: its groove's shade a line above the words, its lit edge a line below.
fn engraved(words: SharedString) -> Div {
    let copy = |ink, by: f32| div().absolute().left_0().right_0().top(px(by)).text_color(c(ink)).child(words.clone());
    let face = div().relative().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD);
    let face = face.child(copy(theme::GROOVE, -theme::ENGRAVE)).child(copy(theme::GROOVE_LIGHT, theme::ENGRAVE));
    face.child(div().relative().text_color(c(theme::TEXT)).child(words.clone()))
}

/// The "?" beside a title: its card opened as the hand reaches it, standing while the hand rests on it or on the card.
pub fn help_mark(id: impl Into<SharedString>, card: crate::help::card::Card) -> Div {
    let (id, reach) = (id.into(), (theme::HELP_MARK - theme::MINI_KEY) / 2.0);
    let ink = if crate::help::card::open_on(card.subject) { theme::TEXT } else { theme::TEXT_TERTIARY };
    let key = div().id(id.clone()).absolute().left(px(reach)).top(px(reach)).size(px(theme::MINI_KEY)).flex().items_center().justify_center();
    let key = key.child(icon("question", theme::HELP_MARK, ink)).child(probe(id.to_string()));
    div().relative().flex_none().size(px(theme::HELP_MARK)).child(crate::help::card::reach(key, card))
}

/// A setting: its title, its control and what the choice does.
pub fn field(title: impl Into<SharedString>, control: impl IntoElement, said: impl Into<SharedString>) -> Div {
    let said: SharedString = said.into();
    let said = (!said.is_empty()).then(|| caption(said));
    let title = div().font_weight(FontWeight::SEMIBOLD).child(title.into());
    div().flex().flex_col().gap(px(theme::SPACE_XS)).child(title).child(control).children(said)
}

/// A block's heading within a column.
pub fn heading(words: impl Into<SharedString>) -> Div {
    div().pt(px(theme::SPACE_SM)).text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(words.into())
}

/// A mode's or a column's title, in the display face.
pub fn title(words: impl Into<SharedString>) -> Div {
    let face = div().font_family(crate::wrapped::view::DISPLAY).font_weight(FontWeight::BLACK);
    face.text_size(px(theme::HEADING_SIZE)).line_height(px(theme::HEADING_LINE)).text_color(c(theme::TEXT)).child(words.into())
}

/// Words under a control, in the secondary ink.
pub fn caption(words: impl Into<SharedString>) -> Div {
    div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(words.into())
}

/// A block's explanation, at a label's size on a reading leading, in the warning's ink when it warns.
pub fn note(words: impl Into<SharedString>, warning: bool) -> Div {
    let ink = if warning { theme::WARNING } else { theme::TEXT_SECONDARY };
    div().text_size(px(theme::LABEL_SIZE)).line_height(px(theme::NOTE_LINE)).text_color(c(ink)).child(words.into())
}

/// A job's progress on a thin track: the share done, eased there as the work goes, or while no count is known a segment
/// sweeping it there and back; one bar to each place in the code that lays one.
#[track_caller]
pub fn progress(fraction: f32) -> Div {
    let at = std::panic::Location::caller();
    progress_of(&format!("progress:{}:{}", at.file(), at.line()), fraction)
}

/// `progress` eased under `key`, which `motion::forget` clears so a new job's bar rises from its own share.
pub fn progress_of(key: &str, fraction: f32) -> Div {
    let track = div().relative().w_full().h(px(theme::PROGRESS_HEIGHT)).rounded_full().overflow_hidden().bg(c(theme::TRACK));
    let lit = |d: Div| d.absolute().top_0().h_full().rounded_full().bg(c(theme::SELECTED));
    if fraction < 0.0 {
        let along = (1.0 - theme::PROGRESS_SEGMENT) * motion::sweep(motion::SWEEP);
        let segment = lit(div()).w(gpui::relative(theme::PROGRESS_SEGMENT)).left(gpui::relative(along));
        return track.child(segment).child(motion::next_frame());
    }
    let shown = motion::eased(key, fraction.min(1.0), motion::PROGRESS, motion::EASE_OUT);
    track.child(lit(div()).left_0().w(gpui::relative(shown.at))).children(shown.frames())
}

/// The veil over the window while a sheet stands on it, the card resting at `SHEET_REST` of the free height: the
/// scrim darkens as the card rises into place, and Tab walks the sheet's controls alone.
pub fn veil(id: &'static str, card: impl IntoElement) -> Stateful<Div> {
    let now = motion::now();
    let (scrim, come) = VEILS.with(|v| {
        let mut v = v.borrow_mut();
        let shown = |t: &motion::Tween| motion::Shown { at: t.at(now), moving: t.moving(now) };
        v.scrim.aim(1.0, motion::OVERLAY_IN.get(), motion::WEIGHTED, now);
        v.laid.push(id);
        let scrim = shown(&v.scrim);
        let card = v.cards.entry(id).or_insert(motion::Tween::at_rest(0.0));
        card.aim(1.0, motion::OVERLAY_IN.get(), motion::WEIGHTED, now);
        (scrim, shown(card))
    });
    let room = |share: f32| {
        let mut room = div().flex_basis(px(0.0));
        room.style().flex_grow = Some(share);
        room
    };
    let rise = ((1.0 - come.at) * theme::SHEET_RISE).round();
    let column = div().absolute().left_0().right_0().top(px(rise)).bottom(px(-rise)).flex().flex_col().items_center();
    let column = column.px(px(theme::SPACE_MD)).py(px(theme::SPACE_LG)).opacity(come.at.clamp(0.0, 1.0));
    let column = column.child(room(theme::SHEET_REST)).child(card).child(room(1.0 - theme::SHEET_REST));
    let scrim_layer = div().absolute().inset_0().bg(c(theme::SHEET_SCRIM)).opacity(scrim.at.clamp(0.0, 1.0));
    let frames = motion::Shown { at: 0.0, moving: scrim.moving || come.moving }.frames();
    let sheet = div().id(id).absolute().inset_0().occlude().child(keycap::focus::sheet_edge(true)).child(scrim_layer).child(column);
    sheet.children(frames).child(keycap::focus::sheet_edge(false))
}

/// The window's scrim, one for every sheet so a sheet giving way to another keeps it dark; the cards risen, and the
/// sheets laid this frame.
struct Veils {
    scrim: motion::Tween,
    cards: std::collections::HashMap<&'static str, motion::Tween>,
    laid: Vec<&'static str>,
}

thread_local! {
    static VEILS: RefCell<Veils> = RefCell::new(Veils { scrim: motion::Tween::at_rest(0.0), cards: Default::default(), laid: Vec::new() });
}

/// The scrim the last sheet closed leaves lightening behind it, every press reaching the window: laid after every
/// sheet of the frame, it forgets the cards no longer laid, so a sheet opened again rises again.
pub fn scrim_fade() -> Option<AnyElement> {
    let now = motion::now();
    VEILS.with(|v| {
        let mut v = v.borrow_mut();
        let laid = std::mem::take(&mut v.laid);
        v.cards.retain(|id, _| laid.contains(id));
        if !laid.is_empty() {
            return None;
        }
        v.scrim.aim(0.0, motion::OVERLAY_OUT.get(), motion::EASE_OUT, now);
        let shown = motion::Shown { at: v.scrim.at(now), moving: v.scrim.moving(now) };
        let fade = div().absolute().inset_0().bg(c(theme::SHEET_SCRIM)).opacity(shown.at.clamp(0.0, 1.0));
        (shown.at > 0.0).then(|| fade.children(shown.frames()).into_any_element())
    })
}

/// A surface standing out of the window: `fill` sheened at its top and shaded at its foot, its lit edge, a light along
/// its top, and the shadow it casts, `lift` 0 for a card afloat and 1 for a sheet.
pub fn outward(fill: theme::Colour, radius: gpui::Pixels, lift: f32) -> Div {
    let (sheen, shade) = (tabs::mixed(fill, 1.0, theme::pick(theme::RAISE_SHEEN)), tabs::mixed(fill, 0.0, theme::RAISE_SHADE));
    let cast = gpui::BoxShadow {
        color: c(theme::RAISE_SHADOW),
        offset: gpui::point(px(0.0), px(theme::RAISE_DROP * (1.0 + lift))),
        blur_radius: px(theme::RAISE_BLUR * (1.0 + lift)),
        spread_radius: px(0.0),
        inset: false,
    };
    let end = px((f32::from(radius) * theme::RAISE_LIGHT_END).round());
    let light = div().absolute().top(px(1.0)).left(end).right(end).h(px(1.0)).bg(c(theme::RAISE_LIGHT));
    let surface = div().relative().rounded(radius).bg(linear_gradient(180.0, linear_color_stop(sheen, 0.0), linear_color_stop(shade, 1.0)));
    surface.border_1().border_color(c(theme::RAISE_EDGE)).shadow(vec![cast]).child(light)
}

/// A sheet's card over the veil: the panel's grey raised off the window, its parts in a column.
pub fn sheet() -> Div {
    let card = outward(theme::PANEL, theme::radius_card(), 1.0).w(px(theme::SHEET_WIDTH)).max_h_full();
    card.flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD))
}

/// A pill that drops a choice: its words and its chevron on the canvas's grey.
pub fn pill(id: impl Into<SharedString>, words: impl Into<SharedString>) -> Stateful<Div> {
    menu::picker(id, menu::Face::Pill, words, true, false, true)
}

/// A section of a pane: its title with its help mark, no fold, a rule under it.
pub fn section(title: &'static str) -> Div {
    let words = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(oni_i18n::tr(title));
    let help = crate::help::notes::mark(format!("help-{title}"), title, None);
    let head = div().flex().items_center().gap(px(theme::SPACE_SM)).h(px(theme::TITLE_LINE)).child(words.line_height(px(theme::TITLE_LINE))).children(help);
    div().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR)).child(head)
}

/// Facts in a framed list, each its words left and its value right, a rule between them.
pub fn facts(rows: impl IntoIterator<Item = (SharedString, SharedString)>) -> Div {
    let line = |(i, (words, value)): (usize, (SharedString, SharedString))| {
        let line = div().flex().justify_between().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).when(i > 0, |d| d.border_t_1().border_color(c(theme::SEPARATOR)));
        line.child(div().text_color(c(theme::TEXT_TERTIARY)).child(words)).child(div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(value))
    };
    let frame = div().flex().flex_col().text_size(px(theme::LABEL_SIZE)).line_height(px(theme::LABEL_LINE)).rounded(theme::radius_badge());
    let frame = frame.border_1().border_color(c(theme::SEPARATOR));
    frame.children(rows.into_iter().enumerate().map(line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn scrim(at: Instant) -> f32 {
        VEILS.with(|v| v.borrow().scrim.at(at))
    }

    /// The grey, 0 to 255, `over` lays on an opaque grey `under`, a face's grey laid on the panel's.
    fn laid(over: Option<theme::Colour>, under: f32) -> f32 {
        over.map_or(under, |v| {
            let v = theme::hex(v.now());
            under + (v.r * 255.0 - under) * v.a
        })
    }

    /// A flat key's grey on the panel, `on` or not, as the hand's `touch` lays it.
    fn flat_grey(on: bool, touch: keycap::Touch) -> f32 {
        let (face, veil) = flat_layers(on, touch);
        laid(veil, laid(Some(face), theme::hex(theme::PANEL.now()).r * 255.0))
    }

    #[test]
    fn a_flat_key_keeps_its_face_under_the_hands_veil_and_its_press_shows_firmer() {
        let (rest, over) = (keycap::Touch::default(), keycap::Touch { over: true, ..Default::default() });
        let held = keycap::Touch { held: true, ..over };
        for light in [false, true] {
            let at = |on: bool, touch| if light { theme::on_white(|| flat_grey(on, touch)) } else { theme::on_black(|| flat_grey(on, touch)) };
            let (hovered, pressed) = ((at(false, over) - at(false, rest)).abs(), (at(false, held) - at(false, rest)).abs());
            assert!(hovered >= 5.0 && pressed > hovered, "light {light}: the hand {hovered}, the press {pressed}");
            assert!((at(true, over) - at(false, over)).abs() >= 15.0, "light {light}: a key on stays lit under the hand");
        }
        // Twin: the veil laid in place of the light face, over the panel, is under a level off the face at rest.
        let swapped = theme::on_white(|| laid(Some(theme::HAND), theme::hex(theme::PANEL.now()).r * 255.0) - flat_grey(false, rest));
        assert!(swapped.abs() < 1.0, "{swapped}");
    }

    #[test]
    fn a_bar_key_held_by_return_shows_its_press() {
        let id = "bar-key-test-held";
        let face = || theme::on_black(|| bar_key(id, "crop", "Crop", true, false).style().background.clone());
        assert_eq!(face(), None, "twin: at rest a bar key lays no face");
        keycap::struck(id, true, false);
        assert_eq!(face(), Some(theme::on_black(|| c(theme::PRESSED)).into()), "Return holding it lays the press's veil");
        keycap::touch(id, false);
    }

    #[test]
    fn the_scrim_darkens_with_its_sheet_and_lightens_once_the_last_one_goes() {
        let (come, out, t0) = (motion::OVERLAY_IN.get(), motion::OVERLAY_OUT.get(), Instant::now());
        motion::hold(Some(t0));
        let _ = veil("first", div());
        assert!(scrim_fade().is_none(), "a sheet standing lays no fade of its own");
        assert!(motion::reduced() || scrim(t0 + come / 4) < 1.0, "it darkens over the sheet's coming");
        let t1 = t0 + come + out;
        motion::hold(Some(t1));
        assert!(motion::reduced() || scrim_fade().is_some(), "the last sheet gone, the scrim lightens behind it");
        let mid = scrim(t1 + out / 2);
        assert!(motion::reduced() || (mid > 0.0 && mid < 1.0), "halfway through its going: {mid}");
        motion::hold(Some(t1 + out));
        assert!(scrim_fade().is_none(), "gone once its going is over");
        // The twin: a sheet opened as the scrim lightens takes it from where it stands, not from bare.
        motion::hold(Some(t1 + out / 2));
        let _ = veil("second", div());
        assert!(motion::reduced() || scrim(t1 + out / 2) > 0.0, "a new sheet darkens the scrim on from where it stood");
        motion::hold(None);
    }
}
