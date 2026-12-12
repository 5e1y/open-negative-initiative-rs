//! Each canvas tool held, shown on the card: a ring of its ink round it, nested in its keys' order, an inner ring set in
//! by those outside it, and its tab hanging from its key in the bar, or running from the panel's keycap, onto its ring.
//! The rings lie over the window, never in the card's layout, so holding a tool moves no pixel of the photo.

use crate::ds::motion::{self, Tween};
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{AnyElement, Bounds, Corners, IntoElement, Pixels, Styled, Window, canvas, point, size};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The card's place and the film base keycap's, laid this frame.
pub const CARD: &str = "ring-card";
pub const BASE_KEY: &str = "ring-base-key";

thread_local! {
    static MARKS: RefCell<HashMap<&'static str, Bounds<Pixels>>> = RefCell::new(HashMap::new());
}

/// An invisible element recording its parent's place under `name` for the frame being drawn.
pub fn mark(name: &'static str) -> impl IntoElement {
    canvas(move |b, _, _| MARKS.with(|m| { m.borrow_mut().insert(name, b); }), |_, (), _, _| {}).absolute().top_0().left_0().size_full()
}

/// Every place marked forgotten as a frame begins, so an element no longer laid leaves no tab behind.
pub fn forget() {
    MARKS.with(|m| m.borrow_mut().clear());
}

/// Where `name` was laid in the last frame drawn.
pub fn marked(name: &str) -> Option<Bounds<Pixels>> {
    MARKS.with(|m| m.borrow().get(name).copied())
}

/// The tools with a ring, outside in: the bar's keys in their order, then Film Base's pick in the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sheet,
    Crop,
    Dust,
    Compare,
    Base,
}

impl Kind {
    pub const ALL: [Kind; 5] = [Kind::Sheet, Kind::Crop, Kind::Dust, Kind::Compare, Kind::Base];

    fn ink(self) -> theme::Colour {
        match self {
            Kind::Sheet => theme::SHEET,
            Kind::Crop => theme::CROP,
            Kind::Dust => theme::DUST,
            Kind::Compare => theme::COMPARE,
            Kind::Base => theme::BASE,
        }
    }

    /// The bar key its tab hangs from; Film Base's runs from the panel instead.
    fn key(self) -> Option<&'static str> {
        match self {
            Kind::Sheet => Some("sheet"),
            Kind::Crop => Some("crop"),
            Kind::Dust => Some("dedust"),
            Kind::Compare => Some("compare"),
            Kind::Base => None,
        }
    }
}

/// One ring: whether its tool is held, its opacity and its inset, both easing.
#[derive(Clone, Copy, Debug)]
struct Ring {
    open: bool,
    come: Tween,
    inset: Tween,
}

/// The five rings, outside in.
#[derive(Clone, Copy, Debug)]
pub struct Rings {
    rings: [Ring; 5],
}

impl Default for Rings {
    fn default() -> Rings {
        Rings { rings: [Ring { open: false, come: Tween::at_rest(0.0), inset: Tween::at_rest(0.0) }; 5] }
    }
}

/// How the rings are drawn this frame: each laid ring's ink, opacity and inset, and the card's square corners.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Laid {
    pub rings: [Option<(f32, f32)>; 5],
    pub square_left: bool,
    pub square_right: bool,
}

impl Rings {
    /// The tools held now, `open` outside in, at `now`: a ring set in by every ring held outside it, easing in or out
    /// over `fade`, its inset moving over `slide`; a ring appearing lays its inset at once.
    pub fn hold(&mut self, open: [bool; 5], fade: Duration, slide: Duration, now: Instant) {
        let mut depth = 0.0;
        for (ring, open) in self.rings.iter_mut().zip(open) {
            let inset = depth * theme::RING;
            if open && !ring.open && ring.come.at(now) == 0.0 {
                ring.inset = Tween::at_rest(inset);
            } else {
                ring.inset.aim(inset, slide, motion::EASE_OUT, now);
            }
            ring.come.aim(if open { 1.0 } else { 0.0 }, fade, motion::EASE_OUT, now);
            ring.open = open;
            depth += if open { 1.0 } else { 0.0 };
        }
    }

    /// Each ring's opacity and inset in whole points at `now`, none once it has faded.
    pub fn at(&self, now: Instant) -> [Option<(f32, f32)>; 5] {
        self.rings.map(|r| {
            let come = r.come.at(now);
            (r.open || come > 0.0).then(|| (come, r.inset.at(now).round()))
        })
    }

    pub fn moving(&self, now: Instant) -> bool {
        self.rings.iter().any(|r| r.come.moving(now) || r.inset.moving(now))
    }
}

impl Studio {
    /// Which tools the card holds, outside in: the roll together, Crop, De-dust, Compare, and Film Base's pick armed on
    /// the Colour tab; none outside the editor or while a roll is prepared.
    pub fn rings_open(&self) -> [bool; 5] {
        let editing = self.editing && self.prepare.placing.is_none();
        let tab = self.editor.tab;
        let colour = tab == oni_params::Tab::Colour && self.editor.film_base.armed;
        [self.together(), tab == oni_params::Tab::Crop, tab == oni_params::Tab::Dedust, self.editor.split.is_some(), colour].map(|o| editing && o)
    }

    /// The rings over the window, drawn where the card and the keys were laid this frame; none while the export shows.
    pub fn rings_view(&mut self) -> Option<AnyElement> {
        let (fade, slide, now) = (motion::OVERLAY_OUT.get(), motion::QUICK.get(), motion::now());
        let open = if self.export.sheet.open { [false; 5] } else { self.rings_open() };
        self.chrome.rings.hold(open, fade, slide, now);
        let laid = Laid { rings: self.chrome.rings.at(now), square_left: self.editor.library_hidden, square_right: self.editor.panel.hidden };
        if laid.rings.iter().all(Option::is_none) {
            return None;
        }
        let moving = self.chrome.rings.moving(now);
        let paint = move |_: Bounds<Pixels>, (): (), window: &mut Window, _: &mut gpui::App| {
            paint_rings(&laid, window);
            if moving {
                window.request_animation_frame();
            }
        };
        Some(canvas(|_, _, _| (), paint).absolute().inset_0().into_any_element())
    }
}

/// The ring's corners: the card's radius less its inset, square where the card is square.
pub fn corners(inset: f32, square_left: bool, square_right: bool) -> Corners<f32> {
    let round = (f32::from(theme::radius_card()) - inset).max(0.0);
    let (left, right) = (if square_left { 0.0 } else { round }, if square_right { 0.0 } else { round });
    Corners { top_left: left, top_right: 0.0, bottom_right: right, bottom_left: left }
}

fn paint_rings(laid: &Laid, window: &mut Window) {
    let Some(card) = marked(CARD) else { return };
    let tab = (theme::RING_TAB / 2.0).round();
    for (kind, ring) in Kind::ALL.into_iter().zip(laid.rings) {
        let Some((come, inset)) = ring else { continue };
        let ink = c(kind.ink()).opacity(come);
        let set_in = px(inset);
        let rim = Bounds::new(point(card.origin.x + set_in, card.origin.y + set_in), size(card.size.width - set_in * 2.0, card.size.height - set_in * 2.0));
        let k = corners(inset, laid.square_left, laid.square_right);
        let radii = Corners { top_left: px(k.top_left), top_right: px(k.top_right), bottom_right: px(k.bottom_right), bottom_left: px(k.bottom_left) };
        window.paint_quad(gpui::outline(rim, ink, gpui::BorderStyle::Solid).corner_radii(radii).border_widths(px(theme::RING)));
        let reach = px(inset + theme::RING);
        // The tab hangs from the key's foot onto the ring, or runs from the ring across to the panel's keycap.
        let flag = match kind.key() {
            Some(key) => crate::ds::geom::get(key).map(|k| {
                let b = Bounds::new(point(k.origin.x, card.origin.y - px(theme::RING_TAB)), size(k.size.width, px(theme::RING_TAB) + reach));
                (b, Corners { top_left: px(tab), top_right: px(tab), bottom_right: px(0.0), bottom_left: px(0.0) })
            }),
            None => marked(BASE_KEY).filter(|k| k.origin.y >= card.origin.y && k.origin.y + k.size.height <= card.origin.y + card.size.height).map(|k| {
                let b = Bounds::new(point(card.origin.x + card.size.width - reach, k.origin.y), size(reach + px(theme::RING_TAB), k.size.height));
                (b, Corners { top_left: px(0.0), top_right: px(tab), bottom_right: px(tab), bottom_left: px(0.0) })
            }),
        };
        if let Some((b, radii)) = flag {
            window.paint_quad(gpui::fill(b, ink).corner_radii(radii));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FADE: Duration = Duration::from_millis(160);
    const SLIDE: Duration = Duration::from_millis(140);

    #[test]
    fn a_ring_is_set_in_by_every_ring_held_outside_it() {
        let (mut rings, now) = (Rings::default(), Instant::now());
        rings.hold([true, false, true, true, false], FADE, SLIDE, now);
        let at = rings.at(now + FADE);
        assert_eq!(at.map(|r| r.map(|(_, inset)| inset)), [Some(0.0), None, Some(1.0), Some(2.0), None]);
        // Twin: a ring counting the rings not held would sit at its place in the keys, 3 for Compare.
        assert_ne!(at[3].map(|(_, inset)| inset), Some(3.0));
    }

    #[test]
    fn a_ring_let_go_fades_out_and_the_rings_inside_ease_outward() {
        let (mut rings, now) = (Rings::default(), Instant::now());
        rings.hold([true, true, false, false, false], FADE, SLIDE, now);
        let later = now + FADE;
        rings.hold([false, true, false, false, false], FADE, SLIDE, later);
        let half = rings.at(later + FADE / 2);
        let (come, _) = half[0].expect("the ring let go is still laid while it fades");
        assert!(come > 0.0 && come < 1.0);
        assert!(rings.moving(later + FADE / 2));
        let crop = rings.at(later + SLIDE)[1].expect("Crop stays held");
        assert_eq!(crop.1, 0.0, "Crop moves out to the card's edge once Sheet is let go");
        assert_eq!(rings.at(later + FADE)[0], None, "faded, the ring is no longer laid");
        // Twin: a ring that vanished at once would not be laid half way through its fade.
        assert!(half[0].is_some());
    }

    #[test]
    fn a_ring_keeps_the_card_s_square_corners() {
        let k = corners(2.0, true, false);
        assert_eq!((k.top_left, k.top_right, k.bottom_right, k.bottom_left), (0.0, 0.0, f32::from(theme::radius_card()) - 2.0, 0.0));
        assert_eq!(corners(40.0, false, false).bottom_left, 0.0, "never a radius under none");
        // Twin: a ring rounding its top right would leave the card's square corner beside the photo.
        assert_ne!(corners(0.0, false, false).top_right, f32::from(theme::radius_card()));
    }
}
