//! The column beside the projects and beside the ONI Trash: the project ringed or holding the photo picked, its name to
//! retype, its first photos stacked, the films its photos were shot on counted by photo and its description; the trash's
//! count and its one key, Restore on the photos picked or Restore All.

use crate::ds;
use crate::ds::text_field::{Committed, Field};
use crate::ds::text_field::lines::Look;
use crate::studio::Studio;
use crate::ds::icons::icon;
use crate::ds::theme::{self, c, px};
use gpui::{AnyElement, Context, Entity, ObjectFit, SharedString, Window, div, img, prelude::*};
use oni_i18n::{tr, trn};
use oni_library::project;
use oni_settings::Id;
use oni_settings::film::FilmStockKind;

/// The project the gallery shows, its fields and its films as last counted.
pub struct ProjectInfo {
    id: Id,
    name: Entity<Field>,
    description: Entity<Field>,
    /// The films counted with the number of members they were counted on; none once a step may have moved them.
    stocks: Option<(usize, Vec<(FilmStockKind, usize)>)>,
    /// The members a count under way off this thread was asked on, and the count's turn, which a stale count passes.
    asked: Option<usize>,
    turn: u64,
}

impl ProjectInfo {
    /// Its films counted again at the next frame, as a step may have moved a roll's stock.
    pub fn stale(&mut self) {
        (self.stocks, self.asked, self.turn) = (None, None, self.turn + 1);
    }

    /// What the column shows, which the checks read.
    pub fn state(&self, cx: &gpui::App) -> serde_json::Value {
        let stocks: Vec<(&str, usize)> = self.stocks.iter().flat_map(|(_, s)| s.iter().map(|(k, n)| (k.id, *n))).collect();
        serde_json::json!({ "name": self.name.read(cx).text(), "description": self.description.read(cx).text(), "stocks": stocks })
    }
}

/// The photos a stack shows, its first ones.
const STACKED: usize = 3;

/// Where each of a project's first photos lies in its stack, from the front: its step across and down from the front
/// card, and its opacity, the cards behind barely showing.
const STACK: [(f32, f32, f32); STACKED] = [(0.0, 0.0, 1.0), (theme::SPACE_XS, theme::SPACE_XXS, 0.8), (-theme::SPACE_XS, theme::SPACE_XS, 0.55)];

impl Studio {
    /// A project's first photos stacked, the first in front as wide as the column less its margins, three by two; an
    /// empty project's card shows a roll of film.
    fn card_stack(&self, first: &[String]) -> gpui::Div {
        let (w, inset) = (theme::PANEL_WIDTH - 2.0 * theme::SPACE_LG, theme::SPACE_LG);
        let h = (w * 2.0 / 3.0).round();
        let card = |(dx, dy, alpha): (f32, f32, f32)| {
            let card = div().absolute().left(px(inset + dx)).top(px(theme::SPACE_SM + dy)).w(px(w)).h(px(h)).rounded(theme::radius_badge());
            card.overflow_hidden().bg(c(theme::TILE)).opacity(alpha)
        };
        let laid: Vec<_> = first.iter().take(STACKED).zip(STACK).collect();
        let cards = laid.into_iter().rev().map(|(p, place)| {
            card(place).children(self.shown_tile(p).map(|t| img(t).size_full().rounded(theme::radius_badge()).object_fit(ObjectFit::Contain)))
        });
        let none = first.is_empty().then(|| card(STACK[0]).flex().items_center().justify_center().child(icon("film-roll", h, theme::TEXT_TERTIARY)));
        div().relative().w_full().h(px(h + theme::SPACE_SM + theme::SPACE_LG)).children(cards).children(none).child(crate::ds::geom::probe("project-stack"))
    }

    /// The fields made for the project the column describes, or laid anew on what it holds; its films counted once its
    /// members move.
    pub fn lay_project_info(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let described = self.described_project().filter(|_| self.projects.showing.is_some());
        let Some(project) = described.and_then(|id| self.projects.file.projects.iter().find(|p| p.id == id)).cloned() else {
            self.gallery.sides.project = None;
            return;
        };
        let id = project.id;
        if self.gallery.sides.project.as_ref().is_none_or(|p| p.id != id) {
            let name = cx.new(|cx| Field::new(&project.name, SharedString::from(tr("Project name")), window, cx));
            name.update(cx, |f, _| f.look = Look::Title);
            cx.subscribe(&name, move |this, _f, Committed(text), cx| this.renamed(id, text.trim().to_string(), cx)).detach();
            let description = cx.new(|cx| Field::lines(&project.description, SharedString::from(tr("Description")), 4, window, cx));
            cx.subscribe(&description, move |this, _f, Committed(text), cx| this.described(id, text, cx)).detach();
            self.gallery.sides.project = Some(ProjectInfo { id, name, description, stocks: None, asked: None, turn: 0 });
        }
        self.count_project_stocks(id, project.members.len(), cx);
        let Some(info) = self.gallery.sides.project.as_ref() else { return };
        info.name.update(cx, |f, cx| f.hold(&project.name, window, cx));
        info.description.update(cx, |f, cx| f.hold(&project.description, window, cx));
    }

    /// The project's films counted off this thread, its rolls' markers read on the disk, once its `members` move.
    fn count_project_stocks(&mut self, id: Id, members: usize, cx: &mut Context<Self>) {
        let due = |p: &ProjectInfo| p.stocks.as_ref().is_none_or(|(n, _)| *n != members) && p.asked != Some(members);
        if !self.gallery.sides.project.as_ref().is_some_and(due) {
            return;
        }
        let entries = self.project_entries(id);
        let Some(info) = self.gallery.sides.project.as_mut() else { return };
        (info.asked, info.turn) = (Some(members), info.turn + 1);
        let turn = info.turn;
        let count = cx.background_executor().spawn(async move {
            let markers = oni_library::folders::rolls(&entries.iter().map(|e| e.path.clone()).collect::<Vec<_>>());
            oni_library::info::stocks(&entries, &markers)
        });
        cx.spawn(async move |this, cx| {
            let stocks = count.await;
            let _ = this.update(cx, |this, cx| {
                let Some(info) = this.gallery.sides.project.as_mut().filter(|p| p.id == id && p.turn == turn) else { return };
                (info.stocks, info.asked) = (Some((members, stocks)), None);
                cx.notify();
            });
        })
        .detach();
    }

    /// The project's description written as it was left, with no step of its own.
    pub fn described(&mut self, id: Id, text: &str, cx: &mut Context<Self>) {
        if !self.projects_held(cx) && project::set_description(&mut self.projects.file.projects, id, text) {
            self.projects_saved();
        }
        cx.notify();
    }

    /// The project's column: its name, its first photos stacked, its films counted and its description; with no project
    /// ringed nor picked, what to do.
    pub fn project_column(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let Some(info) = self.gallery.sides.project.as_ref() else {
            let said = div().p(px(theme::SPACE_MD)).text_color(c(theme::TEXT_SECONDARY)).child(tr("Select a project"));
            return Some(div().id("project-info").w(px(theme::PANEL_WIDTH)).flex_none().h_full().bg(c(theme::PANEL)).child(said).into_any_element());
        };
        let title = div().px(px(theme::SPACE_MD - theme::SPACE_XS)).py(px(theme::SPACE_SM + theme::SPACE_XS)).child(info.name.clone());
        let first = self.projects.surface.iter().find(|(id, _)| *id == info.id).map(|(_, photos)| photos.as_slice()).unwrap_or_default();
        let stack = self.card_stack(first);
        let stocks = info.stocks.as_ref().map(|(_, s)| s.as_slice()).unwrap_or_default();
        let rows = stocks.iter().map(|(kind, n)| {
            let canister = crate::ds::canisters::icon(kind.id, 24.0);
            let name = div().flex_1().min_w_0().truncate().child(crate::prepare::named(kind));
            let count = div().text_color(c(theme::TEXT_SECONDARY)).child(n.to_string());
            div().flex().items_center().gap(px(theme::SPACE_SM)).child(canister).child(name).child(count).into_any_element()
        });
        let none = stocks.is_empty().then(|| ds::caption(tr("No film stock set yet")).into_any_element());
        let films = div().flex().flex_col().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE)).children(rows).children(none);
        let sections = [
            (oni_i18n::marked("Film Stocks"), "info.stocks", films.into_any_element()),
            (oni_i18n::marked("Description"), "info.description", info.description.clone().into_any_element()),
        ];
        let column = div().flex().flex_col().child(title).child(stack);
        let column = column.children(sections.into_iter().map(|(name, key, body)| self.info_section(name, key, body, cx)));
        Some(ds::scroller::scrolled_on("project-info", column).w(px(theme::PANEL_WIDTH)).flex_none().h_full().bg(c(theme::PANEL)).into_any_element())
    }

    /// The trash's one key and whether it restores the photos picked: Restore All… with none picked, none while the trash
    /// holds nothing.
    pub fn trash_key(&self) -> Option<(String, bool)> {
        let picked = self.reach().iter().filter(|p| self.gallery.trashed.contains(*p)).count();
        match (self.trash_held().len(), picked) {
            (0, 0) => None,
            (_, 0) => Some((tr("Restore All…").to_string(), false)),
            (_, n) => Some((trn("Restore Photo", "Restore {n} Photos", n as u64).to_string(), true)),
        }
    }

    /// The trash's column: its name, how many photos it holds, what it is, and its one key, a plain one as no key here
    /// deletes a file.
    pub fn trash_column(&self, cx: &Context<Self>) -> AnyElement {
        let key = self.trash_key().map(|(words, picked)| {
            let key = ds::flat("trash-restore", None, words, false, true).self_start().px(px(theme::SPACE_MD));
            key.on_click(cx.listener(move |this, _e, _w, cx| if picked { this.restore(cx) } else { this.ask_restore_all(cx) }))
        });
        let column = div().id("trash-info").w(px(theme::PANEL_WIDTH)).flex_none().h_full().p(px(theme::SPACE_MD)).flex().flex_col().gap(px(theme::SPACE_SM));
        let column = column.bg(c(theme::PANEL)).child(ds::title(tr("ONI Trash"))).child(trn("{n} photo", "{n} photos", self.trash_held().len() as u64));
        let note = ds::caption(tr("A photo deleted in ONI waits here, its file untouched, until it is restored."));
        column.child(note).children(key).into_any_element()
    }
}
