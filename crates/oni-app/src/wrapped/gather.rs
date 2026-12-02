//! Gathering: the library's rows and their sidecars read into the year's frames, and their thumbnails
//! into its colours. Nothing is decoded or rendered: only what the disk already holds is read.

use crate::display::Screen;
use oni_library::index::Entry;
use oni_library::wrapped::palette::{Lab, dominant};
use oni_library::wrapped::{Frame, Moment};
use oni_settings::film::film_stock;
use oni_settings::cg::Rect;
use oni_settings::{ConversionMode, Film, sidecar};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::SystemTime;

/// The thumbnails read for the year's colours: past this many, one in every few, spread over the year.
pub const TONES: usize = 400;

/// A stock that names a film: none for a generic one, which says only that nobody picked one.
fn named(key: &str) -> Option<String> {
    film_stock(Some(key)).is_none_or(|k| !k.generic).then(|| key.to_string())
}

/// When the photo was shot: its roll's date typed by hand, else its file's, else the day it joined the library.
fn shot(entry: &Entry, roll: Option<&Film>) -> f64 {
    roll.and_then(|f| f.shot_date).or(entry.captured_at).unwrap_or(entry.imported_at).unix_seconds()
}

/// `work` over `items` on every core, each core a run of them, the results in the items' order.
fn spread<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> Option<R> + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let run = items.len().div_ceil(cores).max(1);
    let work = &work;
    std::thread::scope(|scope| {
        let hands: Vec<_> = items.chunks(run).map(|chunk| scope.spawn(move || chunk.iter().filter_map(work).collect::<Vec<R>>())).collect();
        hands.into_iter().flat_map(|hand| hand.join().unwrap_or_default()).collect()
    })
}

/// What a file read stood on: its length and dates, none while absent. A rewrite keeping all three is a label or a
/// reading kept with its date (`preserving_revision`), which no frame reads, or one alike within a date's tick.
type Witness = Option<(u64, Option<SystemTime>, Option<SystemTime>)>;

fn witness(path: &Path) -> Witness {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok(), m.created().ok()))
}

/// What the year's reads gathered, each part under the files it was read from: a read again reads only what moved.
#[derive(Default, Clone)]
pub struct Gathered {
    rolls: HashMap<String, (Witness, Option<Film>)>,
    frames: HashMap<String, Kept>,
    tones: HashMap<String, (Witness, Option<Lab>)>,
    /// The files the last read took off the disk.
    pub again: Again,
}

/// A frame with the row, the roll and the sidecar it was read from.
#[derive(Clone)]
struct Kept {
    entry: Entry,
    roll: Option<Film>,
    sidecar: Witness,
    frame: Frame,
}

/// The roll markers, sidecars and thumbnails a read took off the disk.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Again {
    pub rolls: usize,
    pub sidecars: usize,
    pub thumbnails: usize,
}

impl Gathered {
    /// The roll each folder holding one of `holding` carries. A marker is dated before it is read, so a write
    /// landing between the two moves the next date.
    pub fn rolls(&mut self, holding: &[String]) -> HashMap<String, Film> {
        let mut was = std::mem::take(&mut self.rolls);
        self.again.rolls = 0;
        let folders: HashSet<String> = holding.iter().map(|p| oni_library::folders::parent(p)).collect();
        for folder in folders {
            let seen = witness(&oni_library::folders::marker(&folder));
            let roll = match was.remove(&folder) {
                Some((before, roll)) if before == seen => roll,
                _ if seen.is_none() => None,
                _ => {
                    self.again.rolls += 1;
                    oni_library::folders::roll(&folder)
                }
            };
            self.rolls.insert(folder, (seen, roll));
        }
        self.rolls.iter().filter_map(|(folder, (_, roll))| Some((folder.clone(), roll.clone()?))).collect()
    }

    /// `year`'s frames among the gallery's `entries`, every one of them for no year, in their order; `markers` are
    /// their folders' rolls. A frame is read again only once its row, its roll or its sidecar moved.
    pub fn frames(&mut self, entries: &[Entry], markers: &HashMap<String, Film>, year: Option<i32>) -> Vec<Frame> {
        let kept = &self.frames;
        let gathered = spread(entries, |entry| {
            let roll = oni_library::info::roll_of(entry, markers);
            let unix = shot(entry, roll);
            if year.is_some_and(|y| Moment::local(unix).year != y) {
                return None;
            }
            let sidecar = entry.sidecar_format.and_then(|_| witness(&sidecar::url_for(Path::new(&entry.path))));
            let unmoved = kept.get(&entry.path).filter(|k| k.entry == *entry && k.roll.as_ref() == roll && k.sidecar == sidecar);
            let read = unmoved.is_none() && entry.sidecar_format.is_some();
            let frame = unmoved.map_or_else(|| frame(entry, roll, unix), |k| k.frame.clone());
            Some((Kept { entry: entry.clone(), roll: roll.cloned(), sidecar, frame }, read))
        });
        self.again.sidecars = gathered.iter().filter(|(_, read)| *read).count();
        let frames = gathered.iter().map(|(kept, _)| kept.frame.clone()).collect();
        self.frames = gathered.into_iter().map(|(kept, _)| (kept.entry.path.clone(), kept)).collect();
        frames
    }

    /// Each photo's own colour off its thumbnail, with its path, for those that have one; `paths` holds each
    /// photo's path and fingerprint by date. A thumbnail is read again only once it moved.
    pub fn tones(&mut self, support: &Path, paths: &[(String, String)]) -> (Vec<String>, Vec<Lab>) {
        let stride = paths.len().div_ceil(TONES).max(1);
        let read: Vec<&(String, String)> = paths.iter().step_by(stride).collect();
        let kept = &self.tones;
        let gathered = spread(&read, |(path, fingerprint)| {
            let seen = witness(&crate::thumbnails::file(support, fingerprint));
            let unmoved = kept.get(fingerprint).filter(|(was, _)| *was == seen).map(|(_, tone)| *tone);
            let loaded = unmoved.is_none() && seen.is_some();
            let tone = match unmoved {
                Some(tone) => tone,
                None if loaded => crate::thumbnails::load(support, fingerprint, Screen::Srgb).and_then(|(rgba, width, height)| dominant(&rgba, width, height)),
                None => None,
            };
            Some((path.clone(), fingerprint.clone(), seen, tone, loaded))
        });
        self.again.thumbnails = gathered.iter().filter(|(.., loaded)| *loaded).count();
        self.tones = gathered.iter().map(|(_, fingerprint, seen, tone, _)| (fingerprint.clone(), (*seen, *tone))).collect();
        gathered.into_iter().filter_map(|(path, _, _, tone, _)| Some((path, tone?))).unzip()
    }
}

/// A row's frame with what its sidecar holds; a sidecar that cannot be read leaves it as the index describes it.
fn frame(entry: &Entry, roll: Option<&Film>, unix: f64) -> Frame {
    let path = Path::new(&entry.path);
    // The original is never opened, which a disk away would make wait: its name says how it decodes,
    // the index's print whose sidecar this is.
    let read = |_| sidecar::read_printed(path, oni_decode::is_raw(path), &entry.fingerprint).ok();
    let settings = entry.sidecar_format.and_then(read).map(|l| l.settings);
    let mode = settings.as_ref().map(|s| s.mode).or(entry.mode).unwrap_or_default();
    let digital = mode == ConversionMode::Digital;
    let stock = match (&settings, digital) {
        (Some(s), true) => s.virtual_film.and_then(|v| named(v.stock.catalogue_id())),
        _ => roll.and_then(|f| f.stock.as_deref()).and_then(named),
    };
    let mut frame = Frame {
        path: entry.path.clone(),
        fingerprint: entry.fingerprint.clone(),
        unix,
        medal: entry.label,
        mode,
        roll: roll.map(|f| (f.id.to_string(), f.name.clone())),
        stock,
        body: entry.body().map(str::to_string),
        lens: entry.lens().map(str::to_string),
        ..Default::default()
    };
    if let Some(s) = &settings {
        frame.paper = s.paper().map(|p| p.key().to_string());
        frame.dust = s.corrections.len();
        frame.cropped = !s.geometry.crop_bypassed && s.geometry.crop != Rect::UNIT;
        frame.straightened = s.geometry.angle != 0.0;
        if digital {
            (frame.grain, frame.halation) = (s.grain.amount, s.halation.amount);
        }
    }
    frame
}

/// `Gathered::tones` with nothing gathered before.
pub fn tones(support: &Path, paths: &[(String, String)]) -> (Vec<String>, Vec<Lab>) {
    Gathered::default().tones(support, paths)
}

#[cfg(test)]
mod tests;
