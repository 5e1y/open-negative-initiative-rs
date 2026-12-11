//! A slider's parts, shared by every slider of the panel and the panes: the rail with its knob, the `−` and `+` keys
//! beside it, and the row laying the label and readout over them.

use crate::ds::geom;
use crate::ds::icons::icon;
use crate::ds::theme::{self, c};
use gpui::{Div, ElementId, Hsla, IntoElement, ParentElement, SharedString, Stateful, Styled, div, linear_color_stop, linear_gradient, prelude::*, relative};
use crate::ds::theme::px;

/// How far the knob's centre stands in from each end of the rail, in points.
const TRAVEL: f32 = 10.0;

/// What a rail shows: where its knob stands, the tall ticks of its rest and its paper's mark, its levels' ticks, and its
/// ground, two inks' gradient or the rail lit from its left end to the knob.
pub struct Rail {
    pub at: f32,
    pub rest: Vec<f32>,
    pub levels: Vec<f32>,
    pub ground: Option<(Hsla, Hsla)>,
}

/// The rail of slider `id`, its travel probed as `track:{id}` for the hand that drags it.
pub fn rail(id: &str, r: Rail) -> Stateful<Div> {
    let (height, thick) = (theme::SLIDER_HEIGHT, theme::TRACK_HEIGHT);
    let top = (height - thick) / 2.0;
    // The track sunk in its well: the well's lower lip lit under it, its edge and a shade under its top over its inks.
    let (lip, lip_end) = theme::WELL_LIP;
    let lit_lip = linear_gradient(180., linear_color_stop(c(lip), thick / (thick + 2.0)), linear_color_stop(c(lip_end), 1.));
    let well = div().absolute().left_0().right_0().top(px(top)).h(px(thick + 2.0)).rounded(px(thick / 2.0 + 1.0)).bg(lit_lip);
    let sunk = linear_gradient(180., linear_color_stop(c(theme::TRACK_SHADE), 0.), linear_color_stop(gpui::transparent_black(), 1.));
    let shade = div().absolute().left(px(-TRAVEL)).right(px(-TRAVEL)).top(px(top)).h(px(thick)).rounded(px(thick / 2.0)).bg(sunk);
    let shade = shade.border_1().border_color(c(theme::TRACK_EDGE));
    let ground = div().absolute().left_0().right_0().top(px(top)).h(px(thick)).rounded(px(thick / 2.0));
    let ground = match r.ground {
        Some((a, b)) => ground.bg(linear_gradient(90., linear_color_stop(a, 0.), linear_color_stop(b, 1.))),
        None => ground.bg(c(theme::RAIL)),
    };
    let mut travel = div().absolute().top_0().bottom_0().left(px(TRAVEL)).right(px(TRAVEL)).child(geom::probe(format!("track:{id}")));
    if r.ground.is_none() {
        let lit = |d: Div| d.absolute().top(px(top)).h(px(thick)).bg(c(theme::RAIL_LIT));
        travel = travel.child(lit(div()).left(px(-TRAVEL)).w(px(TRAVEL)).rounded_l(px(thick / 2.0))).child(lit(div()).left_0().w(relative(r.at)));
    }
    travel = travel.child(shade);
    let tick = |x: f32, tall: f32, ink: u32| div().absolute().top(px((height - tall) / 2.0)).h(px(tall)).w(px(1.0)).left(relative(x)).bg(c(ink));
    travel = travel.children(r.rest.into_iter().map(|x| tick(x, 12.0, theme::TEXT_SECONDARY)));
    travel = travel.children(r.levels.into_iter().map(|x| tick(x, 6.0, theme::TEXT_TERTIARY)));
    travel = travel.child(div().absolute().top_0().left(relative(r.at)).child(knob().ml(px(-TRAVEL)).child(geom::probe(format!("knob:{id}")))));
    div().id(SharedString::from(format!("track-{id}"))).relative().flex_1().h(px(height)).cursor_pointer().child(well).child(ground).child(travel)
}

/// A slider's knob, its two grips struck on a key's face; a switch's too.
pub fn knob() -> Div {
    let grip = || div().w(px(1.0)).h(px(12.0)).bg(c(theme::SELECTED));
    crate::ds::small_cap(theme::KNOB_WIDTH, theme::SLIDER_HEIGHT, 5.0).gap(px(theme::SPACE_XS)).child(grip()).child(grip())
}

/// The `−` or `+` key beside rail `id`, probed for the scripts that press it.
pub fn nudge(id: &str, up: bool) -> Stateful<Div> {
    let glyph = if up { "+" } else { "−" };
    let key = crate::ds::small_cap(theme::SLIDER_HEIGHT, theme::SLIDER_HEIGHT, 6.0).id(ElementId::Name(format!("key-{id}-{glyph}").into()));
    let key = key.cursor_pointer().active(|s| s.opacity(0.85));
    key.child(icon(if up { "plus" } else { "minus" }, 12.0, theme::SELECTED)).child(geom::probe(format!("key-{id}-{glyph}")))
}

/// Slider `id`'s value, in the secondary ink until the hand is on its slider.
pub fn value(id: &str, readout: SharedString) -> Div {
    let value = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).whitespace_nowrap();
    value.group_hover(format!("slider-{id}"), |s| s.text_color(c(theme::TEXT))).child(readout)
}

/// Slider `id`'s row: its label and value over the rail between its `−` and `+`.
pub fn row(id: &str, label: impl IntoElement, value: impl IntoElement, minus: impl IntoElement, rail: impl IntoElement, plus: impl IntoElement) -> Div {
    let head = div().flex().items_center().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE)).line_height(px(theme::LABEL_LINE));
    let head = head.child(div().flex_1().text_color(c(theme::TEXT)).child(label)).child(value);
    let line = div().flex().items_center().gap(px(theme::SPACE_SM)).mt(px(theme::SPACE_XS)).child(minus).child(rail).child(plus);
    div().group(SharedString::from(format!("slider-{id}"))).flex().flex_col().child(head).child(line)
}
