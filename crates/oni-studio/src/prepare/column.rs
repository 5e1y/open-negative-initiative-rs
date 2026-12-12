//! The gallery's column while a photo of the roll waits on a Prepare: the film step's sections, the roll's stock on its
//! card and PREPARE ROLL across the foot; from the window step on, the step's own panel.

use crate::ds::theme::{self, c, px};
use crate::ds::{self, tip::Told};
use crate::editor::panel::stock_search;
use crate::prepare::{FILMS, mode_name, named, offered};
use crate::studio::Studio;
use gpui::{AnyElement, Context, IntoElement, Window, div, prelude::*};
use oni_i18n::tr;

/// The stock's section, which folds as the info column's do.
const STOCK_BLOCK: &str = "prepare.stock";

impl Studio {
    /// The column: the film step, or once it went on, the window step's panel and the measure's.
    pub fn prepare_column(&self, cx: &Context<Self>) -> impl IntoElement {
        let column = div().id("prepare-column").w(px(theme::PANEL_WIDTH)).flex_none().h_full().flex().flex_col().bg(c(theme::PANEL));
        let column = column.border_l_1().border_color(c(theme::SEPARATOR));
        match self.prepare.placing.is_some() || self.prepare.busy() {
            true => column.children(self.roll_panel(cx)),
            false => column.child(ds::scroller::scrolled_on("prepare-film", div().children(self.film_step(cx))).flex_1().min_h_0()).child(self.film_foot(cx)),
        }
    }

    /// The film step: what a roll is, its film type, stock and capture.
    fn film_step(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let one_roll = ds::note(tr("One folder, one roll. Mixing two rolls gives every photo wrong blacks and colours."), false);
        let others = self.others().len();
        let left_out = (others > 0).then(|| ds::note(left_out_text(others), false));
        let head = div().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        let head = head.child(one_roll).children(left_out).children(self.roll_read(cx));
        let taken = FILMS.iter().position(|&(film, _)| self.prepare.film == film);
        let tabs = ds::tabs("film", FILMS.map(|(_, label)| tr(label))).selected(taken);
        let tabs = tabs.on_pick(cx.listener(|this, i: &usize, _w, cx| this.pick_film(FILMS[*i].0, cx)));
        let mut out = vec![head.into_any_element(), ds::section(oni_i18n::marked("Film type")).child(tabs).into_any_element(), self.stock_section(cx)];
        out.extend(self.digitised_section(cx));
        out
    }

    /// The film step's one commit, across the column's foot whatever its sections scroll.
    fn film_foot(&self, cx: &Context<Self>) -> impl IntoElement {
        let go = ds::button("prepare-roll", tr("PREPARE ROLL"), theme::ACCENT, !self.prepare.busy()).told(tr("Prepare the Roll"));
        let foot = div().flex_none().p(px(theme::SPACE_MD)).border_t_1().border_color(c(theme::SEPARATOR));
        foot.child(go.on_click(cx.listener(|this, _e, _w, cx| this.prepare_pressed(cx))))
    }

    /// The roll's stock on its card, folding as a section: the one picked, else its film type's default, said so;
    /// Change opens the sheet of every stock that type takes.
    fn stock_section(&self, cx: &Context<Self>) -> AnyElement {
        use oni_settings::film::{default_stock_id, film_stock};
        let film = self.prepare.film;
        let (kind, said) = match (film_stock(self.prepare.stock.as_deref()), film_stock(default_stock_id(film))) {
            (Some(k), _) => (Some(k), oni_engine::stocks::shown_brand(&k).to_string()),
            (None, Some(k)) => (Some(k), oni_i18n::tr!("Default, from this roll's {mode} mode", mode = mode_name(film))),
            _ => (None, tr("No film stock set").to_string()),
        };
        let change = stock_search::change_key("prepare-stock", !self.prepare.busy());
        let change = change.on_click(cx.listener(|this, _e, w, cx| this.open_prepare_stocks(w, cx)));
        let card = stock_search::hero(kind.map(|k| k.id), kind.as_ref().map(named).unwrap_or_default(), said, change);
        let open = !self.block_folded(STOCK_BLOCK);
        let help = crate::help::notes::mark("help-prepare-stock", "Film Stock", None);
        let head = ds::section_head("prepare-stock-head", tr("Film Stock"), Some(open)).children(help);
        let head = head.on_click(cx.listener(|this, _e, _w, cx| this.fold(STOCK_BLOCK, cx)));
        let section = div().flex().flex_col().gap(px(theme::SPACE_SM)).p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR));
        section.child(head).when(open, |d| d.child(card)).into_any_element()
    }

    /// Change: the sheet of every stock the roll's film type takes, the one it holds named Current.
    pub fn open_prepare_stocks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = oni_settings::film::film_stock(self.prepare.stock.as_deref()).map(|k| k.id);
        self.open_stock_sheet(offered(self.prepare.film), current, Studio::pick_stock, window, cx);
    }
}

/// The frames of the folder left out of the roll, prepared with another roll.
pub fn left_out_text(n: usize) -> String {
    oni_i18n::trn("{n} frame of this folder, prepared with another roll, is left out.", "{n} frames of this folder, prepared with another roll, are left out.", n as u64)
}
