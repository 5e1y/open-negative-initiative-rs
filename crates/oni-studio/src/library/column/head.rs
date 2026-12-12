//! A tree's head: its layout's pill, whose menu also centres the selection and folds the projects, beside the gallery's
//! filter; and the line over the archive's tree beside a photo, dragged to share the column between folders and photos.

use super::rows::Which;
use crate::app::popup::{Act, Entry, Popup, Spot};
use crate::ds;
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window, canvas, div, prelude::*};
use oni_engine::preferences::Preferences;
use oni_engine::sidebar::{EDITOR_KEY, GALLERY_KEY, Layout};
use oni_i18n::{marked, tr};
use oni_settings::Id;
use std::path::Path;

/// The folders' height over the photos beside a photo, in the preferences.
const HEIGHT_KEY: &str = "navigatorEditorHeight";

/// A line of the column's menus.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Choice {
    Layout(Layout),
    ShowSelected(Which),
    FoldProjects(bool),
    RenameProject(Id),
    DeleteProject(Id),
    RestoreFolder(String),
    RestoreAll,
    OpenTrash,
}

/// A layout's name in its menu and on its pill.
fn named(layout: Layout) -> &'static str {
    match layout {
        Layout::List => marked("Names only"),
        Layout::Pairs => marked("Two per row"),
        Layout::Singles => marked("One per row"),
    }
}

/// The layouts in the gallery and beside a photo, and the folders' height beside a photo, as the preferences keep them.
pub(crate) fn stored(support: &Path) -> ([Layout; 2], f32) {
    let preferences = Preferences::load(support);
    let layout = |key: &str, rest: Layout| preferences.string(key).and_then(Layout::of_key).unwrap_or(rest);
    let height = preferences.value(HEIGHT_KEY).and_then(serde_json::Value::as_f64).map_or(theme::NAVIGATOR_REST, |h| h as f32);
    ([layout(GALLERY_KEY, Layout::List), layout(EDITOR_KEY, Layout::Pairs)], height.clamp(0.0, theme::NAVIGATOR_MAX).round())
}

impl Studio {
    /// The layout the trees take now: the gallery's, or the one beside a photo.
    pub(crate) fn tree_layout(&self) -> Layout {
        self.gallery.sides.nav.as_ref().map_or(Layout::List, |n| n.layouts[usize::from(self.editing)])
    }

    /// A tree's head: its layout's pill dropping its menu, then the filter, compact.
    pub(crate) fn list_head(&self, which: Which, cx: &Context<Self>) -> Div {
        let (pill, filter) = match which {
            Which::Archive => ("archive-layout", "strip-filter"),
            Which::Projects => ("project-layout", "project-filter"),
        };
        let layout = ds::menu::picker(pill, ds::menu::Face::Pill, tr(named(self.tree_layout())), true, self.popup_under(pill), true).flex_1();
        let layout = layout.on_click(cx.listener(move |this, _e, _w, cx| this.layout_menu(which, cx)));
        // Beside the projects the medals alone, as the bodies and lenses offered are the open folder's.
        let words = match which {
            Which::Projects => crate::gallery::filter::rating_face(&self.gallery.filter).to_string(),
            Which::Archive if self.gallery.filter.cuts() => crate::gallery::filter::face(&self.gallery.filter),
            Which::Archive => tr("All").to_string(),
        };
        let kept = ds::menu::picker(filter, ds::menu::Face::Pill, words, true, self.popup_under(filter), true);
        let kept = kept.on_click(cx.listener(move |this, _e, _w, cx| match which {
            Which::Projects => this.rating_menu(Spot::Under(filter.into()), cx),
            Which::Archive => this.filter_menu(Spot::Under(filter.into()), cx),
        }));
        div().flex_none().px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).flex().gap(px(theme::SPACE_SM)).child(layout).child(kept)
    }

    /// The layouts, the one taken checked, then Show the Selected Photo; on the projects, folding them all or none.
    pub(crate) fn layout_menu(&mut self, which: Which, cx: &mut Context<Self>) {
        let now = self.tree_layout();
        let mut entries: Vec<Entry> = Layout::ALL.iter().map(|&l| Entry::new(tr(named(l)), Act::Library(Choice::Layout(l))).checked(l == now)).collect();
        entries.push(Entry::new(tr("Show the Selected Photo"), Act::Library(Choice::ShowSelected(which))).ruled(true));
        if which == Which::Projects {
            let any = !self.projects.expanded.is_empty();
            entries.push(Entry::new(if any { tr("Fold every folder") } else { tr("Open every folder") }, Act::Library(Choice::FoldProjects(any))));
        }
        let pill = if which == Which::Archive { "archive-layout" } else { "project-layout" };
        self.popup = Some(Popup::new(Spot::Under(pill.into()), entries, cx));
        cx.notify();
    }

    /// A line of the column's menus chosen.
    pub(crate) fn library_chosen(&mut self, choice: Choice, window: &mut Window, cx: &mut Context<Self>) {
        match choice {
            Choice::Layout(layout) => self.lay_out(layout, cx),
            Choice::ShowSelected(Which::Archive) => self.centre_archive(cx),
            Choice::ShowSelected(Which::Projects) => self.centre_projects(cx),
            Choice::FoldProjects(fold) => self.fold_projects(fold, cx),
            Choice::RenameProject(id) => self.rename_project(id, window, cx),
            Choice::DeleteProject(id) => {
                self.projects.open = Some(id);
                self.ask_delete_project(cx);
            }
            Choice::RestoreFolder(folder) => self.restore_trash_folder(&folder, cx),
            Choice::RestoreAll => self.ask_restore_all(cx),
            Choice::OpenTrash => self.open_trash(cx),
        }
    }

    /// A layout picked for the mode the column is in, kept in the preferences, the selection centred on it.
    fn lay_out(&mut self, layout: Layout, cx: &mut Context<Self>) {
        let mode = usize::from(self.editing);
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        nav.layouts[mode] = layout;
        let _ = Preferences::load(&self.support).set([GALLERY_KEY, EDITOR_KEY][mode], layout.key().into());
        if self.editing { self.centre_archive(cx) } else { self.centre_projects(cx) }
    }

    /// A scripted step on the column: `archive` or `projects` its layouts' menu, `trash` the trash's row's, `trash <k>`
    /// the menu of its k-th folder, `trash-row [k]` its own row or its k-th folder's pressed, `pick <i> cmd|shift` archive
    /// row i pressed with that key held, `project-row <i> cmd|shift` the projects' row i alike, `project-menu <i>` its menu.
    pub fn library_menu_step(&mut self, arg: &str, at: Point<Pixels>, cx: &mut Context<Self>) {
        match arg.split_once(' ').unwrap_or((arg, "")) {
            ("pick", rest) => {
                let (i, held) = rest.split_once(' ').unwrap_or((rest, ""));
                i.parse().into_iter().for_each(|i| self.archive_clicked(i, held == "cmd", held == "shift", cx));
            }
            ("project-row", rest) => {
                let (i, held) = rest.split_once(' ').unwrap_or((rest, ""));
                i.parse().into_iter().for_each(|i| self.project_row_pressed(i, held == "cmd", held == "shift", 1, cx));
            }
            ("project-menu", i) => i.parse().into_iter().for_each(|i| self.project_row_menu_at(i, at, cx)),
            ("archive", _) => self.layout_menu(Which::Archive, cx),
            ("projects", _) => self.layout_menu(Which::Projects, cx),
            ("trash", "") => self.trash_menu(None, at, cx),
            ("trash", k) => {
                let folder = k.parse::<usize>().ok().and_then(|k| self.trash_groups().into_iter().nth(k)).map(|g| g.folder);
                folder.into_iter().for_each(|f| self.trash_menu(Some(f), at, cx));
            }
            ("trash-row", k) => match k.parse::<usize>().ok().and_then(|k| self.trash_groups().into_iter().nth(k)) {
                Some(g) => self.trash_pressed(g.folder, cx),
                None => self.trash_pressed(String::new(), cx),
            },
            _ => {}
        }
    }

    /// The column as the checks read it: both trees, the folders' height and layouts, the ONI Trash's rows, the folder
    /// the keys stand on and whether a key rang it.
    pub fn column_state(&self) -> serde_json::Value {
        let nav = self.gallery.sides.nav.as_ref();
        serde_json::json!({
            "archive": nav.map(|n| n.archive.state()),
            "projects": self.projects.tree.state(),
            "height": nav.map(|n| n.height),
            "layouts": nav.map(|n| [n.layouts[0].key(), n.layouts[1].key()]),
            "trash": self.trash_state(),
            "picked": nav.and_then(|n| n.model.selected.as_deref().map(oni_library::paths::name)),
            "ringed": nav.is_some_and(|n| n.ringed),
            "project_renaming": self.projects.renaming.is_some(),
            "project_tab": self.projects.tab && self.projects.showing.is_some(),
            "project_rows": self.projects.tree.rows.iter().map(|r| serde_json::json!([r.title, r.caption, r.selected])).collect::<Vec<_>>(),
            "described": self.described_project().and_then(|id| self.projects.file.projects.iter().find(|p| p.id == id)).map(|p| p.name.clone()),
            "popup_subs": self.popup.as_ref().map(|p| p.entries.iter().filter(|e| !e.sub.is_empty()).map(|e| {
                serde_json::json!([e.line.words.to_string(), e.sub.iter().map(|s| s.line.words.to_string()).collect::<Vec<_>>()])
            }).collect::<Vec<_>>()),
        })
    }

    /// The line between the folders and the photos' tree: dragged, the folders' height follows the pointer, kept once
    /// let go.
    pub(crate) fn rows_divider(&self, cx: &Context<Self>) -> AnyElement {
        let line = div().w_full().h(px(theme::RULE)).bg(c(theme::SEPARATOR));
        let bar = div().id("rows-divider").flex_none().w_full().py(px(theme::SPACE_XS)).cursor_ns_resize().child(line).child(crate::ds::geom::probe("rows-divider"));
        let bar = bar.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| {
            if let Some(nav) = this.gallery.sides.nav.as_mut() {
                nav.dividing = Some((f32::from(e.position.y), nav.height));
            }
            cx.notify();
        }));
        let dividing = self.gallery.sides.nav.as_ref().is_some_and(|n| n.dividing.is_some());
        let entity = cx.entity();
        // While a hand drags, the window's moves and its release reach the line wherever the pointer goes.
        let follow = dividing.then(|| {
            canvas(|_, _, _| (), move |_, (), window, _| {
                let e = entity.clone();
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _w, cx| {
                    if phase == DispatchPhase::Bubble {
                        e.update(cx, |this, cx| this.divided(ev.pressed_button.map(|_| f32::from(ev.position.y)), cx));
                    }
                });
                let e = entity.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _w, cx| {
                    if phase == DispatchPhase::Bubble {
                        e.update(cx, |this, cx| this.divided(None, cx));
                    }
                });
            })
            .size_0()
        });
        bar.children(follow).into_any_element()
    }

    /// The line dragged to `y`, the folders taking between none and their most; let go, their height kept.
    pub(crate) fn divided(&mut self, y: Option<f32>, cx: &mut Context<Self>) {
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        let Some((from, height)) = nav.dividing else { return };
        match y {
            Some(y) => nav.height = (height + y - from).round().clamp(0.0, theme::NAVIGATOR_MAX),
            None => {
                nav.dividing = None;
                let _ = Preferences::load(&self.support).set(HEIGHT_KEY, f64::from(nav.height).into());
            }
        }
        cx.notify();
    }
}
