//! The library column's projects, as the app's Projects tab lists them: each by name with the photos it shows, a click
//! showing it in the gallery, a double click its name open to type, `+` a New Project of the photos picked.

use crate::ds;
use crate::geom::probe;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, ClickEvent, Context, SharedString, Window, div, prelude::*};
use crate::theme::px;
use oni_i18n::tr;

impl Studio {
    /// The projects' layout and filter, a row a project or the empty list's note, then the New Project key at the foot.
    pub fn projects_section(&self, cx: &Context<Self>) -> AnyElement {
        let projects = &self.projects.file.projects;
        let rows = projects.iter().enumerate().map(|(i, p)| {
            if let Some((_, field)) = self.projects.renaming.as_ref().filter(|(id, _)| *id == p.id) {
                return div().px(px(theme::SPACE_XS)).child(field.clone()).into_any_element();
            }
            let id = p.id;
            let count = self.project_count(i);
            let picked = self.projects.open == Some(id);
            let name = div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(p.name.clone());
            div()
                .id(SharedString::from(format!("project-{i}")))
                .relative()
                .h(px(26.0))
                .px(px(theme::SPACE_SM))
                .flex()
                .items_center()
                .gap(px(theme::SPACE_XS))
                .rounded(theme::radius_badge())
                .when(picked, |d| d.bg(c(theme::KEYCAP)))
                .text_size(px(theme::LABEL_SIZE))
                .text_color(c(theme::TEXT))
                .cursor_pointer()
                .child(name)
                .child(div().text_color(c(theme::TEXT_TERTIARY)).child(count.to_string()))
                .child(probe(format!("project-{i}")))
                .drag_over::<crate::tile_drag::Dragged>(|s, _, _, _| s.bg(c(theme::SELECTION)))
                .on_drop(cx.listener(move |this, d: &crate::tile_drag::Dragged, window, cx| this.dropped_on_project(i, d, window, cx)))
                .on_click(cx.listener(move |this, e: &ClickEvent, window, cx| {
                    if e.click_count() > 1 { this.rename_project(id, window, cx) } else { this.open_project(id, cx) }
                }))
                .into_any_element()
        });
        let empty = projects.is_empty().then(|| {
            let note = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(tr("Select photos in the Archive, then choose New Project."));
            let title = div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(tr("No Projects"));
            div().px(px(theme::SPACE_SM)).py(px(theme::SPACE_SM)).flex().flex_col().gap(px(2.0)).child(title).child(note)
        });
        let list = div().id("project-rows").flex_1().min_h_0().px(px(theme::SPACE_MD)).overflow_y_scroll().children(empty).children(rows);
        let new = ds::mini("project-new", None, Some(tr("New Project").into()), true).on_click(cx.listener(|this, _e, window, cx| this.new_project_named(window, cx)));
        let foot = div().px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).flex().child(new);
        div().flex_1().min_h_0().flex().flex_col().child(self.list_head(cx)).child(list).child(foot).into_any_element()
    }

    /// How many photos a project shows.
    fn project_count(&self, at: usize) -> usize {
        self.projects.file.projects.get(at).map_or(0, |p| self.project_paths(p.id).len())
    }

    /// The column's `+` and File > New Project: the project made, its name open to type.
    pub fn new_project_named(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.new_project(cx) {
            self.rename_project(id, window, cx);
        }
    }

    /// A scripted gesture on the projects: `new`, `open <i>`, `add <i>`, `remove`, `rename <name>` or `delete`.
    pub fn project_step(&mut self, verb: &str, arg: &str, cx: &mut Context<Self>) {
        let at = |s: &Studio| arg.parse::<usize>().ok().and_then(|i| s.projects.file.projects.get(i)).map(|p| p.id);
        match verb {
            "new" => drop(self.new_project(cx)),
            "open" => at(self).into_iter().for_each(|id| self.open_project(id, cx)),
            "add" => at(self).into_iter().for_each(|id| self.join(id, self.picked_set(), cx)),
            "remove" => self.remove_from_project(cx),
            "rename" => self.projects.open.into_iter().for_each(|id| self.renamed(id, arg.to_string(), cx)),
            "delete" => self.projects.open.into_iter().for_each(|id| self.delete_project(id, cx)),
            _ => {}
        }
        cx.notify();
    }
}
