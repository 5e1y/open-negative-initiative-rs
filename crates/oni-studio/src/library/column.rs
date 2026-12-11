//! The library's column: Archive and Projects as tabs, the gallery's filter, the library's folders
//! under their heading and the ONI Trash; in the editor the folders over the roll's film strip, a rule between them.

use crate::ds;
use crate::ds::icons::icon;
use crate::studio::{self, Studio};
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Div, FontWeight, MouseButton, MouseDownEvent, ObjectFit, SharedString, Stateful, div, img, prelude::*};
use crate::ds::theme::px;
use oni_i18n::tr;
use oni_library::navigator::{LIBRARY_ROW, is_heading};
use oni_library::paths;

/// Each level of the tree steps its row this far right.
pub(crate) const STEP: f32 = 16.0;
/// The editor's folders over the film strip, the app's rest.
const EDITOR_ROWS: f32 = 200.0;
/// The column's room inside its edges.
pub(crate) const INNER: f32 = theme::LIBRARY_WIDTH - 2.0 * theme::SPACE_MD;

/// A row's ground: its fold's room, its glyph's slot and its words, lit while picked.
pub(crate) fn row(id: SharedString, depth: usize, picked: bool) -> gpui::Stateful<Div> {
    let row = div().id(id).h(px(theme::ROW)).flex_none().pl(px(theme::SPACE_XS + STEP * depth as f32)).pr(px(theme::SPACE_SM)).flex().items_center();
    let row = row.gap(px(theme::SPACE_XS)).rounded(theme::radius_badge()).text_size(px(theme::LABEL_SIZE)).cursor_pointer();
    row.when(picked, |d| d.bg(c(theme::TRACK)).text_color(c(theme::TEXT))).when(!picked, |d| d.text_color(c(theme::TEXT_SECONDARY)).hover(|s| s.bg(c(theme::HAND))))
}

/// A row's glyph in its slot.
pub(crate) fn glyph(name: &str) -> Div {
    div().w(px(theme::STOCK_SLOT)).flex_none().flex().items_center().justify_center().child(icon(name, theme::ICON, theme::TEXT_SECONDARY))
}

impl Studio {
    /// The column: its tabs, then the archive's or the projects'.
    pub fn nav_column(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let nav = self.gallery.sides.nav.as_ref()?;
        let on_projects = self.projects.tab;
        let tab = |id: &'static str, words: &'static str, on: bool| {
            ds::segment(id, tr(words), on).flex_1().on_click(cx.listener(move |this, _e, _w, cx| {
                this.projects.tab = id == "projects-tab";
                cx.notify();
            }))
        };
        let tabs = ds::segmented().child(tab("archive-tab", oni_i18n::marked("Archive"), !on_projects)).child(tab("projects-tab", oni_i18n::marked("Projects"), on_projects));
        let column = div().id("nav-column").w(px(theme::LIBRARY_WIDTH)).flex_none().h_full().flex().flex_col().bg(c(theme::PANEL));
        let column = column.child(div().px(px(theme::SPACE_MD)).pb(px(theme::SPACE_SM)).child(tabs));
        if on_projects {
            return Some(column.child(self.projects_section(cx)).into_any_element());
        }
        let filter = (!self.editing).then(|| {
            let open = self.popup_under("filter");
            let pill = ds::menu::picker("filter", ds::menu::Face::Pill, crate::gallery::filter::face(&self.gallery.filter), true, open, true);
            let pill = pill.on_click(cx.listener(|this, _e, _w, cx| this.filter_menu(crate::app::popup::Spot::Under("filter".into()), cx)));
            div().px(px(theme::SPACE_MD)).pb(px(theme::SPACE_SM)).child(pill)
        });
        let rows = div().id("nav-rows").px(px(theme::SPACE_MD)).flex().flex_col().overflow_y_scroll().children(self.nav_rows(nav, cx)).child(self.trash_row(cx));
        let rows = match self.editing {
            true => rows.h(px(EDITOR_ROWS)).flex_none(),
            false => rows.flex_1().min_h_0(),
        };
        let strip = self.editing.then(|| {
            let rule = div().h(px(9.0)).flex_none().flex().items_center().child(div().w_full().h(px(1.0)).bg(c(theme::SEPARATOR)));
            div().flex_1().min_h_0().flex().flex_col().child(rule).child(self.strip(cx))
        });
        Some(column.children(filter).child(rows).children(strip).into_any_element())
    }

    /// The library's heading, then its folders, each under the one it lies in.
    fn nav_rows(&self, nav: &crate::library::navigator::Nav, cx: &Context<Self>) -> Vec<AnyElement> {
        let computer = oni_library::navigator::Computer::system();
        // Two of the library's folders named alike carry the folders above them.
        let trails = oni_library::navigator::trails(&nav.library.by_name());
        nav.rows.iter().enumerate().map(|(i, (path, depth))| {
            if let Some((_, field)) = nav.renaming.as_ref().filter(|(p, f)| p == path && !self.band_renames(f)) {
                return div().pl(px(theme::SPACE_XS + STEP * *depth as f32)).child(field.clone()).into_any_element();
            }
            let heading = is_heading(path);
            let open = if heading { !nav.model.folded.contains(LIBRARY_ROW) } else { nav.model.unfolded.contains(path) };
            let facts = nav.facts.get(path);
            let away = crate::library::tree::row_words(crate::library::tree::presence(path, facts, self.gallery.sides.mounted.as_deref(), &computer), path, &computer);
            // Out of reach, it promises no folder inside.
            let empty = away.is_some() || nav.model.listings.get(path).is_some_and(Vec::is_empty);
            let picked = nav.model.selected.as_deref() == Some(path.as_str()) && !heading && self.on_a_roll();
            let (fold, click, asked) = (path.clone(), path.clone(), path.clone());
            let chevron = div().id(SharedString::from(format!("nav-fold-{i}"))).w(px(10.0)).flex_none().when(!empty, |d| d.child(ds::fold_mark(open)));
            let chevron = chevron.on_click(cx.listener(move |this, _e, _w, cx| {
                cx.stop_propagation();
                if is_heading(&fold) { this.nav_clicked(&fold, cx) } else { this.nav_folded(&fold, cx) }
            }));
            let id = SharedString::from(format!("nav-{i}"));
            if heading {
                let words = div().text_size(px(theme::CAPTION_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT_TERTIARY)).child(tr("Library"));
                let row = div().id(id).h(px(theme::ROW)).pl(px(theme::SPACE_XS)).flex().items_center().gap(px(theme::SPACE_XS)).cursor_pointer();
                return row.child(chevron).child(words).on_click(cx.listener(move |this, _e, _w, cx| this.nav_clicked(&click, cx))).into_any_element();
            }
            let name = div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(paths::name(path));
            let trail = trails.get(path).filter(|_| *depth == 0).map(|t| div().flex_none().text_color(c(theme::TEXT_TERTIARY)).child(t.clone()));
            let canister = facts.and_then(|f| f.roll).filter(|id| away.is_none() && crate::ds::canisters::of(id).is_some());
            let mark = match canister {
                Some(id) => crate::ds::canisters::icon(id, theme::STOCK_SLOT).into_any_element(),
                None => glyph(if picked { "folder-open" } else { "folder" }).into_any_element(),
            };
            let unprepared = away.is_none() && facts.is_some_and(|f| f.unprepared);
            let (caption, help) = away.map_or((None, None), |(caption, help)| (Some(caption), Some(help)));
            let help = help.or_else(|| unprepared.then(|| tr("Not prepared yet").to_string()));
            let warned = unprepared.then(|| div().flex_none().child(crate::ds::icons::icon("warning", theme::ICON, theme::WARNING)));
            let caption = caption.map(|w| div().flex_none().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(w));
            let row = row(id, *depth, picked).when(caption.is_some(), |r| r.text_color(c(theme::TEXT_TERTIARY)));
            let row = match help {
                Some(help) => ds::Told::told(row, help),
                None => row,
            };
            row.child(chevron)
                .child(mark)
                .child(name)
                .children(trail)
                .children(caption)
                .children(warned)
                .on_click(cx.listener(move |this, _e, _w, cx| this.nav_clicked(&click, cx)))
                .on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.folder_menu(asked.clone(), e.position, cx)))
                .into_any_element()
        }).collect()
    }

    /// The ONI Trash, its count while it holds photos.
    fn trash_row(&self, cx: &Context<Self>) -> impl IntoElement {
        let held = self.gallery.trashed.len() + if self.gallery.trash_open { 0 } else { self.trashed_elsewhere().len() };
        let count = (held > 0).then(|| div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(held.to_string()));
        let row = row(SharedString::from("oni-trash"), 0, self.gallery.trash_open).mt(px(theme::SPACE_SM)).child(div().w(px(10.0)).flex_none()).child(glyph("trash"));
        let row = row.child(div().flex_1().child(tr("ONI Trash"))).children(count);
        row.on_click(cx.listener(|this, _e, _w, cx| this.toggle_trash(cx)))
    }

    /// A list's layout and its filter, over the editor's strip and the projects alike.
    pub(crate) fn list_head(&self, cx: &Context<Self>) -> Div {
        let layout = ds::pill("strip-layout", tr(if self.editor.strip_singles { oni_i18n::marked("One per row") } else { oni_i18n::marked("Two per row") })).flex_1();
        let layout = layout.on_click(cx.listener(|this, _e, _w, cx| {
            this.editor.strip_singles = !this.editor.strip_singles;
            cx.notify();
        }));
        let words = if self.gallery.filter.cuts() { crate::gallery::filter::face(&self.gallery.filter) } else { tr("All").to_string() };
        let kept = ds::menu::picker("strip-filter", ds::menu::Face::Pill, words, true, self.popup_under("strip-filter"), true);
        let head = div().px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).flex().gap(px(theme::SPACE_SM)).child(layout);
        head.child(kept.on_click(cx.listener(|this, _e, _w, cx| this.filter_menu(crate::app::popup::Spot::Under("strip-filter".into()), cx))))
    }

    /// The film strip in the editor: its layout and its filter, then each roll's heading and count over its photos.
    fn strip(&self, cx: &Context<Self>) -> impl IntoElement {
        let columns = if self.editor.strip_singles { 1 } else { 2 };
        let head = self.list_head(cx);
        let cell = (INNER - (columns - 1) as f32 * theme::SPACE_SM) / columns as f32;
        let mut list = div().id("strip").flex_1().min_h_0().px(px(theme::SPACE_MD)).overflow_y_scroll();
        for (k, (title, photos)) in self.strip_rolls().into_iter().enumerate() {
            let count = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(photos.len().to_string());
            let roll = row(SharedString::from(format!("strip-roll-{k}")), 0, false).text_color(c(theme::TEXT)).child(div().w(px(10.0)).child(ds::fold_mark(true)));
            let roll = roll.child(glyph("folder-open")).child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(title)).child(count);
            let cells = photos.into_iter().map(|(i, number)| self.strip_cell(i, number, cell, cx));
            let grid = div().flex().flex_wrap().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM)).pb(px(theme::SPACE_SM)).children(cells);
            list = list.child(roll).child(grid);
        }
        div().flex_1().min_h_0().flex().flex_col().child(head).child(list)
    }

    /// A photo's tile in a list: its picture three by two, ringed while open, its number and name under it.
    pub(crate) fn tile_cell(&self, id: SharedString, path: &str, width: f32, open: bool, number: usize) -> Stateful<Div> {
        let picture = div().relative().w(px(width)).h(px((width * 2.0 / 3.0).round())).rounded(theme::radius_card()).bg(c(theme::TILE));
        // An image paints its own corners, inside the open photo's ring: a clip rounds none.
        let inner = theme::radius_card() - px(if open { 2.0 } else { 0.0 });
        let picture = picture.children(self.gallery.tiles.get(path).map(|t| img(t.clone()).size_full().rounded(inner).object_fit(ObjectFit::Contain)));
        let picture = picture.child(self.tile_watch(path));
        let picture = picture.when(open, |d| d.border_2().border_color(c(theme::SELECTED)));
        let full = studio::name_of(path).to_string();
        let stem = full.rsplit_once('.').map_or(full.as_str(), |(s, _)| s).to_string();
        let name = div().min_w_0().overflow_hidden().text_ellipsis().text_color(c(if open { theme::TEXT } else { theme::TEXT_SECONDARY })).child(stem);
        let caption = div().h(px(14.0)).mt(px(theme::SPACE_XXS)).flex().justify_center().gap(px(theme::SPACE_XS)).text_size(px(theme::CAPTION_SIZE)).whitespace_nowrap();
        let caption = caption.child(div().flex_none().text_color(c(theme::TEXT_TERTIARY)).child(number.to_string())).child(name);
        div().id(id).relative().w(px(width)).flex().flex_col().cursor_pointer().child(picture).child(caption)
    }

    /// One photo of the strip, numbered on its roll, a press walking to it.
    fn strip_cell(&self, i: usize, number: usize, width: f32, cx: &Context<Self>) -> AnyElement {
        let cell = self.tile_cell(SharedString::from(format!("strip-{i}")), &self.paths[i], width, i == self.index, number);
        cell.on_click(cx.listener(move |this, _e, _w, cx| {
            let shown = this.shown();
            let at = |k: usize| shown.iter().position(|&j| j == k);
            if let (Some(from), Some(to)) = (at(this.index), at(i)) {
                this.walk(to as isize - from as isize, cx);
            }
        }))
        .into_any_element()
    }
}
