//! A click in the library column's trees, as `TreeEngine.click` reads it: the chevron's zone folds,
//! the row rings its node and, beside a photo, opens the photo itself or the first one it holds.

use super::organising::Column;
use super::*;
use oni_library::archive_tree::NodeId;
use oni_library::project_tree::NodeId as ProjectNode;

impl Ctl {
    fn beside_photo(&self) -> bool {
        self.window().is_some_and(|w| !w.global::<App>().get_gallery())
    }

    /// `toggleExpand`: the chevron's zone folds or unfolds the row and nothing else.
    pub(super) fn row_folded(self: &Rc<Self>, i: usize) {
        self.exit_tree_editing();
        {
            let mut s = self.state.borrow_mut();
            let Some(archive) = s.archive.as_mut() else { return };
            let Some(id) = archive.row(i).map(|r| r.id.clone()) else { return };
            archive.toggle(&id);
        }
        self.publish_tree();
    }

    /// A photo row opens its photo, a
    /// group's row beside a photo its first one; the column stays where the hand is. With ⌘ or ⇧
    /// the row joins the tree's pick, whose photos become the selection (`pickInColumn`).
    pub(super) fn row_clicked(self: &Rc<Self>, i: usize, command: bool, shift: bool) {
        self.exit_tree_editing();
        let row = self.state.borrow().org.tree_ids.get(i).cloned();
        if self.row_in_roll(match &row {
            Some(NodeId::Photo(path)) => Some(path.as_str()),
            _ => None,
        }) {
            return;
        }
        let beside = self.beside_photo();
        let picked = {
            let mut guard = self.state.borrow_mut();
            let s = &mut *guard;
            // A double click's second does a picking click's work again, as Swift's tracker lets it.
            if s.second_click(Column::Archive, i) && !command && !shift {
                return;
            }
            let Some(id) = s.org.tree_ids.get(i).cloned() else { return };
            // Beside a photo, frames shown together are the pick a ⌘ or ⇧ click starts from, whoever
            // chose them (⌘A, the gallery, the contact-sheet key); else the frame on screen joins it.
            let members = s.filter_shows().unwrap_or_else(|| s.survey().images.clone());
            if beside && s.picks.selection.len() > 1 && crate::tree_pick::picked_photos(&s.org.tree_pick.selection, &members) != s.picks.selection {
                s.org.tree_pick.selection = s.picks.selection.iter().cloned().map(NodeId::Photo).collect();
            }
            if beside && s.org.tree_pick.selection.is_empty()
                && let Some(open) = s.open_path().map(str::to_string)
            {
                s.org.tree_pick.anchor = Some(NodeId::Photo(open));
            }
            if !s.org.tree_pick.click(&id, &s.org.tree_ids, command, shift) {
                false
            } else {
                s.picks.selection = crate::tree_pick::picked_photos(&s.org.tree_pick.selection, &members);
                true
            }
        };
        if picked {
            if self.beside_photo() {
                self.follow_selection();
            }
            self.publish_tiles();
            self.publish_organising();
            return self.publish_bar();
        }
        if self.state.borrow().org.trash_open {
            self.leave_trash();
            self.lay_grid();
        }
        let (path, photo) = {
            let s = self.state.borrow();
            let Some(archive) = s.archive.as_ref() else { return };
            let Some(row) = archive.row(i) else { return };
            match row.id.clone() {
                NodeId::Photo(path) => (Some(path), true),
                id => (archive.first_shown(&id), false),
            }
        };
        let Some(path) = path.filter(|_| photo || self.beside_photo()) else { return self.publish_tree() };
        self.open_from_row(&path);
    }

    /// The photo a row opens.
    fn open_from_row(self: &Rc<Self>, path: &str) {
        let reopened = self.state.borrow().open_path() == Some(path);
        {
            let mut s = self.state.borrow_mut();
            s.designate(path);
            s.anchored_here(path);
        }
        if !reopened {
            self.open_photo(path);
        }
        // The frame leading a group, clicked alone, shows alone again.
        self.follow_selection();
        self.publish_tiles();
        self.publish_organising();
    }

    /// `takeOff` on a photo row's double click; a folder's is its first click again, and never
    /// types over its name, which its menu renames.
    pub(super) fn row_double_clicked(self: &Rc<Self>, i: usize) {
        if self.state.borrow().prepare.shown {
            return;
        }
        let id = self.state.borrow().archive.as_ref().and_then(|a| a.row(i).map(|r| r.id.clone()));
        if let Some(NodeId::Photo(path)) = id {
            self.open_in_editor(&path);
        }
    }

    /// A click on no row
    /// drops the tree's pick, the selection and the ring; the photo open stays open.
    pub(super) fn tree_empty_clicked(self: &Rc<Self>) {
        self.exit_tree_editing();
        {
            let mut s = self.state.borrow_mut();
            s.org.tree_pick.clear();
            s.picks.selection.clear();
            s.picks.anchor = None;
        }
        self.publish_tiles();
        self.publish_organising();
        self.publish_bar();
    }

    pub(super) fn project_row_folded(self: &Rc<Self>, i: usize) {
        self.exit_tree_editing();
        {
            let mut s = self.state.borrow_mut();
            let Some(id) = s.org.project_nodes.get(i).cloned().filter(|id| matches!(id, ProjectNode::Project(_))) else { return };
            if !s.org.project_expanded.remove(&id) {
                s.org.project_expanded.insert(id);
            }
        }
        self.publish_projects();
    }

    /// `selectProject`, then `openFromTree(project:)` beside a photo: a project row rings it and
    /// clears the photos, a roll's or a photo's row selects its photos; beside a photo each opens its
    /// first. With ⌘ or ⇧ the row joins the tree's pick, whose photos become the selection.
    pub(super) fn project_row_clicked(self: &Rc<Self>, i: usize, command: bool, shift: bool) {
        // A press that became a drag lets go on its row: the drop, never a click.
        if self.project_dragging() {
            return;
        }
        self.exit_tree_editing();
        let row = self.state.borrow().org.project_nodes.get(i).cloned();
        if self.row_in_roll(match &row {
            Some(ProjectNode::Photo { path, .. }) => Some(path.as_str()),
            _ => None,
        }) {
            return;
        }
        let picked = {
            let mut guard = self.state.borrow_mut();
            let s = &mut *guard;
            if s.second_click(Column::Projects, i) && !command && !shift {
                return;
            }
            let Some(id) = s.org.project_nodes.get(i).cloned() else { return };
            if !s.org.project_pick.click(&id, &s.org.project_nodes, command, shift) {
                false
            } else {
                s.picks.selection = s.row_photos(&s.org.project_pick.selection).into_iter().collect();
                true
            }
        };
        if picked {
            if self.beside_photo() {
                self.follow_selection();
            }
            self.publish_tiles();
            self.publish_organising();
            return self.publish_bar();
        }
        let beside = self.beside_photo();
        let open = {
            let mut guard = self.state.borrow_mut();
            let s = &mut *guard;
            let Some(id) = s.org.project_nodes.get(i).cloned() else { return };
            s.org.project_ring = Some(id.clone());
            let path = match &id {
                ProjectNode::Project(project) => {
                    s.picks.selection.clear();
                    s.picks.cursor = None;
                    let groups = s.project_groups();
                    let first = groups.iter().find(|g| g.id == *project).and_then(|g| g.entries.first()).map(|e| e.path.clone());
                    // `revealInTree`: the photo opened rings under its project, which opens.
                    first.filter(|_| beside).inspect(|path| {
                        s.org.project_expanded.insert(id.clone());
                        s.org.project_ring = Some(ProjectNode::Photo { path: path.clone(), project: *project });
                    })
                }
                ProjectNode::Photo { .. } => {
                    let photos = s.row_photos([&id]);
                    let first = photos.first().cloned();
                    s.picks.selection = photos.into_iter().collect();
                    (s.picks.cursor, s.picks.anchor) = (first.clone(), first.clone());
                    first.filter(|_| beside)
                }
            };
            if let Some(path) = &path {
                s.designate(path);
                s.project_anchored(path);
            }
            path.filter(|p| s.open_path() != Some(p.as_str()))
        };
        if let Some(path) = open {
            self.open_photo(&path);
        }
        if beside {
            self.follow_selection();
        }
        self.publish_tiles();
        self.publish_organising();
        self.publish_bar();
    }

    /// `takeOff` on a photo row's double click, as in the grid; a project's or a roll's is its first
    /// click again, as a folder's: Return or Rename… types over a project's name.
    pub(super) fn project_row_double_clicked(self: &Rc<Self>, i: usize) {
        if self.project_dragging() || self.state.borrow().prepare.shown {
            return;
        }
        let id = self.state.borrow().org.project_nodes.get(i).cloned();
        if let Some(ProjectNode::Photo { path, .. }) = id {
            self.open_in_editor(&path);
        }
    }
}
