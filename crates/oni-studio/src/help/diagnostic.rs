//! The Help menu's Diagnostic Log: a window of its own beside the main one, the log's last lines read off the interface
//! thread each half second while it stands, selectable, the blocks counted, Copy and Reveal; and the launch's opening of that log.

use crate::ds::theme::{self, c, px};
use crate::ds::{Height, Tone, key_as, note, readout};
use crate::studio::Studio;
use crate::ds::text_field::Field;
use gpui::{App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window};
use gpui::{WindowHandle, div, size};
use oni_engine::timing;
use oni_i18n::{tr, trn};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// How often the log is read again while its window stands.
const REFRESH: Duration = Duration::from_millis(500);
/// The lines the window shows, or a long session lays out megabytes each read.
const LINES: usize = 4000;
/// How far from its end a first read of the log starts, well past the ceiling's lines.
const FIRST_READ: u64 = 1 << 20;
/// The window's natural size.
const WIDTH: f32 = 620.0;
const HEIGHT: f32 = 420.0;
/// A monospaced face, so aligned figures stay in column.
const MONO: &str = "Menlo";

thread_local! {
    static WINDOW: RefCell<Option<WindowHandle<Console>>> = const { RefCell::new(None) };
    /// While the window is built, so a second ask builds no second one.
    static OPENING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The support folder, its log opened: every run appends to `Logs/oni.log`, a panic included.
pub fn logged(support: PathBuf) -> PathBuf {
    match timing::open_file(&timing::log_path(&support)) {
        Ok(()) => timing::line("log: oni.log, in the app's support folder"),
        Err(e) => timing::line(&format!("no log file ({e}); stderr only")),
    }
    timing::keep_panics();
    timing::line(&format!("system: {}, ONI {}", oni_engine::system::described(), env!("CARGO_PKG_VERSION")));
    support
}

/// Whether the log's window stands.
pub fn shown() -> bool {
    OPENING.get() || WINDOW.with_borrow(Option::is_some)
}

/// Whether `window` is the log's.
pub fn is(window: gpui::AnyWindowHandle) -> bool {
    WINDOW.with_borrow(|w| w.is_some_and(|h| gpui::AnyWindowHandle::from(h) == window))
}

/// The log's last lines, each read taking only the bytes written since the one before.
#[derive(Default)]
pub struct Tail {
    read: u64,
    lines: VecDeque<String>,
    /// The bytes after the last line's end, which the next read completes.
    partial: Vec<u8>,
    /// The bytes gone from the text's front since the last `shed`, every one once the log starts again.
    shed: usize,
}

impl Tail {
    /// The lines written since the last read; `false` when none came. A shorter file is a new log.
    pub fn follow(&mut self, path: &Path) -> bool {
        let Ok(mut file) = std::fs::File::open(path) else { return false };
        let Ok(length) = file.metadata().map(|m| m.len()) else { return false };
        if length < self.read {
            *self = Tail { shed: usize::MAX, ..Tail::default() };
        }
        if length == self.read {
            return false;
        }
        let cut = self.read == 0 && length > FIRST_READ;
        if cut {
            self.read = length - FIRST_READ;
        }
        let mut bytes = Vec::new();
        if file.seek(SeekFrom::Start(self.read)).is_err() || file.take(length - self.read).read_to_end(&mut bytes).is_err() {
            return false;
        }
        self.read += bytes.len() as u64;
        self.partial.extend_from_slice(&bytes);
        let Some(end) = self.partial.iter().rposition(|b| *b == b'\n') else { return false };
        let rest = self.partial.split_off(end + 1);
        let whole = std::mem::replace(&mut self.partial, rest);
        let mut lines = whole[..end].split(|b| *b == b'\n').map(|l| String::from_utf8_lossy(l).into_owned());
        if cut {
            lines.next();
        }
        self.lines.extend(lines);
        let over = self.lines.len().saturating_sub(LINES);
        let gone: usize = self.lines.drain(..over).map(|l| l.len() + 1).sum();
        self.shed = self.shed.saturating_add(gone);
        true
    }

    /// The bytes gone from the text's front since the last call, so a selection stays on the same characters.
    pub fn shed(&mut self) -> usize {
        std::mem::take(&mut self.shed)
    }

    pub fn text(&self) -> String {
        self.lines.iter().map(String::as_str).collect::<Vec<_>>().join("\n")
    }
}

/// The log's window: what it last read, selectable, and the blocks the watchdog counted.
pub struct Console {
    log: PathBuf,
    lines: Entity<Field>,
    blocks: usize,
}

impl Console {
    /// The log read again each `REFRESH` off this thread, until the window closes and drops its view.
    fn follow(&self, cx: &mut Context<Self>) {
        let log = self.log.clone();
        cx.spawn(async move |console, cx| {
            let mut tail = Tail::default();
            loop {
                let read = log.clone();
                let (kept, text) = cx
                    .background_executor()
                    .spawn(async move {
                        timing::flush();
                        let text = tail.follow(&read).then(|| (tail.text(), tail.shed()));
                        (tail, text)
                    })
                    .await;
                tail = kept;
                let blocks = crate::app::watchdog::blocks();
                let shown = console.update(cx, |c, cx| {
                    if let Some((text, shed)) = text {
                        c.lines.update(cx, |f, cx| f.follow(text, shed, cx));
                    }
                    c.blocks = blocks;
                    cx.notify();
                });
                if shown.is_err() {
                    break;
                }
                cx.background_executor().timer(REFRESH).await;
            }
        })
        .detach();
    }
}

impl Render for Console {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let counted = match self.blocks {
            0 => tr("No block recorded").to_string(),
            n => trn("{n} block recorded", "{n} blocks recorded", n as u64),
        };
        let (copied, revealed) = (self.log.clone(), self.log.clone());
        let copy = key_as("log-copy", tr("Copy"), Tone::Bare, Height::Regular);
        let copy = copy.on_click(move |_e, _w, _cx| oni_engine::system::set_text(&std::fs::read_to_string(&copied).unwrap_or_default()));
        let word = oni_engine::platform::reveal_log(oni_engine::platform::Platform::THIS).to_string();
        let reveal = key_as("log-reveal", word, Tone::Bare, Height::Regular).on_click(move |_e, _w, _cx| oni_engine::system::reveal(&revealed));
        let head = div().flex().items_center().gap(px(theme::SPACE_SM)).child(readout(counted)).child(div().flex_1()).child(copy).child(reveal);
        let lines = div().p(px(theme::SPACE_SM)).font_family(MONO).text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY));
        let lines = lines.child(self.lines.clone());
        let scroller = crate::ds::scroller::scrolled("log-lines", lines).flex_1().min_h_0().rounded(theme::radius_card()).bg(c(theme::PANEL));
        let words = tr("Keep this open, reproduce the fault, then Copy. If the app has to be forced to quit, the file above still holds everything.");
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_SM))
            .p(px(theme::SPACE_MD))
            .font_family(SharedString::from(theme::FAMILY))
            .text_size(px(theme::BODY_SIZE))
            .text_color(c(theme::TEXT))
            .bg(c(theme::PANEL))
            .child(head)
            .child(scroller)
            .child(note(words.to_string(), false))
    }
}

impl Studio {
    /// Show Diagnostic Log: its one window raised, built at its first showing; behind the person's work under
    /// `ONI_BACKGROUND`, never taking the focus there.
    pub fn show_log(&mut self, cx: &mut Context<Self>) {
        let background = std::env::var("ONI_BACKGROUND").is_ok_and(|v| v == "1");
        if let Some(handle) = WINDOW.with_borrow(|w| *w) {
            if handle.update(cx, |_, window, _| (!background).then(|| window.activate_window())).is_ok() {
                return;
            }
            WINDOW.set(None);
        }
        if OPENING.replace(true) {
            return;
        }
        let options = gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(Bounds::centered(None, size(px(WIDTH), px(HEIGHT)), cx))),
            titlebar: Some(gpui::TitlebarOptions { title: Some(tr("Diagnostic Log").into()), appears_transparent: false, traffic_light_position: None }),
            focus: !background,
            show: true,
            window_background: gpui::WindowBackgroundAppearance::Opaque,
            ..Default::default()
        };
        let log = timing::log_path(&self.support);
        let opened = cx.open_window(options, move |window, cx: &mut App| {
            window.on_window_should_close(cx, |_, _| {
                WINDOW.set(None);
                true
            });
            let lines = cx.new(|cx| Field::to_read("", tr("Nothing recorded yet.").into(), window, cx));
            cx.new(|cx| {
                let console = Console { log, lines, blocks: crate::app::watchdog::blocks() };
                console.follow(cx);
                console
            })
        });
        cx.spawn(async move |studio, cx| {
            let opened = opened.await;
            OPENING.set(false);
            match opened {
                Ok(handle) => WINDOW.set(Some(handle)),
                Err(e) => drop(studio.update(cx, |s, cx| {
                    s.say_in_status(oni_i18n::tr!("The diagnostic log cannot open: {error}", error = e), cx);
                    cx.notify();
                })),
            }
        })
        .detach();
    }

    /// Show What's New Again: the notes marked unseen, the welcome from its overture.
    pub fn whats_new_again(&mut self, cx: &mut Context<Self>) {
        let mut prefs = oni_engine::preferences::Preferences::load(&self.support);
        if let Err(e) = prefs.set(oni_engine::welcome::SEEN_KEY, serde_json::Value::Array(Vec::new())) {
            self.say_in_status(oni_i18n::tr!("The notes cannot be shown again: {error}", error = e), cx);
        }
        self.open_welcome(true, cx);
    }
}

#[cfg(test)]
mod tests;
