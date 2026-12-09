//! WRAPPED, the year on film, as the app tells it: through December and the January after, a key in the gallery's bar
//! reads the year off the library the app keeps, its journal and its thumbnails, and tells it scene by scene.

use crate::studio::Studio;
use gpui::{Context, RenderImage};
use oni_app::app::year::{season, told_year};
use oni_app::display::Screen;
use oni_app::wrapped::gather::Gathered;
use oni_app::wrapped::{SWATCHES, Scene, scenes};
use oni_library::index::{self, LibraryIndex};
use oni_library::journal::Journal;
use oni_library::wrapped::{Darkroom, Frames, Moment, Palette, Year, today};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// The year told: its scenes, the one shown, each photo's picture once read.
#[derive(Default)]
pub struct Wrapped {
    pub shown: bool,
    pub reading: bool,
    pub year: i32,
    pub scenes: Vec<Scene>,
    pub at: usize,
    pub pictures: HashMap<String, Arc<RenderImage>>,
}

/// `year` read as the app reads it: the library's shown rows, the trashed ones counting for nothing, their rolls and
/// sidecars, the thumbnails' colours and the journal's gestures.
fn read_year(support: &Path, year: i32) -> Year {
    let at = LibraryIndex::default_path(&oni_app::system::caches());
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
                let read = print.and_then(|f| oni_app::thumbnails::load(&support, &f, Screen::DisplayP3));
                pictures.extend(read.and_then(|(rgba, w, h)| crate::gallery::picture(rgba, w, h)).map(|p| (path.clone(), p)));
            }
            drop(tx.send((story, pictures)));
        });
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
        cx.notify();
    }

    /// The story holds the keys while shown: an arrow or the space bar moves a scene, Escape closes it.
    pub fn wrapped_key(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "left" => self.wrapped_step(-1, cx),
            "right" | "space" => self.wrapped_step(1, cx),
            "escape" => self.close_wrapped(cx),
            _ => {}
        }
    }

    pub fn close_wrapped(&mut self, cx: &mut Context<Self>) {
        for (_, picture) in std::mem::take(&mut self.wrapped).pictures {
            cx.drop_image(picture, None);
        }
        cx.notify();
    }
}
