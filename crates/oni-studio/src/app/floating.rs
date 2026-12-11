//! A column folded beside the photo slides back over the card from its side as the pointer meets its edge, peeking as it
//! nears; it goes once the pointer leaves, unless a press in it opened a menu, which keeps it until the card is met.

use crate::ds::geom;
use crate::ds::motion::{self, Tween};
use crate::ds::theme::{self, px};
use crate::studio::Studio;
use gpui::{
    AnyElement, Bounds, Context, DispatchPhase, HoverListenerMode, IntoElement, MouseDownEvent, MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    SharedString, canvas, div, prelude::*,
};
use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// The library's column, folded at the card's left, or the panel's, at its right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Library,
    Panel,
}

impl Side {
    pub const BOTH: [Side; 2] = [Side::Library, Side::Panel];

    pub fn name(self) -> &'static str {
        match self {
            Side::Library => "library",
            Side::Panel => "panel",
        }
    }

    /// The column's width over the card: its own, with its surface's edge and inset on either side.
    pub fn width(self) -> f32 {
        let own = match self {
            Side::Library => theme::LIBRARY_WIDTH,
            Side::Panel => theme::PANEL_WIDTH,
        };
        own + 2.0 * (theme::SPACE_SM + theme::RULE)
    }
}

/// One folded column's slide over the card.
#[derive(Clone, Copy, Debug)]
pub struct Slid {
    /// Folded beside a photo: the column floats.
    pub floats: bool,
    /// Out whole, from the pointer meeting its edge until it leaves it.
    pub revealed: bool,
    /// Kept out once the pointer left it, a press since it came having opened what took the pointer.
    pub held: bool,
    /// The window's presses as the pointer came onto it.
    entered_at: u32,
    /// The pointer on the column.
    over: bool,
    /// The pointer on the card within `PEEK_ZONE` of the column's side.
    pub peeking: bool,
    /// How far the column stands out over the card.
    out: Tween,
}

impl Slid {
    fn new(floats: bool) -> Slid {
        Slid { floats, revealed: false, held: false, entered_at: 0, over: false, peeking: false, out: Tween::at_rest(0.0) }
    }

    /// The pointer came onto the column, the window's `presses` so far, or left it, onto the card or not: it goes back
    /// unless a press since it came opened what took the pointer.
    fn hovered(&mut self, over: bool, card: bool, presses: u32) {
        self.over = over;
        if over {
            (self.entered_at, self.held, self.revealed) = (presses, false, true);
        } else if card || presses == self.entered_at {
            self.back();
        } else {
            self.held = true;
        }
    }

    /// The pointer met the column's edge on the card.
    fn met(&mut self) {
        self.revealed = true;
    }

    /// Met at its edge but never entered: it goes back once the pointer lies on the card `past` where it stands out
    /// whole, no button down, as no leaving of it will ever be heard.
    fn strayed(&mut self, past: bool, pressed: bool) -> bool {
        let goes = self.revealed && !self.held && !self.over && past && !pressed;
        if goes {
            self.back();
        }
        goes
    }

    /// The pointer on the card, a button down or not: a held column goes back once no button holds the pointer.
    fn settle(&mut self, card: bool, pressed: bool) -> bool {
        let goes = self.held && card && !self.over && !pressed;
        if goes {
            self.back();
        }
        goes
    }

    fn back(&mut self) {
        (self.revealed, self.held, self.over) = (false, false, false);
    }

    /// Aimed out whole while revealed and at its edge while peeking, over `pace`; back at once, so the card under it is
    /// the hand's again.
    fn aim(&mut self, width: f32, pace: Duration, now: Instant) {
        let (out, moves) = match (self.floats, self.revealed, self.peeking) {
            (false, ..) => (0.0, false),
            (true, true, _) => (width, true),
            (true, false, true) => (theme::PEEK, true),
            (true, false, false) => (0.0, false),
        };
        self.out.aim(out, if moves { pace } else { Duration::ZERO }, motion::OUT, now);
    }

    /// How far it stands out at `now`, and whether it still moves.
    pub fn shown(&self, now: Instant) -> motion::Shown {
        motion::Shown { at: self.out.at(now), moving: self.out.moving(now) }
    }
}

/// Whether the pointer at `at` lies on the card at `card` within `PEEK_ZONE` of `side`'s edge, along the column's height.
fn peeks(side: Side, at: Point<Pixels>, card: Bounds<Pixels>) -> bool {
    let inside = f32::from(match side {
        Side::Library => at.x - card.left(),
        Side::Panel => card.right() - at.x,
    });
    (0.0..theme::PEEK_ZONE).contains(&inside) && at.y > card.top() && at.y < card.bottom()
}

/// Whether the pointer at `at` lies on the card at `card` past where `side`'s column stands out whole.
fn past(side: Side, at: Point<Pixels>, card: Bounds<Pixels>) -> bool {
    let inside = f32::from(match side {
        Side::Library => at.x - card.left(),
        Side::Panel => card.right() - at.x,
    });
    inside >= side.width() && card.contains(&at)
}

/// Both columns' slides, and what of the window they read: its presses, the pointer, the card under it.
#[derive(Clone, Copy, Debug)]
pub struct Floating {
    library: Slid,
    panel: Slid,
    /// Every press in the window, counted before any element hears it.
    presses: u32,
    /// A button held down, which keeps a held column out until it comes up.
    pressed: bool,
    /// The pointer on the card or its status line, under no overlay.
    card: bool,
}

impl Default for Floating {
    fn default() -> Floating {
        Floating { library: Slid::new(false), panel: Slid::new(false), presses: 0, pressed: false, card: false }
    }
}

impl Floating {
    pub fn get(&self, side: Side) -> &Slid {
        match side {
            Side::Library => &self.library,
            Side::Panel => &self.panel,
        }
    }

    fn slid(&mut self, side: Side) -> &mut Slid {
        match side {
            Side::Library => &mut self.library,
            Side::Panel => &mut self.panel,
        }
    }

    /// Each held column whose time has come laid back; whether any went.
    fn settle(&mut self) -> bool {
        let (card, pressed) = (self.card, self.pressed);
        self.library.settle(card, pressed) | self.panel.settle(card, pressed)
    }

    fn floating(&self) -> bool {
        self.library.floats || self.panel.floats
    }
}

impl Studio {
    /// Whether each column floats, laid back where that changed, and how far it stands out aimed.
    pub fn lay_floating(&mut self) {
        let beside = self.editing && !self.export.sheet.open;
        let now = motion::now();
        for side in Side::BOTH {
            let floats = beside && self.folded_column(side);
            let slid = self.editor.floating.slid(side);
            if slid.floats != floats {
                *slid = Slid::new(floats);
            }
            slid.aim(side.width(), motion::REVEAL.get(), now);
        }
    }

    fn folded_column(&self, side: Side) -> bool {
        match side {
            Side::Library => self.editor.library_hidden,
            Side::Panel => self.editor.panel.hidden,
        }
    }

    /// The folded columns over the card: the window's hooks, each one's edge, and the column while it stands out.
    pub fn floating(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let f = &self.editor.floating;
        if !f.floating() {
            return Vec::new();
        }
        let now = motion::now();
        let mut laid = vec![hooks(cx).into_any_element()];
        for side in Side::BOTH.into_iter().filter(|s| f.get(*s).floats) {
            laid.push(edge(side, cx));
            let (slid, shown) = (f.get(side), f.get(side).shown(now));
            if shown.at <= 0.0 && !slid.revealed {
                continue;
            }
            let content = match side {
                Side::Library => self.nav_column(cx).map(|n| div().size_full().pt(px(theme::COLUMN_INSET)).pb(theme::radius_card()).child(n).into_any_element()),
                Side::Panel => Some(self.panel(cx).into_any_element()),
            };
            laid.push(column(side, shown.at, content, cx));
            laid.extend(shown.frames().map(IntoElement::into_any_element));
        }
        laid
    }

    /// The card under the pointer or not: a held column goes back once it is.
    fn card_hovered(&mut self, over: bool, cx: &mut Context<Self>) {
        self.editor.floating.card = over;
        if self.editor.floating.settle() {
            cx.notify();
        }
    }

    fn column_hovered(&mut self, side: Side, over: bool, cx: &mut Context<Self>) {
        let f = &mut self.editor.floating;
        let (card, presses) = (f.card, f.presses);
        f.slid(side).hovered(over, card, presses);
        cx.notify();
    }

    fn edge_met(&mut self, side: Side, cx: &mut Context<Self>) {
        self.editor.floating.slid(side).met();
        cx.notify();
    }

    /// The pointer in the window or gone from it, a button down or not: each column's edge peeks while it nears it.
    fn pointed(&mut self, at: Option<Point<Pixels>>, pressed: bool, cx: &mut Context<Self>) {
        let f = &mut self.editor.floating;
        f.pressed = pressed;
        let card = geom::get("card");
        let mut stirred = false;
        for side in Side::BOTH {
            let peeking = matches!((at, card), (Some(p), Some(b)) if peeks(side, p, b));
            let gone_past = matches!((at, card), (Some(p), Some(b)) if past(side, p, b));
            let slid = f.slid(side);
            if slid.floats && slid.peeking != peeking {
                slid.peeking = peeking;
                stirred = true;
            }
            stirred |= slid.strayed(gone_past, pressed);
        }
        if stirred | f.settle() {
            cx.notify();
        }
    }

    /// The hover over the card and its status line, which a held column reads.
    pub fn card_area(&self, area: gpui::Stateful<gpui::Div>, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        let area = area.hover_listener_mode(HoverListenerMode::InputModalityIndependent);
        area.on_hover(cx.listener(|this, over: &bool, _w, cx| this.card_hovered(*over, cx)))
    }

    /// What a check reads of the folded columns: whether each floats, stands revealed or held, and how far it is out.
    pub fn floating_state(&self) -> serde_json::Value {
        let now = motion::now();
        let one = |s: Side| {
            let slid = self.editor.floating.get(s);
            serde_json::json!({ "floats": slid.floats, "revealed": slid.revealed, "held": slid.held, "peeking": slid.peeking, "out": slid.shown(now).at })
        };
        serde_json::json!({ "library": one(Side::Library), "panel": one(Side::Panel) })
    }
}

/// The window's presses, counted before any element hears them, and the pointer wherever it goes.
fn hooks(cx: &Context<Studio>) -> impl IntoElement {
    let entity = cx.entity().downgrade();
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            let e = entity.clone();
            window.on_mouse_event(move |_: &MouseDownEvent, phase, _w, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = e.update(cx, |this, _| {
                        this.editor.floating.presses += 1;
                        this.editor.floating.pressed = true;
                    });
                }
            });
            let e = entity.clone();
            window.on_mouse_event(move |ev: &MouseUpEvent, phase, _w, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = e.update(cx, |this, cx| this.pointed(Some(ev.position), false, cx));
                }
            });
            let e = entity.clone();
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _w, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = e.update(cx, |this, cx| this.pointed(Some(ev.position), ev.pressed_button.is_some(), cx));
                }
            });
            let e = entity.clone();
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _w, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = e.update(cx, |this, cx| this.pointed(None, false, cx));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// A folded column's edge on the card: the pointer meeting it brings the column out whole.
fn edge(side: Side, cx: &Context<Studio>) -> AnyElement {
    let name = format!("edge-{}", side.name());
    let strip = div().id(SharedString::from(name.clone())).absolute().top_0().bottom_0().w(px(theme::SPACE_MD));
    let strip = match side {
        Side::Library => strip.left_0(),
        Side::Panel => strip.right_0(),
    };
    let strip = strip.hover_listener_mode(HoverListenerMode::InputModalityIndependent).child(geom::probe(name));
    strip.on_hover(cx.listener(move |this, over: &bool, _w, cx| if *over { this.edge_met(side, cx) })).into_any_element()
}

/// The column `out` from the card's side, on a surface afloat inset from the card's edges.
fn column(side: Side, out: f32, content: Option<AnyElement>, cx: &Context<Studio>) -> AnyElement {
    let (name, width) = (format!("floating-{}", side.name()), side.width());
    let at = px((out - width).round());
    let col = div().id(SharedString::from(name.clone())).absolute().top_0().bottom_0().w(px(width)).p(px(theme::SPACE_SM)).occlude();
    let col = match side {
        Side::Library => col.left(at),
        Side::Panel => col.right(at),
    };
    let surface = crate::ds::outward(theme::PANEL, theme::radius_card(), 0.0).size_full().flex().flex_col().children(content);
    let col = col.hover_listener_mode(HoverListenerMode::InputModalityIndependent).child(surface).child(geom::probe(name));
    col.on_hover(cx.listener(move |this, over: &bool, _w, cx| this.column_hovered(side, *over, cx))).into_any_element()
}
