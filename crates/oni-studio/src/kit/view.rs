//! The Kit's column, where the gallery picks no photo and beside the gear sheet's search: The Lens DB offered while
//! signed out, the browser awaited while a sign-in runs, then the bodies and lenses, each folding, its title held on top.

use crate::ds::theme::{self, c, px};
use crate::ds::{self, geom};
use crate::kit::mark::mark;
use crate::studio::Studio;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div};
use oni_i18n::tr;
use oni_tldb::Kind;

/// Which title is held over the list scrolled `down` points, the bodies' block `bodies` tall: none at its top, the
/// bodies' once it moves, the lenses' once their block reaches the top.
pub fn held(down: f32, bodies: f32) -> Option<Kind> {
    match down {
        d if d > bodies => Some(Kind::Lens),
        d if d > 0.0 => Some(Kind::Camera),
        _ => None,
    }
}

/// A kind's place among the folds and its words.
fn side(kind: Kind) -> (usize, &'static str, &'static str) {
    match kind {
        Kind::Camera => (0, oni_i18n::marked("Bodies"), oni_i18n::marked("No body yet")),
        Kind::Lens => (1, oni_i18n::marked("Lenses"), oni_i18n::marked("No lens yet")),
    }
}

impl Studio {
    /// The column, in the place of a roll's while no photo is picked.
    pub fn kit_column(&self, cx: &Context<Self>) -> AnyElement {
        let column = self.kit_view(false, cx).w(px(theme::PANEL_WIDTH)).flex_none().h_full();
        column.bg(c(theme::PANEL)).border_l_1().border_color(c(theme::SEPARATOR)).into_any_element()
    }

    /// The Kit as the column shows it; beside the sheet's search, Search Gear is left out, the search being there.
    pub(crate) fn kit_view(&self, in_sheet: bool, cx: &Context<Self>) -> Div {
        let place = if in_sheet { "kit-sheet" } else { "kit" };
        if self.kit.waiting() || !self.kit.linked() {
            let waiting = self.kit.waiting();
            let body = if waiting { self.kit_waiting(cx) } else { self.kit_offer(cx) };
            // The offer stands in the middle of the column's height, scrolled where the window is shorter than it.
            let middle = div().min_h_full().flex().flex_col().when(!waiting, |d| d.justify_center()).child(body);
            return div().flex().flex_col().child(ds::scroller::scrolled(format!("{place}-offer"), middle).flex_1().min_h_0());
        }
        let head = div().flex().items_center().gap(px(theme::SPACE_SM)).pb(px(theme::SPACE_SM)).child(ds::title(tr("My Kit")).flex_1());
        let credit = mark(&format!("{place}-credit"), (theme::TLDB_MARK_HEAD, theme::LABEL_SIZE), Some(tr("provided by")), cx);
        let search = (!in_sheet).then(|| ds::button_glyph("kit-search", "search", tr("Search Gear"), theme::KEYCAP, true).on_click(cx.listener(|s, _e, w, cx| s.kit_open_search(0, w, cx))));
        let top = div().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).child(head.child(credit)).children(search);
        let note = self.kit_caution().map(|note| div().px(px(theme::SPACE_MD)).pb(px(theme::SPACE_MD)).child(note));
        let bodies = self.pieces(Kind::Camera, in_sheet, cx).child(geom::probe(format!("{place}-bodies")));
        let list = format!("{place}-list");
        let down = -f32::from(ds::scroller::handle(&list).offset().y);
        let tall = geom::get(&format!("{place}-bodies")).map_or(f32::INFINITY, |b| f32::from(b.size.height));
        let lists = div().flex().flex_col().child(bodies).child(self.pieces(Kind::Lens, in_sheet, cx));
        let over = held(down, tall).map(|kind| self.pieces_head(kind, cx).pb(px(theme::SPACE_MD)).absolute().top_0().left_0().right_0().bg(c(theme::PANEL)));
        let over = over.map(|head| head.child(geom::probe(format!("{place}-held"))));
        let list = ds::scroller::scrolled_on(list, lists).flex_1().min_h_0().children(over);
        div().flex().flex_col().child(top).children(note).child(list)
    }

    /// One kind's block: its folding title over the Kit's pieces then the sheet's picks, or the words saying none, which
    /// slide shut or open as it folds, each view's on its own.
    fn pieces(&self, kind: Kind, in_sheet: bool, cx: &Context<Self>) -> Div {
        let (fold, _, empty) = side(kind);
        let default = self.kit.default_of(kind);
        let kept = self.kit.kept.of(kind).chain(self.kit.picks.iter().filter(|p| p.kind == kind));
        let on_top = in_sheet == self.kit.picking;
        let cards: Vec<AnyElement> = kept.enumerate().map(|(i, p)| {
            let preferred = default.as_deref() == Some(p.name.as_str());
            self.kept_card((kind, i), p, preferred, on_top, cx).into_any_element()
        }).collect();
        let body = div().flex().flex_col().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM)).px(px(theme::SPACE_MD));
        let body = if cards.is_empty() { body.child(ds::note(tr(empty), false)) } else { body.children(cards) };
        let block = div().relative().flex().flex_col().pb(px(theme::SPACE_MD)).child(self.pieces_head(kind, cx));
        let name = format!("kit-{}-{}", if in_sheet { "sheet" } else { "column" }, if kind == Kind::Camera { "bodies" } else { "lenses" });
        let folding = ds::fold::Fold::of(&name, !self.kit.folded[fold]);
        if folding.laid() { block.child(folding.body(body)) } else { block }
    }

    /// A block's title under its rule, its chevron and its words folding it.
    fn pieces_head(&self, kind: Kind, cx: &Context<Self>) -> Div {
        let (fold, title, _) = side(kind);
        let id = format!("kit-{}-head", if kind == Kind::Camera { "bodies" } else { "lenses" });
        let head = ds::section_head(id.clone(), tr(title), Some(!self.kit.folded[fold])).on_click(cx.listener(move |s, _e, _w, cx| {
            s.kit.folded[fold] = !s.kit.folded[fold];
            cx.notify();
        }));
        let head = div().relative().pt(px(theme::SPACE_MD)).px(px(theme::SPACE_MD)).border_t_1().border_color(c(theme::SEPARATOR)).child(head);
        head.child(geom::probe(id))
    }

    /// A script's step on the Kit: `connect`, `sign-up`, `approve` (the simulated service answering the page kept in the
    /// browser's place), `cancel`, `disconnect`, `search <0-2>`, `type <words>`, `take <i>`, `done`, `prefer <body|lens> <i>`,
    /// `drop <known field>`.
    pub fn kit_step(&mut self, verb: &str, arg: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let at = || arg.rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0);
        let kind = if arg.starts_with("lens") { Kind::Lens } else { Kind::Camera };
        match verb {
            "connect" | "sign-up" => self.kit_connect(verb == "sign-up", cx),
            "approve" => {
                let page = self.kit.browsed.take().zip(oni_engine::kit::TldbSite::simulated_service());
                if let Some((url, fake)) = page {
                    follow(fake.approve(&url, false));
                }
            }
            "cancel" => self.kit_cancel(cx),
            "disconnect" => self.kit_disconnect(cx),
            "search" => self.kit_open_search(at(), window, cx),
            "type" => {
                if let Some(field) = self.kit.field.clone() {
                    field.update(cx, |f, cx| f.typed(arg, cx));
                }
            }
            "take" => self.kit_take(at(), cx),
            "done" => self.kit_done(cx),
            "prefer" => self.kit_prefer(kind, at(), cx),
            "drop" => crate::kit::known::KnownAt::named(arg).into_iter().for_each(|at| self.known_drop(at, window, cx)),
            _ => {}
        }
    }
}

/// The address the simulated service sent the browser to, asked on a thread of its own as a browser would.
fn follow(address: String) {
    let Some(rest) = address.strip_prefix("http://") else { return };
    let (host, path) = rest.split_once('/').map_or((rest.to_string(), "/".to_string()), |(h, p)| (h.to_string(), format!("/{p}")));
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        if let Ok(mut s) = std::net::TcpStream::connect(&host) {
            let _ = write!(s, "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
            let _ = s.read_to_end(&mut Vec::new());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_held_is_the_bodies_once_the_list_moves_and_the_lenses_once_their_block_reaches_the_top() {
        assert_eq!(held(0.0, 200.0), None, "at its top no title is held");
        assert_eq!(held(1.0, 200.0), Some(Kind::Camera));
        assert_eq!(held(201.0, 200.0), Some(Kind::Lens));
        // Twin: the lenses' title is not held while their block is still under the top.
        assert_ne!(held(199.0, 200.0), Some(Kind::Lens));
    }
}
