//! A piece of the catalogue, alike in the Kit's column and in the search's sheet: its name opening its page on The Lens
//! DB, a Default badge where it is one and what tells it from its kin, then its photos and More, or the sheet's key.

use crate::ds::dropdown::{Chosen, Closed, Dropped, dropdown};
use crate::ds::icons::icon;
use crate::ds::menu::Line;
use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told, geom, marks};
use crate::kit::Mark;
use crate::studio::Studio;
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled, div};
use oni_engine::kit::words;
use oni_i18n::{tr, trn};
use oni_tldb::{Kind, Piece};
use std::rc::Rc;

/// The More menu's lines on a piece: a pick not sent yet can only be taken out again.
pub fn more_lines(preferred: bool, picked: bool) -> Vec<&'static str> {
    match (picked, preferred) {
        (true, _) => vec![tr("Remove from My Kit")],
        (false, true) => vec![tr("Remove Default"), tr("Remove from My Kit")],
        (false, false) => vec![tr("Set as Default"), tr("Remove from My Kit")],
    }
}

/// The card's id for a script: the piece's kind and its place.
pub fn card_id(kind: Kind, at: usize) -> String {
    format!("kit-{}-{at}", if kind == Kind::Camera { "body" } else { "lens" })
}

/// The card outlined on its ground: the piece's name, `detail` under it, and `end` at its right.
fn card(id: &str, p: &Piece, (detail, preferred): (String, bool), end: impl IntoElement, cx: &Context<Studio>) -> Stateful<Div> {
    let name = div().flex().items_center().gap(px(theme::SPACE_XS)).min_w_0().child(linked(id, p, cx));
    let name = name.when(preferred, |d| d.child(marks::tag(tr("Default")).flex_none()));
    let detail = ds::caption(detail).text_color(c(theme::TEXT_TERTIARY)).whitespace_nowrap().overflow_hidden().text_ellipsis();
    let body = div().flex_1().min_w_0().flex().flex_col().gap(px(theme::SPACE_XXS)).child(name).child(detail);
    let card = div().id(SharedString::from(id.to_string())).relative().flex().items_center().gap(px(theme::SPACE_SM));
    let card = card.py(px(theme::SPACE_SM)).pl(px(theme::SPACE_MD)).pr(px(theme::SPACE_XS)).rounded(theme::radius_card());
    card.border_1().border_color(c(theme::SEPARATOR)).child(body).child(end).child(geom::probe(id.to_string()))
}

/// The piece's name opening its page, an arrow after it that keeps its place however short the name is cut; underlined
/// under the hand.
fn linked(id: &str, p: &Piece, cx: &Context<Studio>) -> Stateful<Div> {
    let group = SharedString::from(format!("{id}-name"));
    let words = div().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().text_size(px(theme::LABEL_SIZE));
    let words = words.group_hover(group.clone(), |s| s.underline()).child(p.name.clone());
    let arrow = icon("arrow-up-right", theme::LINK_ARROW, theme::TEXT_TERTIARY).group_hover(group.clone(), |s| s.text_color(c(theme::TEXT)));
    let link = div().id(group.clone()).group(group).flex().items_center().gap(px(theme::SPACE_XXS)).min_w_0().cursor_pointer();
    let url = p.url.clone();
    let link = link.child(words).child(arrow).role(gpui::Role::Button).told(tr("See {} on The Lens DB").replace("{}", &p.name));
    link.on_click(cx.listener(move |s, _e, _w, _cx| s.kit_page(|service| service.page(&url))))
}

impl Studio {
    /// A piece of the Kit, a pick of the sheet listed after the service's: the photos naming it and its More, whose
    /// menu drops from the column on top, the sheet's while it is open.
    pub(crate) fn kept_card(&self, (kind, at): (Kind, usize), p: &Piece, preferred: bool, on_top: bool, cx: &Context<Self>) -> Stateful<Div> {
        let id = card_id(kind, at);
        let picked = at >= self.kit.kept.of(kind).count();
        let named = self.kit.counts.as_ref().filter(|_| !picked).map(|counts| if kind == Kind::Camera { counts.body(&p.name) } else { counts.lens(&p.name) });
        let photos = named.map(|n| ds::caption(trn("{n} photo", "{n} photos", n as u64)).text_color(c(theme::TEXT_TERTIARY)).whitespace_nowrap().flex_none());
        let more_id = format!("{id}-more");
        // A ghost mini key: the hand's veil alone over the card's ground.
        let more = ds::mini(more_id.clone(), Some("more-horiz"), None, true).bg(gpui::transparent_black()).told(tr("More for {}").replace("{}", &p.name));
        let more = more.on_click(cx.listener(move |s, _e, window, cx| s.kit_more(kind, at, window, cx)));
        let dropped = self.kit.menu.as_ref().filter(|(k, i, _)| on_top && (*k, *i) == (kind, at)).map(|(_, _, d)| d.clone());
        let menu = dropped.zip(geom::get(&more_id)).map(|(dropped, under)| {
            let lines: Vec<Line> = more_lines(preferred, picked).into_iter().enumerate().map(|(i, w)| Line { rule: i == 1, ..Line::new(w) }).collect();
            let this = cx.entity().downgrade();
            let chosen: Chosen = Rc::new(move |i, window, cx| {
                let _ = this.update(cx, |s, cx| s.kit_more_chosen(kind, at, i, window, cx));
            });
            let this = cx.entity().downgrade();
            let closed: Closed = Rc::new(move |_w, cx| {
                let _ = this.update(cx, |s, cx| s.kit_more_closed(cx));
            });
            dropdown(&more_id, &lines, (under, theme::MENU_WIDTH, gpui::Anchor::TopRight), &dropped, chosen, closed)
        });
        let end = div().flex().items_center().gap(px(theme::SPACE_SM)).flex_none().children(photos).child(more).children(menu);
        card(&id, p, (words::detail(p), preferred), end, cx)
    }

    /// An answer of the search: Add, Added (which takes it out again), or the words saying the Kit holds it.
    pub(crate) fn found_card(&self, at: usize, p: &Piece, cx: &Context<Self>) -> Stateful<Div> {
        let id = format!("kit-found-{at}");
        let take = |glyph: &str, words: &'static str, on: bool| {
            ds::flat(id.clone(), Some(glyph), tr(words), on, true).on_click(cx.listener(move |s, _e, _w, cx| s.kit_take(at, cx)))
        };
        let end: AnyElement = match self.kit.mark(p) {
            Mark::Free => take("plus", oni_i18n::marked("Add"), false).into_any_element(),
            Mark::Added => take("check", oni_i18n::marked("Added"), true).told(tr("Takes it out before Done")).into_any_element(),
            Mark::Kept => ds::caption(tr("In your Kit")).text_color(c(theme::TEXT_TERTIARY)).whitespace_nowrap().into_any_element(),
        };
        card(&format!("kit-answer-{at}"), p, (words::found(p), false), div().flex_none().pr(px(theme::SPACE_XS)).child(end), cx)
    }

    /// A card's More dropped, or taken back when it lies under it.
    fn kit_more(&mut self, kind: Kind, at: usize, window: &mut gpui::Window, cx: &mut Context<Self>) {
        match self.kit.menu.take() {
            Some((k, i, dropped)) if (k, i) == (kind, at) => dropped.hand_back(window, cx),
            _ => self.kit.menu = Some((kind, at, Dropped::new(window, cx))),
        }
        cx.notify();
    }

    fn kit_more_closed(&mut self, cx: &mut Context<Self>) {
        if self.kit.menu.take().is_some() {
            cx.notify();
        }
    }

    /// A line of a card's More: the default set or taken back, or the piece taken out of the Kit.
    fn kit_more_chosen(&mut self, kind: Kind, at: usize, line: usize, window: &mut gpui::Window, cx: &mut Context<Self>) {
        self.kit_more_closed(cx);
        let picked = at >= self.kit.kept.of(kind).count();
        match (picked, line) {
            (false, 0) => self.kit_prefer(kind, at, cx),
            _ => self.kit_remove(kind, at, window, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pieces_more_offers_its_default_then_its_removal_and_a_pick_its_removal_alone() {
        assert_eq!(more_lines(false, false), ["Set as Default", "Remove from My Kit"]);
        assert_eq!(more_lines(true, false), ["Remove Default", "Remove from My Kit"], "a default offers to take it back");
        // Twin: a pick not sent yet has no default to set, only its removal.
        assert_eq!(more_lines(false, true), ["Remove from My Kit"]);
    }
}
