//! Edit Together's sheet written as one file: each frame decoded at a tile's side and laid row by row as the canvas lays
//! it, on the sheet's ground above its logo, each number set as `EdgePrint` sets it, painted in bands from its top.

use super::plate::{Face, Inks, Lettering, Plate, linear};
use super::*;
use crate::export::Target;
use crate::render::Laid;
use oni_colour::{PaperCorrection, Space};
use oni_export::{Failure, Image as Picture};
use std::cell::RefCell;
use std::ops::Range;
use std::sync::{Condvar, Mutex, PoisonError};
use swash::scale::ScaleContext;

/// What a sheet shows beside its frames: each one's number, and the sheet's inks.
pub struct Captions {
    pub numbers: Vec<Option<usize>>,
    pub inks: Inks,
}

/// Rows of frames decoded at once, the one being drawn included: what a sheet of any length holds of them.
const ROWS_HELD: usize = 2;

/// A band of the sheet: its place from the top, the sheet's height, its pixels, and the frames it is the last to show.
pub(super) struct Band {
    pub at: usize,
    pub height: usize,
    pub picture: Picture,
    pub ends: Range<usize>,
}

/// The sheet of `targets` at full scale, laid on `sizes` (each frame's cropped size, else its file's), handed to `take` in
/// bands of `tall(width, height)` rows from its top; `Ok(false)` once `stop` is raised.
#[allow(clippy::too_many_arguments)]
pub(super) fn painted(
    engine: &Shared,
    targets: &[Target],
    sizes: Option<Vec<(f64, f64)>>,
    captions: &Captions,
    space: &Space,
    stop: &AtomicBool,
    told: &dyn Told,
    tall: &dyn Fn(usize, usize) -> usize,
    mut take: impl FnMut(Band) -> Result<(), Failure>,
) -> Result<bool, Refused> {
    let sizes = match sizes.filter(|s| s.len() == targets.len()) {
        Some(sizes) => sizes,
        None => targets.iter().enumerate().map(|(i, t)| shape(engine, t).map_err(Refused::on(i))).collect::<Result<_, _>>()?,
    };
    let sheet = laid(&sizes);
    let (width, height) = sheet.drawn(1.0);
    let (width, height) = (width as usize, height as usize);
    let tall = tall(width, height).clamp(1, height.max(1));
    let ground = captions.inks.ground;
    let labels = under(&captions.numbers, &sheet.pictures);
    let logo = sheet.band.map(|(x, y, w, _)| (super::logo::drawn(w as usize, captions.inks.logo), (x as i64, y as i64)));
    let mut context = ScaleContext::new();
    let ahead = Ahead::of(targets.len());
    std::thread::scope(|scope| {
        for _ in 0..crate::decode_gate::DECODES.min(targets.len()) {
            scope.spawn(|| ahead.decode(engine, targets, stop, told));
        }
        let _closes = Closes(&ahead);
        let mut row = 0;
        let mut drawn: Option<Row> = None;
        for (at, top) in (0..height).step_by(tall).enumerate() {
            let mut picture = filled(width, tall.min(height - top), linear(ground));
            let bottom = top + picture.height;
            let first = row;
            // Rows are drawn one at a time, so no texture outgrows the GPU's side.
            while row < targets.len() {
                let frames = row..(row + COLUMNS).min(targets.len());
                if drawn.is_none() {
                    let window = window(&sheet, frames.clone());
                    if window.1 as usize >= bottom {
                        break;
                    }
                    let Some(negatives) = ahead.taken(frames.clone(), stop)? else { return Ok(false) };
                    frames.clone().for_each(|i| told.reached(i, Stage::Rendering));
                    let band = tiled(engine, &sheet, (frames.clone(), window), &negatives, targets, space).map_err(Refused::on(row))?;
                    frames.clone().for_each(|i| told.reached(i, Stage::Encoding));
                    drawn = Some(Row { band, at: (window.0 as usize, window.1 as i64) });
                }
                let Some(r) = &drawn else { break };
                laid_on(&mut picture, &r.band, (r.at.0, r.at.1 - top as i64));
                if r.at.1 as usize + r.band.height > bottom {
                    break;
                }
                (drawn, row) = (None, frames.end);
            }
            for &(x, y, n) in labels.iter().filter(|l| l.1 < bottom as f64 + 1.0 && l.1 + MARGIN as f64 + 1.0 > top as f64) {
                number(&mut picture, (x, y - top as f64), n, captions.inks.numbers, ground, &mut context);
            }
            if let Some((plate, (x, y))) = &logo {
                plate.lay_on(&mut picture, (*x, y - top as i64), ground);
            }
            if stop.load(Ordering::Relaxed) {
                return Ok(false);
            }
            take(Band { at, height, picture, ends: first..row })?;
        }
        Ok(true)
    })
}

/// A row of the sheet drawn: its pixels, and where they lie.
struct Row {
    band: Picture,
    at: (usize, i64),
}

/// The box row `frames` is drawn in.
fn window(sheet: &sheet::Sheet, frames: Range<usize>) -> sheet::Window {
    let row = &sheet.pictures[frames];
    let top = row.iter().map(|p| p.1).fold(f64::MAX, f64::min);
    let bottom = row.iter().map(|p| p.1 + p.3).fold(0.0, f64::max);
    sheet.seen(1.0, (0.0, top, sheet.size.0, bottom - top)).1
}

/// Row `frames` drawn in its box from its `negatives`, each tile corrected on a paper.
fn tiled(engine: &Shared, sheet: &sheet::Sheet, (frames, (wx, wy, ww, wh)): (Range<usize>, sheet::Window), negatives: &[Negative], targets: &[Target], space: &Space) -> Result<Picture, Failure> {
    let row: Vec<usize> = frames.collect();
    let present: Vec<Laid> = row.iter().zip(negatives).map(|(&i, n)| Laid::Frame(n, &targets[i].settings)).collect();
    let tiles = RefCell::new(Vec::with_capacity(row.len()));
    let at = |k: usize, tile: (u32, u32)| {
        let (x, y) = sheet.place(row[k], tile, 1.0);
        let placed = (x - wx as i32, y - wy as i32);
        tiles.borrow_mut().push((k, placed, tile));
        placed
    };
    let mut e = engine.lock().map_err(|_| Failure::Render)?;
    let drawn = e.render_laid(&present, TILE, &at, (ww, wh)).map_err(|error| {
        crate::timing::line(&format!("contact sheet: row of {:?} at {:?} not drawn: {error}", row, (wx, wy, ww, wh)));
        Failure::Render
    })?;
    let mut band = crate::export::read_laid(&mut e, drawn)?;
    drop(e);
    for (k, placed, tile) in tiles.take().into_iter().filter(|_| space.paper().is_some()) {
        corrected(&mut band, placed, tile, &targets[row[k]].settings.paper_correction);
    }
    Ok(band)
}

/// A frame's size as it is cropped, read from its file's header, else from its decode.
fn shape(engine: &Shared, t: &Target) -> Result<(f64, f64), Failure> {
    let cropped = |w: f64, h: f64| crate::export::cropped_size((w, h), &t.settings);
    if let Some((w, h)) = oni_decode::full_size(&t.path) {
        return Ok(cropped(w as f64, h as f64));
    }
    let (w, h) = decoded(engine, t, || true)?.size();
    Ok(cropped(f64::from(w), f64::from(h)))
}

/// A frame at a tile's side.
fn decoded(engine: &Shared, t: &Target, wanted: impl Fn() -> bool) -> Result<Negative, Failure> {
    let path = oni_library::paths::normal(&t.path.to_string_lossy()).into_owned();
    tiles::tile_decoded(engine, &path, &t.settings, wanted).map_err(|_| Failure::Decode)
}

/// The frames decoded ahead of the row being drawn, `ROWS_HELD` rows at the most, each held until its row takes it.
struct Ahead {
    held: Mutex<Held>,
    moved: Condvar,
}

struct Held {
    next: usize,
    /// Frames from here on wait for a row to be taken.
    bound: usize,
    made: Vec<Option<Result<Negative, Failure>>>,
}

impl Ahead {
    fn of(n: usize) -> Ahead {
        Ahead { held: Mutex::new(Held { next: 0, bound: ROWS_HELD * COLUMNS, made: (0..n).map(|_| None).collect() }), moved: Condvar::new() }
    }

    /// Frames decoded one after another on this thread, as many threads as the decode gate admits.
    fn decode(&self, engine: &Shared, targets: &[Target], stop: &AtomicBool, told: &dyn Told) {
        let stopped = || stop.load(Ordering::Relaxed);
        loop {
            let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
            let mut held = self.moved.wait_while(held, |h| h.next >= h.bound && h.next < targets.len()).unwrap_or_else(PoisonError::into_inner);
            let i = held.next;
            let Some(t) = targets.get(i).filter(|_| !stopped()) else { return self.moved.notify_all() };
            held.next += 1;
            drop(held);
            told.reached(i, Stage::Decoding);
            // A tile reads a reduced decode: a stroke with no patch on disk is healed on the whole frame first.
            let made = crate::export::heal_ahead(engine, t).and_then(|()| decoded(engine, t, || !stopped()));
            self.held.lock().unwrap_or_else(PoisonError::into_inner).made[i] = Some(made);
            self.moved.notify_all();
        }
    }

    /// Row `frames` once all of it is decoded, the next ones then let in; `None` once stopped.
    fn taken(&self, frames: Range<usize>, stop: &AtomicBool) -> Result<Option<Vec<Negative>>, Refused> {
        let stopped = || stop.load(Ordering::Relaxed);
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        while !stopped() && held.made[frames.clone()].iter().any(Option::is_none) {
            // A stop raised by the hand wakes no one: it is looked for between two waits.
            held = self.moved.wait_timeout(held, LISTENS).unwrap_or_else(PoisonError::into_inner).0;
        }
        if stopped() {
            return Ok(None);
        }
        held.bound = frames.end + ROWS_HELD * COLUMNS;
        let row = frames.map(|i| held.made[i].take().unwrap_or(Err(Failure::Decode)).map_err(Refused::on(i))).collect::<Result<_, _>>();
        self.moved.notify_all();
        row.map(Some)
    }
}

/// How often a wait for a decode looks for a stop.
const LISTENS: std::time::Duration = std::time::Duration::from_millis(50);

/// Lets every decoding thread go as the sheet ends, whichever way it does: none waits for a row never drawn.
struct Closes<'a>(&'a Ahead);

impl Drop for Closes<'_> {
    fn drop(&mut self) {
        self.0.held.lock().unwrap_or_else(PoisonError::into_inner).next = usize::MAX;
        self.0.moved.notify_all();
    }
}

/// An opaque sheet of `ground`, in working light.
fn filled(width: usize, height: usize, ground: [f32; 3]) -> Picture {
    let pixels = std::iter::repeat_n([ground[0], ground[1], ground[2], 1.0], width * height).flatten().collect();
    Picture { width, height, pixels }
}

/// `band` laid on `sheet` at `at`, over its top or past its foot where it runs, over its ground: a clear pixel, a gap
/// between tiles, keeps it.
fn laid_on(sheet: &mut Picture, band: &Picture, at: (usize, i64)) {
    let within = |v: i64| v.clamp(0, band.height as i64) as usize;
    for y in within(-at.1)..within(sheet.height as i64 - at.1) {
        let down = (at.1 + y as i64) as usize;
        for x in 0..band.width.min(sheet.width.saturating_sub(at.0)) {
            let s = &band.pixels[(y * band.width + x) * 4..][..4];
            let a = s[3].clamp(0.0, 1.0);
            let d = &mut sheet.pixels[(down * sheet.width + at.0 + x) * 4..][..4];
            let over = [0, 1, 2].map(|c| s[c] * a + d[c] * (1.0 - a));
            d.copy_from_slice(&[over[0], over[1], over[2], 1.0]);
        }
    }
}

/// `correction`'s gains laid on the tile of `size` at `at` in `band`, and nowhere else.
fn corrected(band: &mut Picture, at: (i32, i32), size: (u32, u32), correction: &PaperCorrection) {
    let span = |from: i32, length: u32, most: usize| (from.max(0) as usize).min(most)..((from + length as i32).max(0) as usize).min(most);
    let (xs, ys) = (span(at.0, size.0, band.width), span(at.1, size.1, band.height));
    for y in ys {
        correction.apply(&mut band.pixels[(y * band.width + xs.start) * 4..(y * band.width + xs.end) * 4]);
    }
}

/// Frame `n`'s number at `NUMBER` pixels from the left of `at`, centred in the `MARGIN` band under it.
fn number(sheet: &mut Picture, at: (f64, f64), n: usize, lettering: Lettering, ground: [f32; 3], context: &mut ScaleContext) {
    let Some(face) = Face::of(lettering.weight) else { return };
    let mut plate = Plate::clear(6 * NUMBER, MARGIN);
    plate.text((0.0, face.centred(0.0, MARGIN as f32, NUMBER as f32)), &n.to_string(), NUMBER as f32, lettering, context);
    plate.lay_on(sheet, (at.0.round() as i64, at.1.round() as i64), ground);
}

#[cfg(test)]
mod tests {
    use super::super::plate::ORANGE;
    use super::*;

    /// The rows of `p` holding any lit pixel, and its lit pixels' count.
    fn lit(p: &Picture) -> (Vec<usize>, usize) {
        let on = |i: usize| p.pixels[i * 4..i * 4 + 3].iter().any(|v| *v > 1e-4);
        let rows = (0..p.height).filter(|y| (0..p.width).any(|x| on(y * p.width + x))).collect();
        (rows, (0..p.width * p.height).filter(|i| on(*i)).count())
    }

    #[test]
    fn a_number_is_set_in_the_band_under_its_picture_orange_on_black() {
        let mut sheet = filled(400, 200, [0.0; 3]);
        number(&mut sheet, (20.0, 40.0), 12, ORANGE, [0.0; 3], &mut ScaleContext::new());
        let (rows, count) = lit(&sheet);
        assert!(count > 200, "the digits are drawn: {count} pixels");
        assert!(rows[0] >= 40 && *rows.last().unwrap() < 40 + MARGIN, "within the band: rows {}..{}", rows[0], rows.last().unwrap());
        // Its fullest pixel is the ink linearised: red above green above blue, opaque.
        let brightest = sheet.pixels.chunks_exact(4).max_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
        assert!(brightest[0] > brightest[1] && brightest[1] > brightest[2] && brightest[3] == 1.0, "{brightest:?}");
        // Twin: the regular weight lights fewer pixels than the bold one.
        let mut regular = filled(400, 200, [0.0; 3]);
        number(&mut regular, (20.0, 40.0), 12, Lettering { weight: 400.0, ..ORANGE }, [0.0; 3], &mut ScaleContext::new());
        assert!(lit(&regular).1 < count, "a regular number as heavy as a bold one");
    }

    #[test]
    fn a_frames_correction_is_laid_on_its_tile_alone() {
        // Two 2 × 2 tiles a pixel apart on a grey band 6 wide, the first's blue a stop down.
        let grey = [0.4, 0.4, 0.4, 1.0];
        let band = || Picture { width: 6, height: 3, pixels: grey.repeat(18) };
        let down = PaperCorrection { stops: [0.0, 0.0, -1.0] };
        let at = |p: &Picture, x: usize, y: usize| p.pixels[(y * 6 + x) * 4..][..4].to_vec();
        let mut sheet = band();
        corrected(&mut sheet, (0, 0), (2, 2), &down);
        corrected(&mut sheet, (3, 0), (2, 2), &PaperCorrection::default());
        assert_eq!(at(&sheet, 1, 1), [0.4, 0.4, 0.2, 1.0], "the first tile's blue halved, red and green kept");
        for (x, y) in [(3, 0), (4, 1), (2, 0), (5, 1), (0, 2)] {
            assert_eq!(at(&sheet, x, y), grey, "({x}, {y}) is the second tile's, a gap or the margin");
        }
        // A tile running past the band is laid on the part inside it.
        let mut cut = band();
        corrected(&mut cut, (5, 2), (4, 4), &down);
        assert_eq!((at(&cut, 5, 2), at(&cut, 4, 2)), (vec![0.4, 0.4, 0.2, 1.0], grey.to_vec()));
        // Twin: the first frame's gains laid on the whole sheet move the second tile and the gaps.
        let mut whole = band();
        down.apply(&mut whole.pixels);
        assert_ne!(at(&whole, 4, 1), grey);
        assert_ne!(at(&whole, 2, 0), grey);
    }

    #[test]
    fn a_band_lies_on_the_ground_its_gaps_keeping_it() {
        let mut sheet = filled(4, 2, [0.0; 3]);
        let band = Picture { width: 2, height: 1, pixels: vec![0.5, 0.4, 0.3, 1.0, 0.9, 0.9, 0.9, 0.0] };
        laid_on(&mut sheet, &band, (1, 1));
        assert_eq!(&sheet.pixels[(4 + 1) * 4..(4 + 2) * 4], &[0.5, 0.4, 0.3, 1.0], "a picture's pixel lands at its place");
        assert_eq!(&sheet.pixels[(4 + 2) * 4..(4 + 3) * 4], &[0.0, 0.0, 0.0, 1.0], "a clear one stays black, opaque");
        // On white, a clear pixel stays white.
        let mut white = filled(4, 2, [1.0; 3]);
        laid_on(&mut white, &band, (1, 1));
        assert_eq!(&white.pixels[(4 + 2) * 4..(4 + 3) * 4], &[1.0; 4]);
        // Twin: nothing lands outside the band's place.
        assert!(sheet.pixels[..4 * 4].chunks_exact(4).all(|p| p == [0.0, 0.0, 0.0, 1.0]));
    }
}
