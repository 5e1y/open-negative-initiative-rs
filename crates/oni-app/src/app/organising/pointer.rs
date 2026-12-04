//! The gallery's pointer: a click, a drag that reorders a project, and the ground.

use super::*;

impl Ctl {
    pub(in crate::app) fn pointer_down(self: &Rc<Self>, x: f32, y: f32) {
        let mut s = self.state.borrow_mut();
        s.org.press = Some((x, y));
        s.org.reorder = None;
    }

    /// Only a project rearranges its photos by drag; the archive and the ONI Trash move nothing.
    pub(in crate::app) fn pointer_moved(self: &Rc<Self>, x: f32, y: f32) {
        {
            let mut s = self.state.borrow_mut();
            let Some((px, py)) = s.org.press else { return };
            if !s.org.projects_surface {
                return;
            }
            if s.org.reorder.is_none() {
                if (x - px).hypot(y - py) < DRAG_DISTANCE {
                    return;
                }
                let Some(start) = s.layout.cell_at(px, py) else { return };
                let Some(lead) = s.order.get(start).cloned() else { return };
                let sources = if s.picks.selection.contains(&lead) { s.picks.selection.clone() } else { HashSet::from([lead.clone()]) };
                let width = s.layout.frame(start).map_or(0.0, |f| f.width);
                let size = (width, s.layout.tile.1);
                s.org.reorder = Some(Reorder { sources, lead, size, boundary: None, pointed: None, at: (x, y) });
            }
            // The line shows only where the drop would change the project, weighed once a cell and side.
            let pointed = s.layout.boundary(x, y);
            let Some(r) = s.org.reorder.as_ref() else { return };
            let boundary = if r.pointed == pointed { r.boundary } else { pointed.filter(|(cell, past)| s.reorders(&r.sources, *cell, *past)) };
            if let Some(r) = s.org.reorder.as_mut() {
                (r.at, r.boundary, r.pointed) = ((x, y), boundary, pointed);
            }
        }
        self.publish_reorder();
    }

    pub(in crate::app) fn pointer_up(self: &Rc<Self>, x: f32, y: f32, command: bool, shift: bool) {
        let (press, reorder) = {
            let mut s = self.state.borrow_mut();
            (s.org.press.take(), s.org.reorder.take())
        };
        if let Some(r) = reorder {
            self.publish_reorder();
            return self.commit_reorder(r);
        }
        let Some((px, py)) = press else { return };
        if (x - px).hypot(y - py) >= DRAG_DISTANCE {
            return;
        }
        // `RollHeaderContent` lies over the document: a release on it reaches no cell.
        let heading = self.state.borrow().heading_at(y);
        if let Some(i) = heading {
            return self.heading_clicked(i);
        }
        self.exit_heading();
        // A cell under the point, else the ground: a gutter, a margin, the room past the last cell.
        let index = self.state.borrow().layout.cell_at(x, y);
        match index {
            Some(i) => self.click(i, command, shift),
            None => self.click_empty(),
        }
    }

    pub(super) fn publish_reorder(&self) {
        let Some(w) = self.window() else { return };
        let lib = w.global::<Library>();
        let s = self.state.borrow();
        let Some(r) = &s.org.reorder else {
            lib.set_ghost_shown(false);
            lib.set_drop_shown(false);
            return;
        };
        let picture = s.fingerprints.get(&r.lead).and_then(|f| s.thumbs.get(f)).unwrap_or_default();
        lib.set_ghost(picture);
        lib.set_ghost_x(r.at.0);
        lib.set_ghost_y(r.at.1);
        lib.set_ghost_width(r.size.0);
        lib.set_ghost_height(r.size.1);
        lib.set_ghost_shown(true);
        match r.boundary.and_then(|b| s.layout.boundary_line(b, DROP_LINE)) {
            Some(line) => {
                lib.set_drop_x(line.x);
                lib.set_drop_y(line.y);
                lib.set_drop_width(line.width);
                lib.set_drop_height(line.height);
                lib.set_drop_shown(true);
            }
            None => lib.set_drop_shown(false),
        }
    }

    /// `commitReorder`: beside the cell the line stood at, in its project; one step of the Undo key.
    pub(super) fn commit_reorder(self: &Rc<Self>, r: Reorder) {
        let Some((cell, past)) = r.boundary else { return };
        let Some(target) = self.state.borrow().order.get(cell).cloned() else { return };
        self.regroup(tr("Move"), |projects, reach| project::reorder_drop(projects, reach, &r.sources, &target, past));
    }

    /// `click(_:)` on a cell: the picks, then the second plain click within the system's interval opens.
    pub(in crate::app) fn click(self: &Rc<Self>, index: usize, command: bool, shift: bool) {
        let _flow = oni_settings::waits::flow("gallery click");
        let (outcome, trash) = {
            let mut s = self.state.borrow_mut();
            let keys = s.band_keys();
            let order = s.order.clone();
            let columns = s.layout.columns;
            let shown = Shown { order: &order, groups: &keys, columns };
            let interval = system::double_click().as_secs_f64();
            let trash = s.trash_shown();
            if !trash {
                s.org.project_ring = None;
                s.chosen_in_gallery();
            }
            (s.shown_picks_mut().click(index, &shown, command, shift, uptime(), interval), trash)
        };
        match outcome {
            // The ONI Trash laid as a folder is; a tile opens nothing.
            Outcome::Open(path) if !trash => {
                self.open_in_editor(&path);
            }
            _ if !trash => self.prefetch_selected(),
            _ => {}
        }
        self.publish_tiles();
        self.publish_organising();
        self.publish_bar();
    }

    /// `onClickEmpty`: the ground clears the selection and the ring, the ONI Trash's its selection; in the
    /// archive the column turns to the person's collection.
    pub(super) fn click_empty(self: &Rc<Self>) {
        {
            let mut s = self.state.borrow_mut();
            if !s.trash_shown() {
                s.picks.anchor = None;
                s.org.gear_shown = !s.org.projects_surface;
            }
            s.shown_picks_mut().clear();
            s.org.project_ring = None;
        }
        self.publish_tiles();
        self.publish_organising();
        self.publish_bar();
    }
}
