//! The marks laid on a photo's tile or round it: the selection's ring, the hand's and the keyboard's, a state's
//! disc in a corner, a foil seal and a tag.

use crate::ds::icons::icon;
use crate::ds::theme::{self, Colour, c, px};
use gpui::{Div, FontWeight, ParentElement, Styled, div, linear_color_stop, linear_gradient, rgb};

/// The hand's ring on the gallery's ground, white at 47 % on the dark one and black at 25 % on the light one.
pub const MARKER: Colour = Colour::new(0xffffff77, 0x00000040);
/// A dark badge's fill over the photo, black at 60 %.
pub const OVERLAY: Colour = Colour::fixed(0x00000099);
/// A seal's height, and a state's disc's across: a tile's marks lie centred on it.
pub const SEAL: f32 = 20.0;
const DISC_GLYPH: f32 = 12.0;
const SEAL_PAD: f32 = 9.0;
const SEAL_SIZE: f32 = 10.0;
const SEAL_INK: Colour = Colour::fixed(0x130d03ff);
const SEAL_RULE: Colour = Colour::fixed(0x130d0359);
const STROKE: f32 = 2.0;
/// A tile's marks this far in from its corners.
pub const INSET: f32 = theme::SPACE_SM;
/// The share of its light a missing original's picture keeps, and a frame left out of its roll whole.
pub const FADED: f32 = 0.4;

/// The foil a seal is struck in: holographic for an RGB frame, red for a pass gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metal {
    Holographic,
    Red,
}

/// The selection's ring on a tile's bounds, white on the photo in either appearance, a dark edge just inside it
/// so it reads on a light photo.
pub fn selected() -> Div {
    let r = f32::from(theme::radius_card());
    let edge = div().absolute().inset(px(STROKE)).rounded(px(r - STROKE)).border_1().border_color(c(theme::SCRIM));
    div().absolute().inset_0().rounded(theme::radius_card()).border_2().border_color(c(theme::WHITE)).child(edge)
}

/// The hand's ring, a step out from a tile's bounds on the ground round it, covering none of the photo.
pub fn hovered() -> Div {
    round(MARKER)
}

/// The selection's ring where the hand's lies, on the ground round the tile in the ground's own ink: it reads apart
/// from a scan's own white border, which a ring on the photo melts into.
pub fn selected_round() -> Div {
    round(theme::TEXT)
}

fn round(ink: Colour) -> Div {
    let out = theme::SPACE_XS;
    let ring = div().absolute().top(px(-out)).left(px(-out)).right(px(-out)).bottom(px(-out));
    ring.rounded(px(f32::from(theme::radius_card()) + out)).border_2().border_color(c(ink))
}

/// The keyboard's ring round the tile its keys act on, in the accent, a hair further out than the hand's.
pub fn focused() -> Div {
    let reach = theme::SPACE_XXS + STROKE;
    let ring = div().absolute().top(px(-reach)).left(px(-reach)).right(px(-reach)).bottom(px(-reach));
    ring.rounded(px(f32::from(theme::radius_card()) + reach)).border_2().border_color(c(theme::ACCENT))
}

/// A state's disc in a tile's corner, told by its glyph: an original away, refused or gone.
pub fn disc(glyph: &str) -> Div {
    let disc = div().size(px(SEAL)).flex_none().rounded_full().bg(c(OVERLAY)).flex().items_center().justify_center();
    disc.child(icon(glyph, DISC_GLYPH, theme::WHITE))
}

/// A seal: its words in one dark ink on a capsule of brushed foil, lit from above, a rule inside its edge.
pub fn seal(words: impl Into<gpui::SharedString>, metal: Metal) -> Div {
    let (top, foot) = match metal {
        Metal::Holographic => (rgb(0x90ff90), rgb(0x9090ff)),
        Metal::Red => (rgb(0xff9b94), rgb(0x4d080a)),
    };
    let foil = linear_gradient(if metal == Metal::Red { 180.0 } else { 100.0 }, linear_color_stop(top, 0.0), linear_color_stop(foot, 1.0));
    let rule = div().absolute().inset(px(theme::SPACE_XXS)).rounded_full().border_1().border_color(c(SEAL_RULE));
    let words = div().text_size(px(SEAL_SIZE)).font_weight(FontWeight::EXTRA_BOLD).text_color(c(SEAL_INK)).child(words.into());
    div().relative().h(px(SEAL)).px(px(SEAL_PAD)).flex().items_center().rounded_full().bg(foil).child(rule).child(words)
}

/// A tag over the photo: short words on the dark badge's fill.
pub fn tag(words: impl Into<gpui::SharedString>) -> Div {
    let tag = div().h(px(SEAL)).px(px(theme::SPACE_XS + theme::SPACE_XXS)).flex().items_center().rounded(theme::radius_badge());
    tag.bg(c(OVERLAY)).text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::WHITE)).child(words.into())
}
