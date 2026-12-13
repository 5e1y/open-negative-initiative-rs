//! A stock shown large on its card, its canister, name and a line under it, its Change key at its right; and a photo's
//! Film and Paper as menus whose lines show on the photo before a pick writes one.

use super::{Line, Lines, Picks};
use crate::ds::menu::{Face, picker};
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, SharedString, Stateful, div, prelude::*};
use oni_i18n::tr;
use oni_params::Param;

/// The choices laid as menus of stocks.
const FILM: &str = "film.stock";
const PAPER: &str = "tone.paper";

/// A stock on its card: `art`'s canister, `name` and `note` under it, and `key` at its right.
pub(crate) fn hero(art: Option<&'static str>, name: String, note: String, key: impl IntoElement) -> Div {
    let side = theme::STOCK_HERO;
    let canister = div().relative().size(px(side)).flex_none().child(crate::ds::geom::probe("stock-canister"));
    let canister = canister.children(art.map(|id| crate::ds::canisters::icon(id, side)));
    let name = div().text_size(px(theme::LABEL_SIZE)).line_height(px(theme::LABEL_LINE)).text_color(c(theme::TEXT)).truncate().child(name);
    let note = div().text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE)).text_color(c(theme::TEXT_TERTIARY)).truncate().child(note);
    let words = div().flex_1().min_w_0().flex().flex_col().child(name).child(note);
    let card = div().flex().items_center().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_SM)).rounded(theme::radius_card()).border_1().border_color(c(theme::SEPARATOR));
    card.child(canister).child(words).child(key)
}

/// The key a stock's card changes it by.
pub(crate) fn change_key(id: impl Into<SharedString>, enabled: bool) -> Stateful<Div> {
    crate::ds::mini(id, None, Some(tr("Change").into()), enabled).h(px(theme::WELL)).px(px(theme::SPACE_MD)).text_size(px(theme::LABEL_SIZE))
}

/// The films a digital photo is shot on, under their brands, each its stock's canister.
fn films() -> Lines {
    let all = oni_settings::film::stocks();
    let line = |i: &usize| all.get(*i).and_then(|k| Some(Line { key: Some(k.film?.key()), name: crate::prepare::named(k), art: Some(k.id) }));
    let by_brand = oni_engine::stocks::among(|k| k.film.is_some_and(|v| v.entry().offered()));
    by_brand.into_iter().map(|(brand, list)| (brand.to_string(), list.iter().filter_map(line).collect())).collect()
}

/// The papers under their makers, ONI's first with ONI Flat, the line of no paper.
fn papers(choice: &oni_params::Choice, s: &oni_settings::PipelineSettings, prefs: oni_params::Prefs) -> Lines {
    let mut out: Lines = Vec::new();
    for e in (choice.options)(s, prefs) {
        let line = Line { key: e.key, name: tr(e.name).to_string(), art: None };
        match out.last_mut().filter(|(g, _)| *g == tr(e.group)) {
            Some((_, lines)) => lines.push(line),
            None => out.push((tr(e.group).to_string(), vec![line])),
        }
    }
    out
}

impl Studio {
    /// The Film and Paper choices as menus of stocks, none for another parameter.
    pub fn stock_choice(&self, p: &'static Param, cx: &Context<Self>) -> Option<AnyElement> {
        match p.id {
            FILM => Some(self.film_hero(cx)),
            PAPER => Some(self.paper_picker(p, cx)),
            _ => None,
        }
    }

    /// A digital photo's film on its card, Mixed over photos shot on films apart, Change dropping the films with their
    /// search under it.
    fn film_hero(&self, cx: &Context<Self>) -> AnyElement {
        let shared = oni_params::shown::shared(self.store.lives().into_iter().map(|s| s.film().map(|f| f.stock)));
        let stock = shared.flatten();
        let kind = stock.and_then(|v| oni_settings::film::film_stock(Some(v.catalogue_id())));
        let (name, note) = match (stock, kind) {
            _ if shared.is_none() => (tr("Mixed").to_string(), String::new()),
            (Some(v), _) if !v.is_known() => (oni_engine::stocks::missing(v.key()), String::new()),
            (_, Some(k)) => (crate::prepare::named(&k), oni_engine::stocks::shown_brand(&k).to_string()),
            (Some(v), None) => (v.name().to_string(), String::new()),
            (None, None) => ("—".to_string(), String::new()),
        };
        let change = change_key("film-change", true).on_click(cx.listener(|this, _e, w, cx| this.drop_menu(FILM, Picks::Param(FILM), true, w, cx)));
        let card = hero(kind.map(|k| k.id), name, note, change).into_any_element();
        let current = shared.map(|stock| stock.map(|v| v.key()));
        div().py(px(theme::SPACE_XS)).child(self.stock_menu("film-stock", FILM, Some(card), films(), current, Picks::Param(FILM), cx)).into_any_element()
    }

    /// The paper named on its picker, Mixed over photos on papers apart, which drops the papers, ONI's first.
    fn paper_picker(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        let Some(choice) = p.choice() else { return div().into_any_element() };
        let photos = self.store.lives();
        let (s, chosen) = (photos[0], p.chosen_over(&photos).and_then(oni_params::Shown::same));
        let name = chosen.map_or_else(|| tr("Mixed").to_string(), |_| crate::editor::panel::chosen_name(choice, s, self.prefs));
        let open = self.listing == Some(PAPER);
        let face = picker(format!("choice-{PAPER}"), Face::Field, name, true, open, true);
        let face = face.on_click(cx.listener(|this, _e, w, cx| this.drop_menu(PAPER, Picks::Param(PAPER), false, w, cx))).into_any_element();
        let menu = self.stock_menu("paper", PAPER, Some(face), papers(choice, s, self.prefs), chosen, Picks::Param(PAPER), cx);
        div().py(px(theme::SPACE_XS)).child(menu).into_any_element()
    }
}
