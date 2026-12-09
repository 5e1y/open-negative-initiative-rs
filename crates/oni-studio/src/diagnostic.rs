//! The Help menu's Diagnostic Log, as the app's console: the last lines of the log every run appends to, read again
//! each second while it shows, with Copy and Reveal; and the launch's opening of that log, as the app's.

use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, div, px};
use oni_engine::timing;
use oni_i18n::tr;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// The lines the console holds while it shows: one a process, as the app's one window.
static SHOWN: Mutex<Option<String>> = Mutex::new(None);
/// The log's end read each time, and the lines of it kept: the tail a fault report needs.
const READ: u64 = 128 * 1024;
const KEPT: usize = 400;
const REFRESH: Duration = Duration::from_secs(1);

/// The support folder, its log opened as the app's: every run appends to `Logs/oni.log`, a panic included.
pub fn logged(support: PathBuf) -> PathBuf {
    match timing::open_file(&timing::log_path(&support)) {
        Ok(()) => timing::line("log: oni.log, in the app's support folder"),
        Err(e) => timing::line(&format!("no log file ({e}); stderr only")),
    }
    timing::keep_panics();
    timing::line(&format!("system: {}, ONI Studio {}", oni_engine::system::described(), env!("CARGO_PKG_VERSION")));
    support
}

pub fn shown() -> bool {
    SHOWN.lock().is_ok_and(|s| s.is_some())
}

/// The log's last lines, a line the read cut through left out.
fn tail(log: &Path) -> String {
    timing::flush();
    let Ok(mut file) = std::fs::File::open(log) else { return String::new() };
    let length = file.metadata().map_or(0, |m| m.len());
    let mut bytes = Vec::new();
    if file.seek(SeekFrom::Start(length.saturating_sub(READ))).is_err() || file.read_to_end(&mut bytes).is_err() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().skip(usize::from(length > READ)).collect();
    lines[lines.len().saturating_sub(KEPT)..].join("\n")
}

fn key(id: &'static str, label: String) -> gpui::Stateful<gpui::Div> {
    let key = div().id(id).h(px(28.0)).px(px(theme::SPACE_MD)).flex().items_center().rounded(theme::radius_badge()).bg(c(theme::KEYCAP));
    key.font_weight(FontWeight::SEMIBOLD).cursor_pointer().child(label)
}

impl Studio {
    /// Show Diagnostic Log: the sheet up, its lines read off the interface thread until it closes.
    pub fn show_log(&mut self, cx: &mut Context<Self>) {
        if shown() {
            return;
        }
        if let Ok(mut s) = SHOWN.lock() {
            *s = Some(String::new());
        }
        let log = timing::log_path(&self.support);
        cx.spawn(async move |this, cx| {
            while shown() {
                let read = log.clone();
                let text = cx.background_executor().spawn(async move { tail(&read) }).await;
                if let Ok(mut s) = SHOWN.lock()
                    && s.is_some()
                {
                    *s = Some(text);
                }
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
                cx.background_executor().timer(REFRESH).await;
            }
        })
        .detach();
        cx.notify();
    }

    pub fn close_log(&mut self, cx: &mut Context<Self>) {
        if let Ok(mut s) = SHOWN.lock() {
            *s = None;
        }
        cx.notify();
    }

    pub fn log_view(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let text = SHOWN.lock().ok()?.clone()?;
        let log = timing::log_path(&self.support);
        let (copied, revealed) = (log.clone(), log);
        let copy = key("log-copy", tr("Copy").to_string()).on_click(move |_e, _w, _cx| oni_engine::system::set_text(&std::fs::read_to_string(&copied).unwrap_or_default()));
        let reveal = key("log-reveal", oni_engine::platform::reveal_log(oni_engine::platform::Platform::THIS).to_string());
        let reveal = reveal.on_click(move |_e, _w, _cx| oni_engine::system::reveal(&revealed));
        let done = key("log-done", tr("Done").to_string()).on_click(cx.listener(|this, _e, _w, cx| this.close_log(cx)));
        let head = div()
            .flex()
            .items_center()
            .gap(px(theme::SPACE_SM))
            .child(div().flex_1().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(tr("Diagnostic Log").to_string()))
            .child(copy)
            .child(reveal)
            .child(done);
        let lines: Vec<String> = if text.is_empty() { vec![tr("Nothing recorded yet.").to_string()] } else { text.lines().map(str::to_string).collect() };
        let body = div()
            .id("log-lines")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(theme::SPACE_SM))
            .rounded(theme::radius_badge())
            .bg(c(theme::CANVAS))
            .text_size(px(theme::CAPTION_SIZE))
            .children(lines.into_iter().enumerate().map(|(i, l)| div().id(SharedString::from(format!("log-{i}"))).child(l)));
        let note = tr("Keep this open, reproduce the fault, then Copy. If the app has to be forced to quit, the file above still holds everything.");
        let card = div()
            .id("log-card")
            .w(px(820.0))
            .h(px(560.0))
            .max_h_full()
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_SM))
            .p(px(theme::SPACE_MD))
            .rounded(theme::radius_card())
            .bg(c(theme::PANEL))
            .border_1()
            .border_color(c(theme::SEPARATOR))
            .on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation())
            .child(head)
            .child(body)
            .child(div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(note.to_string()));
        let veil = div().id("log-veil").absolute().inset_0().flex().items_center().justify_center().p(px(theme::SPACE_MD)).bg(c(theme::VEIL));
        Some(veil.on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _e, _w, cx| this.close_log(cx))).child(card).into_any_element())
    }

    /// Show What's New Again, as the app's: the notes marked unseen, the welcome from its overture.
    pub fn whats_new_again(&mut self, cx: &mut Context<Self>) {
        let mut prefs = oni_engine::preferences::Preferences::load(&self.support);
        if let Err(e) = prefs.set(oni_engine::welcome::SEEN_KEY, serde_json::Value::Array(Vec::new())) {
            self.notice = Some(oni_i18n::tr!("The notes cannot be shown again: {error}", error = e));
        }
        self.open_welcome(true, cx);
    }
}
