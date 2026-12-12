//! A stocks' menu dropped under its field, its words keeping the lines that hold them all: a line lit shows on the photo
//! unwritten, Return or a press picks it, Escape or a press beside it closes the menu, the photo back on its own look.

mod hero;
mod menu;

pub use menu::{Line, Lines};
pub(crate) use hero::{change_key, hero};

use crate::ds::text_field::{Field, Reverted};
use crate::prepare::{Offered, Pick};
use crate::studio::Studio;
use gpui::{Context, Entity, Focusable, SharedString, Window, prelude::*};
use oni_settings::PipelineSettings;
use std::cell::{Cell, RefCell};

/// What a pick does: hands a roll's stock to `Pick`, or writes a parameter's choice as one step, which the menu lights
/// on the photo before.
#[derive(Clone, Copy)]
pub enum Picks {
    Stock(Pick),
    Param(&'static str),
}

/// The open menu: its list, its field and words when it searches, what a pick does, the line lit, `Some(None)` the
/// line of no stock, the lines' keys as last laid, which the arrows walk, and whether their tables are baked.
pub struct StockSearch {
    pub(super) list: &'static str,
    pub(super) field: Option<Entity<Field>>,
    pub(super) words: String,
    /// The first stock the words leave, which Return picks while no line is lit.
    pub first: Cell<Option<&'static str>>,
    pub(super) picks: Picks,
    lit: Option<Option<&'static str>>,
    laid: RefCell<Vec<Option<&'static str>>>,
    /// The line in use as last laid, which the arrows start from while none is lit.
    current: Cell<Option<Option<&'static str>>>,
    baked: bool,
    /// The sheet of every stock, while the menu is one.
    pub(super) sheet: Option<super::stock_sheet::Sheet>,
    /// The menu's opening, which its panel fades in under once.
    serial: u64,
    /// Whether its list was laid yet, which then shows the line in use, and the line an arrow lit, shown at the next lay.
    opened: Cell<bool>,
    reach: Cell<Option<Option<&'static str>>>,
}

static OPENINGS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// A parameter's choice, by its id.
fn choice_of(id: &str) -> Option<&'static oni_params::Choice> {
    oni_params::get(id).and_then(|p| p.choice())
}

/// The tables a render of `s` reads, baked now so the line lit later renders at once.
fn bake(s: &PipelineSettings) {
    if let Some(f) = s.film().filter(|f| !f.stock.entry().neutral) {
        oni_pipeline::film::stock(f.stock);
    }
    if let Some(paper) = s.paper().filter(|_| !s.print.bypassed) {
        let _ = oni_pipeline::paper::sheet(paper);
    }
}

impl Studio {
    /// The list `list` dropped under its field, which takes the keys, or closed when open; a pick hands `pick` a stock.
    pub fn toggle_stocks(&mut self, list: &'static str, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_menu(list, Picks::Stock(pick), true, window, cx);
    }

    /// The menu `list` dropped, its field above it when it `searches`, or closed when open.
    pub fn drop_menu(&mut self, list: &'static str, picks: Picks, searches: bool, window: &mut Window, cx: &mut Context<Self>) {
        let said = searches.then(|| oni_i18n::tr("Select Film Stock"));
        self.open_menu(list, picks, said, window, cx);
    }

    /// The menu `list` opened, its field saying `said` while empty when it has one, or closed when open.
    pub(super) fn open_menu(&mut self, list: &'static str, picks: Picks, said: Option<&'static str>, window: &mut Window, cx: &mut Context<Self>) {
        if self.listing == Some(list) {
            return self.close_stocks(cx);
        }
        let field = said.map(|said| {
            let field = cx.new(|cx| Field::new("", SharedString::from(said), window, cx));
            cx.subscribe(&field, |this, _f, crate::ds::text_field::Edited(text), cx| this.stock_words(text.clone(), cx)).detach();
            cx.subscribe(&field, |this, _f, _: &Reverted, cx| this.close_stocks(cx)).detach();
            window.focus(&field.focus_handle(cx), cx);
            field
        });
        let serial = OPENINGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let (first, laid, current) = (Cell::new(None), RefCell::default(), Cell::new(None));
        let (opened, reach) = (Cell::new(false), Cell::new(None));
        let search = StockSearch { list, field, words: String::new(), first, picks, lit: None, laid, current, baked: false, sheet: None, serial, opened, reach };
        (self.listing, self.editor.panel.stock_search) = (Some(list), Some(search));
        cx.notify();
    }

    /// The menu closed, the photo back on its own look when a parameter's line was lit.
    pub fn close_stocks(&mut self, cx: &mut Context<Self>) {
        let lit = self.editor.panel.stock_search.as_ref().is_some_and(|s| s.lit.is_some() && matches!(s.picks, Picks::Param(_)));
        (self.listing, self.editor.panel.stock_search) = (None, None);
        if lit {
            self.offer();
        }
        cx.notify();
    }

    /// The search open on `list`, while its menu shows.
    pub(super) fn searching(&self, list: &str) -> Option<&StockSearch> {
        self.editor.panel.stock_search.as_ref().filter(|s| s.list == list && self.listing == Some(list))
    }

    /// The words typed: the lines laid anew, none lit until the hand or the arrows light one.
    fn stock_words(&mut self, words: String, cx: &mut Context<Self>) {
        if let Some(s) = self.editor.panel.stock_search.as_mut() {
            s.words = words;
        }
        self.light(None, cx);
        cx.notify();
    }

    /// Line `key` lit, or none: a parameter's shown on the photo unwritten, every line's tables baked at its first light.
    pub(crate) fn light(&mut self, key: Option<Option<&'static str>>, cx: &mut Context<Self>) {
        let Some(s) = self.editor.panel.stock_search.as_mut().filter(|s| s.lit != key) else { return };
        s.lit = key;
        let picks = s.picks;
        if let (Picks::Param(id), false, Some(_)) = (picks, s.baked, key) {
            s.baked = true;
            let (keys, settings) = (s.laid.borrow().clone(), self.store.settings().clone());
            if let Some(choose) = choice_of(id).map(|c| c.choose) {
                let _ = std::thread::Builder::new().name("bake ahead".into()).spawn(move || keys.iter().for_each(|k| bake(&choose(&settings, *k))));
            }
        }
        if matches!(picks, Picks::Param(_)) {
            self.offer();
        }
        cx.notify();
    }

    /// What a check reads of the menu open: its list, the line lit, how many lines it lays, the film and paper the
    /// canvas renders and the photo's own, and the store's revision.
    pub fn stock_menu_state(&self) -> serde_json::Value {
        let m = self.editor.panel.stock_search.as_ref().filter(|m| self.listing == Some(m.list));
        let shown = self.previewed();
        let chosen = |id: &str, s: &PipelineSettings| choice_of(id).map(|c| (c.chosen)(s).unwrap_or("none"));
        serde_json::json!({
            "list": m.map(|m| m.list),
            "lit": m.and_then(|m| m.lit).map(|k| k.unwrap_or("none")),
            "laid": m.map_or(0, |m| m.laid.borrow().len()),
            "shown_film": chosen("film.stock", &shown),
            "shown_paper": chosen("tone.paper", &shown),
            "own_film": chosen("film.stock", self.settings()),
            "own_paper": chosen("tone.paper", self.settings()),
            "revision": self.store.revision(),
            "sheet": m.and_then(|m| Some(m.sheet.as_ref()?.state(&m.words))),
        })
    }

    /// `s` with the parameter's line lit laid on it, as a pick of it would write it.
    pub fn lit_over(&self, s: PipelineSettings) -> PipelineSettings {
        let lit = self.editor.panel.stock_search.as_ref().filter(|m| self.listing == Some(m.list));
        match lit.and_then(|m| Some((m.picks, m.lit?))) {
            Some((Picks::Param(id), key)) => match choice_of(id) {
                Some(c) => (c.choose)(&s, key),
                None => s,
            },
            _ => s,
        }
    }

    /// A line picked: a roll's stock handed on, a parameter's choice written as one step unless it is the one in use;
    /// the menu closed.
    pub(crate) fn pick_line(&mut self, picks: Picks, key: Option<&'static str>, cx: &mut Context<Self>) {
        match (picks, key) {
            (Picks::Stock(pick), Some(id)) => pick(self, id, cx),
            (Picks::Param(id), key) if choice_of(id).is_some_and(|c| (c.chosen)(self.settings()) != key) => self.choose(id, key, cx),
            _ => {}
        }
        self.close_stocks(cx);
    }

    /// Return: the line lit picked, else the first a search's words leave; a menu without words, none lit, picks nothing.
    pub(super) fn stock_return(&mut self, cx: &mut Context<Self>) {
        let Some(s) = self.editor.panel.stock_search.as_ref() else { return };
        let first = s.field.as_ref().and_then(|_| s.laid.borrow().first().copied());
        let (picks, chosen, searches) = (s.picks, s.lit.or(first), s.field.is_some());
        match chosen {
            Some(key) => self.pick_line(picks, key, cx),
            None if searches => self.close_stocks(cx),
            None => {}
        }
    }

    /// Whether a menu is dropped, which holds the keys its field does not.
    pub fn stock_menu_open(&self) -> bool {
        self.editor.panel.stock_search.as_ref().is_some_and(|s| self.listing == Some(s.list))
    }

    /// A key while a menu is dropped: Escape closes it, Return picks, the arrows walk its lines.
    pub fn stock_menu_key(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "escape" => self.close_stocks(cx),
            "enter" => self.stock_return(cx),
            "down" => self.stock_step(1, cx),
            "up" => self.stock_step(-1, cx),
            _ => {}
        }
    }

    /// An arrow: the line after or before the one lit, held at the ends, from the one in use when none is lit, brought into view.
    fn stock_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(s) = self.editor.panel.stock_search.as_ref() else { return };
        let laid = s.laid.borrow().clone();
        let from = s.lit.or(s.current.get()).and_then(|k| laid.iter().position(|l| *l == k));
        if let Some(at) = crate::ds::menu::stepped(from, by, laid.len()) {
            s.reach.set(Some(laid[at]));
            self.light(Some(laid[at]), cx);
        }
    }

    /// The stocks of `groups` under their brands, the chosen one checked, a press handing its key to `pick`; while the
    /// list has its field, the field above them and only the stocks its words leave.
    pub(crate) fn stock_rows(&self, prefix: &str, groups: Offered, chosen: Option<&str>, pick: Pick, cx: &Context<Self>) -> impl IntoElement {
        self.stock_rows_under(prefix, self.listing.unwrap_or_default(), None, groups, chosen, pick, cx)
    }

    /// The menu `list` of `groups` under `head`, the card whose key drops it and a press on which keeps it open.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stock_rows_under(
        &self,
        prefix: &str,
        list: &'static str,
        head: Option<gpui::AnyElement>,
        groups: Offered,
        chosen: Option<&str>,
        pick: Pick,
        cx: &Context<Self>,
    ) -> gpui::AnyElement {
        let lines = menu::offered(groups);
        let current = lines.iter().flat_map(|(_, l)| l).find(|l| l.key.is_some() && l.key == chosen).map(|l| l.key);
        self.stock_menu(prefix, list, head, lines, current, Picks::Stock(pick), cx)
    }
}
