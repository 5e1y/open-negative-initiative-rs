//! WRAPPED, the year on film, as the app tells it: through December and the January after, a key in the gallery's bar
//! reads the year off the library the app keeps, its journal and its thumbnails, and tells it scene by scene.

use crate::studio::Studio;
use gpui::{Context, RenderImage};
use oni_engine::year::{season, told_year};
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
/// `TICK`, as the app's.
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
    /// The cards being taken, the brand's band laid and the keys gone; what was done, said under the keys.
    pub sharing: bool,
    pub said: Option<String>,
}

impl Wrapped {
    /// How long the scene shown has told itself, a pause holding it.
    pub fn shown_for(&self) -> Duration {
        self.paused.or_else(|| self.since.map(|s| s.elapsed())).unwrap_or_default()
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

/// `year` read as the app reads it: the library's shown rows, the trashed ones counting for nothing, their rolls and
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
                for path in owed.into_iter().filter(|p| !this.tiles.contains_key(*p)) {
                    this.drawer.ask(path);
                }
                this.wrapped.scenes = story;
                this.wrapped.since = Some(Instant::now());
                this.wrapped.reading = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// The scene `by` away, the story closed past its last.
    pub fn wrapped_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        let next = w.at as isize + by;
        if next >= w.scenes.len() as isize {
            return self.close_wrapped(cx);
        }
        w.at = next.max(0) as usize;
        (w.since, w.paused) = (Some(Instant::now()), w.paused.map(|_| Duration::ZERO));
        cx.notify();
    }

    /// The story holds the keys while shown: an arrow moves a scene, the space bar pauses it, Escape closes it.
    pub fn wrapped_key(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "left" => self.wrapped_step(-1, cx),
            "right" => self.wrapped_step(1, cx),
            "space" => self.wrapped_pause(cx),
            "escape" => self.close_wrapped(cx),
            _ => {}
        }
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
