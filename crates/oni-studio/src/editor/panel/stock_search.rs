//! The stocks' list typed as a combobox: its words, each sought in a stock's brand and name, keep the
//! stocks holding them all; Return picks the first left, Escape closes the list with nothing changed.

use crate::ds::text_field::{Field, Reverted};
use crate::prepare::{Offered, Pick};
use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use gpui::{Context, Entity, Focusable, SharedString, Window, div, prelude::*};
use std::cell::Cell;

/// The open list's field and its words, the list it searches, and what Return picks: the first stock left, for `pick`.
pub struct StockSearch {
    list: &'static str,
    field: Entity<Field>,
    words: String,
    pub first: Cell<Option<&'static str>>,
    pick: Pick,
}

/// The stocks of `groups` whose brand and name hold every word of `words`, a brand kept while it holds one.
fn sought(groups: Offered, words: &str) -> Offered {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    let holds = |brand: &str, name: &str| words.iter().all(|w| format!("{brand} {name}").to_lowercase().contains(w.as_str()));
    let kept = groups.into_iter().map(|(brand, stocks)| (brand, stocks.into_iter().filter(|(_, n)| holds(brand, n)).collect::<Vec<_>>()));
    kept.filter(|(_, stocks)| !stocks.is_empty()).collect()
}

impl Studio {
    /// The list `list` opened under its field, which takes the keys, or closed when open; Return hands `pick` a stock.
    pub fn toggle_stocks(&mut self, list: &'static str, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        if self.listing == Some(list) {
            return self.close_stocks(cx);
        }
        let field = cx.new(|cx| Field::new("", SharedString::from(oni_i18n::tr("Select Film Stock")), window, cx));
        cx.subscribe(&field, |this, _f, crate::ds::text_field::Edited(text), cx| {
            if let Some(s) = this.editor.panel.stock_search.as_mut() {
                s.words = text.clone();
            }
            cx.notify();
        })
        .detach();
        cx.subscribe(&field, |this, _f, _: &Reverted, cx| this.close_stocks(cx)).detach();
        window.focus(&field.focus_handle(cx), cx);
        (self.listing, self.editor.panel.stock_search) = (Some(list), Some(StockSearch { list, field, words: String::new(), first: Cell::new(None), pick }));
        cx.notify();
    }

    pub fn close_stocks(&mut self, cx: &mut Context<Self>) {
        (self.listing, self.editor.panel.stock_search) = (None, None);
        cx.notify();
    }

    /// Return in the field: the first stock its words leave picked, the list closed; no words change nothing.
    fn stock_return(&mut self, cx: &mut Context<Self>) {
        let picked = self.editor.panel.stock_search.as_ref().filter(|s| !s.words.trim().is_empty()).and_then(|s| s.first.get().map(|id| (s.pick, id)));
        if let Some((pick, id)) = picked {
            pick(self, id, cx);
        }
        self.close_stocks(cx);
    }

    /// The stocks of `groups` under their brands, the chosen one lit, a press handing its key to `pick`; while the list
    /// has its field, the field above them and only the stocks its words leave.
    pub(crate) fn stock_rows(&self, prefix: &str, groups: Offered, chosen: Option<&str>, pick: Pick, cx: &Context<Self>) -> impl IntoElement {
        let search = self.editor.panel.stock_search.as_ref().filter(|s| Some(s.list) == self.listing);
        let groups = match search {
            Some(s) => sought(groups, &s.words),
            None => groups,
        };
        let mut list = div().id(SharedString::from(format!("{prefix}s"))).max_h(px(360.0)).overflow_y_scroll().flex().flex_col();
        for (brand, stocks) in &groups {
            list = list.child(div().pt(px(theme::SPACE_SM)).text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(brand.to_string()));
            for &(id, ref name) in stocks {
                // Each stock beside its canister, a slot kept where it draws none so the names stand in line.
                let row = div().id(SharedString::from(format!("{prefix}-{id}"))).h(px(theme::STOCK_SLOT + 2.0 * theme::SPACE_XS)).px(px(theme::SPACE_SM));
                let row = row.flex().items_center().gap(px(theme::SPACE_SM)).child(crate::ds::canisters::icon(id, theme::STOCK_SLOT));
                let row = row.rounded(theme::radius_badge()).text_size(px(theme::LABEL_SIZE)).cursor_pointer().hover(|s| s.bg(c(theme::KEYCAP)));
                let row = row.text_color(c(if Some(id) == chosen { theme::ACCENT } else { theme::TEXT })).child(name.clone());
                list = list.child(row.on_click(cx.listener(move |this, _e, _w, cx| {
                    pick(this, id, cx);
                    this.close_stocks(cx);
                })));
            }
        }
        let field = search.map(|s| {
            s.first.set(groups.first().and_then(|(_, stocks)| stocks.first()).map(|(id, _)| *id));
            // Return reaches the list before the field, whose own commit the list does not hear apart from a press beside it.
            div().capture_action(cx.listener(|this, _: &crate::ds::text_field::Commit, _w, cx| this.stock_return(cx))).child(s.field.clone())
        });
        div().flex().flex_col().gap(px(theme::SPACE_XS)).children(field).child(list)
    }
}
