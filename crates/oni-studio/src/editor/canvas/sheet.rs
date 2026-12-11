//! Edit Together's contact sheet on the canvas: every frame laid five to a row and rendered as one picture, which the
//! view zooms, pans and resizes as it does a photo; each frame is decoded at a tile's side a few at once.

use super::{Gpu, Job, Landed, Slot};
use crate::ds::theme;
use gpui::RenderImage;
use oni_engine::contact::sheet::{Sheet, Window, laid, scale_for};
use oni_engine::contact::{TILE, UNKNOWN, logo, tiles::tile_decoded};
use oni_engine::display::{self, Params, Screen};
use oni_engine::render::{Laid, Negative, Reading, Shared};
use oni_engine::viewport::{Rect, Viewport};
use oni_settings::PipelineSettings;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// The frames shown together in the roll's order, each on its settings, each one's place on its roll, and whether
/// Compare draws their befores.
#[derive(Clone)]
pub struct Together {
    pub frames: Vec<(String, PipelineSettings)>,
    pub numbers: Vec<Option<usize>>,
    pub compare: bool,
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
    logo: Option<(usize, Arc<RenderImage>)>,
}

impl Sources {
    /// Every source let go once the canvas shows a photo alone again.
    pub(super) fn let_go(&mut self) {
        if self.last.lock().is_ok_and(|mut l| l.take().is_some()) {
            self.generation.fetch_add(1, Ordering::SeqCst);
            self.held.lock().expect("sources").clear();
            self.queue.lock().expect("queue").clear();
            self.counted = None;
        }
    }

    fn get(&self, (path, settings): &Frame) -> Option<Arc<Negative>> {
        let held = self.held.lock().ok()?;
        held.get(path).filter(|(read, _)| *read == Reading::of(settings)).map(|(_, n)| n.clone())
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
            let (generation, at) = (self.generation.clone(), self.generation.load(Ordering::SeqCst));
            let run = move || {
                let current = || generation.load(Ordering::SeqCst) == at;
                while let Some((path, settings)) = queue.lock().ok().and_then(|mut q| (!q.is_empty()).then(|| q.remove(0))) {
                    match tile_decoded(&engine, &path, &settings, current) {
                        Ok(n) if current() => {
                            held.lock().expect("sources").insert(path, (Reading::of(&settings), Arc::new(n)));
                            let mut job = slot.job.lock().expect("slot");
                            if job.is_none() {
                                *job = last.lock().ok().and_then(|l| l.clone());
                                slot.ready.notify_one();
                            }
                        }
                        Ok(_) => break,
                        Err(e) if !e.is_empty() => eprintln!("oni-studio: a frame together: {}", crate::editor::reader::said(&e)),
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
        let lacking = together.frames.iter().zip(&held).filter(|(_, n)| n.is_none()).map(|(f, _)| f.clone()).collect();
        self.sheet.decode(&self.engine, slot, lacking);
        // Each frame as framed, its crop and its quarter turns; a frame not yet decoded on a 3:2 place.
        let proportions: Vec<(f64, f64)> =
            together.frames.iter().zip(&held).map(|((_, s), n)| n.as_ref().map_or(UNKNOWN, |n| oni_engine::export::cropped_size(n.full(), s))).collect();
        let sheet = laid(&proportions);
        let size = (f64::from(job.size.0), f64::from(job.size.1));
        let Framed { scale, shows, window, placed } = framed(&sheet, job.viewport, size);
        let cells: Vec<usize> = (0..held.len()).filter(|&i| shows[i] && held[i].is_some()).collect();
        let at = |i: usize, tile| {
            let (x, y) = sheet.place(cells[i], tile, scale);
            (x - window.0 as i32, y - window.1 as i32)
        };
        let drawn_on = |settings: &dyn Fn(usize) -> PipelineSettings| -> Vec<(Arc<Negative>, PipelineSettings)> {
            cells.iter().filter_map(|&i| held[i].clone().map(|n| (n, settings(i)))).collect()
        };
        let after = drawn_on(&|i| together.frames[i].1.clone());
        let laid_out = |e: &mut oni_engine::render::EngineGuard, tiles: &[(Arc<Negative>, PipelineSettings)]| {
            let tiles: Vec<Laid> = tiles.iter().map(|(n, s)| Laid::Frame(n.as_ref(), s)).collect();
            e.render_laid(&tiles, side(scale), &at, (window.2, window.3))
        };
        let source = laid_out(&mut self.engine.lock()?, &after)?;
        let buffer = self.encoded(seq, &source, false)?;
        let before = if together.compare {
            let tiles = drawn_on(&|i| oni_core::compare::reference(&together.frames[i].1));
            let source = laid_out(&mut self.engine.lock()?, &tiles)?;
            Some(self.encoded(seq, &source, true)?)
        } else {
            None
        };
        let histogram = self.sheet_count(job, together, &held, &sheet)?;
        let logo = sheet.band.and_then(|b| self.sheet.logo(b.2 as usize));
        let contact = Some(Contact { sheet: sheet.clone(), numbers: together.numbers.clone(), logo });
        let (path, view, full) = (job.path.clone(), (job.viewport, size), sheet.size);
        Ok(Landed { seq, path, buffer, placed, view, full, scan: full, enlarges: (1.0, true), histogram, before, levels: None, loupe: None, undeclared: None, contact })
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
}

#[cfg(test)]
mod tests {
    use super::*;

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
