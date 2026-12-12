//! The year read off the interface thread and kept under a stamp of what the library and the journal held: asked again
//! while nothing moved, it is told unread, so a year read ahead of its showing comes in at once.

use crate::ds::motion;
use crate::studio::Studio;
use crate::wrapped::{developing, light_of};
use crate::wrapped::story::Light;
use futures::StreamExt;
use gpui::{Context, RenderImage};
use oni_engine::display::Screen;
use oni_engine::wrapped::SWATCHES;
use oni_engine::wrapped::gather::Gathered;
use oni_engine::year::told_year;
use oni_library::index::{self, Entry, LibraryIndex};
use oni_library::journal::Journal;
use oni_library::wrapped::{Darkroom, Frames, Moment, Palette, Year, today};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What the library and the journal held when a year was read: a digest of the rows, and the journal's bytes.
type Stamp = (u64, u64);

/// The years read off the disk since launch, one told again unread left out, which the flows read.
pub static READS: AtomicUsize = AtomicUsize::new(0);

/// The last year read with its stamp, what that read gathered under the files it came from, and whether a read is
/// under way; kept from one showing to the next.
#[derive(Default)]
pub struct Read {
    kept: Option<(Stamp, Year)>,
    gathered: Gathered,
    under_way: bool,
    /// The engine apart the story's photos are developed on, made at the first showing.
    apart: Arc<std::sync::OnceLock<oni_engine::render::Shared>>,
}

/// The rows as a year reads them, in one number: a photo added, removed, trashed, rated or given a roll changes it.
fn digest(rows: &[Entry]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    for row in rows {
        (&row.path, &row.fingerprint, std::mem::discriminant(&row.label), row.trashed_at.is_some(), row.sidecar_format).hash(&mut hasher);
        let roll = |film: &oni_settings::Film| (film.name.clone(), film.stock.clone(), film.camera_body.clone(), film.shot_date.map(|d| d.unix_seconds().to_bits()));
        row.film.as_ref().map(roll).hash(&mut hasher);
    }
    hasher.finish()
}

/// The journal's bytes on the disk: they grow with every gesture noted.
fn journal_bytes(support: &Path) -> u64 {
    let Ok(files) = std::fs::read_dir(support.join("Journal")) else { return 0 };
    files.flatten().filter_map(|file| file.metadata().ok()).map(|data| data.len()).sum()
}

/// `year` told: the one `kept` while the rows and the journal are as they were, else read again, the library's shown
/// rows, the trashed ones counting for nothing, their rolls and sidecars, the thumbnails' colours and the journal's
/// gestures, only the files that moved taken off the disk.
fn told(support: &Path, year: i32, kept: Option<(Stamp, Year)>, gathered: &mut Gathered) -> (Stamp, Year) {
    let at = LibraryIndex::default_path(&oni_engine::system::caches());
    let rows = LibraryIndex::open(&at).map(|i| i.all()).unwrap_or_default();
    let stamp = (digest(&rows), journal_bytes(support));
    if let Some((_, told)) = kept.filter(|(was, told)| *was == stamp && told.year == year) {
        return (stamp, told);
    }
    READS.fetch_add(1, Ordering::Relaxed);
    let hidden: HashSet<String> = index::trashed(&rows).into_iter().map(|e| e.path).collect();
    let shown = index::shown(&rows);
    let paths: Vec<String> = shown.iter().map(|e| e.path.clone()).collect();
    let markers = gathered.rolls(&paths);
    let frames = Frames::build(&gathered.frames(&shown, &markers, Some(year)), year, Moment::local);
    let (read, tones) = gathered.tones(support, &frames.paths);
    let palette = Palette::of(&tones, SWATCHES);
    let (records, names) = Journal::in_support(support).read();
    let darkroom = Darkroom::build(&records, &names, year, &hidden, |time| Moment::local(Moment::journal_unix(time)));
    (stamp, Year::new(year, darkroom, frames, palette, &read))
}

/// A photo's thumbnail landed: its picture, and the light of each scene it opens.
type Landed = (String, Option<Arc<RenderImage>>, Vec<(usize, Light)>);

impl Studio {
    /// The year a click would tell read ahead of it, so it comes in at once.
    pub fn ready_wrapped(&mut self, cx: &mut Context<Self>) {
        self.read_wrapped(told_year(today()), cx);
    }

    /// `year` read off this thread unless a read is under way, whose landing reads again for a year still waited for.
    pub(super) fn read_wrapped(&mut self, year: i32, cx: &mut Context<Self>) {
        let read = &mut self.wrapped.read;
        if read.under_way {
            return;
        }
        read.under_way = true;
        let (kept, mut gathered, support) = (read.kept.clone(), std::mem::take(&mut read.gathered), self.support.clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let (stamp, year) = told(&support, year, kept, &mut gathered);
            drop(tx.send((stamp, year, gathered)));
        });
        cx.spawn(async move |this, cx| {
            let _ = match rx.await {
                Ok((stamp, year, gathered)) => this.update(cx, |this, cx| this.wrapped_read(stamp, year, gathered, cx)),
                // A read that failed leaves the next asking free to read again.
                Err(_) => this.update(cx, |this, _| this.wrapped.read.under_way = false),
            };
        })
        .detach();
    }

    /// A year read: kept for the next asking, and told now when a showing waits for it.
    fn wrapped_read(&mut self, stamp: Stamp, year: Year, gathered: Gathered, cx: &mut Context<Self>) {
        let w = &mut self.wrapped;
        (w.read.gathered, w.read.under_way, w.read.kept) = (gathered, false, Some((stamp, year.clone())));
        let waited = (w.shown && w.reading).then_some(w.year);
        match waited {
            Some(waited) if waited == year.year => self.present_wrapped(&year, cx),
            Some(waited) => self.read_wrapped(waited, cx),
            None => {}
        }
    }

    /// The year told from its first scene; each photo's thumbnail lands as it is read, lighting the scenes it opens,
    /// one never drawn asked of the gallery's drawer in the story's order.
    fn present_wrapped(&mut self, year: &Year, cx: &mut Context<Self>) {
        let story = oni_engine::wrapped::scenes(year);
        let prints: HashMap<String, String> = year.frames.paths.iter().cloned().collect();
        let mut photos: Vec<String> = Vec::new();
        for path in story.iter().flat_map(|s| s.photos.iter()) {
            if !photos.contains(path) {
                photos.push(path.clone());
            }
        }
        let firsts: Vec<(usize, String)> = story.iter().enumerate().filter_map(|(i, s)| s.photos.first().map(|p| (i, p.clone()))).collect();
        let lights = vec![Light::default(); story.len()];
        self.wrapped.lay(story, lights, motion::now());
        let (mine, owed) = self.wrapped.owe();
        cx.notify();
        let (support, told) = (self.support.clone(), year.year);
        let engines = (self.renderer.engine.clone(), self.wrapped.read.apart.clone());
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<Landed>();
        let (developed, landed) = futures::channel::mpsc::unbounded();
        self.lay_developed(mine, landed, cx);
        // The thumbnails on disk first, each lighting the scenes it opens and standing in until its photo is developed.
        std::thread::spawn(move || {
            let mut shapes = HashMap::new();
            for path in photos {
                let print = prints.get(&path).cloned().or_else(|| oni_library::relink::fingerprint(Path::new(&path)));
                let thumb = print.and_then(|f| oni_engine::thumbnails::load(&support, &f, Screen::DisplayP3));
                let lit: Vec<(usize, Light)> = firsts.iter().filter(|(_, p)| *p == path).map(|(i, _)| (*i, light_of(thumb.as_ref()))).collect();
                if let Some((_, w, h)) = &thumb {
                    shapes.insert(path.clone(), *w as f32 / (*h).max(1) as f32);
                }
                let picture = thumb.and_then(|(rgba, w, h)| crate::gallery::picture(rgba, w, h));
                if tx.unbounded_send((path, picture, lit)).is_err() {
                    return;
                }
            }
            oni_engine::decode_gate::in_background();
            developing::develop(owed, &shapes, engines, mine, &developed);
        });
        cx.spawn(async move |this, cx| {
            while let Some(landed) = rx.next().await {
                if !this.update(cx, |this, cx| this.wrapped_landed(told, landed, cx)).unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    /// A thumbnail landed on the story still telling `year`; whether it still does.
    fn wrapped_landed(&mut self, year: i32, (path, picture, lit): Landed, cx: &mut Context<Self>) -> bool {
        let w = &mut self.wrapped;
        let mut unused: Vec<Arc<RenderImage>> = Vec::new();
        let telling = w.shown && !w.reading && w.year == year;
        for (i, light) in lit {
            match w.lights.get_mut(i).filter(|l| telling && l.backdrop.is_none()) {
                Some(unlit) => *unlit = light,
                None => unused.extend(light.backdrop),
            }
        }
        match picture {
            Some(picture) if telling => unused.extend(w.pictures.insert(path, picture)),
            Some(picture) => unused.push(picture),
            None if telling && !self.gallery.tiles.contains_key(&path) => self.gallery.drawer.ask(&path),
            None => {}
        }
        for picture in unused {
            cx.drop_image(picture, None);
        }
        cx.notify();
        telling
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::{Date, Medal};

    #[test]
    fn the_rows_digest_moves_with_a_photo_trashed_rated_or_rolled_and_with_nothing_else() {
        let rows = |edit: fn(&mut Entry)| {
            let mut rows = vec![Entry::new("/a.nef", Date::now(), "1"), Entry::new("/b.nef", Date::now(), "2")];
            edit(&mut rows[1]);
            digest(&rows)
        };
        let still = rows(|_| {});
        assert_eq!(rows(|e| e.manual_order = Some(3.0)), still, "a row moved among its siblings tells the same year");
        // Twins: a photo trashed, given a medal or a roll tells another.
        assert_ne!(rows(|e| e.trashed_at = Some(Date::now())), still);
        assert_ne!(rows(|e| e.label = Medal::Gold), still);
        assert_ne!(rows(|e| e.film = Some(oni_settings::Film::new("Roll"))), still);
    }
}
