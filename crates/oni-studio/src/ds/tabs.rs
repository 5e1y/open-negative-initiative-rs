//! Tabs: a hollow sunk to the canvas, one raised pill under the tab taken that slides to the next one taken; a tab
//! answers the hand with its words alone, so a choice never moves a word.

use crate::ds::geom;
use crate::ds::icons::icon;
use crate::ds::motion::{self, Tween};
use crate::ds::theme::{self, c, px};
use gpui::{
    App, Background, BorderStyle, Bounds, BoxShadow, Corners, Div, Hsla, IntoElement, KeyDownEvent, ParentElement, Pixels, RenderOnce, Role,
    SharedString, Stateful, Styled, Window, canvas, div, linear_color_stop, linear_gradient, point, prelude::*, quad, size,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

/// Where a tab was laid this frame, whether it is taken, and whether a hollow's pill stands under it.
struct Laid {
    bounds: Bounds<Pixels>,
    on: bool,
    claimed: bool,
}

/// A hollow's pill under the tab taken, in points from the hollow's left edge: where that tab lies, and the pill's left
/// and width on their way there.
struct Slide {
    tab: SharedString,
    to: (f32, f32),
    x: Tween,
    w: Tween,
}

impl Slide {
    fn at(tab: SharedString, to: (f32, f32)) -> Self {
        Slide { tab, to, x: Tween::at_rest(to.0), w: Tween::at_rest(to.1) }
    }
}

thread_local! {
    static LAID: RefCell<HashMap<SharedString, Laid>> = RefCell::new(HashMap::new());
    static SLIDES: RefCell<HashMap<SharedString, Slide>> = RefCell::new(HashMap::new());
}

/// Tabs, every choice among a few, each a `segment`: a hollow on the canvas's grey sunk in the panel, its edge dark, a
/// shade under its rim and its lower lip lit, the pill under the tab taken.
pub fn segmented() -> Div {
    let lip = BoxShadow { color: c(theme::WELL_LIP.0), offset: point(px(0.0), px(1.0)), blur_radius: px(0.0), spread_radius: px(0.0), inset: false };
    let shade = BoxShadow { color: c(theme::TABS_SHADE), offset: point(px(0.0), px(theme::TABS_DROP)), blur_radius: px(theme::TABS_REACH), spread_radius: px(0.0), inset: true };
    let hollow = div().relative().flex().h(px(theme::TABS_HEIGHT)).gap(px(1.0)).p(px(theme::TABS_INSET - 1.0)).rounded_full().bg(c(theme::CANVAS));
    hollow.border_1().border_color(c(theme::WELL_EDGE)).shadow(vec![lip, shade]).child(pill())
}

/// One tab, its words faded until taken or under the hand, 4 pt from its pill's ends at least, a row's room shared
/// out among its tabs. Taken outside a hollow, it stands on a pill of its own.
pub fn segment(id: impl Into<SharedString>, label: impl Into<SharedString>, on: bool) -> Stateful<Div> {
    tab(id.into(), on, true).child(label.into())
}

/// A walk's step as a tab: its `place` in a disc, a check there once `done`, then its words; out of reach while the
/// walk may not move, faded and deaf to the hand.
pub fn step(id: impl Into<SharedString>, place: usize, label: impl Into<SharedString>, on: bool, done: bool, enabled: bool) -> Stateful<Div> {
    let disc = div().size(px(theme::TABS_STEP)).flex_none().rounded_full().bg(c(theme::TRACK)).flex().items_center().justify_center();
    let disc = match done {
        true => disc.child(icon("check", theme::TABS_CHECK, theme::TEXT)),
        false => disc.text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE)).child(place.to_string()),
    };
    tab(id.into(), on, enabled).gap(px(theme::SPACE_XS)).child(disc).child(label.into())
}

/// A tab's ground under what it shows: faded until taken or under the hand, or out of reach.
fn tab(id: SharedString, on: bool, enabled: bool) -> Stateful<Div> {
    let item = div().id(id.clone()).relative().flex_grow(1.0).h_full().px(px(theme::SPACE_XS)).flex().items_center().justify_center();
    let item = item.rounded_full().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).whitespace_nowrap().role(Role::Tab).aria_selected(on);
    let item = match (on, enabled) {
        (_, false) => item.opacity(theme::DISABLED),
        (true, true) => item.cursor_pointer(),
        (false, true) => item.cursor_pointer().opacity(theme::pick(theme::IDLE)).hover(|s| s.opacity(1.0)).on_click(|_e, _w, _cx| crate::app::clicks::press()),
    };
    item.child(seat(id.clone(), on)).child(geom::probe(id.to_string()))
}

/// The tab's bounds recorded for its hollow's pill; taken with no hollow to slide under it, its own pill.
fn seat(id: SharedString, on: bool) -> impl IntoElement {
    let key = id.clone();
    let prepaint = move |bounds: Bounds<Pixels>, _: &mut Window, _: &mut App| {
        LAID.with(|l| l.borrow_mut().insert(key, Laid { bounds, on, claimed: false }));
    };
    let paint = move |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let alone = on && LAID.with(|l| l.borrow().get(&id).is_some_and(|t| !t.claimed));
        if alone {
            paint_pill(bounds, window);
        }
    };
    canvas(prepaint, paint).absolute().top_0().left_0().size_full()
}

/// The hollow's pill, under its tabs' words: placed on the tab taken as laid this frame, sliding when the choice moves,
/// at once when the layout does.
fn pill() -> impl IntoElement {
    let prepaint = |bounds: Bounds<Pixels>, _: &mut Window, _: &mut App| {
        LAID.with(|l| l.borrow_mut().retain(|_, t| !bounds.contains(&t.bounds.center())));
    };
    let paint = |bounds: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
        let Some((key, tab, at)) = taken(bounds) else { return };
        let to = (f32::from(at.origin.x - bounds.origin.x), f32::from(at.size.width));
        let ((x, w), moving) = SLIDES.with(|s| {
            let mut s = s.borrow_mut();
            let slide = s.entry(key).or_insert_with(|| Slide::at(tab.clone(), to));
            follow(slide, tab, to, motion::now())
        });
        if moving {
            window.request_animation_frame();
        }
        paint_pill(Bounds::new(point(bounds.origin.x + px(x.round()), at.origin.y), size(px(w.round()), at.size.height)), window);
    };
    canvas(prepaint, paint).absolute().top_0().left_0().size_full()
}

/// The pill under `tab` laid at `to`: sliding there from where it shows when the choice moves on a lively spring, laid
/// there at once when the layout moves; where it stands at `now`, and whether it still moves.
fn follow(slide: &mut Slide, tab: SharedString, to: (f32, f32), now: Instant) -> ((f32, f32), bool) {
    if slide.tab != tab {
        (slide.tab, slide.to) = (tab, to);
        slide.x.aim(to.0, motion::GRAB.get(), motion::LIVELY, now);
        slide.w.aim(to.1, motion::GRAB.get(), motion::LIVELY, now);
    } else if slide.to != to {
        *slide = Slide::at(tab, to);
    }
    ((slide.x.at(now), slide.w.at(now)), slide.x.moving(now) || slide.w.moving(now))
}

/// The tab taken among those laid inside `hollow` this frame, claimed for its pill, with the leftmost tab's id naming
/// the hollow across frames.
fn taken(hollow: Bounds<Pixels>) -> Option<(SharedString, SharedString, Bounds<Pixels>)> {
    LAID.with(|l| {
        let mut l = l.borrow_mut();
        let inside = || l.iter().filter(|(_, t)| hollow.contains(&t.bounds.center()));
        let key = inside().min_by(|a, b| a.1.bounds.origin.x.partial_cmp(&b.1.bounds.origin.x).unwrap_or(std::cmp::Ordering::Equal))?.0.clone();
        let tab = inside().find(|(_, t)| t.on)?.0.clone();
        let laid = l.get_mut(&tab)?;
        laid.claimed = true;
        Some((key, tab, laid.bounds))
    })
}

/// A raised pill at `b`: a shadow cast under it, its face sheened at its top and shaded at its foot, its lit edge and
/// the light along its top.
fn paint_pill(b: Bounds<Pixels>, window: &mut Window) {
    let radius = b.size.height / 2.0;
    let corners = Corners::all(radius);
    let cast = BoxShadow { color: c(theme::RAISE_SHADOW), offset: point(px(0.0), px(theme::RAISE_DROP)), blur_radius: px(theme::RAISE_BLUR), spread_radius: px(0.0), inset: false };
    window.paint_drop_shadows(b, corners, &[cast]);
    let (sheen, shade) = (mixed(theme::PILL, 1.0, theme::pick(theme::RAISE_SHEEN)), mixed(theme::PILL, 0.0, theme::RAISE_SHADE));
    let face: Background = linear_gradient(180.0, linear_color_stop(sheen, 0.0), linear_color_stop(shade, 1.0));
    window.paint_quad(quad(b, corners, face, px(1.0), c(theme::RAISE_EDGE), BorderStyle::Solid));
    let end = px((f32::from(radius) * theme::RAISE_LIGHT_END).round());
    let light = Bounds::new(point(b.origin.x + end, b.origin.y + px(1.0)), size((b.size.width - end * 2.0).max(px(0.0)), px(1.0)));
    window.paint_quad(gpui::fill(light, c(theme::RAISE_LIGHT)));
}

/// `fill` moved `share` of the way toward white (1) or black (0), its alpha kept.
pub fn mixed(fill: theme::Colour, toward: f32, share: f32) -> Hsla {
    let a: gpui::Rgba = c(fill).into();
    let m = |v: f32| v + (toward - v) * share;
    gpui::Rgba { r: m(a.r), g: m(a.g), b: m(a.b), a: a.a }.into()
}

type Pick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// `hollow`'s tabs on Tab's walk as one stop named `id`, ringed whole: ← and → take the tab beside the one `taken`, one
/// out of reach (`live` false) passed over, none past either end, as a radio group does.
pub fn keyed(hollow: Div, id: impl Into<SharedString>, live: Vec<bool>, taken: Option<usize>, pick: Pick) -> Stateful<Div> {
    let id = id.into();
    let hollow = hollow.id(id.clone()).role(Role::TabList).on_key_down(move |e: &KeyDownEvent, window, cx| {
        let k = &e.keystroke;
        let by = match k.key.as_str() {
            "left" => -1,
            "right" => 1,
            _ => return,
        };
        if !(k.modifiers.control || k.modifiers.platform || k.modifiers.alt) {
            cx.stop_propagation();
            if let Some(next) = beside(taken, &live, by) {
                pick(&next, window, cx);
            }
        }
    });
    crate::ds::keycap::focus::control(hollow, &id, px(theme::TABS_HEIGHT / 2.0))
}

/// The tab `by` places from the one taken, from before the first or past the last while none is, passing over one out
/// of reach; none past either end.
fn beside(taken: Option<usize>, live: &[bool], by: isize) -> Option<usize> {
    let from = taken.map_or(if by > 0 { -1 } else { live.len() as isize }, |t| t as isize);
    let out = |i: isize| usize::try_from(i).ok().and_then(|i| live.get(i)) == Some(&false);
    let next = if out(from + by) { from + 2 * by } else { from + by };
    usize::try_from(next).ok().filter(|&i| live.get(i) == Some(&true))
}

/// A row of tabs laid from their words: the one taken and what a press on another asks; `id` names each tab `{id}-{i}`
/// for a script's click.
#[derive(IntoElement)]
pub struct Tabs {
    id: SharedString,
    labels: Vec<SharedString>,
    selected: Option<usize>,
    pick: Option<Pick>,
}

pub fn tabs(id: impl Into<SharedString>, labels: impl IntoIterator<Item = impl Into<SharedString>>) -> Tabs {
    let labels = labels.into_iter().map(Into::into).collect();
    Tabs { id: id.into(), labels, selected: None, pick: None }
}

impl Tabs {
    pub fn selected(mut self, i: Option<usize>) -> Self {
        self.selected = i;
        self
    }

    /// What a press on a tab not taken asks, its place handed: a studio's listener as it stands.
    pub fn on_pick(mut self, pick: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.pick = Some(Rc::new(pick));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(self, _w: &mut Window, _cx: &mut App) -> impl IntoElement {
        let Tabs { id, labels, selected, pick } = self;
        let tab = |(i, label): (usize, SharedString)| {
            let item = segment(SharedString::from(format!("{id}-{i}")), label, selected == Some(i));
            let pick = pick.clone().filter(|_| selected != Some(i));
            item.when_some(pick, |d, pick| d.on_click(move |_e, w, cx| pick(&i, w, cx)))
        };
        let live = vec![true; labels.len()];
        let hollow = segmented().children(labels.into_iter().enumerate().map(tab));
        match pick {
            Some(pick) => keyed(hollow, format!("{id}-tabs"), live, selected, pick).into_any_element(),
            None => hollow.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_choice_slides_the_pill_from_where_it_stood() {
        let t0 = Instant::now();
        let mut s = Slide::at("a".into(), (0.0, 80.0));
        let ((x, _), moving) = follow(&mut s, "b".into(), (100.0, 80.0), t0);
        assert!(moving && x == 0.0, "it sets off from the tab it stood on: {x}");
        let ((x, _), moving) = follow(&mut s, "b".into(), (100.0, 80.0), t0 + motion::GRAB.full() / 8);
        assert!(moving && x > 0.0 && x < 100.0, "on its way it lies between the two tabs: {x}");
        let ((x, _), moving) = follow(&mut s, "b".into(), (100.0, 80.0), t0 + motion::GRAB.full() * 8);
        assert!(!moving && x == 100.0, "it rests on the tab taken once settled: {x}");
        // The twin: a pill laid at once stands on the tab taken on its way, which the check above refuses.
        let x = Tween::at_rest(100.0).at(t0 + motion::GRAB.full() / 8);
        assert!(!(x > 0.0 && x < 100.0), "a jump fails the check: {x}");
    }

    #[test]
    fn an_arrow_takes_the_tab_beside_passing_over_one_out_of_reach_and_never_round() {
        let all = [true, true, true];
        assert_eq!((beside(Some(1), &all, 1), beside(Some(1), &all, -1)), (Some(2), Some(0)));
        assert_eq!(beside(Some(0), &[true, false, true], 1), Some(2), "a tab out of reach passed over");
        assert_eq!(beside(Some(0), &[true, false, false], 1), None, "one passed over, no more");
        assert_eq!((beside(None, &all, 1), beside(None, &all, -1)), (Some(0), Some(2)), "none taken: the first or the last");
        // Twin: past the last, a step going round would take the first; the row's end holds.
        assert_eq!((beside(Some(2), &all, 1), beside(Some(0), &all, -1)), (None, None));
    }

    #[test]
    fn a_layout_moved_lays_the_pill_at_once() {
        let t0 = Instant::now();
        let mut s = Slide::at("b".into(), (100.0, 80.0));
        let ((x, w), moving) = follow(&mut s, "b".into(), (140.0, 90.0), t0);
        assert!(!moving && (x, w) == (140.0, 90.0), "a wider window moves no choice: the pill stands on its tab at once");
        // The twin: the same move as a new choice slides.
        let ((x, _), moving) = follow(&mut s, "c".into(), (240.0, 90.0), t0);
        assert!(moving && x == 140.0, "a choice sets off from where it stood");
    }
}
