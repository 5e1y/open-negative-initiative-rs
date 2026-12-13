//! A slider's parts, shared by every slider of the panel and the panes: the rail with its knob, the `−` and `+` keys
//! beside it, and the row laying the label and readout over them.

use crate::ds::geom;
use crate::ds::icons::icon;
use crate::ds::keycap::{light, sense, touch};
use crate::ds::motion::{self, Curve, Shown, Tween};
use crate::ds::theme::{self, c, px};
use gpui::{Div, Hsla, IntoElement, ParentElement, Rgba, SharedString, Stateful, Styled, div, linear_color_stop, linear_gradient, prelude::*, relative};
use oni_params::control::{Fill as Lit, Hue};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// How far the knob's centre stands in from each end of the rail, in points.
const TRAVEL: f32 = 10.0;
/// A knob springing to a value come from elsewhere over `motion::SETTLE`: damped 0.72, overshooting 4 % once.
pub const SETTLING: Curve = Curve::Spring(0.28);

thread_local! {
    /// Each knob's place as shown, and the photos opened when it was last drawn.
    static KNOBS: RefCell<HashMap<String, (Tween, u32)>> = RefCell::new(HashMap::new());
    static OPENED: Cell<u32> = const { Cell::new(0) };
    /// When each slider's keys or a scroll last moved it, and whether a scroll did.
    static STIRRED: RefCell<HashMap<String, (Instant, bool)>> = RefCell::new(HashMap::new());
}
/// What a rail shows: where its knob stands, or the band its photos' own values span with no knob, the tall ticks of its
/// rest and its paper's mark, its levels' ticks, and its ground, two inks' gradient or the rail lit up to the knob.
pub struct Rail {
    pub at: oni_params::Shown<f32>,
    pub rest: Vec<f32>,
    pub levels: Vec<f32>,
    pub ground: Option<(Hsla, Hsla)>,
}

/// What lights a rail: its lit ink up to the knob, a hue from faint to strong up to it, brushed metal up to it, or two
/// hues from end to end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fill {
    Level,
    Ramp(Hsla),
    Bipolar(Hsla, Hsla),
    Metal,
}

/// How a rail is lit, its knob's albedo, whether a hand holds it, and whether the hand is on its block, which brings
/// its hues out as its own row does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub fill: Fill,
    pub knob: Hsla,
    pub held: bool,
    pub near: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look { fill: Fill::Level, knob: c(theme::KEYCAP), held: false, near: false }
    }
}

/// A parameter's look: its rail and its knob in the hues it names, held while a hand drags it.
pub fn look(k: &oni_params::Slider, held: bool) -> Look {
    Look { fill: fill(k.lit()), knob: k.knob_hue.map_or(c(theme::KEYCAP), hue), held, near: false }
}

/// A track's hues as the palette paints them.
pub fn fill(lit: Lit) -> Fill {
    match lit {
        Lit::Level => Fill::Level,
        Lit::Ramp(h) => Fill::Ramp(hue(h)),
        Lit::Bipolar(low, high) => Fill::Bipolar(hue(low), hue(high)),
        Lit::Metal => Fill::Metal,
    }
}

/// A hue as the palette paints it: a channel's in the appearance's own, white and black as they are.
pub fn hue(h: Hue) -> Hsla {
    match h {
        Hue::Red => c(theme::CHANNEL_RED),
        Hue::Green => c(theme::CHANNEL_GREEN),
        Hue::Blue => c(theme::CHANNEL_BLUE),
        Hue::Cyan => c(theme::CHANNEL_CYAN),
        Hue::Magenta => c(theme::CHANNEL_MAGENTA),
        Hue::Yellow => c(theme::CHANNEL_YELLOW),
        Hue::White => c(theme::WHITE),
        Hue::Black => c(theme::BLACK),
    }
}

/// The rail of slider `id`, lit plainly or in its ground's two inks.
pub fn rail(id: &str, r: Rail) -> Stateful<Div> {
    let look = grounded(&r);
    lit(id, r, look)
}

/// The look of a rail lit plainly or in its ground's two inks.
pub fn grounded(r: &Rail) -> Look {
    Look { fill: r.ground.map_or(Fill::Level, |(low, high)| Fill::Bipolar(low, high)), ..Look::default() }
}

/// The rail of slider `id` in `look`, its travel probed as `track:{id}` for the hand that drags it: its hollow deepens
/// and its knob grows under the hand or held, its hues come out while the hand is on its row or its block.
pub fn lit(id: &str, r: Rail, look: Look) -> Stateful<Div> {
    let (handled, stirred, notched) = (handled(id, look.held), stirred(id), !r.levels.is_empty());
    let hues = motion::eased(&format!("rail-hues:{id}"), if vivid(id, look, handled) { 1.0 } else { 0.0 }, motion::RISE, motion::EASE_OUT);
    let ends = theme::HUE_REST + (1.0 - theme::HUE_REST) * hues.at;
    let ground = match look.fill {
        Fill::Bipolar(low, high) if !hued(low) && !hued(high) => div().bg(linear_gradient(90., linear_color_stop(low, 0.), linear_color_stop(high, 1.))),
        Fill::Bipolar(low, high) => div().bg(c(theme::RAIL)).child(two_hues(low, high, ends, hues.at)),
        _ => div().bg(c(theme::RAIL)),
    };
    // The lit stretch lies along the travel, under the well's shade.
    let along = div().absolute().top_0().bottom_0().left(px(TRAVEL)).right(px(TRAVEL));
    let ground = ground.child(along.children(match r.at {
        oni_params::Shown::Same(at) => stretch(look.fill, at, ends),
        oni_params::Shown::Mixed { lo, hi } => Some(band(id, lo, hi)),
    }));
    let height = theme::SLIDER_HEIGHT;
    let travel = div().absolute().top_0().bottom_0().left(px(TRAVEL)).right(px(TRAVEL)).child(geom::probe(format!("track:{id}")));
    let tick = |x: f32, tall: f32, ink: theme::Colour| div().absolute().top(px((height - tall) / 2.0)).h(px(tall)).w(px(1.0)).left(relative(x)).bg(c(ink));
    let travel = travel.children(r.rest.into_iter().map(|x| tick(x, theme::TICKS.0, theme::TEXT_SECONDARY)));
    let travel = travel.children(r.levels.into_iter().map(|x| tick(x, theme::TICKS.1, theme::NOTCH_INK)));
    // Notched knobs step from notch to notch; the hand's knob and a scroll's stand where they lay it.
    let placed = look.held || touch(&format!("rail:{id}"), true).held || notched || stirred == Some(true);
    let shown = r.at.same().map(|at| knob_at(id, at, placed));
    let knob = |at: f32| div().absolute().top_0().left(relative(at)).child(handle(id, look.knob, handled).child(geom::probe(format!("knob:{id}"))));
    let travel = travel.children(shown.map(|s| knob(s.at)));
    let track = div().id(SharedString::from(format!("track-{id}"))).relative().flex_1().h(px(height)).cursor_pointer();
    let frames = (hues.moving || shown.is_some_and(|s| s.moving) || stirred.is_some()).then(motion::next_frame);
    track.child(well(id, handled, ground)).child(travel).children(frames)
}

/// Whether rail `id` shows its hues whole: a hand on its well, its keys, its row or its block, or just moved.
fn vivid(id: &str, look: Look, handled: bool) -> bool {
    let keyed = ["−", "+"].iter().any(|glyph| touch(&format!("key-{id}-{glyph}"), true).held);
    handled || keyed || look.near || stirred(id).is_some() || touch(&format!("slider:{id}"), true).over
}

/// Where knob `id` shows its place `at`: there at once when `placed`, at its first drawing or once a photo opened,
/// else sprung there from where it shows, as a value come from elsewhere does.
pub fn knob_at(id: &str, at: f32, placed: bool) -> Shown {
    let (now, opened) = (motion::now(), OPENED.get());
    KNOBS.with(|k| {
        let mut knobs = k.borrow_mut();
        let (tween, seen) = knobs.entry(id.to_owned()).or_insert((Tween::at_rest(at), opened));
        let pace = if placed || *seen != opened { Duration::ZERO } else { motion::SETTLE.get() };
        tween.aim(at, pace, SETTLING, now);
        *seen = opened;
        Shown { at: tween.at(now), moving: tween.moving(now) }
    })
}

/// Every knob stands at its new place at its next drawing, none springing there: a photo opened.
pub fn place_all() {
    OPENED.set(OPENED.get().wrapping_add(1));
}

/// Slider `id` moved by one of its keys, or by a scroll when `scrolled`: its hues come out a settle long, and a
/// scroll's knob stands where it lays it.
pub fn stir(id: &str, scrolled: bool) {
    STIRRED.with(|s| s.borrow_mut().insert(id.to_owned(), (motion::now(), scrolled)));
}

/// Whether slider `id` was stirred less than a settle ago, and whether by a scroll.
pub fn stirred(id: &str) -> Option<bool> {
    let now = motion::now();
    STIRRED.with(|s| {
        let mut stirred = s.borrow_mut();
        let &(at, scrolled) = stirred.get(id)?;
        let fresh = now.saturating_duration_since(at) < motion::SETTLE.full();
        if !fresh {
            stirred.remove(id);
        }
        fresh.then_some(scrolled)
    })
}

/// Whether a hand is on rail `id`'s well, or `held` drags it.
pub fn handled(id: &str, held: bool) -> bool {
    let touched = touch(&format!("rail:{id}"), true);
    held || touched.over || touched.held
}

/// A rail's well filling its parent, a slider's row tall, sensing the hand as `rail:{id}`: its lit lower lip, `ground`
/// laid in it from end to end, and the shade under its top, deepening while `handled`.
pub fn well(id: &str, handled: bool, ground: Div) -> Div {
    let deep = motion::eased(&format!("rail-deep:{id}"), if handled { 1.0 } else { 0.0 }, motion::RISE, motion::EASE_OUT);
    let thick = theme::TRACK_HEIGHT;
    let top = (theme::SLIDER_HEIGHT - thick) / 2.0;
    let laid = |d: Div| d.absolute().left_0().right_0().top(px(top)).h(px(thick)).rounded(px(thick / 2.0));
    let (lip, lip_end) = theme::WELL_LIP;
    let lit_lip = linear_gradient(180., linear_color_stop(c(lip), thick / (thick + 2.0)), linear_color_stop(c(lip_end), 1.));
    let lip = div().absolute().left_0().right_0().top(px(top)).h(px(thick + 2.0)).rounded(px(thick / 2.0 + 1.0)).bg(lit_lip);
    let shade = theme::pick(theme::RAIL_SHADE) * relief(deep.at);
    let sunk = linear_gradient(180., linear_color_stop(alpha(c(theme::BLACK), shade), 0.), linear_color_stop(gpui::transparent_black(), 1.));
    let shade = laid(div()).bg(sunk).border_1().border_color(c(theme::TRACK_EDGE));
    let hand = sense(format!("rail:{id}").into(), false);
    div().absolute().inset_0().child(hand).child(lip).child(laid(ground)).child(shade).children(deep.frames())
}

/// A rail's lit stretch across its travel, from its left end, its overhang included, to the knob's centre at `at`.
fn stretch(fill: Fill, at: f32, ends: f32) -> Option<Div> {
    let round = || div().absolute().inset_0().rounded(px(theme::TRACK_HEIGHT / 2.0));
    let face = match fill {
        Fill::Level => round().bg(c(theme::RAIL_LIT)),
        // A ramp of hue rests as faint as a rail of hues' ends, whole under the hand; a grey one stays whole.
        Fill::Ramp(tint) => {
            let ((from, to), lift) = (theme::RAMP, if hued(tint) { ends } else { 1.0 });
            round().bg(linear_gradient(90., linear_color_stop(alpha(tint, from * lift), 0.), linear_color_stop(alpha(tint, to * lift), 1.)))
        }
        // Light along its middle third, darkening to both edges.
        Fill::Metal => {
            let (edge, middle) = (c(theme::METAL.0), c(theme::METAL.1));
            let fade = |from: f32, to: f32, a: Hsla, b: Hsla| round().bg(linear_gradient(180., linear_color_stop(a, from), linear_color_stop(b, to)));
            round().bg(middle).child(fade(0.0, 1.0 / 3.0, edge, alpha(edge, 0.0))).child(fade(2.0 / 3.0, 1.0, alpha(edge, 0.0), edge))
        }
        Fill::Bipolar(..) => return None,
    };
    let reach = div().absolute().top_0().bottom_0().left_0().right(px(-TRAVEL)).child(face);
    Some(div().absolute().top_0().bottom_0().left(px(-TRAVEL)).w(relative(at)).child(reach))
}

/// The band from `lo` to `hi` across a rail's travel where its photos hold values of their own, probed as `band:{id}`.
fn band(id: &str, lo: f32, hi: f32) -> Div {
    let band = div().absolute().top_0().bottom_0().left(relative(lo)).w(relative(hi - lo)).min_w(px(theme::TRACK_HEIGHT));
    band.rounded(px(theme::TRACK_HEIGHT / 2.0)).bg(c(theme::RAIL_LIT)).child(geom::probe(format!("band:{id}")))
}

/// Two hues from end to end over a rail's ground: `ends` opaque at its ends, `middle` from `HUE_REACH` in.
fn two_hues(low: Hsla, high: Hsla, ends: f32, middle: f32) -> Div {
    let (reach, round) = (theme::HUE_REACH, px(theme::TRACK_HEIGHT / 2.0));
    let (near, far) = (alpha(mix(low, high, reach), middle), alpha(mix(low, high, 1.0 - reach), middle));
    let part = |share: f32, a: Hsla, b: Hsla| div().h_full().w(relative(share)).bg(linear_gradient(90., linear_color_stop(a, 0.), linear_color_stop(b, 1.)));
    let (first, last) = (part(reach, alpha(low, ends), near).rounded_l(round), part(reach, far, alpha(high, ends)).rounded_r(round));
    div().absolute().inset_0().flex().child(first).child(part(1.0 - 2.0 * reach, near, far)).child(last)
}

/// A knob of `albedo` centred on its parent's left edge across a slider's row, easing to its grown size and darker
/// edge while `handled` and back, `key` naming its motion.
pub fn handle(key: &str, albedo: Hsla, handled: bool) -> Div {
    let grown = motion::eased(&format!("knob:{key}"), if handled { 1.0 } else { 0.0 }, motion::RISE, motion::EASE_OUT_BACK);
    let grow = (theme::KNOB_GROW * grown.at).round();
    let knob = cap(albedo, (theme::KNOB_WIDTH + 2.0 * grow, theme::SLIDER_HEIGHT + 2.0 * grow), grown.at.clamp(0.0, 1.0));
    knob.ml(px(-(theme::KNOB_WIDTH / 2.0 + grow))).mt(px(-grow)).children(grown.frames())
}

/// The knob `w` by `h`: a small level keycap of `albedo` in a black edge darkening `deep` of the way to under the hand,
/// its two grips dark on a light cap.
fn cap(albedo: Hsla, (w, h): (f32, f32), deep: f32) -> Div {
    let edge = alpha(c(theme::BLACK), theme::pick(theme::KNOB_EDGE) * relief(deep));
    let (on_dark, on_light) = theme::GRIP_INK;
    let ink = c(if lightness(albedo) > theme::GRIP_TURN { on_light } else { on_dark });
    let grip = || div().w(px(1.0)).h(px(theme::GRIP)).bg(ink);
    let (top, foot) = (theme::KEY_RING + theme::SMALL_WALL, theme::KEY_RING + theme::SMALL_FOOT);
    let key = div().relative().w(px(w)).h(px(h)).flex_none().pt(px(top)).pb(px(foot)).rounded(px(theme::KNOB_RADIUS)).bg(edge);
    key.flex().items_center().justify_center().gap(px(theme::SPACE_XS)).child(face(albedo, h)).child(grip()).child(grip())
}

/// A small level keycap's lit walls and dished face on `albedo` inside its edge, on the keycap's own light.
fn face(albedo: Hsla, h: f32) -> Div {
    let (ring, wall, foot) = (theme::KEY_RING, theme::SMALL_WALL, theme::SMALL_FOOT);
    let (radius, albedo) = (theme::KNOB_RADIUS - ring, albedo.into());
    let walls = light::walls(div().absolute().inset(px(ring)).rounded(px(radius)), albedo, h - 2.0 * ring, (wall, foot), radius, true);
    let dished = div().absolute().top(px(ring + wall)).bottom(px(ring + foot)).left(px(ring + wall)).right(px(ring + wall));
    div().absolute().inset_0().child(walls).child(dished.rounded(px(radius - wall)).bg(light::face(albedo, h - 2.0 * ring - wall - foot)))
}

/// The share of a well's shade or a knob's edge `deep` of the way from rest to under the hand.
fn relief(deep: f32) -> f32 {
    theme::RELIEF_AT_REST + (1.0 - theme::RELIEF_AT_REST) * deep
}

/// The `−` or `+` keycap beside rail `id`, as tall as its knob, sinking under the hand, probed for the scripts.
pub fn nudge(id: &str, up: bool) -> Stateful<Div> {
    let glyph = if up { "+" } else { "−" };
    let side = theme::SLIDER_HEIGHT;
    let key = crate::ds::small_key(format!("key-{id}-{glyph}"), side, side, theme::NUDGE_RADIUS);
    key.child(icon(if up { "plus" } else { "minus" }, theme::NUDGE_GLYPH, theme::SELECTED))
}

/// Slider `id`'s value, in the secondary ink until the hand is on its slider.
pub fn value(id: &str, readout: SharedString) -> Div {
    let value = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).whitespace_nowrap();
    value.group_hover(format!("slider-{id}"), |s| s.text_color(c(theme::TEXT))).child(readout)
}

/// Slider `id`'s row: its label and value over the rail between its `−` and `+`, the hand on it bringing out its hues.
pub fn row(id: &str, label: impl IntoElement, value: impl IntoElement, minus: impl IntoElement, rail: impl IntoElement, plus: impl IntoElement) -> Div {
    let head = div().flex().items_center().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE)).line_height(px(theme::LABEL_LINE));
    let head = head.child(div().flex_1().text_color(c(theme::TEXT)).child(label)).child(value);
    let line = div().flex().items_center().gap(px(theme::SPACE_SM)).mt(px(theme::SPACE_XS)).child(minus).child(rail).child(plus);
    let row = div().group(SharedString::from(format!("slider-{id}"))).relative().flex().flex_col();
    row.child(sense(format!("slider:{id}").into(), false)).child(head).child(line)
}

/// Whether an ink is a hue rather than a grey: its HSV saturation past `HUED`.
fn hued(ink: Hsla) -> bool {
    let Rgba { r, g, b, .. } = ink.into();
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    most > 0.0 && (most - least) / most > theme::HUED
}

/// OKLab's lightness of `ink`, past which a knob's grips turn dark.
fn lightness(ink: Hsla) -> f32 {
    let Rgba { r, g, b, .. } = ink.into();
    let linear = |v: f32| if v <= 0.04045 { f64::from(v) / 12.92 } else { ((f64::from(v) + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (linear(r), linear(g), linear(b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s) as f32
}

fn alpha(ink: Hsla, a: f32) -> Hsla {
    Hsla { a, ..ink }
}

/// `share` of the way from `a` to `b`, in sRGB.
fn mix(a: Hsla, b: Hsla, share: f32) -> Hsla {
    let (a, b): (Rgba, Rgba) = (a.into(), b.into());
    let at = |x: f32, y: f32| x + (y - x) * share;
    Rgba { r: at(a.r, b.r), g: at(a.g, b.g), b: at(a.b, b.b), a: at(a.a, b.a) }.into()
}

#[cfg(test)]
mod tests;
