//! Photos dragged within a project: onto a photo of its tree or a tile of the project shown, before it or past it as
//! the half pointed at says, in the project's own order; a line marks only a drop that moves one, one step of the Undo key.

use crate::ds::geom::probe;
use crate::ds::theme::{self, c, px};
use crate::gallery::tile_drag::Dragged;
use crate::studio::Studio;
use gpui::{AppContext, Context, Div, SharedString, Stateful, StyleRefinement, div, prelude::*};
use oni_i18n::tr;
use oni_library::project;
use oni_settings::Id;
use std::collections::HashSet;

/// A photo's row of the projects' tree dragged: it carries the photos picked when it is one of them, else itself.
pub struct MemberDragged(pub String);

/// The drop line along a half's outer edge: before a photo its leading edge, past it its trailing one.
fn lined(mut s: StyleRefinement, across: bool, past: bool) -> StyleRefinement {
    let width = Some(px(theme::DROP_LINE).into());
    let edges = &mut s.border_widths;
    match (across, past) {
        (true, false) => edges.left = width,
        (true, true) => edges.right = width,
        (false, false) => edges.top = width,
        (false, true) => edges.bottom = width,
    }
    s.border_color = Some(c(theme::ACCENT));
    s
}

impl Studio {
    /// Row `i` of the projects' tree: a project's takes photos and projects; a photo's is dragged, and takes photos
    /// beside it, side by side when the tiles stand two a row.
    pub(crate) fn project_row_drops(&self, i: usize, cell: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        if let Some(k) = self.project_at_row(i) {
            return self.project_drops(k, cell, cx);
        }
        let Some((_, Some(path))) = self.projects.nodes.get(i) else { return cell };
        // The badge counts the rows the drag carries as it starts, the picks as the press left them.
        let (studio, carried) = (cx.weak_entity(), path.clone());
        let cell = cell.on_drag(MemberDragged(path.clone()), move |_d, at, _w, cx| {
            let n = studio.upgrade().map_or(1, |s| s.read(cx).row_carries(&carried).len());
            cx.new(|_| super::tree::Chip::carrying(n, at))
        });
        self.beside_drops(cell, &format!("project-tree-{i}"), path, self.projects.tree.layout.columns() > 1, cx)
    }

    /// `cell` of the photo at `target` split in two halves, left and right when `across`, else top and bottom: a drop
    /// on the first lands the photos carried before it, on the second past it.
    pub(crate) fn beside_drops(&self, cell: Stateful<Div>, key: &str, target: &str, across: bool, cx: &Context<Self>) -> Stateful<Div> {
        cell.child(self.half(key, target, across, false, cx)).child(self.half(key, target, across, true, cx))
    }

    fn half(&self, key: &str, target: &str, across: bool, past: bool, cx: &Context<Self>) -> Stateful<Div> {
        let name = format!("{key}-{}", if past { "past" } else { "before" });
        let half = div().id(SharedString::from(name.clone())).absolute().child(probe(name));
        let half = match (across, past) {
            (true, false) => half.left_0().top_0().h_full().w_1_2(),
            (true, true) => half.right_0().top_0().h_full().w_1_2(),
            (false, false) => half.left_0().top_0().w_full().h_1_2(),
            (false, true) => half.left_0().bottom_0().w_full().h_1_2(),
        };
        let (weak, aimed) = (cx.weak_entity(), target.to_string());
        let (tile, row) = ((weak.clone(), aimed.clone()), (weak, aimed));
        let half = half.drag_over::<Dragged>(move |s, d, _w, cx| {
            let lands = tile.0.upgrade().is_some_and(|st| st.read(cx).lands(&st.read(cx).tile_carries(d.0), &tile.1, past));
            if lands { lined(s, across, past) } else { s }
        });
        let half = half.drag_over::<MemberDragged>(move |s, d, _w, cx| {
            let lands = row.0.upgrade().is_some_and(|st| st.read(cx).lands(&st.read(cx).row_carries(&d.0), &row.1, past));
            if lands { lined(s, across, past) } else { s }
        });
        let (on_tile, on_row) = (target.to_string(), target.to_string());
        let half = half.on_drop(cx.listener(move |this, d: &Dragged, _w, cx| this.landed_beside(this.tile_carries(d.0), &on_tile, past, cx)));
        half.on_drop(cx.listener(move |this, d: &MemberDragged, _w, cx| this.landed_beside(this.row_carries(&d.0), &on_row, past, cx)))
    }

    /// The photos a drag from tile `i` carries: the selection holding it, else itself.
    fn tile_carries(&self, i: usize) -> HashSet<String> {
        let selected = if self.selected.contains(&i) { self.selected.iter().copied().collect() } else { vec![i] };
        selected.into_iter().filter_map(|j| self.paths.get(j).cloned()).collect()
    }

    /// The photos a drag from the tree's row of `path` carries: the photos picked holding it, else itself.
    fn row_carries(&self, path: &str) -> HashSet<String> {
        let picked: HashSet<String> = self.reach().into_iter().collect();
        if picked.contains(path) { picked } else { HashSet::from([path.to_string()]) }
    }

    /// Whether `carried` laid beside `target` would move a photo, weighed on a copy, so no line promises a drop in vain.
    fn lands(&self, carried: &HashSet<String>, target: &str, past: bool) -> bool {
        project::reorder_drop(&mut self.projects.file.projects.clone(), &self.rows_reach(), carried, target, past)
    }

    /// `carried` laid beside `target` in its project, those of another leaving it: one step of the Undo key, the
    /// members of each project it changed written to the projects' file.
    fn landed_beside(&mut self, carried: HashSet<String>, target: &str, past: bool, cx: &mut Context<Self>) {
        self.gallery.kept_press = None;
        self.regroup(tr("Move"), |projects, reach| project::reorder_drop(projects, reach, &carried, target, past), cx);
    }

    /// Photos of the tree dragged onto project `id`'s row join it, as Add to Project lays them.
    pub(crate) fn members_joined(&mut self, path: &str, id: Id, cx: &mut Context<Self>) {
        let carried = self.row_carries(path);
        self.join(id, carried, cx);
    }
}
