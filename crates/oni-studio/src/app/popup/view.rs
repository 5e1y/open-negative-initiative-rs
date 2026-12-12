//! The menu drawn over everything: its raised panel where it was asked, an opener's submenu beside it, turned left
//! where the window leaves no room on its right; the hand and the arrows lighting its lines.

use super::{Entry, Spot};
use crate::ds::geom;
use crate::ds::menu::{self, Line};
use crate::ds::theme::{self, px};
use crate::studio::Studio;
use gpui::{Anchor, AnyElement, Context, KeyDownEvent, MouseDownEvent, MouseMoveEvent, Pixels, Point, Window, anchored, canvas, deferred, div, point, prelude::*};

/// The probes the menu's panels are laid under, which the submenu and a press outside both read.
const PANEL: &str = "menu-panel";
const SUB: &str = "menu-sub";

impl Studio {
    /// The menu over everything, kept inside the window.
    pub fn popup_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let p = self.popup.as_ref()?;
        let view = menu::view();
        let tallest = if view.height > px(0.0) { (f32::from(view.height) - 2.0 * theme::SPACE_SM).floor() } else { theme::MENU_TALLEST };
        let (at, least) = match &p.spot {
            Spot::At(at) => (*at, theme::MENU_WIDTH),
            Spot::Under(field) => match geom::get(field) {
                Some(b) => (point(b.left(), b.bottom() + px(theme::SPACE_XXS)), f32::from(b.size.width).round().max(theme::MENU_WIDTH)),
                None => (point(px(0.0), px(0.0)), theme::MENU_WIDTH),
            },
        };
        let lead = menu::lead(&p.entries.iter().map(|e| (&e.line, e.medal > 0)).collect::<Vec<_>>());
        let lines = p.entries.iter().enumerate().flat_map(|(n, e)| {
            let lit = p.lit == Some(n) || p.open == Some(n);
            let line = menu::entry(format!("popup-line-{n}"), &e.line, lead, mark(e), lit);
            let line = line.on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _w, cx| this.popup_pointed(n, ev.position, cx)));
            let line = line.when(!e.line.off, |d| d.cursor_pointer().on_click(cx.listener(move |this, _e, window, cx| this.popup_chosen(n, window, cx))));
            e.line.rule.then(|| menu::divider().into_any_element()).into_iter().chain([line.into_any_element()])
        });
        let focus = p.focus.clone();
        let hold = canvas(
            move |_, window, cx| {
                if !focus.is_focused(window) {
                    let focus = focus.clone();
                    window.defer(cx, move |window, cx| window.focus(&focus, cx));
                }
            },
            |_, (), _, _| {},
        );
        let lines = crate::ds::scroller::scrolled_on("popup-lines", div().flex().flex_col().children(lines)).min_h_0();
        let panel = menu::surface("popup").min_w(px(least)).max_h(px(tallest)).track_focus(&p.focus);
        let panel = panel.on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| this.popup_key(e, window, cx)));
        let panel = panel.on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, window, cx| this.popup_pressed_out(e.position, SUB, window, cx)));
        let panel = panel.child(lines).child(geom::probe(PANEL)).child(menu::view_probe()).child(hold.absolute().size_0());
        let main = deferred(anchored().position(at).snap_to_window().child(menu::fading(panel, p.serial))).with_priority(1);
        let sub = self.sub_view(cx).map(|s| deferred(s).with_priority(2));
        Some(div().absolute().size_0().child(main).children(sub).into_any_element())
    }

    /// The opener's submenu, its first line level with its opener's, on the menu's right or, short of room, its left.
    fn sub_view(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let p = self.popup.as_ref()?;
        let (lines, open) = (p.sub()?, p.open?);
        let (panel, opener) = (geom::get(PANEL)?, geom::get(&format!("popup-line-{open}"))?);
        let width = geom::get(SUB).map_or(px(theme::MENU_WIDTH), |b| b.size.width);
        let view = menu::view();
        let turned = view.width > px(0.0) && panel.right() + width > view.width && panel.left() >= width;
        let top = opener.top() - px(theme::SPACE_XS);
        let (x, corner) = if turned { (panel.left(), Anchor::TopRight) } else { (panel.right(), Anchor::TopLeft) };
        let entries = lines.iter().enumerate().flat_map(|(j, e)| {
            let line = Line { checked: false, ..e.line.clone() };
            let entry = menu::entry(format!("popup-sub-{j}"), &line, theme::MENU_GLYPH, menu::mark(&line), p.sub_lit == Some(j));
            let entry = entry.on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _w, cx| this.popup_sub_pointed(j, ev.position, cx)));
            let entry = entry.when(!e.line.off, |d| d.cursor_pointer().on_click(cx.listener(move |this, _e, window, cx| this.popup_sub_chosen(j, window, cx))));
            e.line.rule.then(|| menu::divider().into_any_element()).into_iter().chain([entry.into_any_element()])
        });
        let sub = menu::surface("popup-sub").min_w(px(theme::MENU_WIDTH)).children(entries).child(geom::probe(SUB));
        let sub = sub.on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, window, cx| this.popup_pressed_out(e.position, PANEL, window, cx)));
        Some(anchored().anchor(corner).position(point(x, top)).snap_to_window().child(sub))
    }

    /// A press outside a panel closes the menu, unless it lands on the other one.
    fn popup_pressed_out(&mut self, at: Point<Pixels>, other: &str, window: &mut Window, cx: &mut Context<Self>) {
        let shown = self.popup.as_ref().is_some_and(|p| other == PANEL || p.sub().is_some());
        if !(shown && geom::get(other).is_some_and(|b| b.contains(&at))) {
            self.close_popup(window, cx);
        }
    }

    /// The pointer on line `n`: lit at once, and its submenu opened or the open one closed once it rests there; a step
    /// heading into the open submenu leaves it open, the lines it crosses unlit.
    fn popup_pointed(&mut self, n: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(p) = self.popup.as_mut() else { return };
        let to = (f32::from(at.x), f32::from(at.y));
        let sub = geom::get(SUB).filter(|_| p.sub().is_some());
        let turned = sub.zip(geom::get(PANEL)).is_some_and(|(s, m)| s.left() < m.left());
        let before = (p.lit, p.sub_lit);
        let heading = p.open != Some(n) && sub.zip(p.last).is_some_and(|(sub, from)| menu::heading(from, to, sub, turned));
        let arm = heading || p.aim != Some(n);
        if !heading {
            (p.lit, p.sub_lit) = (Some(n), None);
            if p.open == Some(n) {
                p.rest += 1;
            }
        }
        (p.aim, p.last) = (Some(n), Some(to));
        if arm && p.open != Some(n) {
            self.popup_arm(cx);
        }
        if self.popup.as_ref().is_some_and(|p| (p.lit, p.sub_lit) != before) {
            cx.notify();
        }
    }

    /// The pointer on the submenu's line `j`: the opener stays lit, the wait for another line called off.
    fn popup_sub_pointed(&mut self, j: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(p) = self.popup.as_mut() else { return };
        let before = p.sub_lit;
        (p.rest, p.aim, p.lit, p.sub_lit, p.last) = (p.rest + 1, p.open, p.open, Some(j), Some((f32::from(at.x), f32::from(at.y))));
        if before != Some(j) {
            cx.notify();
        }
    }

    /// The rest the pointer's line waits on, renewed by each call: past it, the line's submenu opens or the open one closes.
    fn popup_arm(&mut self, cx: &mut Context<Self>) {
        let Some(p) = self.popup.as_mut() else { return };
        p.rest += 1;
        let (rest, serial) = (p.rest, p.serial);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(menu::SUB_DELAY).await;
            let _ = this.update(cx, |this, cx| this.popup_settle(serial, rest, cx));
        })
        .detach();
    }

    fn popup_settle(&mut self, serial: u64, rest: u64, cx: &mut Context<Self>) {
        let Some(p) = self.popup.as_mut().filter(|p| p.serial == serial && p.rest == rest) else { return };
        let Some(aim) = p.aim.filter(|a| Some(*a) != p.open) else { return };
        p.lit = Some(aim);
        match p.entries.get(aim).is_some_and(|e| e.line.opens && !e.line.off) {
            true => self.popup_open_sub(aim, cx),
            false => {
                (p.open, p.sub_lit) = (None, None);
                cx.notify();
            }
        }
    }

    /// Line `n`'s submenu shown beside it, lit.
    pub(super) fn popup_open_sub(&mut self, n: usize, cx: &mut Context<Self>) {
        let Some(p) = self.popup.as_mut() else { return };
        (p.rest, p.aim, p.lit) = (p.rest + 1, Some(n), Some(n));
        if p.open != Some(n) {
            (p.open, p.sub_lit) = (Some(n), None);
        }
        cx.notify();
    }

    fn popup_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.modifiers.platform || k.modifiers.control || k.modifiers.alt {
            return;
        }
        if self.popup_key_named(&k.key, window, cx) {
            cx.stop_propagation();
        }
    }

    /// The arrows walk the lines, or the submenu's once it is entered; → opens an opener's submenu and ← closes it;
    /// Return or Space chooses the line lit, Escape closes the menu. Whether the key was the menu's.
    pub(super) fn popup_key_named(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(p) = self.popup.as_mut() else { return false };
        let inside = p.sub().filter(|_| p.sub_lit.is_some()).map(<[Entry]>::len);
        match key {
            "down" | "up" => {
                let by = if key == "down" { 1 } else { -1 };
                match inside {
                    Some(count) => p.sub_lit = menu::stepped(p.sub_lit, by, count),
                    None => {
                        p.lit = menu::stepped(p.lit, by, p.entries.len());
                        p.aim = p.lit;
                    }
                }
            }
            "right" => {
                if let Some(n) = p.lit.filter(|n| inside.is_none() && p.entries.get(*n).is_some_and(|e| e.line.opens && !e.line.off)) {
                    self.popup_open_sub(n, cx);
                    self.popup.as_mut().into_iter().for_each(|p| p.sub_lit = Some(0));
                }
            }
            "left" => (p.open, p.sub_lit) = (None, None),
            "enter" | "space" => match (inside, p.sub_lit, p.lit) {
                (Some(_), Some(j), _) => self.popup_sub_chosen(j, window, cx),
                (None, _, Some(n)) if p.entries.get(n).is_some_and(|e| e.line.opens) => {
                    self.popup_open_sub(n, cx);
                    self.popup.as_mut().into_iter().for_each(|p| p.sub_lit = Some(0));
                }
                (None, _, Some(n)) => self.popup_chosen(n, window, cx),
                _ => {}
            },
            "escape" => self.close_popup(window, cx),
            _ => return false,
        }
        cx.notify();
        true
    }
}

/// The mark a line wears: its check while it holds, else the medal it names or its glyph.
fn mark(e: &Entry) -> Option<AnyElement> {
    match e.medal {
        rank if rank > 0 && !e.line.checked => Some(crate::gallery::medals::disc(rank, theme::MEDAL_SIZE, true, None).into_any_element()),
        _ => menu::mark(&e.line),
    }
}
