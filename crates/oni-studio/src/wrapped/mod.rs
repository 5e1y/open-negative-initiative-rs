//! WRAPPED, the year on film: through December and the January after, a key in the gallery's bar
//! reads the year off the library the app keeps, its journal and its thumbnails, and tells it scene by scene.

pub mod view;
pub mod cards;
pub mod journal;

use crate::studio::Studio;
use gpui::{Context, RenderImage};
use oni_engine::year::{SHOWN_YEAR_KEY, offer_due, season, told_year};
use oni_engine::display::Screen;
use oni_engine::wrapped::gather::Gathered;
use oni_engine::wrapped::{SWATCHES, Scene, scenes};
use oni_library::index::{self, LibraryIndex};
use oni_library::journal::Journal;
use oni_library::wrapped::{Darkroom, Frames, Moment, Palette, Year, today};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A scene tells itself over `TELL`, its figure counted up, then holds until `HOLD` has passed; the story looks every
/// `TICK`.
pub const TELL: Duration = Duration::from_millis(1500);
pub const HOLD: Duration = Duration::from_secs(6);
const TICK: Duration = Duration::from_millis(50);

/// The year told: its scenes, the one shown, each photo's picture once read.
#[derive(Default)]
pub struct Wrapped {
    pub shown: bool,
    pub reading: bool,
    pub year: i32,
    pub scenes: Vec<Scene>,
    pub at: usize,
    pub pictures: HashMap<String, Arc<RenderImage>>,
    /// When the scene shown began, and how long it had shown when paused.
    since: Option<Instant>,
    paused: Option<Duration>,
    /// The cards being taken, the brand's band laid and the keys gone; what was done, said beside the keys.
    pub sharing: bool,
    pub said: Option<String>,
    /// Each photo's settings as the journal last read them, so a rest notes the rows it moved.
    pub year_last: HashMap<String, oni_settings::PipelineSettings>,
    /// The story told to its end: every card laid out to share.
    pub board: bool,
    /// The scene whose card a scripted run copied, which a check reads in place of the clipboard.
    pub copied: Option<usize>,
}

impl Wrapped {
    /// How long the scene shown has told itself, a pause holding it.
    pub fn shown_for(&self) -> Duration {
        self.paused.or_else(|| self.since.map(|s| s.elapsed())).unwrap_or_default()
    }

    /// Whether the story is held on its scene.
    pub fn paused(&self) -> bool {
        self.paused.is_some()
    }

    /// The story held while its cards are taken, whether it was paused given back to `resume`.
    pub fn hold(&mut self) -> Option<Duration> {
        let was = self.paused;
        self.paused = Some(self.shown_for());
        was
    }

    /// The scene told again from its start, paused still when it was.
    pub fn resume(&mut self, was: Option<Duration>) {
        (self.since, self.paused) = (Some(Instant::now()), was.map(|_| Duration::ZERO));
    }
}

/// What a launch opens over the gallery: the welcome while due, which gives the year itself; else in December the year
/// not shown yet.
#[derive(Debug, PartialEq)]
pub enum Opening {
    Welcome,
    Wrapped,
}

pub fn at_launch(welcome: bool, today: (i32, u32), shown: i64) -> Option<Opening> {
    if welcome { Some(Opening::Welcome) } else { offer_due(today, shown).then_some(Opening::Wrapped) }
}

/// `year` read: the library's shown rows, the trashed ones counting for nothing, their rolls and
/// sidecars, the thumbnails' colours and the journal's gestures.
fn read_year(support: &Path, year: i32) -> Year {
    let at = LibraryIndex::default_path(&oni_engine::system::caches());
    let rows = LibraryIndex::open(&at).map(|i| i.all()).unwrap_or_default();
    let hidden: HashSet<String> = index::trashed(&rows).into_iter().map(|e| e.path).collect();
    let shown = index::shown(&rows);
    let paths: Vec<String> = shown.iter().map(|e| e.path.clone()).collect();
    let mut gathered = Gathered::default();
    let markers = gathered.rolls(&paths);
    let frames = Frames::build(&gathered.frames(&shown, &markers, Some(year)), year, Moment::local);
    let (read, tones) = gathered.tones(support, &frames.paths);
    let palette = Palette::of(&tones, SWATCHES);
    let (records, names) = Journal::in_support(support).read();
    let darkroom = Darkroom::build(&records, &names, year, &hidden, |time| Moment::local(Moment::journal_unix(time)));
    Year::new(year, darkroom, frames, palette, &read)
}

impl Studio {
    /// The bar's key through the season, `WRAPPED 26` in every language; none out of it. Read once a launch.
    pub fn wrapped_title() -> Option<&'static str> {
        static TITLE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        TITLE.get_or_init(|| season(today()).map(|year| format!("WRAPPED {:02}", year.rem_euclid(100)))).as_deref()
    }

    /// The year read off the interface thread, then told from its first scene; each photo's thumbnail lands as read,
    /// one never drawn asked of the gallery's drawer in the story's order.
    pub fn show_wrapped(&mut self, cx: &mut Context<Self>) {
        let year = told_year(today());
        // A year shown in its own December, by the launch, the bar or the welcome, is December's offer made.
        let mut prefs = oni_engine::preferences::Preferences::load(&self.support);
        if year == today().0 && offer_due(today(), prefs.value(SHOWN_YEAR_KEY).and_then(serde_json::Value::as_i64).unwrap_or(0)) {
            let _ = prefs.set(SHOWN_YEAR_KEY, year.into());
        }
        self.wrapped = Wrapped { shown: true, reading: true, year, ..Wrapped::default() };
        cx.notify();
        let support = self.support.clone();
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let told = read_year(&support, year);
            let story = scenes(&told);
            let prints: HashMap<String, String> = told.frames.paths.iter().cloned().collect();
            let mut pictures = Vec::new();
            for path in story.iter().flat_map(|s| s.photos.iter()).collect::<HashSet<_>>() {
                if pictures.iter().any(|(p, _)| p == path) {
                    continue;
                }
                let print = prints.get(path).cloned().or_else(|| oni_library::relink::fingerprint(Path::new(path)));
                let read = print.and_then(|f| oni_engine::thumbnails::load(&support, &f, Screen::DisplayP3));
                pictures.extend(read.and_then(|(rgba, w, h)| crate::gallery::picture(rgba, w, h)).map(|p| (path.clone(), p)));
            }
            drop(tx.send((story, pictures)));
        });
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                let going = this.update(cx, |this, cx| {
                    let w = &this.wrapped;
                    if !w.shown || w.year != year {
                        return false;
                    }
                    if w.paused.is_none() && w.since.is_some() {
                        if w.shown_for() >= HOLD {
                            this.wrapped_step(1, cx);
                        }
                        cx.notify();
                    }
                    true
                });
                if !going.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let Ok((story, pictures)) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                if !this.wrapped.shown || this.wrapped.year != year {
                    return;
                }
                this.wrapped.pictures = pictures.into_iter().collect();
                let owed: Vec<&String> = story.iter().flat_map(|s| s.photos.iter()).filter(|p| !this.wrapped.pictures.contains_key(*p)).collect();
                for path in owed.into_iter().filter(|p| !this.gallery.tiles.contains_key(*p)) {
                    this.gallery.drawer.ask(path);
                }
                this.wrapped.scenes = story;
                this.wrapped.since = Some(Instant::now());
                this.wrapped.reading = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// The scene `by` away; past the last every card laid out, and past those the story closed.
    pub fn wrapped_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        // What the last save or copy did is said until the film moves on.
        w.said = None;
        if w.board {
            w.board = by < 0;
            return if w.board { cx.notify() } else { self.close_wrapped(cx) };
        }
        let next = w.at as isize + by;
        if next >= w.scenes.len() as isize {
            w.board = !w.scenes.is_empty();
            return if w.board { cx.notify() } else { self.close_wrapped(cx) };
        }
        w.at = next.max(0) as usize;
        (w.since, w.paused) = (Some(Instant::now()), w.paused.map(|_| Duration::ZERO));
        cx.notify();
    }

    /// The story holds the keys while shown: an arrow moves a scene, the space bar pauses it, S saves its card and C
    /// copies it, Escape closes it.
    pub fn wrapped_key(&mut self, key: &str, window: &mut gpui::Window, cx: &mut Context<Self>) {
        match key {
            "left" | "up" => self.wrapped_step(-1, cx),
            "right" | "down" | "enter" => self.wrapped_step(1, cx),
            "space" => self.wrapped_pause(cx),
            "s" => self.save_wrapped(false, window, cx),
            "c" => self.copy_wrapped(window, cx),
            "escape" => self.close_wrapped(cx),
            _ => {}
        }
    }

    /// The story as the checks read it: the scene shown, how many, the cards laid out, the card copied and the words.
    pub fn wrapped_state(&self) -> serde_json::Value {
        let w = &self.wrapped;
        serde_json::json!({ "at": w.at, "count": w.scenes.len(), "board": w.board, "copied": w.copied, "said": w.said, "paused": w.paused.is_some() })
    }

    /// The story held on its scene, or going on from where it was held.
    pub fn wrapped_pause(&mut self, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        match w.paused.take() {
            Some(held) => w.since = Instant::now().checked_sub(held),
            None => w.paused = Some(w.shown_for()),
        }
        cx.notify();
    }

    pub fn close_wrapped(&mut self, cx: &mut Context<Self>) {
        for (_, picture) in std::mem::take(&mut self.wrapped).pictures {
            cx.drop_image(picture, None);
        }
        self.welcome_after_wrapped(cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_opens_the_welcome_while_due_else_december_s_year_once() {
        assert_eq!(at_launch(false, (2026, 12), 0), Some(Opening::Wrapped));
        assert_eq!(at_launch(true, (2026, 12), 0), Some(Opening::Welcome), "the welcome gives the year itself");
        // Twins: a year shown already, and November, open nothing.
        assert_eq!(at_launch(false, (2026, 12), 2026), None);
        assert_eq!(at_launch(false, (2026, 11), 0), None);
    }
}
