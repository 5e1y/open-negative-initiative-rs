//! The gallery's library column, as the app's navigator walks it (`oni_library::navigator`): the library's folders under
//! their heading, each unfolded one listed off the interface thread, a click opening its folder in the gallery.

use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, FontWeight, MouseButton, MouseDownEvent, SharedString, Window, div, prelude::*, px};
use oni_i18n::tr;
use oni_library::navigator::{LIBRARY_ROW, Navigation, children, is_heading};
use oni_library::paths;
use oni_library::places::{Places, VERSION};
use std::path::Path;

/// The column's width, the app's tree's at rest.
const WIDTH: f32 = 240.0;
/// Each level of the tree steps its row this far right.
const STEP: f32 = 14.0;

/// The library's walk, its folders, and the rows laid from them.
pub struct Nav {
    model: Navigation,
    library: Places,
    /// Whether the library was read from its file, which it is then written back to; else it lives this run alone.
    kept: bool,
    /// The folder the gallery shows, which the walk reveals.
    shown: String,
    rows: Vec<(String, usize)>,
    /// The folder whose name is being typed, in its row.
    pub renaming: Option<(String, gpui::Entity<crate::field::Field>)>,
}

/// The gallery's two columns: the library on the left, the roll's Info on the right.
#[derive(Default)]
pub struct Sides {
    pub nav: Option<Nav>,
    pub info: Option<crate::info::Info>,
}

impl Studio {
    /// Both columns laid on the folder the gallery shows.
    pub fn lay_columns(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lay_info(window, cx);
        self.lay_nav(cx);
    }

    /// The walk made once, the folder shown joining the library as one opened in the app does, the rows laid and the
    /// folders they unfold read.
    fn lay_nav(&mut self, cx: &mut Context<Self>) {
        let (support, due) = (self.support.clone(), self.places_due);
        let nav = self.sides.nav.get_or_insert_with(|| {
            let read = Places::load(&support);
            let kept = read.is_some() && !due;
            let library = read.unwrap_or(Places { version: VERSION, places: Vec::new() });
            Nav { model: Navigation::default(), library, kept, shown: String::new(), rows: Vec::new(), renaming: None }
        });
        let folder = paths::parent(&self.paths[0]);
        if nav.shown != folder {
            if nav.library.admit(&folder) && nav.kept {
                let _ = nav.library.save(&support);
            }
            nav.model.reveal(&folder, &nav.library.by_name());
            nav.shown = folder;
        }
        nav.rows = nav.model.rows(&nav.library.by_name());
        for wanted in nav.model.take_wanted() {
            let (tx, rx) = futures::channel::oneshot::channel();
            // One thread a folder: a disk asleep holds its own listing, never another's.
            let reading = wanted.clone();
            let _ = std::thread::Builder::new().name("listing".into()).spawn(move || drop(tx.send(children(&reading))));
            cx.spawn(async move |this, cx| {
                let Ok(listed) = rx.await else { return };
                let _ = this.update(cx, |this, cx| {
                    if let Some(nav) = this.sides.nav.as_mut() {
                        let _ = match listed {
                            Some(found) => nav.model.listed(&wanted, found),
                            None => nav.model.refused(&wanted),
                        };
                    }
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// A row pressed: the heading folds the library, a folder opens in the gallery.
    fn nav_clicked(&mut self, row: &str, cx: &mut Context<Self>) {
        let Some(nav) = self.sides.nav.as_mut() else { return };
        if is_heading(row) {
            nav.model.toggle_section(row);
            return cx.notify();
        }
        if let Some(folder) = nav.model.click(row, 1) {
            self.open_folder(Path::new(&folder), cx);
        }
        cx.notify();
    }

    /// A row's chevron: its folders shown under it, or folded away.
    fn nav_folded(&mut self, row: &str, cx: &mut Context<Self>) {
        if let Some(nav) = self.sides.nav.as_mut() {
            nav.model.toggle(row);
        }
        cx.notify();
    }

    /// A row pressed or folded by its folder's name, for a scripted step.
    pub fn nav_step(&mut self, name: &str, fold: bool, cx: &mut Context<Self>) {
        let rows = self.sides.nav.as_ref().map(|n| n.rows.clone()).unwrap_or_default();
        let named = |p: &String| if is_heading(p) { name == "library" } else { paths::name(p) == name };
        if let Some((row, _)) = rows.iter().find(|(p, _)| named(p)) {
            if fold { self.nav_folded(row, cx) } else { self.nav_clicked(row, cx) }
        }
    }

    /// A folder made inside another: its parent unfolds and lists it again, the new row picked.
    pub fn nav_made(&mut self, folder: &str) {
        if let Some(nav) = self.sides.nav.as_mut() {
            nav.model.made(folder);
            nav.model.renaming = None;
        }
    }

    /// The column's folders by name, as a check reads them.
    pub fn library_rows(&self) -> Vec<String> {
        let rows = self.sides.nav.as_ref().map(|n| n.rows.clone()).unwrap_or_default();
        rows.into_iter().filter(|(p, _)| !is_heading(p)).map(|(p, _)| paths::name(&p)).collect()
    }

    /// Whether the library lists `path` itself, which Remove from Library takes off it.
    pub fn listed(&self, path: &str) -> bool {
        self.sides.nav.as_ref().is_some_and(|n| n.library.contains(path))
    }

    /// The row's folder the column names `name`, for a scripted step.
    pub fn folder_named(&self, name: &str) -> Option<String> {
        let rows = &self.sides.nav.as_ref()?.rows;
        rows.iter().map(|(p, _)| p).find(|p| !is_heading(p) && paths::name(p) == name).cloned()
    }

    /// A library's own folder taken off it, its files left as they are.
    pub fn unlist(&mut self, path: &str, cx: &mut Context<Self>) {
        let support = self.support.clone();
        let Some(nav) = self.sides.nav.as_mut() else { return };
        if nav.library.remove(path).is_none() {
            return;
        }
        let failed = if nav.kept { nav.library.save(&support).err() } else { None };
        self.notice = Some(match failed {
            Some(e) => oni_i18n::tr!("The library cannot be saved: {error}", error = e),
            None => oni_i18n::tr!("“{name}” is no longer in the library. No file was touched.", name = paths::name(path)),
        });
        cx.notify();
    }

    /// A folder renamed on the disk: the library, its rows and the folder shown follow it; the library written where it
    /// was read from a file.
    pub fn nav_followed(&mut self, old: &str, new: &str) -> Option<String> {
        let support = self.support.clone();
        let nav = self.sides.nav.as_mut()?;
        nav.model.follow(old, new);
        nav.library.follow(old, new);
        if paths::holds(old, &nav.shown) {
            nav.shown = paths::moved(&nav.shown, old, new);
        }
        let failed = nav.kept.then(|| nav.library.save(&support).err()).flatten();
        failed.map(|e| oni_i18n::tr!("The library cannot be saved: {error}", error = e))
    }

    /// The column: the library's heading, then its folders, each under the one it lies in.
    pub fn nav_column(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let nav = self.sides.nav.as_ref()?;
        let rows = nav.rows.iter().enumerate().map(|(i, (path, depth))| {
            if let Some((_, field)) = nav.renaming.as_ref().filter(|(p, _)| p == path) {
                return div().pl(px(theme::SPACE_SM + STEP * *depth as f32)).child(field.clone()).into_any_element();
            }
            let heading = is_heading(path);
            let open = if heading { !nav.model.folded.contains(LIBRARY_ROW) } else { nav.model.unfolded.contains(path) };
            let empty = nav.model.listings.get(path).is_some_and(Vec::is_empty);
            let picked = nav.model.selected.as_deref() == Some(path.as_str()) && !heading && self.on_a_roll();
            let name = if heading { tr("Library").to_string() } else { paths::name(path) };
            let (fold, click, asked) = (path.clone(), path.clone(), path.clone());
            let chevron = div()
                .id(SharedString::from(format!("nav-fold-{i}")))
                .w(px(STEP))
                .flex_none()
                .text_color(c(theme::TEXT_TERTIARY))
                .when(!empty, |d| d.child(if open { "▾" } else { "▸" }))
                .on_click(cx.listener(move |this, _e, _w, cx| {
                    cx.stop_propagation();
                    if is_heading(&fold) { this.nav_clicked(&fold, cx) } else { this.nav_folded(&fold, cx) }
                }));
            div()
                .id(SharedString::from(format!("nav-{i}")))
                .h(px(26.0))
                .pl(px(theme::SPACE_SM + STEP * *depth as f32))
                .pr(px(theme::SPACE_SM))
                .flex()
                .items_center()
                .gap(px(theme::SPACE_XS))
                .rounded(theme::radius_badge())
                .when(picked, |d| d.bg(c(theme::KEYCAP)))
                .text_size(px(if heading { theme::CAPTION_SIZE } else { theme::LABEL_SIZE }))
                .when(heading, |d| d.font_weight(FontWeight::SEMIBOLD))
                .text_color(c(if heading { theme::TEXT_SECONDARY } else { theme::TEXT }))
                .cursor_pointer()
                .child(chevron)
                .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(name))
                .on_click(cx.listener(move |this, _e, _w, cx| this.nav_clicked(&click, cx)))
                .when(!heading, |d| {
                    d.on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.folder_menu(asked.clone(), e.position, cx)))
                })
                .into_any_element()
        });
        let column = div().id("nav-column").w(px(WIDTH)).flex_none().h_full().overflow_y_scroll().flex().flex_col().p(px(theme::SPACE_SM));
        let column = column.bg(c(theme::PANEL)).border_r_1().border_color(c(theme::SEPARATOR)).children(rows);
        Some(column.child(self.projects_section(cx)).into_any_element())
    }
}
