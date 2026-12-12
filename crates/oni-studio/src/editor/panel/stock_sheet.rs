//! Select Film Stock: a roll's stocks as cards three to a row, found by words and one brand or every one; a card's key
//! picks its stock and closes the sheet, the one in use named Current, Done in the header closing it with none taken away.

use super::stock_search::Picks;
use crate::ds::dropdown::{Chosen, Closed, Dropped, dropdown};
use crate::ds::menu::{Face, Line, picker};
use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told, geom};
use crate::prepare::{Offered, Pick};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, Window, div, prelude::*};
use oni_i18n::tr;
use std::rc::Rc;

/// The sheet's list, which the window's listing names while it is open.
pub const SHEET: &str = "stocks.sheet";
/// The brands' picker beside the words, its lines every brand then each one.
const BRANDS: &str = "stock-brands";

/// The sheet's stocks under their brands, the roll's own, the brand shown, none for every brand, and its picker's menu
/// while dropped.
pub struct Sheet {
    groups: Offered,
    current: Option<&'static str>,
    brand: Option<&'static str>,
    brands: Option<Dropped>,
}

impl Sheet {
    /// What a check reads of the sheet: its brand, its brands' names, whether their menu is dropped, and the stocks it
    /// shows under `words`.
    pub(super) fn state(&self, words: &str) -> serde_json::Value {
        let shown: Vec<&str> = shown(&self.groups, self.brand, words).into_iter().map(|(_, id, _)| id).collect();
        let names: Vec<&str> = self.groups.iter().map(|(b, _)| *b).collect();
        serde_json::json!({ "brand": self.brand, "brands": self.groups.len(), "names": names, "dropped": self.brands.is_some(), "shown": shown, "current": self.current })
    }

    /// The picker's lines: every brand, then each, with how many stocks it lists.
    fn lines(&self) -> Vec<String> {
        let total: usize = self.groups.iter().map(|(_, s)| s.len()).sum();
        let each = self.groups.iter().map(|(b, s)| format!("{b} · {}", s.len()));
        std::iter::once(oni_i18n::tr!("Every Brand · {n}", n = total)).chain(each).collect()
    }
}

/// The stocks of `groups` the sheet shows, brand after brand: those of `brand` alone when it names one, each holding
/// every word of `words` in its brand and name.
fn shown<'a>(groups: &'a Offered, brand: Option<&str>, words: &str) -> Vec<(&'static str, &'static str, &'a str)> {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    let holds = |b: &str, name: &str| words.iter().all(|w| format!("{b} {name}").to_lowercase().contains(w.as_str()));
    let of = groups.iter().filter(|(b, _)| brand.is_none_or(|one| one == *b));
    of.flat_map(|(b, stocks)| stocks.iter().filter(|(_, n)| holds(b, n)).map(move |(id, n)| (*b, *id, n.as_str()))).collect()
}

/// A card's width on the sheet, its cards a row filling it within its margins a gap apart, in whole points.
fn card_width() -> f32 {
    let columns = theme::STOCK_COLUMNS as f32;
    ((theme::STOCK_SHEET.0 - 2.0 * theme::SPACE_LG - (columns - 1.0) * theme::SPACE_SM) / columns).floor()
}

impl Studio {
    /// The sheet opened on `groups`, `current` the roll's stock, a pick handed to `pick`.
    pub fn open_stock_sheet(&mut self, groups: Offered, current: Option<&'static str>, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        self.open_menu(SHEET, Picks::Stock(pick), Some(tr("A brand, a film: Portra 400, HP5…")), window, cx);
        if let Some(s) = self.editor.panel.stock_search.as_mut().filter(|s| s.list == SHEET) {
            s.sheet = Some(Sheet { groups, current, brand: None, brands: None });
        }
    }

    /// Whether the sheet stands over the window.
    pub fn stock_sheet_open(&self) -> bool {
        self.searching(SHEET).is_some()
    }

    fn sheet_mut(&mut self) -> Option<&mut Sheet> {
        self.editor.panel.stock_search.as_mut().and_then(|s| s.sheet.as_mut())
    }

    /// The brands' menu dropped or put away, the keys handed back where they stood.
    fn drop_brands(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.sheet_mut() {
            match sheet.brands.take() {
                Some(dropped) => dropped.hand_back(window, cx),
                None => sheet.brands = Some(Dropped::new(window, cx)),
            }
        }
        cx.notify();
    }

    /// The picker's line `i` shown: every brand for the first, the brand it names for the others.
    fn sheet_brand(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some(sheet) = self.sheet_mut() {
            (sheet.brand, sheet.brands) = (i.checked_sub(1).and_then(|b| sheet.groups.get(b)).map(|(b, _)| *b), None);
        }
        cx.notify();
    }

    /// The brands' picker and its menu while dropped.
    fn sheet_brands(&self, sheet: &Sheet, cx: &Context<Self>) -> Div {
        let lines = sheet.lines();
        let on = sheet.brand.and_then(|b| sheet.groups.iter().position(|(g, _)| *g == b)).map_or(0, |i| i + 1);
        let face = picker(BRANDS, Face::Field, lines[on].clone(), true, sheet.brands.is_some(), true).told(tr("Every brand or one"));
        let face = face.on_click(cx.listener(|this, _e, window, cx| this.drop_brands(window, cx)));
        let menu = sheet.brands.clone().zip(geom::get(BRANDS)).map(|(dropped, under)| {
            let lines: Vec<Line> = lines.into_iter().enumerate().map(|(i, w)| Line { checked: i == on, ..Line::new(w) }).collect();
            let this = cx.entity().downgrade();
            let chosen: Chosen = Rc::new(move |i, _w, cx| {
                let _ = this.update(cx, |this, cx| this.sheet_brand(i, cx));
            });
            let this = cx.entity().downgrade();
            let closed: Closed = Rc::new(move |_w, cx| {
                let _ = this.update(cx, |this, cx| {
                    if let Some(sheet) = this.sheet_mut() {
                        sheet.brands = None;
                    }
                    cx.notify();
                });
            });
            dropdown(BRANDS, &lines, (under, 0.0, gpui::Anchor::TopLeft), &dropped, chosen, closed)
        });
        div().flex_none().child(face).children(menu)
    }

    /// The sheet while it is open: its title and Done on the header's bar, the words and the brands under it, then the
    /// cards scrolling.
    pub fn stock_sheet(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let search = self.searching(SHEET)?;
        let sheet = search.sheet.as_ref()?;
        let done = ds::cap("stock-sheet-done", None, tr("Done"), theme::ACCENT, true).on_click(cx.listener(|this, _e, _w, cx| this.close_stocks(cx)));
        let head = div().flex().items_center().justify_between().px(px(theme::SPACE_LG)).py(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        let head = head.child(ds::title(tr("Select Film Stock"))).child(done);
        let field = div().flex_1().min_w_0().children(search.field.clone());
        let top = div().flex().items_center().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_LG)).py(px(theme::SPACE_MD)).child(field).child(self.sheet_brands(sheet, cx));
        let cells = shown(&sheet.groups, sheet.brand, &search.words);
        let none = cells.is_empty().then(|| {
            let said = if sheet.brand.is_none() { tr("No film stock matches these words.") } else { tr("No film stock of this brand matches these words.") };
            ds::note(said, false)
        });
        let picks = search.picks;
        let mut cards = cells.into_iter().map(|(brand, id, name)| self.stock_card(brand, id, name, sheet.current == Some(id), picks, cx));
        let rows = (0..).map_while(|_| {
            let row: Vec<AnyElement> = cards.by_ref().take(theme::STOCK_COLUMNS).collect();
            (!row.is_empty()).then(|| div().flex().gap(px(theme::SPACE_SM)).children(row))
        });
        let list = div().flex().flex_col().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_LG)).pb(px(theme::SPACE_MD)).children(none).children(rows.collect::<Vec<_>>());
        let list = ds::scroller::scrolled_on("stock-cards", list).flex_1().min_h_0();
        let card = ds::outward(theme::PANEL, theme::radius_card(), 1.0).id("stock-sheet").w(px(theme::STOCK_SHEET.0)).h(px(theme::STOCK_SHEET.1)).max_w_full().max_h_full();
        let card = card.flex().flex_col().child(head).child(top).child(list).on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        Some(ds::veil("stock-veil", card).into_any_element())
    }

    /// A stock's card on the sheet: its canister, its name and brand, and Select, or Current for the one in use.
    fn stock_card(&self, brand: &'static str, id: &'static str, name: &str, current: bool, picks: Picks, cx: &Context<Self>) -> AnyElement {
        let key = match current {
            true => div().flex_none().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(tr("Current")).into_any_element(),
            false => {
                let key = ds::flat(format!("stock-card-{id}"), None, tr("Select"), false, true).flex_none();
                key.on_click(cx.listener(move |this, _e, _w, cx| this.pick_line(picks, Some(id), cx))).into_any_element()
            }
        };
        let side = theme::STOCK_CANISTER;
        let canister = div().size(px(side)).flex_none().child(ds::canisters::icon(id, side));
        let name = div().text_size(px(theme::LABEL_SIZE)).line_height(px(theme::LABEL_LINE)).text_color(c(theme::TEXT)).truncate().child(name.to_string());
        let brand = div().text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE)).text_color(c(theme::TEXT_TERTIARY)).truncate().child(brand);
        let words = div().flex_1().min_w_0().flex().flex_col().child(name).child(brand);
        let card = div().w(px(card_width())).flex_none().flex().items_center().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_SM)).rounded(theme::radius_card());
        card.border_1().border_color(c(theme::SEPARATOR)).child(canister).child(words).child(key).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups() -> Offered {
        vec![("Kodak", vec![("p4", "Portra 400".into()), ("g2", "Gold 200".into())]), ("Ilford", vec![("h5", "HP5 Plus".into())])]
    }

    #[test]
    fn the_sheet_shows_one_brand_or_every_one_each_word_sought_in_brand_and_name() {
        let ids = |b: Option<&str>, w: &str| shown(&groups(), b, w).into_iter().map(|(_, id, _)| id).collect::<Vec<_>>();
        assert_eq!(ids(None, ""), ["p4", "g2", "h5"], "every brand, brand after brand");
        assert_eq!(ids(Some("Kodak"), ""), ["p4", "g2"]);
        assert_eq!(ids(None, "kodak 200"), ["g2"]);
        assert!(ids(Some("Ilford"), "portra").is_empty(), "twin: a brand chosen leaves out another's stocks the words hold");
        let row = theme::STOCK_COLUMNS as f32 * card_width() + (theme::STOCK_COLUMNS as f32 - 1.0) * theme::SPACE_SM;
        assert!(row <= theme::STOCK_SHEET.0 - 2.0 * theme::SPACE_LG && card_width() == card_width().round(), "three cards fill the sheet: {row}");
        // Twin: cards laid on the narrower margin pass the sheet's.
        assert!(row + 2.0 * (theme::SPACE_LG - theme::SPACE_MD) > theme::STOCK_SHEET.0 - 2.0 * theme::SPACE_LG);
    }
}
