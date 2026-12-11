//! The library column's projects: a tree, each project a row that opens onto its
//! photos as tiles, a click on it showing it in the gallery, on a photo picking it there, a double click opening it.

use crate::ds;
use crate::ds::geom::probe;
use crate::library::column::{INNER, STEP, glyph, row};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, ClickEvent, Context, SharedString, Window, div, prelude::*};
use crate::ds::theme::px;
use oni_i18n::tr;
use oni_library::index::Entry;
use oni_settings::Id;
use std::collections::BTreeSet;

impl Studio {
    /// The projects' layout and filter, a row a project, an open one's photos under it, or the empty list's note, then
    /// the New Project key at the foot.
    pub fn projects_section(&self, cx: &Context<Self>) -> AnyElement {
        let projects = &self.projects.file.projects;
        let mut rows = Vec::new();
        for (i, p) in projects.iter().enumerate() {
            if let Some((_, field)) = self.projects.renaming.as_ref().filter(|(id, _)| *id == p.id) {
                rows.push(div().px(px(theme::SPACE_XS)).child(field.clone()).into_any_element());
                continue;
            }
            let id = p.id;
            let photos = self.tree_photos(id);
            let open = self.projects.expanded.contains(&id);
            let chevron = div().id(SharedString::from(format!("project-fold-{i}"))).w(px(10.0)).flex_none();
            let chevron = chevron.when(!photos.is_empty(), |d| d.child(ds::fold_mark(open))).on_click(cx.listener(move |this, _e, _w, cx| {
                cx.stop_propagation();
                this.project_folded(id, cx);
            }));
            let name = div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(p.name.clone());
            let count = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(photos.len().to_string());
            let project = row(SharedString::from(format!("project-{i}")), 0, self.projects.open == Some(id))
                .relative()
                .child(chevron)
                .child(glyph("sticky-note"))
                .child(name)
                .child(count)
                .child(probe(format!("project-{i}")))
                .drag_over::<crate::gallery::tile_drag::Dragged>(|s, _, _, _| s.bg(c(theme::SELECTION)))
                .on_drop(cx.listener(move |this, d: &crate::gallery::tile_drag::Dragged, window, cx| this.dropped_on_project(i, d, window, cx)))
                .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                    if e.click_count() > 1 { this.rename_project(id, window, cx) } else { this.open_project(id, cx) }
                }));
            rows.push(project.into_any_element());
            if open && !photos.is_empty() {
                rows.push(self.project_photos(i, id, &photos, cx));
            }
        }
        let empty = projects.is_empty().then(|| {
            let note = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(tr("Select photos in the Archive, then choose New Project."));
            let title = div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(tr("No Projects"));
            div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_SM)).flex().flex_col().gap(px(2.0)).child(title).child(note)
        });
        let list = div().id("project-rows").flex_1().min_h_0().px(px(theme::SPACE_MD)).overflow_y_scroll().children(empty).children(rows);
        let new = ds::mini("project-new", None, Some(tr("New Project").into()), true).on_click(cx.listener(|this, _e, window, cx| this.new_project_named(true, window, cx)));
        let foot = div().px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).flex().child(new);
        div().flex_1().min_h_0().flex().flex_col().child(self.list_head(cx)).child(list).child(foot).into_any_element()
    }

    /// An open project's photos a level down, one or two a row as the list's layout says, those picked ringed.
    fn project_photos(&self, i: usize, id: Id, photos: &[Entry], cx: &Context<Self>) -> AnyElement {
        let columns = if self.editor.strip_singles { 1.0 } else { 2.0 };
        let cell = ((INNER - STEP - (columns - 1.0) * theme::SPACE_SM) / columns).floor();
        let picked = self.picked_set();
        let cells = photos.iter().enumerate().map(|(k, e)| {
            let name = format!("project-{i}-photo-{k}");
            let path = e.path.clone();
            let tile = self.tile_cell(SharedString::from(name.clone()), &e.path, cell, picked.contains(&e.path), k + 1).child(probe(name));
            tile.on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| this.project_photo_clicked(id, &path, ev.click_count(), cx))).into_any_element()
        });
        div().pl(px(STEP)).py(px(theme::SPACE_SM)).flex().flex_wrap().gap(px(theme::SPACE_SM)).children(cells).into_any_element()
    }

    /// A project's photos as the tree lays them: the list's filter kept, as the gallery's.
    pub fn tree_photos(&self, id: Id) -> Vec<Entry> {
        let mut photos = self.project_entries(id);
        photos.retain(|e| self.gallery.filter.admits(e));
        photos
    }

    /// The tree's rows by name, a project's photos under it while it is open, which the checks read.
    pub fn tree_rows(&self) -> Vec<String> {
        let open = |id: &Id| self.projects.expanded.contains(id);
        let photos = |id: Id| self.tree_photos(id).into_iter().map(|e| crate::studio::name_of(&e.path).to_string());
        self.projects.file.projects.iter().flat_map(|p| std::iter::once(p.name.clone()).chain(open(&p.id).then(|| photos(p.id)).into_iter().flatten())).collect()
    }

    /// A project's fold: opened, its photos' tiles asked.
    pub fn project_folded(&mut self, id: Id, cx: &mut Context<Self>) {
        if !self.projects.expanded.remove(&id) {
            self.projects.expanded.insert(id);
            self.ask_tree_tiles();
        }
        cx.notify();
    }

    /// The open projects' tiles the column lacks, asked after the gallery's own.
    pub fn ask_tree_tiles(&self) {
        let open = self.projects.expanded.iter().flat_map(|id| self.project_paths(*id));
        open.filter(|p| !self.gallery.tiles.contains_key(p)).for_each(|p| self.gallery.drawer.ask(&p));
    }

    /// A photo of the tree: its project shown in the gallery and the photo picked there, a double click opening it;
    /// beside a photo, that photo opened in the editor.
    pub fn project_photo_clicked(&mut self, id: Id, path: &str, clicks: usize, cx: &mut Context<Self>) {
        let beside = self.editing;
        if self.projects.showing != Some(id) {
            self.open_project(id, cx);
        }
        self.projects.open = Some(id);
        let Some(i) = self.paths.iter().position(|p| p == path) else { return cx.notify() };
        if self.editing {
            let shown = self.shown();
            let at = |k: usize| shown.iter().position(|&j| j == k);
            if let (Some(from), Some(to)) = (at(self.index), at(i)) {
                self.walk(to as isize - from as isize, cx);
            }
            return cx.notify();
        }
        (self.selected, self.index) = (BTreeSet::from([i]), i);
        if clicks >= 2 || beside {
            self.edit(cx);
        }
        cx.notify();
    }

    /// The column's key, a project empty, and File > New Project, of the photos picked: the project made, its name
    /// open to type.
    pub fn new_project_named(&mut self, empty: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.new_project(empty, cx) {
            self.rename_project(id, window, cx);
        }
    }

    /// A scripted gesture on the projects: `new` of the photos picked, `empty` as the column's key, `open <i>`,
    /// `fold <i>`, `photo <i> <k>`, `add <i>`, `remove`, `rename <name>`, `describe <text>` or `delete`.
    pub fn project_step(&mut self, verb: &str, arg: &str, cx: &mut Context<Self>) {
        let nth = |s: &Studio, n: Option<usize>| n.and_then(|i| s.projects.file.projects.get(i)).map(|p| p.id);
        let numbers: Vec<usize> = arg.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        let at = |s: &Studio| nth(s, numbers.first().copied());
        match verb {
            "new" => drop(self.new_project(false, cx)),
            "empty" => drop(self.new_project(true, cx)),
            "open" => at(self).into_iter().for_each(|id| self.open_project(id, cx)),
            "fold" => at(self).into_iter().for_each(|id| self.project_folded(id, cx)),
            "photo" => {
                let photo = at(self).and_then(|id| Some((id, self.tree_photos(id).get(*numbers.get(1)?)?.path.clone())));
                photo.into_iter().for_each(|(id, path)| self.project_photo_clicked(id, &path, 1, cx));
            }
            "add" => at(self).into_iter().for_each(|id| self.join(id, self.picked_set(), cx)),
            "remove" => self.remove_from_project(cx),
            "rename" => self.projects.open.into_iter().for_each(|id| self.renamed(id, arg.to_string(), cx)),
            "describe" => self.projects.showing.into_iter().for_each(|id| self.described(id, arg, cx)),
            "delete" => self.projects.open.into_iter().for_each(|id| self.delete_project(id, cx)),
            _ => {}
        }
        cx.notify();
    }
}
