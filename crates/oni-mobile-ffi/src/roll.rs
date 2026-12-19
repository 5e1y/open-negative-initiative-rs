//! A roll on the phone: its photos, its Prepare, the film base, the open photo's render and the roll's export.

use crate::exports::{ExportRecord, FrameMark, Record, kept_all, now_ms};
use crate::{Core, Done, Picture, State, failed};
use oni_core::auto::Modes;
use oni_engine::display::{Params, Screen};
use oni_engine::masks::{self, MaskLine};
use oni_engine::prepare::{prepared_on, roll_measure};
use oni_engine::render;
use oni_i18n::tr;
use oni_library::history::Marker;
use oni_params::{Eyes, Opening};
use oni_settings::cg::{Point, Rect};
use oni_settings::frame::{FlatField, RollReference};
use oni_settings::{ConversionMode, PipelineSettings};
use oni_engine::export::batch::{End, Job};
use oni_export::Failure;
use oni_export::file::Ledger;
use oni_export::landing::{Clash, plan};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// The film a roll is prepared on: the phone reads negatives alone.
#[derive(Clone, Copy, uniffi::Enum)]
pub enum Film {
    Colour,
    Monochrome,
}

impl Film {
    /// The film a photo's conversion reads, none for a mode the phone does not prepare.
    fn of(mode: ConversionMode) -> Option<Film> {
        match mode {
            ConversionMode::Negative => Some(Film::Colour),
            ConversionMode::Monochrome => Some(Film::Monochrome),
            _ => None,
        }
    }

    fn mode(self) -> ConversionMode {
        match self {
            Film::Colour => ConversionMode::Negative,
            Film::Monochrome => ConversionMode::Monochrome,
        }
    }
}

/// The roll's folder: its photos' names and whether each was prepared.
#[derive(uniffi::Record)]
pub struct Roll {
    pub name: String,
    pub photos: Vec<String>,
    pub prepared: Vec<bool>,
    /// Why no sidecar can be written in the roll's folder, the system's own words; none when one can.
    pub refusal: Option<String>,
    /// The film and stock it was prepared on, which preparing it again starts from; none for a roll never prepared.
    pub film: Option<Film>,
    pub stock: Option<String>,
    /// That stock's name in the app's language; none for a roll never prepared or a stock no file defines.
    pub stock_name: Option<String>,
}

/// Why Prepare wrote no roll: nothing could be measured (no frame read, or the window holds nothing to balance), or
/// the roll could not be written; `reason` in the words the screen may show.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct PrepareFailure {
    pub kind: PrepareFault,
    pub reason: String,
}

#[derive(uniffi::Enum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrepareFault {
    Unmeasured,
    Unwritten,
}

/// A refusal in the system's own words, with the kind and the number the phone's log and a report carry.
fn system(e: &std::io::Error) -> String {
    format!("{e} ({:?}, {:?})", e.kind(), e.raw_os_error())
}

/// Whether the folder takes a file written as a sidecar is, through the same writer: the system's refusal if not.
fn refusal(folder: &Path) -> Option<String> {
    let probe = folder.join(".oni-write-check.json");
    let written = oni_settings::atomic::write_atomically(&probe, b"{}");
    let _ = std::fs::remove_file(&probe);
    written.err().map(|e| system(&e))
}

/// How an export ended: the folder written, each file in it and the roll index of its photo, in the same order,
/// `stopped` when the hand ended it first, `failure` when a photo or the folder refused, the files before it kept.
#[derive(uniffi::Record)]
pub struct Exported {
    pub folder: String,
    pub files: Vec<String>,
    pub photos: Vec<u32>,
    pub stopped: bool,
    pub failure: Option<ExportFailure>,
    /// Seconds spent decoding, rendering, encoding and writing, summed over the frames, which overlap in a roll.
    pub seconds: Vec<f64>,
    /// Seconds from the press to the last file.
    pub total: f64,
}

/// What ended an export early: the photo it met, by its roll index, none when the folder refused before any photo;
/// whether writing refused (a file or the exports folder), else reading or rendering; the words the screen shows.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ExportFailure {
    pub photo: Option<u32>,
    pub writing: bool,
    pub reason: String,
}

#[derive(uniffi::Record)]
pub struct Stock {
    pub key: String,
    pub name: String,
}

#[derive(uniffi::Record)]
pub struct Brand {
    pub name: String,
    pub stocks: Vec<Stock>,
}

/// A rectangle in fractions of the picture shown, its origin at the top left.
#[derive(Clone, Copy, uniffi::Record)]
pub struct Window {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// A photo's size, in pixels.
#[derive(uniffi::Record, Clone, Copy, Debug, PartialEq)]
pub struct Extent {
    pub width: f64,
    pub height: f64,
}

/// The open photo as the screen lays its keys.
#[derive(uniffi::Record)]
pub struct Photo {
    pub index: u32,
    pub name: String,
    pub awaiting_base: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Its quarter turns counter-clockwise, 0 to 3, and whether it is flipped left to right, as its settings hold them.
    pub quarter_turns: u32,
    pub mirrored: bool,
    /// Whether its roll has a film base to pick (a negative roll), asked for or already picked or skipped.
    #[uniffi(default = false)]
    pub has_base: bool,
}

/// The engine's own reader, an automation's eyes.
pub(crate) struct Reader;

impl Eyes for Reader {
    fn balance(&self, path: &str, s: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        oni_engine::measuring::measured(path, s)
    }

    fn kept_balance(&self, path: &str, s: &PipelineSettings) -> Option<oni_core::balance::Outcome> {
        oni_engine::measuring::kept(path, s)
    }

    fn white_point(&self, path: &str, s: &PipelineSettings) -> Option<f32> {
        oni_engine::measuring::white::read(path, s, true)
    }

    fn kept_white(&self, path: &str, s: &PipelineSettings) -> Option<f32> {
        oni_engine::measuring::white::kept(path, s)
    }
}

/// A stock's name as the screen lists it: a generic stock's in the app's language, a maker's as it sells it.
fn stock_name(k: &oni_settings::film::FilmStockKind) -> String {
    if k.generic { tr(k.display_name).to_string() } else { k.display_name.to_string() }
}

/// The name of the stock keyed `key`, none where no file defines it.
fn stock_named(key: &str) -> Option<String> {
    oni_settings::film::stocks().iter().find(|k| k.id == key).map(stock_name)
}

/// The photos of `folder` the engine reads, each RAW paired with its JPEG, in name order.
fn photos_in(folder: &Path) -> Done<Vec<String>> {
    let entries = std::fs::read_dir(folder).map_err(|e| failed(e.to_string()))?;
    let mut photos: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file() && oni_library::library::is_importable(p))
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    photos.sort();
    oni_engine::adobe_dng::superseded(&mut photos);
    oni_library::folders::paired(&mut photos, |p| oni_settings::sidecar::url_for(Path::new(p)).exists());
    Ok(photos)
}

/// The settings kept beside `path`, a new photo's when none is.
pub(crate) fn kept(path: &str) -> PipelineSettings {
    let file = Path::new(path);
    oni_settings::sidecar::read(file, oni_decode::decodes_via_mosaic(file)).map(|l| l.settings).unwrap_or_default()
}

/// The photo at `path` as its tile shows it, from its header and its sidecar alone.
fn frame_size(path: &str) -> Option<Extent> {
    let (w, h) = oni_decode::full_size(Path::new(path))?;
    let (width, height) = render::shown((w as f64, h as f64), &kept(path));
    Some(Extent { width, height })
}

pub(crate) fn name_of(path: &str) -> String {
    Path::new(path).file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// The roll a base is picked for, while the photo is a measured negative.
fn reference(s: &PipelineSettings) -> Option<&RollReference> {
    let negative = matches!(s.mode, ConversionMode::Negative | ConversionMode::Monochrome);
    s.roll_reference.as_ref().filter(|_| negative && s.sheet.is_none())
}

/// The settings the roll was measured from, which a pick reads on.
fn start(s: &PipelineSettings) -> PipelineSettings {
    let window = s.geometry.measure_window.unwrap_or(s.geometry.crop);
    let mut start = oni_measure::roll::start(s, s.mode, window, None, s.capture_stops);
    start.inverted_source = false;
    start.rgb_passes = s.rgb_passes.clone();
    start
}

/// The disc a base pick reads, in pixels of the measuring copy.
fn base_radius() -> f64 {
    oni_measure::pipette::radius(oni_measure::roll::BASE_RADIUS)
}

/// The bare film's light the window fractions `read` stand for on `start`, each channel's density undone through the
/// graduation and the pedestal, encoded on the sRGB curve as Prepare's frames show the negative.
fn swatch(read: [f32; 3], start: &PipelineSettings) -> Vec<u8> {
    use oni_settings::axis::{density_axis, graduation};
    let pedestal = density_axis::pedestal(start.density_ceiling);
    read.iter().map(|f| crate::srgb_code(10f32.powf(-graduation::value(*f, start.mode)) - pedestal)).collect()
}

/// What a base pick would read: the bare film's colour as sRGB codes, red, green and blue; whether its disc holds film
/// unevenly; the disc's radius as a fraction of the photo's shown width.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct BaseProbe {
    pub swatch: Vec<u8>,
    pub uneven: bool,
    pub radius: f64,
}

impl State {
    /// The bare film read at `x`, `y`, fractions of the photo shown from its top left, as a pick reads it: the disc,
    /// the roll it would rebase and the photo's settings.
    fn base_at(&mut self, x: f64, y: f64) -> Done<(oni_measure::pipette::Reading, RollReference, PipelineSettings)> {
        let (path, s) = (self.path()?, self.settings().clone());
        let scan = self.negative()?.full();
        let at = s.placing(scan).on_scan(Point::new(x, y));
        let measurer = oni_engine::measuring::measurer().ok_or_else(|| failed("The reader is not ready."))?;
        let r = reference(&s).ok_or_else(|| failed("This photo has no roll to pick a base for."))?.clone();
        let read = measurer
            .base_reading(&path, &start(&s), at, base_radius())
            .ok_or_else(|| failed(tr("Nothing could be read there: click inside the photo, on bare film.")))?;
        Ok((read, r, s))
    }

    /// The open photo developed on `s`, `side` on its long side, as the sRGB screen shows it.
    fn developed(&mut self, s: &PipelineSettings, side: u32) -> Done<Picture> {
        let negative = self.negative()?;
        let linear =
            self.engine.lock().map_err(|_| failed(tr("the render engine failed earlier")))?.render(&negative, s, Some(side as usize)).map_err(failed)?;
        let (w, h) = (linear.width, linear.height);
        Ok(Picture::of((render::encoded(&linear, &Params::new(Screen::Srgb, w as u32, h as u32, 0), 1), w, h)))
    }

    fn photo(&self) -> Done<Photo> {
        let index = self.open.ok_or_else(|| failed("No photo is open."))?;
        let s = self.settings();
        Ok(Photo {
            index: index as u32,
            name: name_of(&self.path()?),
            awaiting_base: reference(s).is_some_and(|r| r.awaiting_base),
            can_undo: self.store.can_undo(),
            can_redo: self.store.can_redo(),
            quarter_turns: s.geometry.quarter_turns.rem_euclid(4) as u32,
            mirrored: s.geometry.mirrored,
            has_base: reference(s).is_some(),
        })
    }

    /// The roll laid on every frame of it, the open photo balanced on the reading made for it, one step.
    fn lay_roll(&mut self, reference: &RollReference, step: &str) -> Done<()> {
        let path = self.path()?;
        let based = oni_core::balance::rebased(reference, self.settings());
        let outcome = Reader.kept_balance(&path, &based).or_else(|| Reader.balance(&path, &based));
        let default = Modes::current().balance;
        let followed = move |p: &str, s: PipelineSettings| {
            if p == path { oni_core::balance::opened(&s, outcome.as_ref(), default).unwrap_or(s) } else { s }
        };
        self.store.lay_base(reference, step, followed);
        // A write the disk refused is said, as the bar's commands say it.
        let flushed = self.store.flush();
        self.store.failure.take().or(flushed).map_or(Ok(()), |why| Err(failed(why)))
    }
}

#[uniffi::export]
impl Core {
    /// Opens the roll in `folder`, the one roll the phone holds; the photo open before is written and closed.
    pub fn open_roll(&self, folder: String) -> Done<Roll> {
        let mut st = self.lock();
        st.store.flush();
        st.store.close();
        let folder = PathBuf::from(folder);
        let photos = photos_in(&folder)?;
        st.store.set_archive_paths(photos.clone());
        let prepared: Vec<bool> = photos.iter().map(|p| oni_engine::prepare::prepared(p)).collect();
        let names = photos.iter().map(|p| name_of(p)).collect();
        *self.paths.lock().unwrap_or_else(|e| e.into_inner()) = photos.clone();
        (st.folder, st.photos, st.open, st.flat) = (Some(folder.clone()), photos, None, None);
        st.negatives.clear();
        self.screens.release();
        self.unlooked();
        let film = st.photos.iter().zip(&prepared).find(|(_, ready)| **ready).and_then(|(p, _)| Film::of(kept(p).mode));
        let stock = film.and(oni_library::folders::roll(&folder.to_string_lossy()).and_then(|f| f.stock));
        let stock_name = stock.as_deref().and_then(stock_named);
        Ok(Roll { name: name_of(&folder.to_string_lossy()), photos: names, prepared, refusal: refusal(&folder), film, stock, stock_name })
    }

    /// Why no sidecar can be written in the open roll's folder now, the system's own words; none when one can, or no
    /// roll is open.
    pub fn refusal(&self) -> Option<String> {
        let folder = self.lock().folder.clone()?;
        refusal(&folder)
    }

    /// The open roll's writes its folder refused, tried again once it takes one: none when every one landed, else the
    /// first refusal; while the folder still refuses, the system's words, nothing written.
    pub fn heal(&self) -> Option<String> {
        let mut st = self.lock();
        let folder = st.folder.clone()?;
        if let Some(words) = refusal(&folder) {
            return Some(words);
        }
        // The refusal said before is the one tried again, its words now its outcome's.
        st.store.failure = None;
        let retried = st.store.retry_unsaved(None);
        let flushed = st.store.flush();
        retried.or(flushed).or_else(|| st.store.failure.take())
    }

    /// The open roll's photos, by their index, whose roll still awaits its film base picked, as their sidecars hold it.
    pub fn awaiting(&self) -> Vec<u32> {
        let Some((_, _, settings)) = self.roll_settings() else {
            return Vec::new();
        };
        let waits = |s: &PipelineSettings| reference(s).is_some_and(|r| r.awaiting_base);
        settings.iter().enumerate().filter(|(_, s)| waits(s)).map(|(i, _)| i as u32).collect()
    }

    /// Why the last Prepare wrote no roll; none once it wrote one, or when the hand stopped it.
    pub fn prepare_failure(&self) -> Option<PrepareFailure> {
        self.prepare_failure.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Photo `index` of the strip, as developed once prepared, else as its file holds it: the gallery's tile, kept on
    /// disk and drawn again only once the photo's sidecar no longer depicts it, so a roll reopens on its tiles at once.
    pub fn thumbnail(&self, index: u32, _side: u32) -> Done<Picture> {
        let path = {
            let mut st = self.lock();
            if st.open == Some(index as usize) {
                st.store.flush();
            }
            st.photos.get(index as usize).cloned().ok_or_else(|| failed("No such photo."))?
        };
        let key = tile_key(&path);
        let (jpeg, tile) = oni_engine::thumbnails::drawn(&self.apart, &self.previews, &path, Screen::Srgb, 0, (&self.support, &key))
            .map_err(|_| failed(tr("The photo cannot be read.")))?;
        if let Some(jpeg) = jpeg
            && let Err(e) = oni_engine::thumbnails::persist(&self.support, &key, &jpeg)
        {
            oni_engine::timing::line(&format!("strip: a tile is not kept: {e}"));
        }
        Ok(Picture::of(tile))
    }

    /// Each photo's size as its tile shows it, cut and turned, in full-resolution pixels: read from its file's header and
    /// its sidecar, no pixel decoded, so the strip lays true-aspect tiles before any lands; none for a file unread.
    pub fn frame_sizes(&self) -> Vec<Option<Extent>> {
        let photos = self.lock().photos.clone();
        photos.iter().map(|p| frame_size(p)).collect()
    }

    /// The stocks a roll of `film` is prepared on, under their brands.
    pub fn stocks(&self, film: Film) -> Vec<Brand> {
        let mode = film.mode();
        let all = oni_settings::film::stocks();
        let takes = |i: &usize| all.get(*i).filter(|k| prepared_on(k.id, mode) == k.id).map(|k| Stock { key: k.id.to_string(), name: stock_name(k) });
        oni_engine::stocks::every_by_brand(None)
            .into_iter()
            .map(|(brand, list)| Brand { name: tr(brand).to_string(), stocks: list.iter().filter_map(takes).collect() })
            .filter(|b| !b.stocks.is_empty())
            .collect()
    }

    /// The stock a roll of `film` takes when none is chosen.
    pub fn default_stock(&self, film: Film) -> Option<String> {
        oni_settings::film::default_stock_id(film.mode()).map(str::to_string)
    }

    /// Photo `index` taken as the roll's flat-field, read as its mask and left out of the measure; none takes none.
    pub fn set_flat(&self, index: Option<u32>) -> Done<()> {
        let path = match index {
            None => {
                self.lock().flat = None;
                return Ok(());
            }
            Some(i) => self.lock().photos.get(i as usize).cloned().ok_or_else(|| failed("No such photo."))?,
        };
        let entry = oni_engine::flat_fields::load(&self.support, Path::new(&path), |p| masks::picture(&self.apart, p)).map_err(|f| failed(tr(f.message())))?;
        let flat = masks::chose(&FlatField::default(), MaskLine::Custom(entry.id));
        self.lock().flat = Some((index.unwrap_or_default() as usize, FlatField { amount: FlatField::default().amount, ..flat }));
        Ok(())
    }

    /// Photo `index` as Prepare reads it on `film`, through the flat-field, uninverted and whole, `side` on its long side;
    /// its glimpse kept on disk, which `prepare_glimpse` shows at once the next time.
    pub fn prepare_picture(&self, index: u32, film: Film, side: u32) -> Done<Picture> {
        let (path, s) = self.prepared_on(index, film)?;
        let side = side as usize;
        let sizing = move |_: (f64, f64), _: f64| side;
        let picture = oni_engine::thumbnails::framed(&self.apart, &self.previews, &path, &s.per_pixel_only(), &sizing, Screen::Srgb).map_err(failed)?;
        let (w, h) = glimpse_size(picture.1, picture.2);
        let kept = oni_engine::thumbnails::jpeg(&reduced(&picture.0, picture.1, picture.2, w, h), w, h)
            .ok_or_else(|| std::io::Error::other("no JPEG of the glimpse"))
            .and_then(|jpeg| oni_engine::thumbnails::persist(&self.support, &glimpse_key(&path, &s), &jpeg));
        if let Err(e) = kept {
            oni_engine::timing::line(&format!("prepare: a glimpse is not kept: {e}"));
        }
        Ok(Picture::of(picture))
    }

    /// Photo `index` as Prepare showed it last on `film` and the flat-field now chosen, else its strip tile while that
    /// shows its file unconverted; none otherwise. Read from the disk alone, no decode and no GPU, so a step opens on it.
    pub fn prepare_glimpse(&self, index: u32, film: Film) -> Option<Picture> {
        let (path, s) = self.prepared_on(index, film).ok()?;
        let screen = Screen::Srgb;
        let glimpse = oni_engine::thumbnails::load(&self.support, &glimpse_key(&path, &s), screen);
        glimpse.or_else(|| oni_engine::thumbnails::kept_scan(&self.support, &tile_key(&path), &kept(&path), screen)).map(Picture::of)
    }

    /// PREPARE ROLL: every photo but the flat-field measured on `film` and `stock` inside `window`, then written as one
    /// roll; the number of photos written. Blocks until done: `progress` counts it, `stop` ends it.
    pub fn prepare(&self, film: Film, stock: String, window: Window) -> Done<u32> {
        // An export counts its frames on the same counter: a Prepare waits for its end.
        if self.counter.exporting.load(Ordering::Acquire) {
            return Err(failed(tr("An export is running.")));
        }
        let mut st = self.lock();
        let folder = st.folder.clone().ok_or_else(|| failed("No roll is open."))?;
        let flat = st.flat.clone();
        let frames: Vec<String> = st.photos.iter().enumerate().filter(|(i, _)| flat.as_ref().is_none_or(|(f, _)| f != i)).map(|(_, p)| p.clone()).collect();
        st.store.flush();
        st.store.close();
        st.open = None;
        let failing = |kind, reason: String| {
            *self.prepare_failure.lock().unwrap_or_else(|e| e.into_inner()) = Some(PrepareFailure { kind, reason: reason.clone() });
            failed(reason)
        };
        *self.prepare_failure.lock().unwrap_or_else(|e| e.into_inner()) = None;
        self.counter.begin(frames.len());
        let asked = roll_measure::Asked {
            frames: frames.clone(),
            film: film.mode(),
            window: Rect { x: window.x, y: 1.0 - window.y - window.height, width: window.width, height: window.height },
            mask: flat.map(|(_, f)| f),
            stock: Some(stock.clone()),
            modes: Modes::current(),
            open: None,
        };
        let counter = &self.counter;
        let photos = st.photos.clone();
        let ended = roll_measure::measure_until(
            asked,
            &counter.stop,
            &counter.commit,
            &|_| counter.reading(),
            |landed| {
                if let Some(photo) = photos.iter().position(|p| p == landed.path) {
                    let voted = match landed.roll {
                        roll_measure::SoFar::Frames(_, voted) | roll_measure::SoFar::Slides(_, voted) => voted,
                    };
                    let negative = landed.tile.and_then(crate::shown);
                    counter.measured.lock().unwrap_or_else(|e| e.into_inner()).push(crate::Measured { photo: photo as u32, negative, voted });
                }
                counter.done.fetch_add(1, Ordering::Relaxed);
            },
            &|_, _| {},
        );
        let finish = |r| {
            counter.running.store(false, Ordering::Relaxed);
            r
        };
        let Some(written) = ended.written.filter(|w| !w.is_empty()) else {
            if ended.stopped {
                return finish(Err(failed(tr("Prepare the Roll was stopped."))));
            }
            let said = tr("No frame of this roll could be measured: the files could not be read, or the measuring window holds nothing to balance.");
            return finish(Err(failing(PrepareFault::Unmeasured, said.to_string())));
        };
        let roll = folder.clone();
        let folder = folder.to_string_lossy().into_owned();
        let before = oni_library::folders::roll(&folder);
        let mut after = before.clone().unwrap_or_else(|| oni_settings::Film::new(&oni_library::paths::name(&folder)));
        after.stock = Some(stock);
        let marker = Marker { folder, before, after: Some(after) };
        let count =
            st.store.land_roll(&written, Some(marker), None).map_err(|_| failing(PrepareFault::Unwritten, tr("The roll could not be written.").to_string()));
        let flushed = st.store.flush();
        st.negatives.clear();
        self.screens.release();
        // Prepare counts only once its frames read back prepared: a write the disk refused is said, never passed over.
        let refused = st.store.failure.take().or(flushed);
        let unread = written.iter().filter(|(p, _, _)| !oni_engine::prepare::prepared(p)).count();
        if unread > 0 {
            let why = refused.unwrap_or_else(|| "no sidecar reached the disk".into());
            return finish(Err(failing(PrepareFault::Unwritten, format!("{} {unread}/{}: {why}", tr("The roll could not be written."), written.len()))));
        }
        // Each frame's look as Prepare wrote it, which the strip's edited mark reads against.
        let mut record = Record::load(&self.support, &roll);
        record.prepared(written.iter().map(|(p, _, _)| (p.clone(), kept(p))));
        if let Err(e) = record.save(&self.support, &roll) {
            oni_engine::timing::line(&format!("prepare: the export record is not kept: {e}"));
        }
        finish(count.map(|c| c as u32))
    }

    /// Photo `index` as its file holds it, framed as the photo is and no longer than `side`: a RAW's own JPEG turned
    /// upright, any other file read small; what the editor shows until its render lands. None for a file carrying none.
    pub fn photo_preview(&self, index: u32, side: u32) -> Option<Picture> {
        let path = self.path_of(index)?;
        let preview = oni_engine::preview::preview(Path::new(&path), side.max(1) as usize, Screen::Srgb, &kept(&path).geometry);
        preview.map(Picture::of)
    }

    /// Where photo `index` will lie once `open_photo` opens it on the view shown now, read from its header and its
    /// sidecar: its preview is laid there, where its render lands. None for a file whose size is unread.
    pub fn placed(&self, index: u32) -> Option<crate::screen::Displayed> {
        let path = self.path_of(index)?;
        let s = kept(&path);
        let full = oni_decode::full_size(Path::new(&path)).map(|(w, h)| render::shown((w as f64, h as f64), &s));
        let keep = !reference(&s).is_some_and(|r| r.awaiting_base);
        self.screens.placed(index, full, crate::screen::Turn::of(&s), keep)
    }

    /// Photo `index` asked by the hand, ahead of its open: the work for any photo left is called off, its decodes with it.
    /// Never waits on a step under way, so it is asked as the hand moves.
    pub fn ask_photo(&self, index: u32) {
        self.screens.asking.ask(index);
    }

    /// Opens photo `index` of the roll, the photo asked last (asked now when none is), laying what the automatic modes
    /// read on it as it opens; another photo asked before or while it reads calls it off, nothing laid.
    pub fn open_photo(&self, index: u32) -> Done<Photo> {
        // An export yields to a photo opening, from the hand's tap to its first frame asked.
        let _opening = self.screens.viewing.opening();
        let asked = self.screens.asking.open(index);
        if asked.abandoned() {
            return Err(failed(tr("Another photo was asked.")));
        }
        let mut st = self.lock();
        // A refused open leaves the open photo asked, its frames painting on.
        let refused = |st: &State, why: String| {
            self.screens.asking.back(index, st.open.map(|o| o as u32));
            Err(failed(why))
        };
        let Some(path) = st.photos.get(index as usize).cloned() else { return refused(&st, "No such photo.".into()) };
        // A photo its roll has not measured opens nothing, as the studio's gallery keeps it.
        if !oni_engine::prepare::prepared(&path) {
            return refused(&st, "This photo is not prepared yet: prepare the roll first.".into());
        }
        st.store.flush();
        // A sidecar that cannot be read is said and the frame opens on its rest, as the studio's does.
        let unread = st.store.open(&path).err().map(|e| e.to_string());
        st.open = Some(index as usize);
        let opened = st.settings().clone();
        for a in oni_params::automations() {
            let s = st.settings().clone();
            let mut opening = a.opening(&Reader, &path, &s);
            if opening == Opening::Reads {
                // Read outside the lock and under the ask, so a photo asked since opens without waiting for this read.
                drop(st);
                let read = {
                    let _watched = crate::asked::Watched::by(&asked);
                    a.read(&Reader, &path, &s)
                };
                st = self.lock();
                if asked.abandoned() {
                    return Err(failed(tr("Another photo was asked.")));
                }
                // A step that closed the photo meanwhile (a Prepare) leaves it unopened, said so.
                if st.open != Some(index as usize) {
                    return refused(&st, tr("The roll changed while this photo opened.").into());
                }
                if read.is_none() {
                    continue;
                }
                opening = a.opening(&Reader, &path, st.settings());
            }
            if let Opening::Lays(next) = opening {
                st.store.lay_read_balance(&path, &next);
            }
        }
        // What the automatic modes laid on a photo no hand moved is still the roll's look, no edit.
        if *st.settings() != opened {
            let after = st.settings().clone();
            self.followed(&st, &[(path.clone(), opened)], |_| Some(after.clone()));
        }
        let i = index as usize;
        let around = [i + 1, i.wrapping_sub(1), i + 2, i.wrapping_sub(2)];
        let neighbours = around.iter().filter_map(|n| st.photos.get(*n).cloned()).collect();
        let photo = st.photo();
        // The size its header reads, so the view is laid before its first frame; a roll awaiting its base opens fitted.
        let s = st.settings();
        let full = oni_decode::full_size(Path::new(&path)).map(|(w, h)| oni_engine::render::shown((w as f64, h as f64), s));
        let (turn, keep) = (crate::screen::Turn::of(s), !reference(s).is_some_and(|r| r.awaiting_base));
        drop(st);
        self.opened(index, neighbours, full, turn, keep);
        if let Some(why) = unread {
            self.screens.refuse(why);
        }
        photo
    }

    /// Photo `index`, which its roll's Prepare left out, joined to the roll and opened: the roll's preparation and settings
    /// laid on it from the open photo, else the roll's first prepared one, its own look kept, written outside the undo.
    pub fn measure_photo(&self, index: u32) -> Done<Photo> {
        let (path, donor) = {
            let mut st = self.lock();
            let path = st.photos.get(index as usize).cloned().ok_or_else(|| failed(tr("This photo is no longer in the roll.")))?;
            if self.flat_field(&st) == Some(index as usize) {
                return Err(failed(tr("The light source photo is not measured with its roll.")));
            }
            st.store.flush();
            let open = st.path().ok().filter(|p| oni_engine::prepare::prepared(p)).map(|_| st.settings().clone());
            let first = || st.photos.iter().find(|p| oni_engine::prepare::prepared(p)).map(|p| kept(p));
            let donor = open.or_else(first).ok_or_else(|| failed(tr("No photo of this roll is prepared yet: prepare the roll first.")))?;
            (path, donor)
        };
        // Measured, the photo is the one asked.
        self.ask_photo(index);
        if !oni_engine::prepare::prepared(&path) {
            let file = Path::new(&path);
            let joined = |loaded: &PipelineSettings| oni_core::store::joining(&donor, &path, loaded).unwrap_or_else(|| loaded.clone());
            oni_settings::sidecar::update(file, oni_decode::decodes_via_mosaic(file), joined).map_err(|e| failed(e.to_string()))?;
        }
        self.open_photo(index)
    }

    /// The open photo's keys as they stand.
    pub fn photo(&self) -> Done<Photo> {
        self.lock().photo()
    }

    /// The bare film read at `x`, `y`, fractions of the photo shown from its top left, and the roll rebased on it.
    pub fn pick_base(&self, x: f64, y: f64) -> Done<Photo> {
        let mut st = self.lock();
        let (read, r, s) = st.base_at(x, y)?;
        let rebased = oni_measure::roll::rebased(&r, read.fractions, s.mode);
        self.laid_on_roll(&mut st, |st| st.lay_roll(&rebased, oni_i18n::marked("Pick the Film Base")))?;
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }

    /// What a pick at `x`, `y` would read, fractions of the photo shown from its top left, laid nowhere: the bare film's
    /// colour, whether the disc holds film unevenly (grain, dust or the image), and its radius; none where nothing reads.
    pub fn probe_base(&self, x: f64, y: f64) -> Option<BaseProbe> {
        let mut st = self.lock();
        let (read, _, s) = st.base_at(x, y).ok()?;
        let negative = st.negative().ok()?;
        let (full, shown) = (negative.full(), negative.shown(&s));
        // The disc's radius is in pixels of the measuring copy, its long side the scan's at most `MEASURE_SIDE`.
        let copy = oni_measure::reader::MEASURE_SIDE.min(full.0.max(full.1));
        let radius = base_radius() / copy * full.0.max(full.1) / shown.0.max(1.0);
        Some(BaseProbe { swatch: swatch(read.fractions, &start(&s)), uneven: read.spread > oni_measure::roll::BASE_UNEVEN, radius })
    }

    /// Skip: the roll goes on with the blacks its frames read.
    pub fn skip_base(&self) -> Done<Photo> {
        let mut st = self.lock();
        let r = reference(st.settings()).filter(|r| r.awaiting_base).map(|r| RollReference { awaiting_base: false, ..r.clone() });
        if let Some(r) = r {
            self.laid_on_roll(&mut st, |st| st.lay_roll(&r, oni_i18n::marked("Skip the Film Base")))?;
        }
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }

    /// The open photo developed, `side` on its long side; with `compare`, its reference before any edit.
    pub fn render(&self, side: u32, compare: bool) -> Done<Picture> {
        let mut st = self.lock();
        let s = if compare { oni_core::compare::reference(st.settings()) } else { st.settings().clone() };
        st.developed(&s, side)
    }

    /// The open photo developed with control `id` alone at rest, `side` on its long side: Compare's reference of that
    /// control; none where it already stands at rest.
    pub fn render_without(&self, side: u32, id: String) -> Done<Option<Picture>> {
        let p = oni_params::get(&id).ok_or_else(|| failed(format!("No parameter {id}.")))?;
        let mut st = self.lock();
        let Some(s) = p.rested(st.settings()) else { return Ok(None) };
        st.developed(&s, side).map(Some)
    }

    /// The open photo's size in full-resolution pixels, cut and turned as shown: a picture's zoom reaches 100 % at it.
    pub fn extent(&self) -> Done<Extent> {
        let mut st = self.lock();
        let (width, height) = st.negative()?.shown(st.settings());
        Ok(Extent { width, height })
    }

    /// The open photo turned by `quarters` quarter turns counter-clockwise, its frame with it.
    pub fn rotate(&self, quarters: i32) -> Done<Photo> {
        self.geometry(|g, image| g.rotate(i64::from(quarters), image))
    }

    /// The open photo flipped left to right, its frame with it.
    pub fn mirror(&self) -> Done<Photo> {
        self.geometry(|g, _| g.mirror())
    }

    /// The photos at `indices` written to the roll's `exports` folder on the sRGB screen, as JPEG or 16-bit TIFF;
    /// the files written. Blocks until done: `progress` counts it, `stop` ends it.
    /// The open photo decoded whole and laid on the GPU while the export is chosen: its file then starts rendering at
    /// once. The slot is held throughout, so an export of it waits for this one rather than decode it again.
    pub fn ready_export(&self) {
        let Some(path) = ({
            let st = self.lock();
            st.open.and_then(|i| st.photos.get(i).cloned())
        }) else {
            return;
        };
        let (slot, apart) = (self.laid.clone(), self.apart.clone());
        let _ = std::thread::Builder::new().name("export-ahead".into()).spawn(move || {
            let mut held = slot.lock().unwrap_or_else(|e| e.into_inner());
            let reading = render::Reading::of(&kept(&path));
            let path = PathBuf::from(path);
            if held.as_ref().is_some_and(|l| l.path == path && l.reading == reading) {
                return;
            }
            // The last photo's texture goes before this one's is made.
            *held = None;
            let laid = render::decode_full(&path, reading.clone()).and_then(|d| Ok((apart.upload(&d.linear)?, d.seed)));
            match laid {
                Ok((source, seed)) => *held = Some(crate::Laid { path, reading, source, seed }),
                Err(e) => oni_engine::timing::line(&format!("export ahead: {e}")),
            }
        });
    }

    /// The photos at `indices` written as JPEG or 16-bit TIFF on the sRGB screen to folder `to`, made if missing, else
    /// to the roll's `exports`; each photo's settings read once before its first file, the roll free meanwhile.
    pub fn export(&self, indices: Vec<u32>, jpeg: bool, to: Option<String>) -> Done<Exported> {
        let (folder, photos) = {
            let mut st = self.lock();
            st.store.flush();
            let folder = st.folder.clone().ok_or_else(|| failed("No roll is open."))?;
            (folder, indices.iter().filter_map(|i| st.photos.get(*i as usize).map(|p| (*i, p.clone()))).collect::<Vec<_>>())
        };
        let _exporting = Exporting::on(&self.counter);
        let to = to.map_or_else(|| folder.join("exports"), PathBuf::from);
        let began = std::time::Instant::now();
        let ended = |files, landed, stopped, failure, seconds, total| Exported {
            folder: to.to_string_lossy().into_owned(),
            files,
            photos: landed,
            stopped,
            failure,
            seconds,
            total,
        };
        // A folder refused before any photo is an export that wrote nothing, said as a write refused.
        if let Err(e) = std::fs::create_dir_all(&to) {
            let reason = format!("{}: {}", to.display(), system(&e));
            oni_engine::timing::line(&format!("export: the exports folder is refused: {}", system(&e)));
            let failure = ExportFailure { photo: None, writing: true, reason };
            return Ok(ended(Vec::new(), Vec::new(), false, Some(failure), vec![0.0; 4], began.elapsed().as_secs_f64()));
        }
        let settings = export_settings(jpeg);
        // The ledger of the files ONI exported: one the last export wrote is replaced, never another file.
        let mut ledger = Ledger::in_support(&self.support);
        let named: Vec<PathBuf> = photos.iter().map(|(_, p)| oni_export::destination(&to, Path::new(p), "", settings.format())).collect();
        let sources: Vec<PathBuf> = photos.iter().map(|(_, p)| PathBuf::from(p)).collect();
        let found = plan(&named, &sources, &ledger);
        // A name taken by a file ONI did not export is named around, the Finder way; an earlier export keeps its name.
        let destinations: Vec<PathBuf> =
            named.into_iter().zip(&found.clashes).zip(found.renamed()).map(|((own, clash), free)| if *clash == Clash::Export { own } else { free }).collect();
        let jobs: Vec<Job> = photos
            .iter()
            .zip(destinations)
            .map(|((_, p), destination)| Job {
                target: oni_engine::export::Target { path: PathBuf::from(p), settings: kept(p) },
                destination,
                metadata: oni_export::ExifMetadata::default(),
                typed: Default::default(),
            })
            .collect();
        self.counter.begin_on(jobs.len(), photos.iter().map(|(i, _)| *i).collect());
        let counter = &self.counter;
        let (mut written, mut landed) = (Vec::new(), Vec::new());
        // Each file is recorded as it lands, so a stop or a kill keeps the record of those already written.
        let mut record = Record::load(&self.support, &folder);
        let laid = |t: &oni_engine::export::Target| {
            let held = self.laid.lock().unwrap_or_else(|e| e.into_inner());
            held.as_ref().filter(|l| l.path == t.path && l.reading == render::Reading::of(&t.settings)).map(|l| (l.source.clone(), l.seed))
        };
        let (end, _) = oni_engine::export::batch::write_batch_streamed(
            &self.apart,
            &jobs,
            &settings,
            &mut ledger,
            true,
            &counter.stop,
            &|i, stage| {
                counter.reached(i, stage.into());
                // The photo the hand looks at renders first: each stage waits on the viewer, never past its bound.
                self.screens.viewing.yielded(YIELD);
            },
            &laid,
            |i| {
                counter.landed(i);
                let (job, (index, photo)) = (&jobs[i], &photos[i]);
                written.push(job.destination.to_string_lossy().into_owned());
                landed.push(*index);
                // The flat-field, never prepared, is never recorded.
                if oni_engine::prepare::prepared(photo) {
                    record.landed(photo, &job.destination, &job.target.settings, jpeg, now_ms());
                    if let Err(e) = record.save(&self.support, &folder) {
                        oni_engine::timing::line(&format!("export: the export record is not kept: {e}"));
                    }
                }
            },
        );
        counter.running.store(false, Ordering::Relaxed);
        let (seconds, total) = (counter.spent(), began.elapsed().as_secs_f64());
        let failure = match end {
            End::Failed(i, why) => Some(ExportFailure {
                photo: Some(photos[i].0),
                writing: matches!(why, Failure::Write(_)),
                reason: refused(&photos[i].1, &to, why),
            }),
            End::Stopped | End::Done => None,
        };
        let fault = failure.as_ref().map_or(String::new(), |f| format!(", ended on photo {:?}, writing {}", f.photo, f.writing));
        oni_engine::timing::line(&format!("export: {} of {} frames in {total:.1} s, stages {seconds:.1?}{fault}", written.len(), jobs.len()));
        Ok(ended(written, landed, matches!(end, End::Stopped), failure, seconds, total))
    }

    /// Each photo of the open roll as the strip marks it: edited since Prepare wrote it, and its export, current, stale
    /// or none, read from the phone's record and the files themselves.
    pub fn frames(&self) -> Vec<FrameMark> {
        let Some((folder, photos, settings)) = self.roll_settings() else { return Vec::new() };
        let record = Record::load(&self.support, &folder);
        photos.iter().zip(&settings).map(|(p, s)| record.mark(p, s)).collect()
    }

    /// The open roll's last export: when it ended, how many photos changed since and how many stand exported; none
    /// before its first file.
    pub fn export_record(&self) -> Option<ExportRecord> {
        let (folder, ..) = self.roll_settings()?;
        Record::load(&self.support, &folder).summary(&self.frames())
    }
}

impl Core {
    /// The open roll's folder, photos and each one's settings, the open photo's live.
    fn roll_settings(&self) -> Option<(PathBuf, Vec<String>, Vec<PipelineSettings>)> {
        let (folder, photos, open) = {
            let st = self.lock();
            let open = st.open.and_then(|i| st.photos.get(i).cloned()).map(|p| (p, st.settings().clone()));
            (st.folder.clone()?, st.photos.clone(), open)
        };
        let settings = kept_all(&photos, open.as_ref().map(|(p, s)| (p.as_str(), s)));
        Some((folder, photos, settings))
    }

    /// `photos`, each from the settings given, moved by an automatic step to what `after` reads: an untouched one
    /// takes its new look as Prepare's, so the step reads as no edit.
    fn followed(&self, st: &State, photos: &[(String, PipelineSettings)], after: impl Fn(&str) -> Option<PipelineSettings>) {
        let Some(folder) = st.folder.clone() else { return };
        let mut record = Record::load(&self.support, &folder);
        let moved = photos.iter().filter(|(p, before)| after(p).is_some_and(|a| record.followed(p, before, &a))).count();
        if moved > 0
            && let Err(e) = record.save(&self.support, &folder)
        {
            oni_engine::timing::line(&format!("the export record is not kept: {e}"));
        }
    }

    /// `lay` laying a roll on every frame of it, each untouched frame's new look taken as Prepare's.
    fn laid_on_roll(&self, st: &mut State, lay: impl FnOnce(&mut State) -> Done<()>) -> Done<()> {
        let open = st.open.and_then(|i| st.photos.get(i).cloned()).map(|p| (p, st.settings().clone()));
        let photos = st.photos.clone();
        let before = kept_all(&photos, open.as_ref().map(|(p, s)| (p.as_str(), s)));
        lay(st)?;
        let path = st.path().ok();
        let live = st.settings().clone();
        let pairs: Vec<(String, PipelineSettings)> = photos.into_iter().zip(before).collect();
        self.followed(st, &pairs, |p| Some(if path.as_deref() == Some(p) { live.clone() } else { kept(p) }));
        Ok(())
    }
}

/// The phone keeps no library and no fingerprint: a strip tile is named by its photo's path.
fn tile_key(path: &str) -> String {
    format!("phone-{:016x}", fnv(path.bytes()))
}

fn fnv(bytes: impl IntoIterator<Item = u8>) -> u64 {
    bytes.into_iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// A Prepare glimpse's name: its photo, its film, its flat-field, its turn and the reading of its decode, so any of them
/// changed finds none.
fn glimpse_key(path: &str, s: &PipelineSettings) -> String {
    let flat = s.flat_field.custom.as_deref().filter(|_| s.flat_field.mask == oni_settings::frame::FlatFieldMask::Custom).unwrap_or("");
    let turn = (s.geometry.quarter_turns.rem_euclid(4), s.geometry.mirrored);
    let said = format!("{path}\0{:?}\0{flat}\0{turn:?}\0{}", s.mode, render::Reading::of(s).stamp());
    format!("phone-glimpse-{:016x}", fnv(said.bytes()))
}

/// A glimpse's long side, in pixels.
const GLIMPSE: usize = 384;

/// A picture of `w` by `h` brought to `GLIMPSE` on its long side, its shape kept; a smaller one kept as it is.
fn glimpse_size(w: usize, h: usize) -> (usize, usize) {
    let long = w.max(h).max(1);
    if long <= GLIMPSE {
        return (w, h);
    }
    let side = |n: usize| ((n * GLIMPSE) as f64 / long as f64).round().max(1.0) as usize;
    (side(w), side(h))
}

/// RGBA `rgba` of `w` by `h` averaged over boxes into `sw` by `sh`.
fn reduced(rgba: &[u8], w: usize, h: usize, sw: usize, sh: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(sw * sh * 4);
    for y in 0..sh {
        let (y0, y1) = (y * h / sh, ((y + 1) * h / sh).max(y * h / sh + 1));
        for x in 0..sw {
            let (x0, x1) = (x * w / sw, ((x + 1) * w / sw).max(x * w / sw + 1));
            let mut sum = [0u32; 4];
            for row in y0..y1 {
                for p in rgba[(row * w + x0) * 4..(row * w + x1) * 4].chunks_exact(4) {
                    sum.iter_mut().zip(p).for_each(|(s, v)| *s += u32::from(*v));
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            out.extend(sum.map(|s| ((s + n / 2) / n) as u8));
        }
    }
    out
}

/// The longest an export's stage waits on the viewer's work.
const YIELD: std::time::Duration = std::time::Duration::from_secs(2);

/// The phone's export: the sRGB screen, as JPEG or 16-bit TIFF, the desktop's defaults beside.
pub(crate) fn export_settings(jpeg: bool) -> oni_export::Settings {
    let mut settings = oni_export::Settings::default();
    settings.set_space(oni_colour::Space::Srgb);
    settings.set_format(if jpeg { oni_export::Format::Jpeg } else { oni_export::Format::Tiff16 });
    settings
}

/// An export running, which a Prepare refuses to share the counter with, marked until it drops.
struct Exporting<'a>(&'a crate::Counter);

impl<'a> Exporting<'a> {
    fn on(counter: &'a crate::Counter) -> Exporting<'a> {
        counter.exporting.store(true, Ordering::Release);
        Exporting(counter)
    }
}

impl Drop for Exporting<'_> {
    fn drop(&mut self) {
        self.0.exporting.store(false, Ordering::Release);
    }
}

/// What stopped an export, in words the screen shows: the photo, the engine's reason, its kind, and for a write the
/// system's own refusal when the folder gives it again.
fn refused(photo: &str, to: &Path, why: Failure) -> String {
    let named = format!("{}: {why} [{why:?}]", name_of(photo));
    match (why, refusal(to)) {
        (Failure::Write(_), Some(words)) => format!("{named} {words}"),
        _ => named,
    }
}

impl Core {
    /// Photo `index`'s path and the settings Prepare reads it on with `film` and the flat-field chosen.
    fn prepared_on(&self, index: u32, film: Film) -> Done<(String, PipelineSettings)> {
        let (path, flat) = {
            let st = self.lock();
            (st.photos.get(index as usize).cloned().ok_or_else(|| failed("No such photo."))?, st.flat.clone())
        };
        let mut s = oni_engine::prepare::uncropped(&kept(&path)).carried(film.mode());
        if let Some((_, flat)) = flat {
            s.flat_field = flat;
        }
        Ok((path, s))
    }

    /// The roll's flat-field among its photos: the one Prepare takes now, else the one its prepared frames' mask was
    /// made from, by the name its mask keeps.
    pub(crate) fn flat_field(&self, st: &State) -> Option<usize> {
        if let Some((i, _)) = &st.flat {
            return Some(*i);
        }
        let donor = st.photos.iter().find(|p| oni_engine::prepare::prepared(p)).map(|p| kept(p))?;
        let custom = donor.flat_field.custom.filter(|_| donor.flat_field.mask == oni_settings::frame::FlatFieldMask::Custom)?;
        let name = oni_engine::flat_fields::entries(&self.support).into_iter().find(|e| e.id == custom)?.name;
        st.photos.iter().position(|p| Path::new(p).file_stem().is_some_and(|s| s.to_string_lossy() == name))
    }

    fn geometry(&self, turn: impl FnOnce(&mut oni_settings::frame::Geometry, (f64, f64))) -> Done<Photo> {
        let mut st = self.lock();
        let image = st.negative()?.full();
        let mut s = st.settings().clone();
        turn(&mut s.geometry, image);
        st.store.apply(oni_core::command::Command::Write(Box::new(s)));
        st.store.flush();
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }
}

impl Core {
    /// Photo `index`'s path, read without `state`.
    fn path_of(&self, index: u32) -> Option<String> {
        self.paths.lock().unwrap_or_else(|e| e.into_inner()).get(index as usize).cloned()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::exports::Mark;
    use std::sync::Arc;

    /// A roll folder of `photos` PNGs, `broken` among them written as no picture, and an engine on its own folders.
    pub(crate) fn roll(name: &str, photos: usize, broken: Option<usize>) -> Option<(PathBuf, Arc<Core>)> {
        let root = std::env::temp_dir().join(format!("oni-roll-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let folder = root.join("roll");
        std::fs::create_dir_all(&folder).unwrap();
        for i in 0..photos {
            let file = folder.join(format!("P{i}.png"));
            match broken == Some(i) {
                true => std::fs::write(&file, b"no picture").unwrap(),
                false => image::RgbImage::from_fn(64, 48, |x, y| image::Rgb([(x * 3) as u8, (y * 5) as u8, 90])).save(&file).unwrap(),
            }
        }
        let at = |n: &str| root.join(n).to_string_lossy().into_owned();
        let core = Core::new(at("support"), at("caches"), "en".into()).ok()?;
        core.open_roll(folder.to_string_lossy().into_owned()).ok()?;
        Some((root, core))
    }

    /// A roll of three negatives prepared on the default colour stock, none opened; none where nothing reads.
    pub(crate) fn prepared(name: &str) -> Option<(PathBuf, Arc<Core>)> {
        let (root, core) = roll(name, 0, None)?;
        let folder = root.join("roll");
        for i in 0..3u32 {
            let frame = image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(200 - (x + y + 30 * i) / 4) as u8, (140 - (x + 2 * y) / 8) as u8, (100 - y / 4) as u8]));
            frame.save(folder.join(format!("N{i}.png"))).unwrap();
        }
        core.open_roll(folder.to_string_lossy().into_owned()).ok()?;
        let stock = core.default_stock(Film::Colour)?;
        core.prepare(Film::Colour, stock, Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 }).ok()?;
        Some((root, core))
    }

    #[test]
    fn an_open_overtaken_before_its_reading_lands_lays_nothing_and_the_later_one_opens() {
        let Some((root, core)) = prepared("overtaken") else {
            return println!("SKIPPED the overtaken open: no device or nothing read");
        };
        let left = core.path_of(1).expect("a photo");
        let before = kept(&left);
        // A step holds the state: the open waits for it, and the photo asked meanwhile never waits on it.
        let opening = |asked: u32| {
            let held = core.lock();
            let first = std::thread::spawn({
                let core = core.clone();
                move || core.open_photo(1)
            });
            std::thread::sleep(std::time::Duration::from_millis(200));
            core.ask_photo(asked);
            drop(held);
            first.join().unwrap()
        };
        assert!(opening(2).is_err(), "overtaken, the first open is called off");
        assert_eq!(core.open_photo(2).expect("the later photo opens").index, 2);
        assert_eq!(kept(&left), before, "the photo left lays nothing");
        // Twin: the same photo asked again keeps its open running.
        core.ask_photo(1);
        assert_eq!(opening(1).expect("the photo still asked opens").index, 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_prepared_roll_names_its_stock_and_the_photos_awaiting_their_base() {
        let Some((root, core)) = prepared("stock") else {
            return println!("SKIPPED the stock: no device or nothing read");
        };
        let stock = core.default_stock(Film::Colour).expect("a stock");
        let roll = core.open_roll(root.join("roll").to_string_lossy().into_owned()).expect("the roll");
        let named = oni_settings::film::stocks().iter().find(|k| k.id == stock).map(stock_name);
        assert_eq!(roll.stock.as_deref(), Some(stock.as_str()));
        assert!(roll.stock_name.is_some());
        assert_eq!(roll.stock_name, named);
        assert_eq!(core.awaiting(), vec![0, 1, 2], "a negative roll waits on its film base");
        core.open_photo(1).expect("a prepared photo");
        core.skip_base().expect("the roll goes on");
        // Twin: the base skipped is the roll's, so no photo waits any more.
        assert!(core.awaiting().is_empty());
        assert_eq!(core.prepare_failure(), None, "a roll written is no failure");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_photo_s_preview_lies_where_its_render_will_and_stands_as_it_does() {
        let Some((root, core)) = prepared("placed") else {
            return println!("SKIPPED the place: no device or nothing read");
        };
        core.stage(1080, 1920);
        let placed = core.placed(1).expect("a place read before the open");
        core.open_photo(1).expect("a prepared photo");
        assert_eq!(core.displayed(), Some(placed), "the preview lies where the render lands");
        let shape = |d: crate::screen::Displayed| (d.photo.right - d.photo.left) / (d.photo.bottom - d.photo.top);
        let preview = core.photo_preview(1, 120).expect("a frame read small");
        assert!((f64::from(preview.width) / f64::from(preview.height) - shape(placed)).abs() < 0.02);
        // Turned a quarter and left, the photo is placed and previewed upright the other way.
        core.rotate(1).expect("a turn");
        core.ask_photo(0);
        core.open_photo(0).expect("another photo");
        let turned = core.placed(1).expect("a place");
        assert!(shape(turned) < 1.0 && shape(placed) > 1.0, "the place turns with the photo");
        let preview = core.photo_preview(1, 120).expect("a frame read small");
        assert!(preview.height > preview.width, "the preview turns with it");
        core.ask_photo(1);
        core.open_photo(1).expect("back");
        assert_eq!(core.displayed(), Some(turned));
        // Twin: the place read before the turn no longer matches.
        assert_ne!(core.displayed(), Some(placed));
        assert!(core.placed(9).is_none() && core.photo_preview(9, 120).is_none(), "no photo, no place");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_roll_never_prepared_has_no_stock_and_awaits_nothing() {
        let Some((root, core)) = roll("unprepared", 2, None) else {
            return println!("SKIPPED the roll: no device");
        };
        let roll = core.open_roll(root.join("roll").to_string_lossy().into_owned()).expect("the roll");
        assert_eq!((roll.stock, roll.stock_name), (None, None));
        assert!(core.awaiting().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_prepare_that_measured_nothing_says_so_in_kind() {
        let Some((root, core)) = roll("unmeasured", 1, Some(0)) else {
            return println!("SKIPPED the prepare: no device");
        };
        let stock = core.default_stock(Film::Colour).expect("a stock");
        let window = Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 };
        assert!(core.prepare(Film::Colour, stock.clone(), window).is_err());
        let failure = core.prepare_failure().expect("a failure");
        assert_eq!(failure.kind, PrepareFault::Unmeasured, "{}", failure.reason);
        // Twin: a roll that reads is written, and the failure goes with the next Prepare.
        image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(200 - (x + y) / 4) as u8, (140 - (x + 2 * y) / 8) as u8, (100 - y / 4) as u8]))
            .save(root.join("roll").join("P1.png"))
            .unwrap();
        core.open_roll(root.join("roll").to_string_lossy().into_owned()).expect("the roll");
        if core.prepare(Film::Colour, stock, window).is_ok() {
            assert_eq!(core.prepare_failure(), None);
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_open_roll_s_folder_says_when_it_refuses_a_sidecar() {
        let Some((root, core)) = roll("refusal", 1, None) else {
            return println!("SKIPPED the refusal: no device");
        };
        assert_eq!(core.refusal(), None, "a folder that takes a sidecar");
        // A file where the folder stood refuses every write, root or not.
        let folder = root.join("roll");
        std::fs::remove_dir_all(&folder).unwrap();
        std::fs::write(&folder, b"in the way").unwrap();
        assert!(core.refusal().is_some());
        let _ = std::fs::remove_dir_all(&root);
        // Twin: no roll open, nothing is probed.
        let Some((root, core)) = roll("refusal-none", 0, None) else {
            return;
        };
        core.lock().folder = None;
        assert_eq!(core.refusal(), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_exports_folder_refused_is_an_export_that_wrote_nothing() {
        let Some((root, core)) = roll("refused", 1, None) else { return println!("SKIPPED the export: no device") };
        // A file where the folder should be refuses it, as a read-only roll would, root or not.
        std::fs::write(root.join("roll").join("exports"), b"in the way").unwrap();
        let exported = core.export(vec![0], true, None).expect("an export that says its failure");
        let failure = exported.failure.expect("a failure");
        assert_eq!((failure.photo, failure.writing), (None, true));
        assert!(exported.files.is_empty() && exported.photos.is_empty() && !exported.stopped);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_photo_that_cannot_be_read_ends_the_export_its_files_before_kept() {
        let Some((root, core)) = roll("unread", 3, Some(1)) else { return println!("SKIPPED the export: no device") };
        let exported = core.export(vec![0, 1, 2], true, None).expect("an export that says its failure");
        let failure = exported.failure.clone().expect("a failure");
        assert_eq!((failure.photo, failure.writing), (Some(1), false), "{}", failure.reason);
        assert_eq!(exported.files.len(), exported.photos.len());
        assert_eq!(exported.photos.first(), Some(&0), "the first photo's file kept");
        assert!(Path::new(&exported.files[0]).exists());
        for (file, photo) in exported.files.iter().zip(&exported.photos) {
            assert!(file.contains(&format!("P{photo}")), "{file} is photo {photo}'s");
        }
        // Twin: the broken photo has no file.
        assert!(!exported.photos.contains(&1));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_export_runs_on_the_settings_it_read_first_the_roll_free_meanwhile() {
        let Some((root, core)) = prepared("snapshot") else { return println!("SKIPPED the snapshot: no device or nothing read") };
        let (tx, rx) = std::sync::mpsc::channel();
        let exporting = core.clone();
        std::thread::spawn(move || {
            let _ = tx.send(exporting.export(vec![0, 1, 2], true, None));
        });
        let since = std::time::Instant::now();
        while !core.counter.running.load(Ordering::Relaxed) {
            assert!(since.elapsed().as_secs() < 30, "the export began");
            std::thread::yield_now();
        }
        // The roll held throughout and the last frame's sidecar rewritten under its feet.
        let held = core.lock();
        let last = root.join("roll").join("N2.png");
        let exposure = oni_params::get("lighting.exposure").and_then(oni_params::Param::slider).unwrap().knob;
        oni_settings::sidecar::update(&last, false, |s| exposure.set(s, exposure.get(s) + 1.0)).expect("a rewrite");
        let exported = rx.recv_timeout(std::time::Duration::from_secs(60)).expect("no frame waits on the roll").expect("an export");
        drop(held);
        assert_eq!(exported.files.len(), 3);
        let marks: Vec<Mark> = core.frames().iter().map(|m| m.export).collect();
        assert_eq!(marks, vec![Mark::Current, Mark::Current, Mark::Stale], "the last frame written as it stood first");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_prepare_waits_for_an_export_s_end() {
        let Some((root, core)) = roll("exporting", 1, None) else { return println!("SKIPPED the refusal: no device") };
        let stock = core.default_stock(Film::Colour).expect("a stock");
        let window = Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 };
        {
            let _running = Exporting::on(&core.counter);
            let refused = core.prepare(Film::Colour, stock.clone(), window).err().map(|e| e.to_string());
            assert!(refused.is_some_and(|r| r.contains(tr("An export is running."))));
        }
        // Twin: the export ended, the Prepare runs, whatever it then reads.
        let ran = core.prepare(Film::Colour, stock, window).err().map(|e| e.to_string());
        assert!(!ran.is_some_and(|r| r.contains(tr("An export is running."))));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_photo_its_prepare_left_out_joins_its_roll_its_own_look_kept() {
        let Some((root, core)) = prepared("measure") else { return println!("SKIPPED the measure: no device or nothing read") };
        let folder = root.join("roll");
        let late = folder.join("N3.png");
        image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(190 - (x + y) / 4) as u8, (130 - (x + 2 * y) / 8) as u8, (95 - y / 4) as u8])).save(&late).unwrap();
        let exposure = oni_params::get("lighting.exposure").and_then(oni_params::Param::slider).unwrap().knob;
        oni_settings::sidecar::update(&late, false, |s| exposure.set(s, 0.7)).expect("its own look");
        core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
        assert!(core.open_photo(3).is_err(), "never measured, it opens nothing");
        let mark = core.lock().store.history().undo_mark();
        let photo = core.measure_photo(3).expect("a photo joined");
        assert_eq!(photo.index, 3);
        let (joined, first) = (kept(&late.to_string_lossy()), kept(&folder.join("N0.png").to_string_lossy()));
        assert!(oni_engine::prepare::prepared(&late.to_string_lossy()));
        assert_eq!(joined.roll_reference.as_ref().map(|r| r.id), first.roll_reference.as_ref().map(|r| r.id));
        assert_eq!(exposure.get(&joined), 0.7, "its own look");
        assert_eq!(core.lock().store.history().undo_mark(), mark, "written outside the undo");
        // Twin: a photo past the roll, the flat-field and a roll never prepared are refused.
        assert!(core.measure_photo(9).is_err());
        core.set_flat(Some(3)).expect("a flat-field");
        assert!(core.measure_photo(3).is_err());
        let Some((bare, untouched)) = roll("measure-none", 2, None) else { return };
        assert!(untouched.measure_photo(0).is_err());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&bare);
    }

    #[test]
    fn a_roll_heals_once_its_folder_takes_its_writes_again() {
        let Some((root, core)) = roll("heal", 1, None) else { return println!("SKIPPED the heal: no device") };
        let path = opened(&core, &root);
        // A folder where the probe and the sidecar go refuses both, root or not.
        let (probe, sidecar) = (root.join("roll").join(".oni-write-check.json"), oni_settings::sidecar::url_for(Path::new(&path)));
        std::fs::create_dir_all(&probe).unwrap();
        std::fs::create_dir_all(&sidecar).unwrap();
        core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
        core.flush();
        assert!(core.heal().is_some(), "the folder still refuses");
        assert!(sidecar.is_dir(), "nothing written");
        std::fs::remove_dir_all(&probe).unwrap();
        std::fs::remove_dir_all(&sidecar).unwrap();
        assert_eq!(core.heal(), None);
        let exposure = oni_params::get("lighting.exposure").and_then(oni_params::Param::slider).unwrap().knob;
        // Twin: the edit the folder refused is the one written.
        assert_ne!(exposure.get(&kept(&path)), exposure.get(&PipelineSettings::default()));
        assert_eq!(exposure.get(&kept(&path)), exposure.get(core.lock().settings()));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_prepare_step_opens_on_its_glimpse_else_on_the_strip_s_scan() {
        let Some((root, core)) = roll("glimpse", 2, None) else { return println!("SKIPPED the glimpse: no device") };
        let folder = root.join("roll");
        image::RgbImage::from_fn(800, 500, |x, y| image::Rgb([(x / 4) as u8, (y / 2) as u8, 90])).save(folder.join("P1.png")).unwrap();
        assert!(core.prepare_glimpse(0, Film::Colour).is_none(), "nothing kept yet");
        core.thumbnail(0, 0).expect("a tile");
        let scan = core.prepare_glimpse(0, Film::Colour).expect("the strip's scan");
        assert_eq!((scan.width, scan.height), (64, 48));
        let picture = core.prepare_picture(1, Film::Colour, 1000).expect("Prepare's picture");
        let glimpse = core.prepare_glimpse(1, Film::Colour).expect("its glimpse");
        assert_eq!(glimpse.width.max(glimpse.height), 384);
        let shape = |p: &Picture| f64::from(p.width) / f64::from(p.height);
        assert!((shape(&glimpse) / shape(&picture) - 1.0).abs() < 0.01, "{}x{} of {}x{}", glimpse.width, glimpse.height, picture.width, picture.height);
        // Another flat-field finds no glimpse, and photo 1 has no strip tile to stand in.
        core.set_flat(Some(0)).expect("a flat-field");
        assert!(core.prepare_glimpse(1, Film::Colour).is_none());
        core.set_flat(None).expect("no flat-field");
        assert!(core.prepare_glimpse(1, Film::Colour).is_some());
        // Twin: a sidecar turning photo 0 refuses the scan its tile shows unturned.
        oni_settings::sidecar::update(&folder.join("P0.png"), false, |s| {
            let mut out = s.clone();
            out.geometry.rotate(1, (64.0, 48.0));
            out
        })
        .expect("a turn");
        assert!(core.prepare_glimpse(0, Film::Colour).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Photo 0 of the roll opened as the editor holds it, whether or not a Prepare wrote it.
    pub(crate) fn opened(core: &Core, root: &Path) -> String {
        let path = root.join("roll").join("P0.png").to_string_lossy().into_owned();
        let mut st = core.lock();
        st.store.open(&path).unwrap();
        st.open = Some(0);
        path
    }

    #[test]
    fn a_comparison_without_a_control_records_and_writes_nothing() {
        let Some((root, core)) = roll("without", 1, None) else { return println!("SKIPPED the comparison: no device") };
        let path = opened(&core, &root);
        core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
        core.flush();
        let sidecar = || std::fs::read(oni_settings::sidecar::url_for(Path::new(&path))).ok();
        let (mark, written) = (core.lock().store.history().undo_mark(), sidecar());
        assert!(written.is_some());
        assert!(core.compare_without(Some("lighting.exposure".into())));
        core.compare(1.0);
        core.flush();
        assert_eq!(core.lock().store.history().undo_mark(), mark, "no step");
        assert_eq!(sidecar(), written, "no write");
        // Twin: a control at rest lays nothing.
        assert!(!core.compare_without(Some("colour.tint".into())));
        assert!(core.render_without(64, "colour.tint".into()).expect("a render").is_none());
        assert!(core.render_without(64, "lighting.exposure".into()).expect("a render").is_some());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A probe reads the bare film a pick would, its colour as the negative shows it, even on the film and uneven across
    /// the image's edge, and lays nothing.
    #[test]
    fn a_probe_reads_the_bare_film_a_pick_lays_and_lays_nothing() {
        let Some((root, core)) = roll("probe", 0, None) else { return println!("SKIPPED the probe: no device") };
        let folder = root.join("roll");
        // An orange mask's bare film down the left fifth, the frame's image beside it.
        let film = [214u8, 140, 96];
        for i in 0..3u32 {
            let frame = image::RgbImage::from_fn(300, 200, |x, y| match x < 60 {
                true => image::Rgb(film),
                false => image::Rgb([(180 - (x + y + 30 * i) / 4) as u8, (120 - (x + 2 * y) / 8) as u8, (90 - y / 4) as u8]),
            });
            frame.save(folder.join(format!("N{i}.png"))).unwrap();
        }
        core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
        let stock = core.default_stock(Film::Colour).expect("a stock");
        let window = Window { x: 0.25, y: 0.1, width: 0.7, height: 0.8 };
        let Ok(count) = core.prepare(Film::Colour, stock, window) else { return println!("SKIPPED the probe: the roll reads nothing") };
        assert_eq!(count, 3);
        let photo = core.open_photo(0).expect("a prepared photo");
        assert!(photo.awaiting_base);
        let mark = core.lock().store.history().undo_mark();
        let probe = core.probe_base(0.1, 0.5).expect("bare film read");
        assert!(!probe.uneven);
        assert!(probe.swatch.iter().zip(film).all(|(s, f)| s.abs_diff(f) <= 3), "{:?} for {film:?}", probe.swatch);
        assert!(probe.radius > 0.0 && probe.radius < 0.05, "{}", probe.radius);
        assert_eq!(core.lock().store.history().undo_mark(), mark, "a probe records no step");
        assert!(core.photo().expect("the photo").awaiting_base, "a probe lays no base");
        // Twin: across the edge between film and image the disc reads uneven.
        assert!(core.probe_base(0.2, 0.5).expect("a read").uneven);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The strip's marks through a roll's life: prepared and opened untouched, its base picked, edited, exported, edited
    /// since.
    #[test]
    fn a_frame_is_edited_only_by_a_hand_and_its_export_goes_stale_with_it() {
        let Some((root, core)) = roll("marks", 0, None) else { return println!("SKIPPED the marks: no device") };
        let folder = root.join("roll");
        for i in 0..3u32 {
            let frame = image::RgbImage::from_fn(300, 200, |x, y| image::Rgb([(200 - (x + y + 30 * i) / 4) as u8, (140 - (x + 2 * y) / 8) as u8, (100 - y / 4) as u8]));
            frame.save(folder.join(format!("N{i}.png"))).unwrap();
        }
        core.open_roll(folder.to_string_lossy().into_owned()).expect("the roll");
        let stock = core.default_stock(Film::Colour).expect("a stock");
        let Ok(_) = core.prepare(Film::Colour, stock, Window { x: 0.1, y: 0.1, width: 0.8, height: 0.8 }) else {
            return println!("SKIPPED the marks: the roll reads nothing");
        };
        let untouched = |marks: &[FrameMark]| marks.iter().all(|f| !f.edited && f.export == Mark::None);
        core.open_photo(0).expect("a prepared photo");
        assert!(untouched(&core.frames()), "what opening lays is no edit");
        core.skip_base().expect("the roll goes on");
        assert!(untouched(&core.frames()), "a base skipped is the roll's, no edit");
        core.set_slider("lighting.exposure".into(), 0.8).expect("a slider");
        let marks = core.frames();
        assert!(marks[0].edited && !marks[1].edited, "{marks:?}");
        assert_eq!(core.export_record(), None);
        let exported = core.export(vec![0], true, None).expect("an export");
        assert_eq!(exported.photos, vec![0]);
        assert_eq!(core.frames()[0], FrameMark { edited: true, export: Mark::Current, jpeg: Some(true) });
        // Twin: edited since its export, the file stands for another look.
        core.set_slider("lighting.exposure".into(), 0.3).expect("a slider");
        assert_eq!(core.frames()[0].export, Mark::Stale);
        assert_eq!(core.export_record().map(|r| (r.changed, r.exported)), Some((1, 1)));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A burst of quarter turns that ends where it began is no step; one that ends turned is one.
    #[test]
    fn four_quarter_turns_in_one_gesture_record_no_step() {
        let Some((root, core)) = roll("turns", 1, None) else { return println!("SKIPPED the turns: no device") };
        let path = root.join("roll").join("P0.png").to_string_lossy().into_owned();
        let turned = |quarters: usize| {
            let mut st = core.lock();
            st.store.open(&path).unwrap();
            st.store.hold();
            for _ in 0..quarters {
                let mut s = st.settings().clone();
                s.geometry.rotate(1, (64.0, 48.0));
                st.store.apply(oni_core::command::Command::Write(Box::new(s)));
            }
            st.store.release();
            let undo = st.store.can_undo();
            st.store.close();
            undo
        };
        assert!(!turned(4));
        // Twin: a burst of three turns is a step.
        assert!(turned(3));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A tile's size is its file's header turned and cut as its sidecar says, read without decoding.
    #[test]
    fn a_frame_s_size_is_its_header_s_turned_by_its_sidecar() {
        let root = std::env::temp_dir().join(format!("oni-frame-size-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let (plain, turned) = (root.join("Plain.png"), root.join("Turned.png"));
        for file in [&plain, &turned] {
            image::RgbImage::new(6, 4).save(file).unwrap();
        }
        let mut s = PipelineSettings::default();
        s.geometry.quarter_turns = 1;
        oni_settings::sidecar::write(&s, &turned, Default::default()).unwrap();
        let size = |p: &Path| frame_size(&p.to_string_lossy()).map(|e| (e.width, e.height));
        assert_eq!(size(&plain), Some((6.0, 4.0)));
        assert_eq!(size(&turned), Some((4.0, 6.0)));
        // Twin: the header alone, the sidecar's turn left out, reads the turned photo on its side.
        let header = oni_decode::full_size(&turned).map(|(w, h)| (w as f64, h as f64));
        assert_ne!(header, size(&turned));
        assert_eq!(size(&root.join("Missing.png")), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
