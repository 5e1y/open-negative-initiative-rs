//! The library column's projects: a tree, each project a row that opens onto its photos, a press on it showing it in the
//! gallery, on a photo picking it there, a double click opening it.

use crate::ds;
use crate::library::column::rows::Which;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Window, div, prelude::*};
use crate::ds::theme::px;
use oni_i18n::tr;
use oni_library::index::Entry;
use oni_settings::Id;
use std::collections::BTreeSet;

impl Studio {
    /// The projects' layout and filter, their tree or the empty list's note, then the New Project key at the foot.
    pub fn projects_section(&self, cx: &Context<Self>) -> AnyElement {
        let empty = self.projects.file.projects.is_empty().then(|| {
            let note = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(tr("Select photos in the Archive, then choose New Project."));
            let title = div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(tr("No Projects"));
            div().flex_1().px(px(theme::SPACE_MD + theme::SPACE_SM)).py(px(theme::SPACE_SM)).flex().flex_col().gap(px(theme::SPACE_XXS)).child(title).child(note)
        });
        let tree = empty.is_none().then(|| self.tree_view(Which::Projects, cx));
        let new = ds::mini("project-new", None, Some(tr("New Project").into()), true).on_click(cx.listener(|this, _e, window, cx| this.new_project_named(true, window, cx)));
        let foot = div().flex_none().px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).flex().child(new);
        let section = div().size_full().flex().flex_col().child(self.list_head(Which::Projects, cx));
        section.children(empty).children(tree).child(foot).into_any_element()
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
        let laid = super::tree::newest_first(&self.projects.file.projects);
        laid.into_iter().flat_map(|(_, p)| std::iter::once(p.name.clone()).chain(open(&p.id).then(|| photos(p.id)).into_iter().flatten())).collect()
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

    /// A photo of the tree: picked alone and shown in the gallery, the ring on it so the column describes its project, a
    /// double click opening it; beside a photo, that photo opened in the editor.
    pub fn project_photo_clicked(&mut self, path: &str, clicks: usize, cx: &mut Context<Self>) {
        if self.projects.showing.is_none() {
            self.show_projects(true, cx);
        }
        self.projects.open = None;
        let Some(i) = self.paths.iter().position(|p| p == path) else { return cx.notify() };
        if self.editing {
            self.walk_to(i, cx);
            return cx.notify();
        }
        (self.selected, self.index, self.gallery.aim) = (BTreeSet::from([i]), i, Some(i));
        if clicks >= 2 {
            self.edit(cx);
        }
        cx.notify();
    }

    /// The Projects tab's key, a project empty, its name open to type; File > New Project, of the photos picked, keeps
    /// the tab shown and its name.
    pub fn new_project_named(&mut self, empty: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.new_project(empty, cx).filter(|_| empty && self.projects.tab) {
            self.rename_project(id, window, cx);
        }
    }

    /// A scripted gesture on the projects: `new` of the photos picked, `empty` as the column's key, `tab on|off`, `open <i>`,
    /// `fold <i>`, `photo <i> <k>`, `add <i>`, `remove`, `rename <name>`, `describe <text>` or `delete`.
    pub fn project_step(&mut self, verb: &str, arg: &str, cx: &mut Context<Self>) {
        let nth = |s: &Studio, n: Option<usize>| n.and_then(|i| s.projects.file.projects.get(i)).map(|p| p.id);
        let numbers: Vec<usize> = arg.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        let at = |s: &Studio| nth(s, numbers.first().copied());
        match verb {
            "new" => drop(self.new_project(false, cx)),
            "empty" => drop(self.new_project(true, cx)),
            "tab" => self.show_projects(arg == "on", cx),
            "open" => at(self).into_iter().for_each(|id| self.open_project(id, cx)),
            "fold" => at(self).into_iter().for_each(|id| self.project_folded(id, cx)),
            "photo" => {
                let photo = at(self).and_then(|id| Some(self.tree_photos(id).get(*numbers.get(1)?)?.path.clone()));
                photo.into_iter().for_each(|path| self.project_photo_clicked(&path, 1, cx));
            }
            "add" => at(self).into_iter().for_each(|id| self.join(id, self.picked_set(), cx)),
            "remove" => self.remove_from_project(cx),
            "rename" => self.projects.open.into_iter().for_each(|id| self.renamed(id, arg.to_string(), cx)),
            "describe" => self.described_project().into_iter().for_each(|id| self.described(id, arg, cx)),
            "delete" => self.projects.open.into_iter().for_each(|id| self.delete_project(id, cx)),
            _ => {}
        }
        cx.notify();
    }
}
