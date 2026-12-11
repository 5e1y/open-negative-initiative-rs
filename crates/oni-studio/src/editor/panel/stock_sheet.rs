//! Select Film Stock: a roll's stocks as cards three to a row, found by words and one brand or every one; a card's key
//! picks its stock and closes the sheet, the one in use named Current, Done closing it with no stock taken away.

use super::stock_search::Picks;
use crate::ds::menu::{Face, picker};
use crate::ds::theme::{self, c, px};
use crate::ds::{self, Height, Tone};
use crate::prepare::{Offered, Pick};
use crate::studio::Studio;
use gpui::{AnyElement, Context, FontWeight, SharedString, Window, div, prelude::*};
use oni_i18n::tr;

/// The sheet's list, which the window's listing names while it is open.
pub const SHEET: &str = "stocks.sheet";

/// The sheet's stocks under their brands, the roll's own, and the brand shown, none for every brand.
pub struct Sheet {
    groups: Offered,
    current: Option<&'static str>,
    brand: Option<&'static str>,
}

impl Sheet {
    /// What a check reads of the sheet: its brand and the stocks it shows under `words`.
    pub(super) fn state(&self, words: &str) -> serde_json::Value {
        let shown: Vec<&str> = shown(&self.groups, self.brand, words).into_iter().map(|(_, id, _)| id).collect();
        serde_json::json!({ "brand": self.brand, "brands": self.groups.len(), "shown": shown, "current": self.current })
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

/// A card's width on the sheet, its cards a row filling it a gap apart, in whole points.
fn card_width() -> f32 {
    let columns = theme::STOCK_COLUMNS as f32;
    ((theme::STOCK_SHEET.0 - 2.0 * theme::SPACE_MD - (columns - 1.0) * theme::SPACE_SM) / columns).floor()
}

impl Studio {
    /// The sheet opened on `groups`, `current` the roll's stock, a pick handed to `pick`.
    pub fn open_stock_sheet(&mut self, groups: Offered, current: Option<&'static str>, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        self.open_menu(SHEET, Picks::Stock(pick), Some(tr("A brand, a film: Portra 400, HP5…")), window, cx);
        if let Some(s) = self.editor.panel.stock_search.as_mut().filter(|s| s.list == SHEET) {
            s.sheet = Some(Sheet { groups, current, brand: None });
        }
    }

    /// Whether the sheet stands over the window.
    pub fn stock_sheet_open(&self) -> bool {
        self.searching(SHEET).is_some()
    }

    /// The brand `brand` shown, none for every one.
    fn sheet_brand(&mut self, brand: Option<&'static str>, cx: &mut Context<Self>) {
        if let Some(sheet) = self.editor.panel.stock_search.as_mut().and_then(|s| s.sheet.as_mut()) {
            sheet.brand = brand;
        }
        cx.notify();
    }

    /// The sheet while it is open.
    pub fn stock_sheet(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let search = self.searching(SHEET)?;
        let sheet = search.sheet.as_ref()?;
        let head = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(tr("Select Film Stock"));
        let total: usize = sheet.groups.iter().map(|(_, s)| s.len()).sum();
        let pill = |id: String, words: String, on: bool, brand: Option<&'static str>| {
            picker(id, Face::Pill, words, false, on, true).on_click(cx.listener(move |this, _e, _w, cx| this.sheet_brand(brand, cx)))
        };
        let every = pill("stock-brand-every".into(), oni_i18n::tr!("Every Brand · {n}", n = total), sheet.brand.is_none(), None);
        let brands = sheet.groups.iter().map(|(b, s)| pill(format!("stock-brand-{b}"), format!("{b} · {}", s.len()), sheet.brand == Some(*b), Some(*b)));
        let brands = div().flex().flex_wrap().gap(px(theme::SPACE_XS)).child(every).children(brands);
        let cells = shown(&sheet.groups, sheet.brand, &search.words);
        let none = cells.is_empty().then(|| {
            let said = if sheet.brand.is_none() { tr("No film stock matches these words.") } else { tr("No film stock of this brand matches these words.") };
            ds::caption(said)
        });
        let picks = search.picks;
        let mut cards = cells.into_iter().map(|(brand, id, name)| self.stock_card(brand, id, name, sheet.current == Some(id), picks, cx));
        let rows = (0..).map_while(|_| {
            let row: Vec<AnyElement> = cards.by_ref().take(theme::STOCK_COLUMNS).collect();
            (!row.is_empty()).then(|| div().flex().gap(px(theme::SPACE_SM)).children(row))
        });
        let list = div().flex().flex_col().gap(px(theme::SPACE_SM)).children(none).children(rows.collect::<Vec<_>>());
        let list = ds::scroller::scrolled_on("stock-cards", list).flex_1().min_h_0();
        let field = search.field.clone().map(|f| div().child(f));
        let done = ds::key_as("stock-sheet-done", tr("Done"), Tone::Lit, Height::Regular).on_click(cx.listener(|this, _e, _w, cx| this.close_stocks(cx)));
        let foot = div().flex().justify_end().child(done);
        let card = ds::sheet().id("stock-sheet").w(px(theme::STOCK_SHEET.0)).h(px(theme::STOCK_SHEET.1)).max_w_full();
        let card = card.child(head).children(field).child(brands).child(list).child(foot).on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        Some(ds::veil("stock-veil", card).into_any_element())
    }

    /// A stock's card on the sheet: its canister, its name and brand, and Select, or Current for the one in use.
    fn stock_card(&self, brand: &'static str, id: &'static str, name: &str, current: bool, picks: Picks, cx: &Context<Self>) -> AnyElement {
        let key = match current {
            true => ds::caption(tr("Current")).into_any_element(),
            false => {
                let key = ds::key_as(SharedString::from(format!("stock-card-{id}")), tr("Select"), Tone::Keycap, Height::Small);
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
        assert!(row <= theme::STOCK_SHEET.0 - 2.0 * theme::SPACE_MD && card_width() == card_width().round(), "three cards fill the sheet: {row}");
    }
}
