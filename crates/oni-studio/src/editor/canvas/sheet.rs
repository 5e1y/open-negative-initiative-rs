//! Edit Together's contact sheet on the canvas: every frame laid five to a row and rendered as one picture, which the
//! view zooms, pans and resizes as it does a photo; each frame is decoded at a tile's side a few at once, its preview
//! standing in its tile meanwhile, never its gallery thumbnail.

use super::{Gpu, Job, Landed, Slot};
use crate::ds::theme;
use gpui::RenderImage;
use oni_engine::contact::sheet::{Sheet, Window, laid, scale_for};
use oni_engine::contact::{TILE, UNKNOWN, logo, tiles::tile_decoded};
use oni_engine::display::{self, Params, Screen};
use oni_engine::render::{Laid, Linear, Negative, Reading, Shared};
use oni_engine::viewport::{Rect, Viewport};
use oni_graph::Source;
use oni_measure::histogram::Histogram;
use oni_settings::PipelineSettings;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The frames shown together in the roll's order, each on its settings, each one's place on its roll, and each one's
/// before while Compare draws them.
#[derive(Clone)]
pub struct Together {
    pub frames: Vec<(String, PipelineSettings)>,
    pub numbers: Vec<Option<usize>>,
    pub befores: Option<Vec<PipelineSettings>>,
}

/// The sheet a landing shows: its frames laid at full scale, each one's number and the logo under a full row.
#[derive(Clone)]
pub struct Contact {
    pub sheet: Sheet,
    pub numbers: Vec<Option<usize>>,
    pub logo: Option<Arc<RenderImage>>,
}

/// Decodes at once while a sheet opens: a half-size RAW holds about 100 MB until it is reduced.
const DECODERS: usize = 3;
/// The share of the full sheet the histogram counts, an eighth: 128 px a tile, so a zoom never moves what it counts.
const COUNTED_SCALE: f64 = 0.125;

type Frame = (String, PipelineSettings);

/// The frames' sources at a tile's side, the decoders filling them, and what the sheet last counted and drew its logo at.
#[derive(Default)]
pub(super) struct Sources {
    held: Arc<Mutex<HashMap<String, (Reading, Arc<Negative>)>>>,
    queue: Arc<Mutex<Vec<Frame>>>,
    running: Arc<AtomicUsize>,
    /// Moves as the sheet closes, so a decode under way for it is let go.
    generation: Arc<AtomicU64>,
    /// The last sheet asked, asked again as each frame's source lands.
    last: Arc<Mutex<Option<(u64, Job)>>>,
    counted: Option<(Vec<Frame>, usize)>,
    levelled: Option<(Vec<Frame>, usize)>,
    logo: Option<(usize, Arc<RenderImage>)>,
    /// Each lacking frame's preview on the GPU, and the frames whose preview was asked, read once.
    stand_ins: Arc<Mutex<HashMap<String, Source>>>,
    stood: HashSet<String>,
    /// The frames whose source is decoded or failed and how many there are, which the load bar counts.
    loaded: Arc<Mutex<(usize, usize)>>,
    /// The frames whose decode failed, by the reading it failed on: none is decoded again on that reading.
    failed: Arc<Mutex<HashMap<String, Reading>>>,
}

impl Sources {
    pub(super) fn counting(loaded: Arc<Mutex<(usize, usize)>>) -> Sources {
        Sources { loaded, ..Sources::default() }
    }

    /// Every source let go once the canvas shows a photo alone again.
    pub(super) fn let_go(&mut self) {
        if self.last.lock().is_ok_and(|mut l| l.take().is_some()) {
            self.generation.fetch_add(1, Ordering::SeqCst);
            self.held.lock().expect("sources").clear();
            self.queue.lock().expect("queue").clear();
            self.stand_ins.lock().expect("stand-ins").clear();
            self.stood.clear();
            self.failed.lock().expect("failed").clear();
            *self.loaded.lock().expect("loaded") = (0, 0);
            (self.counted, self.levelled) = (None, None);
        }
    }

    /// Each lacking frame's preview read and laid on the GPU off this thread, once: it stands in its tile until its
    /// frame decodes, and each one landed asks the sheet again.
    fn stand_in(&mut self, engine: &Shared, slot: &Arc<Slot>, lacking: &[Frame]) {
        let fresh: Vec<Frame> = lacking.iter().filter(|(p, _)| self.stood.insert(p.clone())).cloned().collect();
        if fresh.is_empty() {
            return;
        }
        let (engine, slot, stand_ins, last) = (engine.clone(), slot.clone(), self.stand_ins.clone(), self.last.clone());
        let (generation, at) = (self.generation.clone(), self.generation.load(Ordering::SeqCst));
        let run = move || {
            for (path, settings) in fresh {
                let Some(picture) = previewed(&engine, &path, &settings) else { continue };
                if generation.load(Ordering::SeqCst) != at {
                    return;
                }
                stand_ins.lock().expect("stand-ins").insert(path, picture);
                ask_again(&slot, &last);
            }
        };
        let _ = std::thread::Builder::new().name("stand-ins".into()).spawn(run);
    }

    /// The preview standing in for `path`'s tile, while its frame decodes.
    fn stood_in(&self, path: &str) -> Option<Source> {
        self.stand_ins.lock().ok()?.get(path).cloned()
    }

    fn get(&self, (path, settings): &Frame) -> Option<Arc<Negative>> {
        let held = self.held.lock().ok()?;
        held.get(path).filter(|(read, _)| *read == Reading::of(settings)).map(|(_, n)| n.clone())
    }

    /// Whether the frame's decode failed on the reading its settings ask.
    fn failed(&self, (path, settings): &Frame) -> bool {
        self.failed.lock().is_ok_and(|f| f.get(path) == Some(&Reading::of(settings)))
    }

    /// The frames lacking a source queued, the decoders started up to `DECODERS`; each source landed asks the sheet again.
    fn decode(&self, engine: &Shared, slot: &Arc<Slot>, lacking: Vec<Frame>) {
        {
            let mut queue = self.queue.lock().expect("queue");
            queue.retain(|(p, _)| lacking.iter().any(|(q, _)| q == p));
            let fresh: Vec<Frame> = lacking.into_iter().filter(|(p, _)| !queue.iter().any(|(q, _)| q == p)).collect();
            queue.extend(fresh);
        }
        while self.running.load(Ordering::SeqCst) < DECODERS && !self.queue.lock().expect("queue").is_empty() {
            self.running.fetch_add(1, Ordering::SeqCst);
            let (engine, slot, held, queue, running, last) = (engine.clone(), slot.clone(), self.held.clone(), self.queue.clone(), self.running.clone(), self.last.clone());
            let failed = self.failed.clone();
            let (generation, at) = (self.generation.clone(), self.generation.load(Ordering::SeqCst));
            let run = move || {
                let current = || generation.load(Ordering::SeqCst) == at;
                while let Some((path, settings)) = queue.lock().ok().and_then(|mut q| (!q.is_empty()).then(|| q.remove(0))) {
                    match tile_decoded(&engine, &path, &settings, current) {
                        Ok(n) if current() => {
                            held.lock().expect("sources").insert(path, (Reading::of(&settings), Arc::new(n)));
                            ask_again(&slot, &last);
                        }
                        Ok(_) => break,
                        Err(e) if !e.is_empty() && current() => {
                            eprintln!("oni-studio: a frame together: {}", crate::editor::reader::said(&e));
                            failed.lock().expect("failed").insert(path, Reading::of(&settings));
                            ask_again(&slot, &last);
                        }
                        Err(_) => {}
                    }
                }
                running.fetch_sub(1, Ordering::SeqCst);
            };
            if std::thread::Builder::new().name("together".into()).spawn(run).is_err() {
                self.running.fetch_sub(1, Ordering::SeqCst);
                break;
            }
        }
    }

    /// The logo of a band `width` pixels wide, drawn once.
    fn logo(&mut self, width: usize) -> Option<Arc<RenderImage>> {
        if let Some((w, logo)) = &self.logo
            && *w == width
        {
            return Some(logo.clone());
        }
        let [.., ink] = theme::SHEET_INKS.map(|v| [(v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8].map(|c| f32::from(c) / 255.0));
        let plate = logo::drawn(width, ink);
        // The plate holds each ink times its coverage: GPUI's images take it unmultiplied.
        let unmultiplied = |p: &[f32; 4]| {
            let a = p[3].max(1e-6);
            [p[0] / a, p[1] / a, p[2] / a, p[3]].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
        };
        let rgba: Vec<u8> = plate.pixels.iter().flat_map(unmultiplied).collect();
        let logo = crate::gallery::picture(rgba, plate.width, plate.height)?;
        self.logo = Some((width, logo.clone()));
        Some(logo)
    }
}

/// The sheet asked again once a source lands, unless a newer job already waits.
fn ask_again(slot: &Slot, last: &Mutex<Option<(u64, Job)>>) {
    let mut job = slot.job.lock().expect("slot");
    if job.is_none() {
        *job = last.lock().ok().and_then(|l| l.clone());
        slot.ready.notify_one();
    }
}

/// `path`'s preview framed as `settings` frame it, a tile's side long, linear on the working primaries and laid on the GPU.
fn previewed(engine: &Shared, path: &str, settings: &PipelineSettings) -> Option<Source> {
    let (rgba, width, height) = oni_engine::preview::preview(Path::new(path), TILE, Screen::Srgb, &settings.geometry)?;
    let mut pixels: Vec<[f32; 4]> = rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]].map(|v| f32::from(v) / 255.0)).collect();
    oni_colour::source::Source::of(None, None, false).linearise(&mut pixels, false);
    engine.upload(&Linear { width, height, pixels }).ok()
}

/// Each tile's place in the drawn window: its cell's on the sheet at `scale`, less the window's corner.
fn placing<'a>(sheet: &'a Sheet, cells: &'a [usize], scale: f64, window: Window) -> impl Fn(usize, (u32, u32)) -> (i32, i32) + 'a {
    move |i, tile| {
        let (x, y) = sheet.place(cells[i], tile, scale);
        (x - window.0 as i32, y - window.1 as i32)
    }
}

/// What a view draws of a sheet: the share of its size, the tiles it meets, the box of the drawn sheet holding them, and
/// where that box lies on the canvas in drawable pixels.
struct Framed {
    scale: f64,
    shows: Vec<bool>,
    window: Window,
    placed: Rect,
}

fn framed(sheet: &Sheet, viewport: Viewport, size: (f64, f64)) -> Framed {
    let p = viewport.placement(sheet.size, size);
    let scale = scale_for(p.image.2, sheet.size.0);
    let drawn = sheet.drawn(scale);
    // The view's part of the sheet in the drawn sheet's pixels: only the tiles it meets are drawn.
    let k = f64::from(drawn.0) / p.image.2.max(1e-9);
    let (shows, window) = sheet.seen(scale, (p.visible.0 * k, p.visible.1 * k, p.visible.2 * k, p.visible.3 * k));
    let (x, y, w, h) = (f64::from(window.0) / k, f64::from(window.1) / k, f64::from(window.2) / k, f64::from(window.3) / k);
    Framed { scale, shows, window, placed: (p.image.0 + x, p.image.1 + y, w, h) }
}

/// The frames settled, their source held or their decode failed, of all of them; and those left to decode.
fn settled(frames: &[Frame], held: &[bool], failed: &[bool]) -> ((usize, usize), Vec<Frame>) {
    let done = held.iter().zip(failed).filter(|(h, f)| **h || **f).count();
    let lacking = frames.iter().zip(held.iter().zip(failed)).filter(|(_, (h, f))| !**h && !**f).map(|(frame, _)| frame.clone()).collect();
    ((done, frames.len()), lacking)
}

/// A tile's longest side drawn at `scale`.
fn side(scale: f64) -> usize {
    ((TILE as f64 * scale).round() as usize).max(1)
}

impl Gpu {
    /// The sheet over the view's part of it, at the share of its size the view shows, its befores beside it while
    /// Compare is on, and its whole count when its frames moved.
    pub(super) fn render_sheet(&mut self, seq: u64, job: &Job, together: &Together, slot: &Arc<Slot>) -> Result<Landed, String> {
        *self.sheet.last.lock().map_err(|e| e.to_string())? = Some((seq, job.clone()));
        let held: Vec<Option<Arc<Negative>>> = together.frames.iter().map(|f| self.sheet.get(f)).collect();
        let failed: Vec<bool> = together.frames.iter().map(|f| self.sheet.failed(f)).collect();
        let unheld: Vec<Frame> = together.frames.iter().zip(&held).filter(|(_, n)| n.is_none()).map(|(f, _)| f.clone()).collect();
        let (loaded, lacking) = settled(&together.frames, &held.iter().map(Option::is_some).collect::<Vec<_>>(), &failed);
        *self.sheet.loaded.lock().map_err(|e| e.to_string())? = loaded;
        self.sheet.stand_in(&self.engine, slot, &unheld);
        self.sheet.decode(&self.engine, slot, lacking);
        let stood: Vec<Option<Source>> = together.frames.iter().zip(&held).map(|((p, _), n)| n.is_none().then(|| self.sheet.stood_in(p)).flatten()).collect();
        // Each frame as framed, its crop and its quarter turns, else its preview's proportions, else a 3:2 place.
        let proportions: Vec<(f64, f64)> = together.frames.iter().zip(held.iter().zip(&stood)).map(|((_, s), tile)| match tile {
            (Some(n), _) => oni_engine::export::cropped_size(n.full(), s),
            (None, Some(t)) => (f64::from(t.extent().w), f64::from(t.extent().h)),
            (None, None) => UNKNOWN,
        }).collect();
        let sheet = laid(&proportions);
        let size = (f64::from(job.size.0), f64::from(job.size.1));
        let Framed { scale, shows, window, placed } = framed(&sheet, job.viewport, size);
        // A frame decoded draws on its settings, a preview stands in for one still decoding, scaled alone.
        let (cells, after): (Vec<usize>, Vec<Laid>) = (0..held.len())
            .filter(|&i| shows[i])
            .filter_map(|i| match (&held[i], &stood[i]) {
                (Some(n), _) => Some((i, Laid::Frame(n.as_ref(), &together.frames[i].1))),
                (None, Some(t)) => Some((i, Laid::Shown(t))),
                (None, None) => None,
            })
            .unzip();
        let source = self.engine.lock()?.render_laid(&after, side(scale), &placing(&sheet, &cells, scale, window), (window.2, window.3))?;
        let buffer = self.encoded(seq, &source, false)?;
        // A stand-in shows the after alone: its tile waits in the before until its frame decodes.
        let before = if let Some(befores) = &together.befores {
            let cells: Vec<usize> = (0..held.len()).filter(|&i| shows[i] && held[i].is_some()).collect();
            let tiles: Vec<Laid> = cells.iter().filter_map(|&i| held[i].as_deref().zip(befores.get(i)).map(|(n, b)| Laid::Frame(n, b))).collect();
            let source = self.engine.lock()?.render_laid(&tiles, side(scale), &placing(&sheet, &cells, scale, window), (window.2, window.3))?;
            Some(self.encoded(seq, &source, true)?)
        } else {
            None
        };
        let (histogram, levels) = (self.sheet_count(job, together, &held, &sheet)?, self.sheet_levels(job, together, &held)?);
        let logo = sheet.band.and_then(|b| self.sheet.logo(b.2 as usize));
        let contact = Some(Contact { sheet: sheet.clone(), numbers: together.numbers.clone(), logo });
        let (path, view, full) = (job.path.clone(), (job.viewport, size), sheet.size);
        // A frame whose file names no profile offers its encoding; Display P3 only where every such file may take it.
        let undeclared = held.iter().flatten().filter_map(|n| n.undeclared).reduce(|a, b| a && b);
        Ok(Landed { seq, path, buffer, placed, view, full, scan: full, enlarges: (1.0, true), histogram, before, levels, loupe: None, undeclared, contact })
    }

    /// A laid sheet encoded for the screen on the sheet's black, into the afters' ring or the befores'.
    fn encoded(&mut self, seq: u64, source: &oni_graph::Source, before: bool) -> Result<super::Buffer, String> {
        let e = source.extent();
        let ring = if before { &mut self.befores } else { &mut self.ring };
        let (buffer, texture) = ring.next(&self.device.device, (e.w, e.h))?;
        let [ground, ..] = theme::SHEET_INKS;
        let ground = display::ground([(ground >> 24) as u8, (ground >> 16) as u8, (ground >> 8) as u8]);
        let k = Params { ground, ..Params::new(Screen::DisplayP3, e.w, e.h, seq as u32) };
        let view = source.view().ok_or("a laid sheet is one texture")?;
        self.display.run(&self.device.device, &self.device.queue, view, &k, &texture);
        Ok(buffer)
    }

    /// Every frame decoded drawn whole at an eighth and counted, once its frames or their sources moved, on a sharp render.
    fn sheet_count(&mut self, job: &Job, together: &Together, held: &[Option<Arc<Negative>>], sheet: &Sheet) -> Result<Option<oni_measure::histogram::Histogram>, String> {
        let key = (together.frames.clone(), held.iter().flatten().count());
        if job.coarse || self.sheet.counted.as_ref() == Some(&key) {
            let _ = self.device.device.poll(wgpu::PollType::wait_indefinitely());
            return Ok(None);
        }
        let cells: Vec<usize> = (0..held.len()).filter(|&i| held[i].is_some()).collect();
        let tiles: Vec<Laid> = cells.iter().filter_map(|&i| held[i].as_deref().map(|n| Laid::Frame(n, &together.frames[i].1))).collect();
        let place = |i: usize, tile| sheet.place(cells[i], tile, COUNTED_SCALE);
        let source = self.engine.lock()?.render_laid(&tiles, side(COUNTED_SCALE), &place, sheet.drawn(COUNTED_SCALE))?;
        let e = source.extent();
        let view = source.view().ok_or("a laid sheet is one texture")?;
        let counting = self.display.count(&self.device.device, &self.device.queue, view, (e.w, e.h), Screen::DisplayP3, || {});
        let _ = self.device.device.poll(wgpu::PollType::wait_indefinitely());
        let histogram = counting.then(|| self.display.histogram()).flatten();
        if histogram.is_some() {
            self.sheet.counted = Some(key);
        }
        Ok(histogram)
    }

    /// The Per-Channel Levels' count at the window's stage over every frame decoded, added up, while its plot is open
    /// and once the frames moved and the hand rests.
    fn sheet_levels(&mut self, job: &Job, together: &Together, held: &[Option<Arc<Negative>>]) -> Result<Option<Histogram>, String> {
        let key = (together.frames.clone(), held.iter().flatten().count());
        if !job.levels || job.coarse || self.sheet.levelled.as_ref() == Some(&key) {
            return Ok(None);
        }
        let mut engine = self.engine.lock()?;
        let mut read = |n: Option<&Negative>, s| engine.inputs(n?, s, false, [true, false])?.levels;
        let counts: Vec<Histogram> = together.frames.iter().zip(held).filter_map(|((_, s), n)| read(n.as_deref(), s)).collect();
        drop(engine);
        let summed = Histogram::summed(&counts);
        if summed.is_some() {
            self.sheet.levelled = Some(key);
        }
        Ok(summed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame whose decode failed on its reading is settled, counted done and never queued again; twin: its reading
    /// moved, it is queued again and counts as loading.
    #[test]
    fn a_frame_failed_on_its_reading_is_settled_and_never_decoded_again() {
        use oni_settings::ConversionMode;
        let rest = PipelineSettings::rest(ConversionMode::Negative, true);
        let frames: Vec<Frame> = ["A", "B", "C"].map(|p| (p.to_string(), rest.clone())).to_vec();
        let sources = Sources::default();
        sources.failed.lock().unwrap().insert("B".into(), Reading::of(&rest));
        let failed: Vec<bool> = frames.iter().map(|f| sources.failed(f)).collect();
        let (loaded, lacking) = settled(&frames, &[true, false, false], &failed);
        assert_eq!(loaded, (2, 3), "the failed frame counts as settled, the bar ends with the last decode");
        assert_eq!(lacking.iter().map(|(p, _)| p.as_str()).collect::<Vec<_>>(), ["C"], "the failed frame is not queued again");
        let digital = PipelineSettings::rest(ConversionMode::Digital, true);
        assert_ne!(Reading::of(&digital), Reading::of(&rest));
        let moved: Vec<Frame> = frames.iter().map(|(p, s)| (p.clone(), if p == "B" { digital.clone() } else { s.clone() })).collect();
        let failed: Vec<bool> = moved.iter().map(|f| sources.failed(f)).collect();
        let (loaded, lacking) = settled(&moved, &[true, false, false], &failed);
        assert_eq!((loaded, lacking.len()), ((1, 3), 2), "read anew, the frame is decoded again");
    }

    #[test]
    fn a_zoomed_sheet_draws_the_tiles_on_the_canvas_alone_finer_and_where_the_view_lays_them() {
        let sheet = laid(&[(3.0, 2.0); 12]);
        let canvas = (2400.0, 1500.0);
        let fit = framed(&sheet, Viewport::default(), canvas);
        assert!(fit.shows.iter().all(|s| *s), "at fit every tile shows");
        let whole = Viewport::default().placement(sheet.size, canvas).image;
        assert!(fit.placed.0 >= whole.0 && fit.placed.0 + fit.placed.2 <= whole.0 + whole.2 + 1.0, "the box lies inside the sheet's");
        let mut zoomed = Viewport::default();
        zoomed.zoom_by(8.0, (canvas.0 / 2.0, canvas.1 / 2.0), sheet.size, canvas);
        let close = framed(&sheet, zoomed, canvas);
        assert!(close.scale > fit.scale, "a zoom draws the sheet finer: {} against {}", close.scale, fit.scale);
        assert!(close.shows.iter().filter(|s| **s).count() < sheet.pictures.len(), "the tiles off the canvas are not drawn");
        let (x, y, w, h) = close.placed;
        assert!(x < canvas.0 && x + w > 0.0 && y < canvas.1 && y + h > 0.0, "the box drawn meets the canvas: {:?}", close.placed);
        // Twin: the box laid in the drawn sheet's pixels rather than the canvas's lies elsewhere at this zoom.
        let image = zoomed.placement(sheet.size, canvas).image;
        let wrong = (image.0 + f64::from(close.window.0), image.1 + f64::from(close.window.1));
        assert!((wrong.0 - x).abs() > 1.0 || (wrong.1 - y).abs() > 1.0, "{wrong:?} against {:?}", close.placed);
    }
}
