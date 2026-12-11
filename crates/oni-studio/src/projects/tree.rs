//! The projects' tree on the archive's frames: a row a project, newest first or where a drag placed it, an open one's
//! photos a level down in its own order, as names or tiles; a press opens, never renames: Rename… in its menu does.

use crate::app::popup::{Act, Entry, Popup, Spot};
use crate::ds::geom::probe;
use crate::ds::theme::{self, c, px};
use crate::gallery::tile_drag::Dragged;
use crate::library::column::Choice;
use crate::library::column::rows::{Kind, Row};
use crate::studio::{self, Studio};
use gpui::{AnyElement, ClickEvent, Context, Div, IntoElement, MouseDownEvent, Render, SharedString, Stateful, Window, div, prelude::*};
use oni_i18n::tr;
use oni_library::project::{self, Project};
use oni_settings::Id;
use std::collections::HashSet;

/// A project's row dragged to another place in the list.
pub struct ProjectDragged(pub Id);

/// The dragged project's name following the pointer.
pub struct Chip(SharedString);

impl Render for Chip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let chip = div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).rounded(theme::radius_badge());
        chip.bg(c(theme::KEYCAP)).text_color(c(theme::TEXT)).child(self.0.clone())
    }
}

/// The projects as the tree lays them, each with its place in the file: newest first, a project dragged at the place
/// its drop gave it.
pub(crate) fn newest_first(projects: &[Project]) -> Vec<(usize, &Project)> {
    let mut laid: Vec<(usize, &Project)> = projects.iter().enumerate().collect();
    laid.sort_by(|(_, a), (_, b)| project::root_order(b).total_cmp(&project::root_order(a)));
    laid
}

impl Studio {
    /// The projects' rows: each project, then while it is open its photos the filter keeps, the picked lit.
    fn project_rows(&self) -> (Vec<Row>, Vec<(Id, Option<String>)>) {
        let picked = self.picked_set();
        let open = self.editing.then(|| self.paths.get(self.index).cloned()).flatten();
        let (mut rows, mut nodes) = (Vec::new(), Vec::new());
        for (k, p) in newest_first(&self.projects.file.projects) {
            let photos = self.tree_photos(p.id);
            let expanded = !photos.is_empty() && self.projects.expanded.contains(&p.id);
            let selected = self.projects.open == Some(p.id);
            let (key, title, caption) = (format!("project-{k}"), p.name.clone(), photos.len().to_string());
            rows.push(Row { kind: Kind::Project, key, depth: 0, title, number: None, caption, expandable: !photos.is_empty(), expanded, selected });
            nodes.push((p.id, None));
            for (n, e) in photos.into_iter().enumerate().filter(|_| expanded) {
                let lit = picked.contains(&e.path) || open.as_deref() == Some(e.path.as_str());
                let title = studio::name_of(&e.path).to_string();
                let (kind, key, caption) = (Kind::Photo(e.path.clone()), e.path.clone(), String::new());
                let row = Row { kind, key, depth: 1, title, number: Some(n + 1), caption, expandable: false, expanded: false, selected: lit };
                rows.push(row);
                nodes.push((p.id, Some(e.path)));
            }
        }
        (rows, nodes)
    }

    /// The projects' tree laid again on the mode's layout while their tab shows it; beside a photo the open photo's row
    /// centred as another opens, and the selection's on Show the Selected Photo.
    pub(crate) fn lay_projects_tree(&mut self) {
        if !self.projects.tab {
            return;
        }
        let layout = self.tree_layout();
        let (rows, nodes) = self.project_rows();
        let target = rows.iter().find(|r| r.selected && r.photo().is_some()).or_else(|| rows.iter().find(|r| r.selected)).map(|r| r.key.clone());
        let tree = &mut self.projects.tree;
        tree.layout = layout;
        tree.lay(rows);
        self.projects.nodes = nodes;
        let follows = tree.height > 0.0 && (tree.asked || (self.editing && target.is_some() && tree.centred != target));
        if follows {
            if let Some(i) = target.as_deref().and_then(|t| tree.row_of(t)) {
                tree.centre(i);
            }
            (tree.centred, tree.asked) = (target, false);
        }
    }

    /// Show the Selected Photo on the projects: its row centred.
    pub(crate) fn centre_projects(&mut self, cx: &mut Context<Self>) {
        self.projects.tree.asked = true;
        cx.notify();
    }

    /// Every project folded, or every one holding photos open.
    pub(crate) fn fold_projects(&mut self, fold: bool, cx: &mut Context<Self>) {
        self.projects.expanded.clear();
        if !fold {
            let held: Vec<Id> = self.projects.file.projects.iter().map(|p| p.id).filter(|&id| !self.tree_photos(id).is_empty()).collect();
            self.projects.expanded.extend(held);
            self.ask_tree_tiles();
        }
        cx.notify();
    }

    /// A project's row pressed opens it in the gallery, a second press alike; a photo's opens it, ⌘ adding it to the
    /// photos picked or taking it out.
    pub(crate) fn project_row_clicked(&mut self, i: usize, e: &ClickEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, photo)) = self.projects.nodes.get(i).cloned() else { return };
        let Some(path) = photo else { return self.open_project(id, cx) };
        let command = e.modifiers().platform || e.modifiers().control;
        if !command {
            return self.project_photo_clicked(id, &path, e.click_count(), cx);
        }
        if self.projects.showing != Some(id) {
            self.open_project(id, cx);
        }
        if let Some(at) = self.paths.iter().position(|p| *p == path)
            && !self.selected.remove(&at)
        {
            self.selected.insert(at);
        }
        cx.notify();
    }

    /// A project's fold by its row.
    pub(crate) fn project_row_folded(&mut self, i: usize, cx: &mut Context<Self>) {
        if let Some((id, None)) = self.projects.nodes.get(i).cloned() {
            self.project_folded(id, cx);
        }
    }

    /// A right click on a project: Rename… and Delete Project; on a photo shown in the gallery, its tile's menu.
    pub(crate) fn project_row_menu(&mut self, i: usize, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some((id, photo)) = self.projects.nodes.get(i).cloned() else { return };
        if let Some(path) = photo {
            if let Some(at) = self.paths.iter().position(|p| *p == path) {
                self.tile_menu(at, e.position, cx);
            }
            return;
        }
        let rename = Entry::new(tr("Rename…"), Act::Library(Choice::RenameProject(id))).glyph("pencil");
        let delete = Entry::new(tr("Delete Project"), Act::Library(Choice::DeleteProject(id))).glyph("trash").ruled(true);
        self.popup = Some(Popup::new(Spot::At(e.position), vec![rename, delete], cx));
        cx.notify();
    }

    /// The field a project's row gives way to while its name is typed.
    pub(crate) fn project_row_field(&self, i: usize) -> Option<AnyElement> {
        let (id, photo) = self.projects.nodes.get(i)?;
        let (renamed, field) = self.projects.renaming.as_ref()?;
        (photo.is_none() && renamed == id).then(|| gpui::IntoElement::into_any_element(field.clone()))
    }

    /// Project `k`'s row: photos dragged onto it from the gallery or the tree join it; another project dragged onto it
    /// lands just above it, a line marking where while the drag is over it.
    pub(crate) fn project_drops(&self, k: usize, cell: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let Some(project) = self.projects.file.projects.get(k) else { return cell };
        let (id, name) = (project.id, SharedString::from(project.name.clone()));
        let group = SharedString::from(format!("project-drop-{k}"));
        let line = div().absolute().left_0().top_0().w_full().h(px(theme::DROP_LINE)).bg(c(theme::ACCENT)).invisible();
        let line = line.group_drag_over::<ProjectDragged>(group.clone(), |s| s.visible());
        let cell = cell.group(group).child(probe(format!("project-{k}"))).child(line);
        let cell = cell.drag_over::<Dragged>(|s, _, _, _| s.bg(c(theme::SELECTION)));
        let cell = cell.on_drop(cx.listener(move |this, d: &Dragged, _w, cx| this.dropped_on_project(k, d, cx)));
        let cell = cell.drag_over::<super::drops::MemberDragged>(|s, _, _, _| s.bg(c(theme::SELECTION)));
        let cell = cell.on_drop(cx.listener(move |this, d: &super::drops::MemberDragged, _w, cx| this.members_joined(&d.0, id, cx)));
        let cell = cell.on_drag(ProjectDragged(id), move |_d, _at, _w, cx| cx.new(|_| Chip(name.clone())));
        cell.on_drop(cx.listener(move |this, d: &ProjectDragged, _w, cx| this.project_moved(d.0, id, cx)))
    }

    /// A project dropped on another lands just above it: its own place alone written to the projects' file, no step of
    /// the history, as a name is none; a drop that leaves the order as it stands writes nothing.
    fn project_moved(&mut self, dragged: Id, target: Id, cx: &mut Context<Self>) {
        let mut placed = self.projects.file.projects.clone();
        if !project::reorder_root(&mut placed, &HashSet::from([dragged]), target) || self.projects_held(cx) {
            return;
        }
        self.projects.file.projects = placed;
        self.projects_saved();
        cx.notify();
    }

    /// Return, while the projects' tree holds the keys, renames the project picked, as the Finder renames; any other key
    /// is the window's.
    pub(crate) fn project_key(&mut self, e: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke.modifiers;
        let plain = !(k.platform || k.control || k.alt || k.shift);
        if let Some(id) = self.projects.open.filter(|_| e.keystroke.key == "enter" && plain && !crate::ds::text_field::typing(window)) {
            cx.stop_propagation();
            self.rename_project(id, window, cx);
        }
    }

    /// A project's index in the file, for its row's drop.
    pub(crate) fn project_at_row(&self, i: usize) -> Option<usize> {
        let (id, photo) = self.projects.nodes.get(i)?;
        photo.is_none().then(|| self.projects.file.projects.iter().position(|p| p.id == *id)).flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::newest_first;
    use oni_library::project::Project;
    use oni_settings::Date;

    #[test]
    fn the_projects_lay_newest_first_and_a_hand_placed_one_where_its_drop_put_it() {
        let at = |s: f64| Date::since_reference_date(s);
        let mut projects = vec![Project::new("Old", at(0.0), Vec::new()), Project::new("New", at(200.0), Vec::new())];
        let names = |p: &[Project]| newest_first(p).into_iter().map(|(k, p)| (k, p.name.clone())).collect::<Vec<_>>();
        assert_eq!(names(&projects), [(1, "New".to_string()), (0, "Old".to_string())], "each with its place in the file");
        projects[0].manual_order = Some(300.0);
        assert_eq!(names(&projects)[0].1, "Old", "placed above the newest by a drag");
        // Twin: a place under the newest leaves the newest first.
        projects[0].manual_order = Some(100.0);
        assert_eq!(names(&projects)[0].1, "New");
    }
}
