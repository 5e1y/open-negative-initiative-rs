//! A roll on the phone: its photos, its Prepare, the film base, the open photo's render and the roll's export.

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

/// How an export ended: the folder written and each file in it, `stopped` when the hand ended it first.
#[derive(uniffi::Record)]
pub struct Exported {
    pub folder: String,
    pub files: Vec<String>,
    pub stopped: bool,
    /// Seconds spent decoding, rendering, encoding and writing, summed over the frames, which overlap in a roll.
    pub seconds: Vec<f64>,
    /// Seconds from the press to the last file.
    pub total: f64,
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

fn name_of(path: &str) -> String {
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

impl State {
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
        Ok(Roll { name: name_of(&folder.to_string_lossy()), photos: names, prepared, refusal: refusal(&folder), film, stock })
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
        let named = |k: &oni_settings::film::FilmStockKind| {
            if k.generic { tr(k.display_name).to_string() } else { k.display_name.to_string() }
        };
        let takes = |i: &usize| all.get(*i).filter(|k| prepared_on(k.id, mode) == k.id).map(|k| Stock { key: k.id.to_string(), name: named(k) });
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
        let ended = roll_measure::measure(
            asked,
            &counter.stop,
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
            let said = if ended.stopped {
                tr("Prepare the Roll was stopped.")
            } else {
                tr("No frame of this roll could be measured: the files could not be read, or the measuring window holds nothing to balance.")
            };
            return finish(Err(failed(said)));
        };
        let folder = folder.to_string_lossy().into_owned();
        let before = oni_library::folders::roll(&folder);
        let mut after = before.clone().unwrap_or_else(|| oni_settings::Film::new(&oni_library::paths::name(&folder)));
        after.stock = Some(stock);
        let marker = Marker { folder, before, after: Some(after) };
        let count = st.store.land_roll(&written, Some(marker), None).map_err(|_| failed(tr("The roll could not be written.")));
        let flushed = st.store.flush();
        st.negatives.clear();
        self.screens.release();
        // Prepare counts only once its frames read back prepared: a write the disk refused is said, never passed over.
        let refused = st.store.failure.take().or(flushed);
        let unread = written.iter().filter(|(p, _, _)| !oni_engine::prepare::prepared(p)).count();
        if unread > 0 {
            let why = refused.unwrap_or_else(|| "no sidecar reached the disk".into());
            return finish(Err(failed(format!("{} {unread}/{}: {why}", tr("The roll could not be written."), written.len()))));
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
        let (path, s) = (st.path()?, st.settings().clone());
        let scan = st.negative()?.full();
        let at = s.placing(scan).on_scan(Point::new(x, y));
        let radius = oni_measure::pipette::radius(oni_measure::roll::BASE_RADIUS);
        let measurer = oni_engine::measuring::measurer().ok_or_else(|| failed("The reader is not ready."))?;
        let r = reference(&s).ok_or_else(|| failed("This photo has no roll to pick a base for."))?;
        let base =
            measurer.base(&path, &start(&s), at, radius).ok_or_else(|| failed(tr("Nothing could be read there: click inside the photo, on bare film.")))?;
        let rebased = oni_measure::roll::rebased(r, base, s.mode);
        st.lay_roll(&rebased, oni_i18n::marked("Pick the Film Base"))?;
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }

    /// Skip: the roll goes on with the blacks its frames read.
    pub fn skip_base(&self) -> Done<Photo> {
        let mut st = self.lock();
        let r = reference(st.settings()).filter(|r| r.awaiting_base).map(|r| RollReference { awaiting_base: false, ..r.clone() });
        if let Some(r) = r {
            st.lay_roll(&r, oni_i18n::marked("Skip the Film Base"))?;
        }
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }

    /// The open photo developed, `side` on its long side; with `compare`, its reference before any edit.
    pub fn render(&self, side: u32, compare: bool) -> Done<Picture> {
        let mut st = self.lock();
        let negative = st.negative()?;
        let s = if compare { oni_core::compare::reference(st.settings()) } else { st.settings().clone() };
        let linear =
            st.engine.lock().map_err(|_| failed(tr("the render engine failed earlier")))?.render(&negative, &s, Some(side as usize)).map_err(failed)?;
        let (w, h) = (linear.width, linear.height);
        Ok(Picture::of((render::encoded(&linear, &Params::new(Screen::Srgb, w as u32, h as u32, 0), 1), w, h)))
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
        let (folder, paths) = {
            let mut st = self.lock();
            st.store.flush();
            let folder = st.folder.clone().ok_or_else(|| failed("No roll is open."))?;
            (folder, indices.iter().filter_map(|i| st.photos.get(*i as usize).cloned()).collect::<Vec<_>>())
        };
        let to = folder.join("exports");
        std::fs::create_dir_all(&to).map_err(|e| failed(format!("{}: {}", to.display(), system(&e))))?;
        let mut settings = oni_export::Settings::default();
        settings.set_space(oni_colour::Space::Srgb);
        settings.set_format(if jpeg { oni_export::Format::Jpeg } else { oni_export::Format::Tiff16 });
        // The ledger of the files ONI exported: one the last export wrote is replaced, never another file.
        let mut ledger = Ledger::in_support(&self.support);
        let named: Vec<PathBuf> = paths.iter().map(|p| oni_export::destination(&to, Path::new(p), "", settings.format())).collect();
        let sources: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        let found = plan(&named, &sources, &ledger);
        // A name taken by a file ONI did not export is named around, the Finder way; an earlier export keeps its name.
        let destinations: Vec<PathBuf> =
            named.into_iter().zip(&found.clashes).zip(found.renamed()).map(|((own, clash), free)| if *clash == Clash::Export { own } else { free }).collect();
        let jobs: Vec<Job> = paths
            .iter()
            .zip(destinations)
            .map(|(p, destination)| Job {
                target: oni_engine::export::Target { path: PathBuf::from(p), settings: kept(p) },
                destination,
                metadata: oni_export::ExifMetadata::default(),
                typed: Default::default(),
            })
            .collect();
        let began = std::time::Instant::now();
        self.counter.begin(jobs.len());
        let counter = &self.counter;
        let mut written = Vec::new();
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
                counter.done.fetch_add(1, Ordering::Relaxed);
                written.push(jobs[i].destination.to_string_lossy().into_owned());
            },
        );
        counter.running.store(false, Ordering::Relaxed);
        let (seconds, total) = (counter.spent(), began.elapsed().as_secs_f64());
        oni_engine::timing::line(&format!("export: {} of {} frames in {total:.1} s, stages {seconds:.1?}", written.len(), jobs.len()));
        let exported = |stopped| Exported { folder: to.to_string_lossy().into_owned(), files: written.clone(), stopped, seconds: seconds.clone(), total };
        match end {
            End::Failed(i, why) => Err(failed(refused(&paths[i], &to, why))),
            End::Stopped => Ok(exported(true)),
            End::Done => Ok(exported(false)),
        }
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
mod tests {
    use super::*;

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
