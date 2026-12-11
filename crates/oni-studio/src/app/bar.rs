//! The window's bar: the mode's key and the year's at its left, the history, the mode's tools and the keys that reset
//! and remove centred on the window, the app's own keys and EXPORT at its right; a notice passes over the window's foot.

use crate::ds::{Told, bar_key, bar_key_inked, cap, rule};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, ParentElement, SharedString, Styled, Window, div, prelude::*};
use crate::ds::theme::px;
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

/// The width `words` take in the interface's face at `size` and `weight`.
fn width(window: &Window, words: &str, size: f32, weight: FontWeight) -> f32 {
    let font = gpui::Font { weight, ..gpui::font(theme::FAMILY) };
    let run = gpui::TextRun { len: words.len(), font, color: gpui::black(), background_color: None, underline: None, strikethrough: None };
    window.text_system().shape_line(SharedString::from(words.to_string()), px(size), &[run], None).width.into()
}

/// A bar key's width with its word under its glyph.
fn key_width(window: &Window, word: &str) -> f32 {
    theme::BAR_KEY.max(width(window, word, theme::LABEL_SIZE, FontWeight::SEMIBOLD) + 12.0)
}

/// A keycap's width with its legend, the bar's caps keeping theirs.
fn cap_width(window: &Window, legend: &str) -> f32 {
    theme::BAR_KEY.max(width(window, &legend.to_uppercase(), theme::CAPTION_SIZE, FontWeight::BOLD) + 2.0 * theme::SPACE_SM + 2.0)
}

/// The modifier keys as this system names them.
fn keys() -> oni_engine::platform::Keys {
    oni_engine::platform::keys(oni_engine::platform::Platform::THIS)
}

/// A key's help: its words, their "{}" the chord on this system.
fn chord(words: &str, keys: &str) -> String {
    words.replacen("{}", keys, 1)
}

/// A bar key's word, none while the bar is folded to glyphs.
fn word(fold: bool, word: &str) -> SharedString {
    if fold { SharedString::default() } else { SharedString::from(word.to_string()) }
}

impl Studio {
    pub fn bar(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let fold = self.bar_folds(window);
        let photo = !self.paths.is_empty();
        let mode = match self.editing {
            true => cap("gallery", Some("arrow-left"), tr("Back"), theme::KEYCAP, true).told(tr("Gallery (Esc)")).on_click(cx.listener(|this, _e, _w, cx| this.back(cx))),
            false => cap("edit", Some("pencil"), tr("Edit"), theme::KEYCAP, photo).told(tr("Editor (Return)")).on_click(cx.listener(|this, _e, _w, cx| this.edit(cx))),
        };
        let year = (!self.editing).then(Studio::wrapped_title).flatten().map(|t| {
            let key = cap("wrapped", Some("film"), t, theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.show_wrapped(cx)));
            div().flex().child(gap()).child(key)
        });
        // The sides' paddings sit inside them: a flex side's own padding counts in its share, which would push the
        // centre keys off the window's middle by half their difference.
        let left = div().flex().items_center().pl(px(theme::BAR_LEAD)).child(mode.w(px(57.0))).children(year);
        let right = div().flex().items_center().pr(px(theme::SPACE_MD)).child(self.app_keys(fold, cx)).child(gap()).child(self.export_key(cx));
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
            .child(self.centre_keys(fold, cx))
            .child(right)
    }

    /// Undo's or Redo's help: the step it takes back or again, then its chord.
    fn history_help(&self, undo: bool) -> String {
        let open = self.editing.then(|| self.path().to_string());
        let h = self.store.history();
        let named = if undo { h.next_undo() } else { h.next_redo() }.and_then(|s| crate::editor::history::named(s, open.as_deref()));
        let (title, held) = match (undo, named) {
            (true, Some(l)) => (tr!("Undo {action}", action = l), keys().command),
            (true, None) => (tr("Undo").to_string(), keys().command),
            (false, Some(l)) => (tr!("Redo {action}", action = l), keys().command_shift),
            (false, None) => (tr("Redo").to_string(), keys().command_shift),
        };
        format!("{title} ({held}Z)")
    }

    /// Paste's, Trash's and Export's helps, the photos they reach counted past one.
    fn paste_help(&self) -> String {
        let (n, chord) = (self.targets().len(), format!("{}V", keys().command));
        let words = if n > 1 { tr("Paste settings to {} photos ({})").replacen("{}", &n.to_string(), 1) } else { tr("Paste settings ({})").to_string() };
        words.replacen("{}", &chord, 1)
    }

    fn trash_help(&self) -> String {
        let (n, chord) = (self.targets().len(), format!("{}{}", keys().command, keys().delete));
        let words = if n > 1 { tr("Move {} Photos to ONI Trash ({})").replacen("{}", &n.to_string(), 1) } else { tr("Move to ONI Trash ({})").to_string() };
        words.replacen("{}", &chord, 1)
    }

    fn export_help(&self) -> String {
        let (n, chord) = (self.targets().len(), format!("{}E", keys().command));
        let words = if n > 1 { tr("Export {} photos ({})").replacen("{}", &n.to_string(), 1) } else { tr("Export ({})").to_string() };
        words.replacen("{}", &chord, 1)
    }

    /// Whether the bar folds its keys to their glyphs: the window narrower than the bar with every word, the centre
    /// standing in the middle of the two sides, the wider of them taken twice.
    fn bar_folds(&self, window: &Window) -> bool {
        let keys = |words: &[&str]| words.iter().map(|w| key_width(window, w)).sum::<f32>();
        let tools = match self.editing {
            true => keys(&[tr("Sheet"), tr(Tab::Crop.name()), tr(Tab::Dedust.name()), tr("Compare")]) + theme::SPACE_LG + keys(&[tr("Copy"), tr("Paste"), tr("Paste All")]),
            false => cap_width(window, tr("ADD FOLDER…")),
        };
        let ends = keys(&[tr("Reset")]) + if self.editing { 0.0 } else { keys(&[tr("Trash")]) };
        let centre = keys(&[tr("Undo"), tr("Redo")]) + tools + ends + 2.0 * (2.0 * theme::SPACE_LG + 1.0);
        let year = (!self.editing).then(Studio::wrapped_title).flatten().map_or(0.0, |t| theme::SPACE_LG + cap_width(window, t));
        let left = theme::BAR_LEAD + 57.0 + year;
        let right = keys(&[tr("Feedback"), tr("Settings")]) + theme::SPACE_LG + theme::EXPORT_WIDTH + theme::SPACE_MD;
        f32::from(window.viewport_size().width) < centre + 2.0 * left.max(right)
    }

    /// The history, the mode's tools between two rules, then the keys that reset and remove; folded, the rules give way
    /// to the gaps alone.
    fn centre_keys(&self, fold: bool, cx: &Context<Self>) -> Div {
        let (undo, redo) = (self.store.can_undo(), self.store.can_redo());
        let history = group()
            .child(bar_key("undo", "undo", word(fold, tr("Undo")), undo, false).told(self.history_help(true)).on_click(cx.listener(|this, _e, _w, cx| this.history_step(true, cx))))
            .child(bar_key("redo", "redo", word(fold, tr("Redo")), redo, false).told(self.history_help(false)).on_click(cx.listener(|this, _e, _w, cx| this.history_step(false, cx))));
        let tools = match self.editing {
            true => self.editor_tools(fold, cx),
            false => {
                let add = cap("add-folder", Some("folder-plus"), tr("ADD FOLDER…"), if self.exportable() { theme::KEYCAP } else { theme::ACCENT }, true).told(tr("Star a folder of scans and open it"));
                group().child(add.on_click(cx.listener(|this, _e, window, cx| this.ask_folder(window, cx))))
            }
        };
        let picked = !self.targets().is_empty();
        let reset = bar_key("reset", "history", word(fold, tr("Reset")), picked, false).told(chord(tr("Reset the settings ({})"), &format!("{}R", keys().command_shift)))
            .on_click(cx.listener(|this, _e, _w, cx| this.reset_targets(cx)));
        let trash = (!self.editing).then(|| {
            let key = bar_key_inked("trash", "trash", word(fold, tr("Trash")), picked, false, theme::DESTRUCTIVE).told(self.trash_help());
            key.on_click(cx.listener(|this, _e, _w, cx| this.move_to_trash(cx)))
        });
        let ends = group().child(reset).children(trash);
        let rule = || (!fold).then(|| div().flex().child(rule()).child(gap()));
        let centre = div().flex().items_center().flex_none().child(history).child(gap()).children(rule()).child(tools).child(gap()).children(rule());
        centre.child(ends)
    }

    /// A canvas tool's key: its pane opened, or left as Done leaves it; its tab hanging toward the card while it shows.
    fn tool_key(&self, id: &'static str, glyph: &str, tab: Tab, ink: u32, fold: bool, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let key = held(bar_key(id, glyph, word(fold, tr(tab.name())), !self.together(), false), self.editor.tab == tab, ink);
        let key = key.told(match (tab, self.editor.tab == tab) {
            (Tab::Crop, _) if self.together() => tr("Select one photo to crop it").to_string(),
            (_, _) if self.together() => tr("Select one photo to de-dust it").to_string(),
            (Tab::Crop, true) => tr("Leave Crop").to_string(),
            (Tab::Crop, false) => chord(tr("Crop and Straighten ({})"), &format!("{}K", keys().command)),
            (_, true) => tr("Leave De-dust").to_string(),
            (_, false) => tr("De-dust").to_string(),
        });
        key.on_click(cx.listener(move |this, _e, _w, cx| if this.editor.tab == tab { this.leave_tool(false, cx) } else { this.tab_to(tab, cx) }))
    }

    /// Compare, lit while it shows; frames together compare none.
    fn compare_key(&self, fold: bool, cx: &Context<Self>) -> gpui::Stateful<Div> {
        let on = self.editor.split.is_some();
        let key = bar_key("compare", "arrow-expand-vertical", word(fold, tr("Compare")), !self.together(), on);
        key.told(if on { tr("Close Comparison") } else { tr("Compare Before/After") }).on_click(cx.listener(|this, _e, _w, cx| this.toggle_compare(cx)))
    }

    /// The editor's tools on the canvas, then what passes a photo's look to others.
    fn editor_tools(&self, fold: bool, cx: &Context<Self>) -> Div {
        let pastes = self.store.has_copied_settings();
        let canvas = group()
            .child(bar_key("sheet", "orthographic-view", word(fold, tr("Sheet")), self.paths.len() > 1, self.together()).told(if self.together() {
                tr("Back to One Photo").to_string()
            } else {
                chord(tr("Show the Whole Roll Together ({})"), &format!("{}A", keys().command))
            })
                .on_click(cx.listener(|this, _e, _w, cx| this.show_sheet(cx))))
            .child(self.tool_key("crop", "crop", Tab::Crop, theme::CROP, fold, cx))
            .child(self.tool_key("dedust", "bandage", Tab::Dedust, theme::DUST, fold, cx))
            .child(self.compare_key(fold, cx));
        let looks = group()
            .child(bar_key("copy", "copy", word(fold, tr("Copy")), true, false).told(chord(tr("Copy Settings ({})"), &format!("{}C", keys().command))).on_click(cx.listener(|this, _e, _w, cx| {
                this.copy_settings(cx);
            })))
            .child(bar_key("paste", "paste", word(fold, tr("Paste")), pastes, false).told(self.paste_help()).on_click(cx.listener(|this, _e, window, cx| this.paste_settings(window, cx))))
            .child(bar_key("paste-all", "film-roll", word(fold, tr("Paste All")), pastes, false).told(format!("{} ({}V)", tr("Paste to Roll"), keys().option_command))
                .on_click(cx.listener(|this, _e, window, cx| this.paste_to_roll(window, cx))));
        group().child(canvas).child(gap()).child(looks)
    }

    /// Feedback and Settings.
    fn app_keys(&self, fold: bool, cx: &Context<Self>) -> Div {
        group()
            .child(bar_key("feedback", "bug", word(fold, tr("Feedback")), true, false).told(tr("Report a Bug / Give Feedback"))
                .on_click(cx.listener(|this, _e, window, cx| this.open_report(window, cx))))
            .child(bar_key("settings", "gear", word(fold, tr("Settings")), true, self.settings_sheet.open).told(tr("Settings")).on_click(cx.listener(|this, _e, _w, cx| this.toggle_settings(cx))))
    }

    /// EXPORT, the accent unless a roll waits on its preparation or a canvas tool is open; STOP while an export runs,
    /// the update's title while one waits.
    fn export_key(&self, cx: &Context<Self>) -> AnyElement {
        if let Some(stop) = self.export.running.clone() {
            let key = cap("export-stop", Some("cross"), tr("Stop"), theme::KEYCAP, true);
            return key.w(px(theme::EXPORT_WIDTH)).on_click(move |_e, _w, _cx| stop.store(true, std::sync::atomic::Ordering::Relaxed)).into_any_element();
        }
        if let Some(update) = self.update_key(cx) {
            return update.w(px(theme::EXPORT_WIDTH)).into_any_element();
        }
        let tool = self.editing && self.editor.tab.is_tool();
        let face = if !tool && !self.prepare.unprepared.contains(&self.index) { theme::ACCENT } else { theme::KEYCAP };
        let key = cap("export", Some("share-ios"), tr("Export"), face, self.exportable()).w(px(theme::EXPORT_WIDTH)).told(self.export_help());
        key.when(self.exportable(), |k| k.on_click(cx.listener(|this, _e, _w, cx| this.toggle_export_sheet(cx)))).into_any_element()
    }

    /// Something to export: the open photo, or the gallery's selection; else Add Folder takes the accent.
    fn exportable(&self) -> bool {
        !self.paths.is_empty() && (self.editing || !self.selected.is_empty())
    }

    /// ⌘A from the editor: every photo of the roll shown together, as film; pressed again, the open photo alone.
    pub fn show_sheet(&mut self, cx: &mut Context<Self>) {
        if self.together() {
            self.leave_together(cx);
            self.selected = std::collections::BTreeSet::from([self.index]);
            self.offer();
            return cx.notify();
        }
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
        targets.iter().for_each(|t| self.gallery.drawer.ask_first(t));
        cx.notify();
    }

    /// The notice that passes, over the window's foot, the export's invitation beside it; a name in it shown without
    /// the marks that keep it out of the log.
    pub fn notice_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let words: SharedString = oni_i18n::spoken(self.notice.as_deref()?).into();
        // The card lies over the gallery: a press on it, its invitation's keys included, never reaches a tile below.
        let card = div().occlude().flex().items_center().gap(px(theme::SPACE_MD)).px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).rounded(theme::radius_card());
        let card = card.bg(c(theme::KEYCAP)).border_1().border_color(c(theme::SEPARATOR)).text_color(c(theme::TEXT)).child(words).children(self.invite_view(cx));
        Some(div().absolute().bottom(px(theme::SPACE_LG + theme::STATUS_HEIGHT)).left_0().right_0().flex().justify_center().child(card).into_any_element())
    }
}

/// A canvas tool's key while it is held: its tab, in the ring's ink, hanging from the key toward the card.
fn held(key: gpui::Stateful<gpui::Div>, on: bool, ink: u32) -> gpui::Stateful<gpui::Div> {
    let tab = div().absolute().bottom(px(-theme::SPACE_SM)).left(px(theme::SPACE_SM)).right(px(theme::SPACE_SM)).h(px(3.0)).rounded_t(px(2.0)).bg(c(ink));
    key.when(on, |k| k.child(tab))
}
