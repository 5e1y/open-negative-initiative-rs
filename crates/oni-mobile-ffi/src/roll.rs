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
        (st.folder, st.photos, st.open, st.flat) = (Some(folder.clone()), photos, None, None);
        st.negatives.clear();
        self.screens.release();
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
        // The phone keeps no library and no fingerprint: a tile is named by its photo's path.
        let key = format!("phone-{:016x}", path.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)));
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

    /// Photo `index` as Prepare reads it on `film`, through the flat-field, uninverted and whole, `side` on its long side.
    pub fn prepare_picture(&self, index: u32, film: Film, side: u32) -> Done<Picture> {
        let (path, flat) = {
            let st = self.lock();
            (st.photos.get(index as usize).cloned().ok_or_else(|| failed("No such photo."))?, st.flat.clone())
        };
        let mut s = oni_engine::prepare::uncropped(&kept(&path)).carried(film.mode());
        if let Some((_, flat)) = flat {
            s.flat_field = flat;
        }
        let side = side as usize;
        let sizing = move |_: (f64, f64), _: f64| side;
        oni_engine::thumbnails::framed(&self.apart, &self.previews, &path, &s.per_pixel_only(), &sizing, Screen::Srgb).map(Picture::of).map_err(failed)
    }

    /// PREPARE ROLL: every photo but the flat-field measured on `film` and `stock` inside `window`, then written as one
    /// roll; the number of photos written. Blocks until done: `progress` counts it, `stop` ends it.
    pub fn prepare(&self, film: Film, stock: String, window: Window) -> Done<u32> {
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

    /// Opens photo `index` of the roll, laying what the automatic modes read on it as it opens.
    pub fn open_photo(&self, index: u32) -> Done<Photo> {
        let mut st = self.lock();
        let path = st.photos.get(index as usize).cloned().ok_or_else(|| failed("No such photo."))?;
        // A photo its roll has not measured opens nothing, as the studio's gallery keeps it.
        if !oni_engine::prepare::prepared(&path) {
            return Err(failed("This photo is not prepared yet: prepare the roll first."));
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
                if a.read(&Reader, &path, &s).is_none() {
                    continue;
                }
                opening = a.opening(&Reader, &path, &s);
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
        drop(st);
        self.opened(index, neighbours);
        if let Some(why) = unread {
            self.screens.refuse(why);
        }
        photo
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

    /// The open photo turned by `quarters` quarter turns clockwise, its frame with it.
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

    pub fn export(&self, indices: Vec<u32>, jpeg: bool) -> Done<Exported> {
        let (folder, photos) = {
            let mut st = self.lock();
            st.store.flush();
            let folder = st.folder.clone().ok_or_else(|| failed("No roll is open."))?;
            (folder, indices.iter().filter_map(|i| st.photos.get(*i as usize).map(|p| (*i, p.clone()))).collect::<Vec<_>>())
        };
        let to = folder.join("exports");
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
        let mut settings = oni_export::Settings::default();
        settings.set_space(oni_colour::Space::Srgb);
        settings.set_format(if jpeg { oni_export::Format::Jpeg } else { oni_export::Format::Tiff16 });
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
            &|i, stage| counter.reached(i, stage.into()),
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
        let exported = core.export(vec![0], true).expect("an export that says its failure");
        let failure = exported.failure.expect("a failure");
        assert_eq!((failure.photo, failure.writing), (None, true));
        assert!(exported.files.is_empty() && exported.photos.is_empty() && !exported.stopped);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_photo_that_cannot_be_read_ends_the_export_its_files_before_kept() {
        let Some((root, core)) = roll("unread", 3, Some(1)) else { return println!("SKIPPED the export: no device") };
        let exported = core.export(vec![0, 1, 2], true).expect("an export that says its failure");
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
        let exported = core.export(vec![0], true).expect("an export");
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
