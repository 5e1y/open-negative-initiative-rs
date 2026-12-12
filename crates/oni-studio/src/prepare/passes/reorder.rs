//! RGB Passes' order as a hand moves it: the first frame's three files over a hollow of chips, each file's band in
//! capture order; a chip dragged along the hollow lands where it is let go, the others stepping aside, the roll regrouped.

use crate::ds::theme::{self, c, px};
use crate::ds::{self, geom, motion};
use crate::studio::Studio;
use gpui::{
    AnyElement, App, Context, CursorStyle, DispatchPhase, Div, Entity, MouseButton, MouseMoveEvent, MouseUpEvent, ObjectFit, RenderOnce, Window,
    canvas, div, img, prelude::*,
};
use oni_settings::frame::{Channel, PassOrder};

/// The hollow's probe, which a press and a drag read their place along.
const HOLLOW: &str = "pass-reorder";

/// A chip a hand carries: its place, where the press fell along the window, and how far the hand went since, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Carried {
    at: usize,
    pressed: f32,
    travel: f32,
}

/// The chips' pitch along a hollow `wide` points across holding `n`, a hairline between them.
fn pitch(wide: f32, n: usize) -> f32 {
    (wide - 2.0 * theme::SPACE_XS + theme::RULE) / n.max(1) as f32
}

/// The place among `n` a chip carried from `at` lands on, its hand gone `travel` points, the chips `pitch` apart.
fn target(at: usize, travel: f32, pitch: f32, n: usize) -> usize {
    (at as f32 + travel / pitch).round().clamp(0.0, n.saturating_sub(1) as f32) as usize
}

/// Where chip `i` stands while the one carried from `held` would land on `to`: those between step aside toward it.
fn slot(i: usize, held: usize, to: usize) -> usize {
    match i {
        _ if i == held => i,
        _ if held < to && i > held && i <= to => i - 1,
        _ if to < held && i >= to && i < held => i + 1,
        _ => i,
    }
}

/// The order whose band at `from` moved to `to`, the others keeping their turn.
pub fn moved(order: PassOrder, from: usize, to: usize) -> Option<PassOrder> {
    let mut bands = order.channels().to_vec();
    if from >= bands.len() || to >= bands.len() {
        return None;
    }
    let band = bands.remove(from);
    bands.insert(to, band);
    PassOrder::ALL.into_iter().find(|o| o.channels()[..] == bands[..])
}

/// A band's chip: its letter in its channel's ink on the track, or carried, the canvas's on the selection's face.
fn chip(i: usize, band: Channel, held: bool, x: f32) -> Div {
    let ink = if held { theme::CANVAS } else { [theme::CHANNEL_RED, theme::CHANNEL_GREEN, theme::CHANNEL_BLUE][band.index()] };
    let chip = div().relative().left(px(x.round())).flex_1().h_full().rounded_full().bg(c(if held { theme::SELECTED } else { theme::TRACK }));
    let chip = chip.flex().items_center().justify_center().text_size(px(theme::LABEL_SIZE)).text_color(c(ink));
    chip.child(band.letter()).child(geom::probe(format!("pass-chip-{i}")))
}

/// The chips' slides forgotten, so each next stands where it is laid.
fn forget_chips(n: usize) {
    (0..n).for_each(|i| motion::forget(&format!("pass-chip-{i}")));
}

/// The hollow of chips, which holds the chip a hand carries: a hold lives no longer than the hollow it was taken from.
#[derive(IntoElement)]
struct Hollow {
    studio: Entity<Studio>,
    order: PassOrder,
    free: bool,
}

impl RenderOnce for Hollow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let n = self.order.channels().len();
        // A hollow laid anew stands its chips at rest.
        let held = window.use_keyed_state("pass-reorder-held", cx, |_, _| {
            forget_chips(n);
            None::<Carried>
        });
        let carried = *held.read(cx);
        let pitch = geom::get(HOLLOW).map(|b| pitch(f32::from(b.size.width), n));
        let to = carried.zip(pitch).map(|(h, p)| target(h.at, h.travel, p, n));
        let chips = self.order.channels().into_iter().enumerate().map(|(i, band)| {
            let aside = match (carried, to, pitch) {
                (Some(h), Some(to), Some(p)) => (slot(i, h.at, to) as f32 - i as f32) * p,
                _ => 0.0,
            };
            let shown = motion::eased(&format!("pass-chip-{i}"), aside, motion::SLIDE, motion::EASE_OUT);
            match carried.filter(|h| h.at == i) {
                Some(h) => chip(i, band, true, h.travel),
                None => chip(i, band, false, shown.at).children(shown.frames()),
            }
        });
        let hollow = ds::segmented().id(HOLLOW).children(chips).child(geom::probe(HOLLOW));
        let hollow = hollow.when(self.free, |h| {
            let (down, moved, up, studio) = (held.clone(), held.clone(), held.clone(), self.studio.clone());
            let h = h.cursor(CursorStyle::OpenHand).on_mouse_down(MouseButton::Left, move |e, _w, cx| carry(&down, f32::from(e.position.x), n, cx));
            let h = h.on_mouse_move(move |e, _w, cx| carry_to(&moved, e, n, cx));
            h.on_mouse_up(MouseButton::Left, move |_e, _w, cx| let_go(&up, &studio, cx))
        });
        hollow.children(carried.map(|_| follow(held, self.studio, n)))
    }
}

/// A press at `x` along the window takes the chip under it.
fn carry(held: &Entity<Option<Carried>>, x: f32, n: usize, cx: &mut App) {
    let Some(b) = geom::get(HOLLOW) else { return };
    let left = f32::from(b.left()) + theme::SPACE_XS;
    let at = ((x - left) / pitch(f32::from(b.size.width), n)).floor().clamp(0.0, n.saturating_sub(1) as f32) as usize;
    held.update(cx, |h, cx| {
        *h = Some(Carried { at, pressed: x, travel: 0.0 });
        cx.notify();
    });
}

/// The hand moved while it carries a chip; a move with no button down missed the release, so the chip goes back unmoved.
fn carry_to(held: &Entity<Option<Carried>>, e: &MouseMoveEvent, n: usize, cx: &mut App) {
    held.update(cx, |h, cx| {
        let Some(carried) = h.as_mut() else { return };
        match e.pressed_button {
            Some(MouseButton::Left) => carried.travel = f32::from(e.position.x) - carried.pressed,
            _ => {
                *h = None;
                forget_chips(n);
            }
        }
        cx.notify();
    });
}

/// The chip let go: its band moved where it landed.
fn let_go(held: &Entity<Option<Carried>>, studio: &Entity<Studio>, cx: &mut App) {
    let Some(h) = held.update(cx, |h, cx| h.take().inspect(|_| cx.notify())) else { return };
    studio.update(cx, |this, cx| this.drop_pass(h, cx));
}

/// While a chip is carried, the window's moves and its release wherever the hand goes, laid out of the hollow's flow.
fn follow(held: Entity<Option<Carried>>, studio: Entity<Studio>, n: usize) -> AnyElement {
    let follow = canvas(|_, _, _| (), move |_, (), window, _| {
        let moved = held.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _w, cx| {
            if phase == DispatchPhase::Bubble {
                carry_to(&moved, e, n, cx);
            }
        });
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _w, cx| {
            if phase == DispatchPhase::Bubble {
                let_go(&held, &studio, cx);
            }
        });
    });
    follow.absolute().size_0().into_any_element()
}

impl Studio {
    /// The first frame's `files` in capture order, each over the chip of the band `order` reads it as; while the roll
    /// is free, a chip dragged along the hollow moves its band there.
    pub(super) fn pass_reorder(&self, files: &[String], order: PassOrder, cx: &Context<Self>) -> Div {
        let hollow = Hollow { studio: cx.entity(), order, free: !self.prepare.busy() };
        let wells = div().flex().gap(px(theme::RULE)).px(px(theme::SPACE_XS)).children(files.iter().map(|f| self.pass_picture(f)));
        div().flex().flex_col().gap(px(theme::SPACE_SM)).child(wells).child(hollow)
    }

    /// A file's picture on the canvas's ground, its name under it.
    fn pass_picture(&self, path: &str) -> AnyElement {
        let picture = div().relative().w_full().aspect_ratio(theme::NEGATIVE_RATIO.recip()).rounded(theme::radius_card()).bg(c(theme::CANVAS));
        let picture = picture.children(self.gallery.tiles.get(path).map(|t| img(t.clone()).size_full().rounded(theme::radius_card()).object_fit(ObjectFit::Contain)));
        let name = ds::caption(oni_library::paths::name(path).to_string()).text_color(c(theme::TEXT_TERTIARY)).text_center().truncate();
        div().flex_1().min_w_0().flex().flex_col().gap(px(theme::SPACE_XXS)).child(picture.child(self.tile_watch(path))).child(name).into_any_element()
    }

    /// The chip `h` let go: its band moved where it landed, the roll regrouped on that order; the chips stand at once.
    fn drop_pass(&mut self, h: Carried, cx: &mut Context<Self>) {
        let n = self.pass_order().channels().len();
        forget_chips(n);
        let to = geom::get(HOLLOW).map(|b| target(h.at, h.travel, pitch(f32::from(b.size.width), n), n));
        if let Some(order) = to.filter(|to| *to != h.at).and_then(|to| moved(self.pass_order(), h.at, to)) {
            crate::app::clicks::press();
            self.prepare.digitised.order = Some(order);
            self.save_draft(cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_band_dragged_lands_where_let_go_the_bands_between_stepping_aside_toward_where_it_was() {
        let p = pitch(310.0, 3);
        assert_eq!(p, 101.0);
        assert_eq!([0.0, 0.4, 0.6, 1.6, 9.0, -3.0].map(|t| target(0, t * p, p, 3)), [0, 0, 1, 2, 2, 0], "the nearest place, held at the ends");
        assert_eq!([0, 1, 2].map(|i| slot(i, 0, 2)), [0, 0, 1], "B carried right: G and R step left");
        assert_eq!([0, 1, 2].map(|i| slot(i, 2, 0)), [1, 2, 2], "R carried left: B and G step right");
        assert_eq!(moved(PassOrder::Bgr, 0, 2), Some(PassOrder::Grb));
        assert_eq!(moved(PassOrder::Bgr, 2, 0), Some(PassOrder::Rbg));
        assert_eq!(moved(PassOrder::Bgr, 1, 1), Some(PassOrder::Bgr));
        assert_eq!(moved(PassOrder::Bgr, 3, 0), None);
        // Twin: a swap of the two ends is not a move, which keeps the middle band's turn.
        assert_ne!(moved(PassOrder::Bgr, 0, 2), Some(PassOrder::Rgb));
        assert_ne!([0, 1, 2].map(|i| slot(i, 0, 2)), [0, 1, 2]);
    }
}
