//! A menu laid where the pointer pressed, as a right click or a control click asks it: a tile's actions on the
//! selection, a library folder's on its row. A press anywhere else or Escape closes it.

use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, Pixels, Point, SharedString, Window, anchored, deferred, div, point, prelude::*};
use crate::theme::px;
use oni_engine::platform::{self, Platform};
use oni_i18n::tr;
use std::path::{Path, PathBuf};

/// The tallest a menu stands, a longer list scrolling inside it.
const POPUP_HEIGHT: f32 = 420.0;

/// What a line does.
#[derive(Clone)]
enum Act {
    Edit,
    Reveal,
    Copy,
    Paste,
    Trash,
    Restore,
    Open(String),
    RevealFolder(String),
    Unlist(String),
    Rename(String),
    NewFolder(String),
    Preset(usize),
    NamePreset(Option<usize>),
    RemovePreset(usize),
    Line(usize, String),
}

pub struct Popup {
    at: Point<Pixels>,
    lines: Vec<(SharedString, Act)>,
}

impl Popup {
    pub fn labels(&self) -> Vec<String> {
        self.lines.iter().map(|(l, _)| l.to_string()).collect()
    }
}

impl Studio {
    /// A tile's menu, on the selection: a tile outside it is selected alone first, as the Finder does.
    pub fn tile_menu(&mut self, i: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        if !self.selected.contains(&i) {
            self.selected = [i].into();
            self.index = i;
        }
        let n = self.selected.len();
        let reveal = if n > 1 { platform::reveal_photos(Platform::THIS, n) } else { platform::reveal(Platform::THIS).to_string() };
        let mut lines = vec![(tr("Edit").into(), Act::Edit), (reveal.into(), Act::Reveal)];
        if n == 1 {
            lines.push((tr("Copy Settings…").into(), Act::Copy));
        }
        let paste = if n > 1 { oni_i18n::tr!("Paste Settings to {count} Photos", count = n) } else { tr("Paste Settings").to_string() };
        lines.push((paste.into(), Act::Paste));
        lines.push(match (self.trash_open, n > 1) {
            (true, true) => (oni_i18n::tr!("Restore {count} Photos", count = n).into(), Act::Restore),
            (true, false) => (tr("Restore").into(), Act::Restore),
            (false, true) => (oni_i18n::tr!("Move {count} Photos to ONI Trash", count = n).into(), Act::Trash),
            (false, false) => (tr("Move to ONI Trash").into(), Act::Trash),
        });
        self.popup = Some(Popup { at, lines });
        cx.notify();
    }

    /// A library folder's menu: open it, show it in the Finder, and take one the library lists off it.
    pub fn folder_menu(&mut self, path: String, at: Point<Pixels>, cx: &mut Context<Self>) {
        let reveal = platform::reveal(Platform::THIS);
        let mut lines = vec![(tr("Open").into(), Act::Open(path.clone())), (tr("Rename…").into(), Act::Rename(path.clone()))];
        lines.push((tr("New Folder Inside").into(), Act::NewFolder(path.clone())));
        lines.push((reveal.into(), Act::RevealFolder(path.clone())));
        if self.listed(&path) {
            lines.push((tr("Remove from Library").into(), Act::Unlist(path)));
        }
        self.popup = Some(Popup { at, lines });
        cx.notify();
    }

    /// The export's presets under their picker, the built-in ones then those saved.
    pub fn preset_menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let built = oni_export::presets::Preset::ALL.iter().map(|p| tr(p.raw_value()).to_string());
        let presets = built.chain(self.kept_presets().into_iter().map(|k| k.name)).enumerate().map(|(i, name)| (name.into(), Act::Preset(i)));
        let actions = self.preset_actions().into_iter().map(|(line, at, remove)| (line.into(), if remove { Act::RemovePreset(at.unwrap_or(0)) } else { Act::NamePreset(at) }));
        let lines = presets.chain(actions).collect();
        self.popup = Some(Popup { at, lines });
        cx.notify();
    }

    /// A line field's list under its chevron, its choice written as if typed.
    pub fn line_menu(&mut self, i: usize, at: Point<Pixels>, cx: &mut Context<Self>) {
        let lines = self.line_choices(i).into_iter().map(|choice| (choice.clone().into(), Act::Line(i, choice))).collect();
        self.popup = Some(Popup { at, lines });
        cx.notify();
    }

    pub fn close_popup(&mut self, cx: &mut Context<Self>) {
        if self.popup.take().is_some() {
            cx.notify();
        }
    }

    /// The line `n` chosen, the menu closed first.
    pub fn popup_chosen(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(act) = self.popup.take().and_then(|p| p.lines.into_iter().nth(n)).map(|(_, a)| a) else { return };
        match act {
            Act::Edit => self.edit(cx),
            Act::Reveal => oni_engine::system::reveal_all(&self.targets().iter().map(PathBuf::from).collect::<Vec<_>>()),
            Act::Copy => self.copy_settings(cx),
            Act::Paste => self.paste_settings(window, cx),
            Act::Trash => self.move_to_trash(cx),
            Act::Restore => self.restore(cx),
            Act::Open(folder) => self.open_folder(Path::new(&folder), cx),
            Act::RevealFolder(folder) => oni_engine::system::reveal(Path::new(&folder)),
            Act::Unlist(folder) => self.unlist(&folder, cx),
            Act::Rename(folder) => self.rename_folder(folder, window, cx),
            Act::NewFolder(folder) => self.new_folder(folder, window, cx),
            Act::Preset(i) => self.pick_preset(i, cx),
            Act::NamePreset(rename) => self.name_preset(rename, window, cx),
            Act::RemovePreset(i) => self.remove_export_preset(i, cx),
            Act::Line(i, choice) => self.line_typed(i, &choice, cx),
        }
        cx.notify();
    }

    /// A menu asked by a scripted step: `tile <i>`, `folder <name>`, or `pick <n>` on the menu open.
    pub fn context_step(&mut self, what: &str, arg: &str, window: &mut Window, cx: &mut Context<Self>) {
        let at = point(px(120.0), px(120.0));
        match what {
            "tile" => arg.parse().into_iter().for_each(|i| self.tile_menu(i, at, cx)),
            "folder" => self.folder_named(arg).into_iter().for_each(|p| self.folder_menu(p, at, cx)),
            "presets" => self.preset_menu(at, cx),
            "line" => crate::export_line::LINE.iter().position(|l| *l == arg).into_iter().for_each(|i| self.line_menu(i, at, cx)),
            "pick" => arg.parse().into_iter().for_each(|n| self.popup_chosen(n, window, cx)),
            _ => {}
        }
    }

    /// The menu over everything, where it was asked, kept inside the window.
    pub fn popup_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let p = self.popup.as_ref()?;
        let lines = p.lines.iter().enumerate().map(|(n, (label, _))| {
            div()
                .id(("popup-line", n))
                .h(px(24.0))
                .px(px(theme::SPACE_SM))
                .flex()
                .items_center()
                .rounded(theme::radius_badge())
                .cursor_pointer()
                .hover(|s| s.bg(c(theme::KEYCAP)))
                .child(label.clone())
                .on_click(cx.listener(move |this, _e, window, cx| this.popup_chosen(n, window, cx)))
        });
        let list = div().id("popup").min_w(px(200.0)).max_h(px(POPUP_HEIGHT)).overflow_y_scroll().p(px(theme::SPACE_XS)).flex().flex_col().bg(c(theme::PANEL)).rounded(theme::radius_badge());
        let list = list.border_1().border_color(c(theme::SEPARATOR)).text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).children(lines);
        let list = list.on_mouse_down_out(cx.listener(|this, _e, _w, cx| this.close_popup(cx)));
        Some(deferred(anchored().position(p.at).snap_to_window().child(list)).with_priority(1).into_any_element())
    }
}
