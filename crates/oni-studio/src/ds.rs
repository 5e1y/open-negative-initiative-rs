//! The studio's design system: a few parts on `theme`'s tokens, from which every screen is built. A key, a row of
//! segments, a switch, a setting and its words; anything else is laid from them.

use crate::geom::probe;
use crate::theme::{self, c};
use gpui::{Div, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement, SharedString, Stateful, Styled, div, prelude::FluentBuilder, px};

/// How a key reads: on the keycap, its ink the accent while it is on, lit white where it commits, the accent's face
/// where it goes on, or bare, its ink lifted under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Keycap,
    On,
    Lit,
    Accent,
    Bare,
}

/// A key's height: within a line of words, regular, or on a brand screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Height {
    Small,
    Regular,
    Large,
}

/// The regular key on the keycap, `id` naming it for a script's click.
pub fn key(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Stateful<Div> {
    key_as(id, label, Tone::Keycap, Height::Regular)
}

pub fn key_as(id: impl Into<SharedString>, label: impl Into<SharedString>, tone: Tone, height: Height) -> Stateful<Div> {
    let id = id.into();
    let (height, pad, words) = match height {
        Height::Small => (theme::KEY_SMALL, theme::SPACE_SM, theme::CAPTION_SIZE),
        Height::Regular => (theme::KEY, theme::SPACE_MD, theme::LABEL_SIZE),
        Height::Large => (theme::KEY_LARGE, theme::SPACE_MD, theme::LABEL_SIZE),
    };
    let (face, ink) = match tone {
        Tone::Keycap => (Some(theme::KEYCAP), theme::TEXT),
        Tone::On => (Some(theme::KEYCAP), theme::ACCENT),
        Tone::Lit => (Some(theme::SELECTED), theme::CANVAS),
        Tone::Accent => (Some(theme::ACCENT), theme::SELECTED),
        Tone::Bare => (None, theme::TEXT_SECONDARY),
    };
    let key = div().id(id.clone()).relative().h(px(height)).px(px(pad)).flex().items_center().justify_center().rounded(theme::radius_badge());
    let key = key.when_some(face, |d, face| d.bg(c(face))).font_family(theme::FAMILY).text_size(px(words)).font_weight(FontWeight::SEMIBOLD);
    let key = key.text_color(c(ink)).when(tone == Tone::Bare, |d| d.hover(|s| s.text_color(c(theme::TEXT))));
    let key = key.when(tone != Tone::Bare, |d| {
        d.on_mouse_down(MouseButton::Left, |_e, _w, _cx| crate::clicks::press()).on_mouse_up(MouseButton::Left, |_e, _w, _cx| crate::clicks::release())
    });
    key.cursor_pointer().child(label.into()).child(probe(id.to_string()))
}

/// A row of segments sunk in its track, each a `segment`.
pub fn segmented() -> Div {
    div().flex().gap(px(theme::INSET)).p(px(theme::INSET)).rounded(theme::radius_card()).bg(c(theme::CANVAS))
}

/// One choice of a row of segments, raised on the keycap while it is the one held.
pub fn segment(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let id = id.into();
    let item = div().id(id.clone()).relative().h(px(theme::KEY)).px(px(theme::SPACE_XS)).flex().items_center().justify_center();
    let item = item.rounded(theme::radius_badge()).text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::SEMIBOLD).cursor_pointer();
    let item = match on {
        true => item.bg(c(theme::KEYCAP)).text_color(c(theme::TEXT)),
        false => item.text_color(c(theme::TEXT_SECONDARY)).hover(|s| s.text_color(c(theme::TEXT))),
    };
    item.child(label.into()).child(probe(id.to_string()))
}

/// A switch beside its label, the accent while on.
pub fn switch(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    let id = id.into();
    let knob = div().size(px(theme::SWITCH_KNOB)).rounded_full().bg(theme::hex(theme::KNOB_FACE));
    let track = div().w(px(theme::SWITCH_WIDTH)).h(px(theme::SWITCH_KNOB + 2.0 * theme::INSET)).p(px(theme::INSET)).flex().items_center();
    let track = track.when(on, |d| d.justify_end()).rounded_full().bg(c(if on { theme::ACCENT } else { theme::TRACK })).child(knob);
    let row = div().id(id.clone()).relative().flex().items_center().justify_between().gap(px(theme::SPACE_SM)).cursor_pointer();
    row.child(label.into()).child(track).child(probe(id.to_string()))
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
    div().pt(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::SEMIBOLD).child(words.into())
}

/// Words under a control, in the secondary ink.
pub fn caption(words: impl Into<SharedString>) -> Div {
    div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(words.into())
}

/// A caption in the warning's ink when it warns.
pub fn note(words: impl Into<SharedString>, warning: bool) -> Div {
    caption(words).when(warning, |d| d.text_color(c(theme::WARNING)))
}

/// A job's progress on a track: the share done, or the bare track while no count is known.
pub fn progress(fraction: f32) -> Div {
    let track = div().w_full().h(px(theme::TRACK_HEIGHT)).rounded_full().bg(c(theme::TRACK));
    track.when(fraction >= 0.0, |t| t.child(div().h_full().w(gpui::relative(fraction.min(1.0))).rounded_full().bg(c(theme::ACCENT))))
}

/// A sheet's card over the veil: the panel's grey, its parts in a column.
pub fn sheet() -> Div {
    let card = div().w(px(theme::SHEET_WIDTH)).max_h_full().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD));
    card.rounded(theme::radius_card()).bg(c(theme::PANEL)).border_1().border_color(c(theme::SEPARATOR))
}
