//! The gear sheet, one wherever it opens: the catalogue searched as the hand rests, its answers as cards two to a row
//! over The Lens DB's credit, and at its right the Kit's column as the gallery shows it, its offer while signed out.

use crate::ds::dropdown::{Chosen, Closed, Dropped, dropdown};
use crate::ds::menu::{Face, Line};
use crate::ds::text_field::Field;
use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told, geom};
use crate::kit::mark::mark;
use crate::kit::search::KINDS;
use crate::studio::Studio;
use gpui::{AnyElement, Anchor, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement, MouseButton, ParentElement};
use gpui::{StatefulInteractiveElement, Styled, div};
use oni_engine::kit::words;
use oni_i18n::{marked, tr};
use std::rc::Rc;

/// The kinds' picker beside the words.
const KINDS_PICKER: &str = "kit-kinds";

/// The kinds the search looks among, in `KINDS`' order.
fn kinds() -> [&'static str; 3] {
    [marked("Bodies & Lenses"), marked("Bodies"), marked("Lenses")]
}

impl Studio {
    /// The sheet while it is open; Done, disabled while it sends, sends what was added and closes once The Lens DB holds it.
    pub fn kit_sheet(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let kit = &self.kit;
        let field = kit.field.clone().filter(|_| kit.picking)?;
        let done = ds::cap("kit-done", None, tr("Done"), theme::ACCENT, !kit.sending).on_click(cx.listener(|s, _e, _w, cx| s.kit_done(cx)));
        let head = div().flex().items_center().justify_between().px(px(theme::SPACE_LG)).py(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        let head = head.child(ds::title(tr("Add to Your Kit"))).child(done);
        let (wide, tall) = theme::KIT_SHEET;
        let search = match kit.linked() {
            true => self.kit_search(field, cx),
            false => {
                let title = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_center().child(tr("Search The Lens DB"));
                let said = ds::note(tr("Connect The Lens DB at the right to search its bodies and lenses and add them to your Kit."), false).text_center();
                div().flex().flex_col().justify_center().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_LG)).child(title).child(said)
            }
        };
        let column = self.kit_view(true, cx).w(px(theme::PANEL_WIDTH)).flex_none().border_l_1().border_color(c(theme::SEPARATOR));
        let body = div().flex_1().min_h_0().flex().child(search.w(px(wide)).flex_none()).child(column);
        let card = ds::outward(theme::PANEL, theme::radius_card(), 1.0).id("kit-card").w(px(wide + theme::PANEL_WIDTH)).h(px(tall)).max_h_full();
        let card = card.flex().flex_col().child(head).child(body).on_mouse_down(MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        Some(ds::veil("kit-veil", card).into_any_element())
    }

    /// The words and the kinds on the header's margins, the answers scrolling under them, then the credit at the foot.
    fn kit_search(&self, field: Entity<Field>, cx: &Context<Self>) -> Div {
        let kit = &self.kit;
        let top = div().flex().items_center().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_LG)).py(px(theme::SPACE_MD));
        let top = top.child(div().flex_1().min_w_0().child(field)).child(self.kit_kinds(cx));
        let mut said: Vec<AnyElement> = self.kit_caution().into_iter().map(IntoElement::into_any_element).collect();
        if words::query(&kit.typed).chars().count() < 2 {
            said.push(ds::note(tr("Type two letters or more: each word is looked for in the brand and the name, as Leica 35 or Nikon FM2."), false).into_any_element());
        } else if kit.searching && kit.found.is_empty() {
            said.push(ds::note(tr("Searching…"), false).into_any_element());
        } else if kit.found.is_empty() && !kit.searched.is_empty() {
            said.push(ds::note(tr("Nothing on The Lens DB matches “{}”.").replace("{}", &kit.searched), false).into_any_element());
            let suggest = ds::flat("kit-suggest", None, tr("Suggest Missing Gear"), false, true).told(tr("Proposes a piece to The Lens DB, reviewed before it shows"));
            let suggest = suggest.on_click(cx.listener(|s, _e, _w, _cx| s.kit_page(oni_tldb::Service::submit_page)));
            said.push(div().flex().child(suggest).into_any_element());
        }
        let rows = kit.found.chunks(theme::KIT_COLUMNS).enumerate().map(|(row, pair)| {
            let cards = pair.iter().enumerate().map(|(i, p)| self.found_card(row * theme::KIT_COLUMNS + i, p, cx).flex_1().min_w_0().into_any_element());
            let room = (pair.len()..theme::KIT_COLUMNS).map(|_| div().flex_1().into_any_element());
            div().flex().gap(px(theme::SPACE_SM)).children(cards).children(room)
        });
        let answers = div().flex().flex_col().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_LG)).pb(px(theme::SPACE_MD)).children(said).children(rows);
        let answers = ds::scroller::scrolled("kit-found", answers).flex_1().min_h_0();
        let saving = kit.sending.then(|| ds::note(tr("Saving to The Lens DB…"), false));
        let credit = mark("kit-sheet-mark", (theme::TLDB_MARK, theme::LABEL_SIZE), Some(tr("Catalogue provided by")), cx);
        let suggest = ds::mini("kit-suggest-foot", None, Some(tr("Suggest Missing Gear").into()), true).told(tr("Proposes a piece to The Lens DB, reviewed before it shows"));
        let suggest = suggest.on_click(cx.listener(|s, _e, _w, _cx| s.kit_page(oni_tldb::Service::submit_page)));
        let credited = div().flex().items_center().gap(px(theme::SPACE_SM)).child(div().flex_1().min_w_0().flex().child(credit)).child(suggest);
        let foot = div().flex().flex_col().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_LG)).py(px(theme::SPACE_MD)).border_t_1().border_color(c(theme::SEPARATOR));
        div().flex().flex_col().child(top).child(answers).child(foot.children(saving).child(credited))
    }

    /// The kinds' picker and its menu while dropped, the kind chosen asked at once.
    fn kit_kinds(&self, cx: &Context<Self>) -> Div {
        let on = KINDS.iter().position(|k| *k == self.kit.kind_filter).unwrap_or(0);
        let picker = ds::menu::picker(KINDS_PICKER, Face::Field, tr(kinds()[on]), true, self.kit.kinds.is_some(), true).told(tr("Bodies, lenses or both"));
        let picker = picker.on_click(cx.listener(|s, _e, window, cx| {
            match s.kit.kinds.take() {
                Some(dropped) => dropped.hand_back(window, cx),
                None => s.kit.kinds = Some(Dropped::new(window, cx)),
            }
            cx.notify();
        }));
        let menu = self.kit.kinds.clone().zip(geom::get(KINDS_PICKER)).map(|(dropped, under)| {
            let lines: Vec<Line> = kinds().iter().enumerate().map(|(i, w)| Line { checked: i == on, ..Line::new(tr(w)) }).collect();
            let this = cx.entity().downgrade();
            let chosen: Chosen = Rc::new(move |i, _w, cx| {
                let _ = this.update(cx, |s, cx| {
                    s.kit.kinds = None;
                    s.kit_filter(i, cx);
                });
            });
            let this = cx.entity().downgrade();
            let closed: Closed = Rc::new(move |_w, cx| {
                let _ = this.update(cx, |s, cx| {
                    s.kit.kinds = None;
                    cx.notify();
                });
            });
            dropdown(KINDS_PICKER, &lines, (under, 0.0, Anchor::TopLeft), &dropped, chosen, closed)
        });
        div().flex_none().child(picker).children(menu)
    }
}
