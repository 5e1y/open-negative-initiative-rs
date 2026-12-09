//! The window's bar: the mode's key and the year's at its left, the history, the mode's tools and the keys that reset
//! and remove centred on the window, the app's own keys and EXPORT at its right; a notice passes over the window's foot.

use crate::ds::{bar_key, bar_key_inked, cap, rule};
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, Div, IntoElement, ParentElement, SharedString, Styled, div, prelude::*, px};
use oni_i18n::tr;
use oni_params::Tab;

/// Keys of one job side by side, flush.
fn group() -> Div {
    div().flex().items_center().flex_none()
}

/// The gap between the bar's groups.
fn gap() -> Div {
    div().w(px(theme::SPACE_LG)).flex_none()
}

impl Studio {
    pub fn bar(&self, cx: &Context<Self>) -> impl IntoElement {
        let photo = !self.paths.is_empty();
        let mode = match self.editing {
            true => cap("gallery", Some("arrow-left"), tr("Back"), false, true).on_click(cx.listener(|this, _e, _w, cx| this.back(cx))),
            false => cap("edit", Some("pencil"), tr("Edit"), false, photo).on_click(cx.listener(|this, _e, _w, cx| this.edit(cx))),
        };
        let year = (!self.editing).then(Studio::wrapped_title).flatten().map(|t| {
            let key = cap("wrapped", Some("film"), t, false, true).on_click(cx.listener(|this, _e, _w, cx| this.show_wrapped(cx)));
            div().flex().child(gap()).child(key)
        });
        // The sides' paddings sit inside them: a flex side's own padding counts in its share, which would push the
        // centre keys off the window's middle by half their difference.
        let left = div().flex().items_center().pl(px(theme::BAR_LEAD)).child(mode.w(px(57.0))).children(year);
        let right = div().flex().items_center().pr(px(theme::SPACE_MD)).child(self.app_keys(cx)).child(gap()).child(self.export_key(cx));
        let (left, right) = (div().flex_1().flex().child(left), div().flex_1().flex().justify_end().child(right));
        div()
            .id("bar")
            .h(px(theme::BAR_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .bg(c(theme::PANEL))
            .on_mouse_down(gpui::MouseButton::Left, |e, window, _| {
                if e.click_count == 1 {
                    window.start_window_move();
                }
            })
            .child(left)
            .child(self.centre_keys(cx))
            .child(right)
    }

    /// The history, the mode's tools between two rules, then the keys that reset and remove.
    fn centre_keys(&self, cx: &Context<Self>) -> Div {
        let (undo, redo) = (self.store.can_undo(), self.store.can_redo());
        let history = group()
            .child(bar_key("undo", "undo", tr("Undo"), undo, false).on_click(cx.listener(|this, _e, _w, cx| this.history_step(true, cx))))
            .child(bar_key("redo", "redo", tr("Redo"), redo, false).on_click(cx.listener(|this, _e, _w, cx| this.history_step(false, cx))));
        let tools = match self.editing {
            true => self.editor_tools(cx),
            false => {
                let add = cap("add-folder", Some("folder-plus"), tr("ADD FOLDER…"), !self.exportable(), true);
                group().child(add.on_click(cx.listener(|this, _e, _w, cx| this.ask_folder(cx))))
            }
        };
        let picked = !self.targets().is_empty();
        let reset = bar_key("reset", "history", tr("Reset"), picked, false).on_click(cx.listener(|this, _e, _w, cx| this.reset_targets(cx)));
        let trash = (!self.editing).then(|| {
            let key = bar_key_inked("trash", "trash", tr("Trash"), picked, false, theme::DESTRUCTIVE);
            key.on_click(cx.listener(|this, _e, _w, cx| this.move_to_trash(cx)))
        });
        let ends = group().child(reset).children(trash);
        div().flex().items_center().flex_none().child(history).child(gap()).child(rule()).child(gap()).child(tools).child(gap()).child(rule()).child(gap()).child(ends)
    }

    /// A canvas tool's key: its pane opened, or left as Done leaves it; its tab hanging toward the card while it shows.
    fn tool_key(&self, id: &'static str, glyph: &str, tab: Tab, ink: u32, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let key = held(bar_key(id, glyph, tr(tab.name()), true, false), self.tab == tab, ink);
        key.on_click(cx.listener(move |this, _e, _w, cx| if this.tab == tab { this.leave_tool(false, cx) } else { this.tab_to(tab, cx) }))
    }

    /// The editor's tools on the canvas, then what passes a photo's look to others.
    fn editor_tools(&self, cx: &Context<Self>) -> Div {
        let pastes = self.store.has_copied_settings();
        let canvas = group()
            .child(bar_key("sheet", "orthographic-view", tr("Sheet"), self.paths.len() > 1, false).on_click(cx.listener(|this, _e, _w, cx| this.show_sheet(cx))))
            .child(self.tool_key("crop", "crop", Tab::Crop, theme::CROP, cx))
            .child(self.tool_key("dedust", "bandage", Tab::Dedust, theme::DUST, cx))
            .child(bar_key("compare", "arrow-expand-vertical", tr("Compare"), true, false).on_click(cx.listener(|this, _e, _w, cx| this.toggle_compare(cx))));
        let looks = group()
            .child(bar_key("copy", "copy", tr("Copy"), true, false).on_click(cx.listener(|this, _e, _w, cx| {
                this.copy_settings();
                cx.notify();
            })))
            .child(bar_key("paste", "paste", tr("Paste"), pastes, false).on_click(cx.listener(|this, _e, window, cx| this.paste_settings(window, cx))))
            .child(bar_key("paste-all", "film-roll", tr("Paste All"), pastes, false).on_click(cx.listener(|this, _e, window, cx| this.paste_to_roll(window, cx))));
        group().child(canvas).child(gap()).child(looks)
    }

    /// Feedback and Settings.
    fn app_keys(&self, cx: &Context<Self>) -> Div {
        group()
            .child(bar_key("feedback", "bug", tr("Feedback"), true, false).on_click(cx.listener(|this, _e, window, cx| this.open_report(window, cx))))
            .child(bar_key("settings", "gear", tr("Settings"), true, self.settings_open).on_click(cx.listener(|this, _e, _w, cx| this.toggle_settings(cx))))
    }

    /// EXPORT, the accent unless a roll waits on its preparation or a canvas tool is open; STOP while an export runs,
    /// the update's title while one waits.
    fn export_key(&self, cx: &Context<Self>) -> AnyElement {
        if let Some(stop) = self.exporting.clone() {
            let key = cap("export-stop", Some("cross"), tr("Stop"), false, true);
            return key.w(px(theme::EXPORT_WIDTH)).on_click(move |_e, _w, _cx| stop.store(true, std::sync::atomic::Ordering::Relaxed)).into_any_element();
        }
        if let Some(update) = self.update_key(cx) {
            return update.w(px(theme::EXPORT_WIDTH)).into_any_element();
        }
        let tool = self.editing && self.tab.is_tool();
        let accent = !tool && !self.unprepared.contains(&self.index);
        let key = cap("export", Some("share-ios"), tr("Export"), accent, self.exportable()).w(px(theme::EXPORT_WIDTH));
        key.when(self.exportable(), |k| k.on_click(cx.listener(|this, _e, _w, cx| this.toggle_export_sheet(cx)))).into_any_element()
    }

    /// Something to export: the open photo, or the gallery's selection; else Add Folder takes the accent.
    fn exportable(&self) -> bool {
        !self.paths.is_empty() && (self.editing || !self.selected.is_empty())
    }

    /// ⌘A from the editor: every photo of the roll shown together, as film.
    fn show_sheet(&mut self, cx: &mut Context<Self>) {
        self.selected = self.shown().into_iter().collect();
        self.join_selection(cx);
    }

    /// Reset: the open photo, or the gallery's selection, back to its rests and what its automations keep, one step.
    pub fn reset_targets(&mut self, cx: &mut Context<Self>) {
        if self.editing {
            return self.reset_photo(cx);
        }
        let targets = self.targets();
        self.store.reset_frames_read(&targets, oni_engine::measuring::kept, oni_engine::measuring::white::kept);
        targets.iter().for_each(|t| self.drawer.ask_first(t));
        cx.notify();
    }

    /// The notice that passes, over the window's foot, the export's invitation beside it.
    pub fn notice_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let words: SharedString = self.notice.clone()?.into();
        let card = div().flex().items_center().gap(px(theme::SPACE_MD)).px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).rounded(theme::radius_card());
        let card = card.bg(c(theme::KEYCAP)).border_1().border_color(c(theme::SEPARATOR)).text_color(c(theme::TEXT)).child(words).children(self.invite_view(cx));
        Some(div().absolute().bottom(px(theme::SPACE_LG + theme::STATUS_HEIGHT)).left_0().right_0().flex().justify_center().child(card).into_any_element())
    }
}

/// A canvas tool's key while it is held: its tab, in the ring's ink, hanging from the key toward the card.
fn held(key: gpui::Stateful<gpui::Div>, on: bool, ink: u32) -> gpui::Stateful<gpui::Div> {
    let tab = div().absolute().bottom(px(-theme::SPACE_SM)).left(px(theme::SPACE_SM)).right(px(theme::SPACE_SM)).h(px(3.0)).rounded_t(px(2.0)).bg(c(ink));
    key.when(on, |k| k.child(tab))
}
