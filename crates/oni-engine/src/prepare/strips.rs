//! The pictures a scan shows side by side: a strip of film, several strips on a flatbed, two half frames on one scan. Each
//! is found with its place, so one scan can stand as as many photos.

use crate::across::each;
use crate::display::Screen;
use oni_settings::cut::{Frame, in_order};
use oni_settings::frame::Geometry;
use std::path::Path;

mod film;
mod row;
#[cfg(test)]
mod tests;
use film::{Base, OUT, Piece, Plane, bases, lean, pieces, upright};
use row::{RATIOS, Strip, strip};

/// The side a scan is read at: a sheet of four strips of six holds its frames a hundred pixels tall.
const SIDE: usize = 1400;
/// How much likelier each reading of the bare film is than the next, in frames said.
const LIKELIER: f32 = 0.5;
/// The share of the lamp's light a strip's pictures may hold where the lamp was told from the film.
const PIERCED: f32 = 0.02;
/// How much of itself each frame must say for a scan to be parted.
const SAID: f32 = 0.5;
/// How many of a roll's scans are looked at first: a roll scanned a picture at a time is not read whole.
const SCOUTS: usize = 3;

/// The pictures of the scan at `path`, none where it holds a single one.
pub fn of(path: &Path) -> Vec<Frame> {
    scan(path).map_or(Vec::new(), |s| s.alone())
}

/// Where the scan at `path` most likely parts, for a hand that says it holds several: its two halves where nothing tells.
pub fn seeming(path: &Path) -> Vec<Frame> {
    let views = scan(path).map_or(Vec::new(), |s| several(s.views(None)));
    if !views.is_empty() {
        return views;
    }
    let whole = Frame { left: 0.0, top: 0.0, right: 1.0, bottom: 1.0 };
    match oni_decode::full_size(path) {
        Some((w, h)) if w < h => vec![Frame { bottom: 0.5, ..whole }, Frame { top: 0.5, ..whole }],
        _ => vec![Frame { right: 0.5, ..whole }, Frame { left: 0.5, ..whole }],
    }
}

/// The pictures each of a roll's `photos` holds, none for a scan of one. The scans of one roll were made alike, so where most
/// of them surely hold several, the others are read the same; one alone among scans of one picture is left whole.
pub fn over(photos: &[String]) -> Vec<Vec<Frame>> {
    let whole = || vec![Vec::new(); photos.len()];
    if photos.len() > SCOUTS * 2 {
        let scouts: Vec<&String> = (0..SCOUTS).map(|i| &photos[(i * 2 + 1) * photos.len() / (SCOUTS * 2)]).collect();
        if each(&scouts, |p| of(Path::new(p.as_str())).is_empty()).into_iter().all(|one| one) {
            return whole();
        }
    }
    let read = each(photos, |p| scan(Path::new(p)));
    let found: Vec<&Strips> = read.iter().flatten().collect();
    match shared(&found) {
        Some(told) => read.iter().map(|s| s.as_ref().map_or(Vec::new(), |s| several(s.views(Some(told))))).collect(),
        // Three pictures in a row are no accident of a scene; two among single scans may be.
        None => read.iter().map(|s| s.as_ref().map_or(Vec::new(), Strips::alone)).map(|v| if v.len() > 2 || photos.len() == 1 { v } else { Vec::new() }).collect(),
    }
}

fn several(views: Vec<Frame>) -> Vec<Frame> {
    if views.len() > 1 { views } else { Vec::new() }
}

/// The scan at `path` read for its strips; none for a file no reader takes.
fn scan(path: &Path) -> Option<Strips> {
    let (rgba, w, h) = crate::preview::preview(path, SIDE, Screen::Srgb, &Geometry::default())?;
    let light: [f32; 256] = std::array::from_fn(|c| {
        let v = c as f32 / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    // A JPEG is read no smaller than the side asked, up to twice it: every other pixel holds the frames as well.
    let step = w.max(h).div_ceil(SIDE * 5 / 4).max(1);
    let lights: Vec<[f32; 3]> = rgba.chunks_exact(w * 4).step_by(step).flat_map(|r| r.chunks_exact(4).step_by(step)).map(|p| [p[0], p[1], p[2]].map(|c| light[c as usize])).collect();
    read(&lights, w.div_ceil(step), h.div_ceil(step))
}

/// A scan's strips and how well each format says what they hold together: one camera shot them all.
struct Strips {
    size: (usize, usize),
    lean: f32,
    /// Each strip, where it starts, whether it runs along the scan's rows, and its formats' scores.
    held: Vec<(Strip, usize, bool, Vec<(f32, f32)>)>,
}

/// The strips `lights` holds, linear pixels in rows, top first.
fn read(lights: &[[f32; 3]], w: usize, h: usize) -> Option<Strips> {
    if w.min(h) < 32 {
        return None;
    }
    let logs: Vec<[f32; 3]> = lights.iter().map(|p| p.map(|v| v.max(1e-4).log10())).collect();
    let lean = lean(&logs, w, h);
    let logs = upright(&logs, w, h, lean);
    let mut best: Option<(f32, Strips)> = None;
    for (i, base) in bases(lights).iter().enumerate() {
        let read = under(&logs, w, h, base, lean);
        let score = read.worth() - i as f32 * LIKELIER;
        if best.as_ref().is_none_or(|b| score > b.0) {
            best = Some((score, read));
        }
    }
    best.map(|b| b.1)
}

/// The strips the scan holds if its bare film is `base`.
fn under(logs: &[[f32; 3]], w: usize, h: usize, base: &Base, lean: f32) -> Strips {
    let plane = Plane::new(logs, w, h, base);
    let turned = std::cell::OnceCell::new();
    let mut held: Vec<(Strip, usize, bool, Vec<(f32, f32)>)> = pieces(&plane)
        .into_iter()
        .filter_map(|b| {
            let along = b.x.1 - b.x.0 >= b.y.1 - b.y.0;
            let (p, b) = if along { (&plane, b) } else { (turned.get_or_init(|| plane.turned()), Piece { x: b.y, y: b.x }) };
            let s = strip(p, &b)?;
            // No picture is lighter than its own film: the lamp inside one says the film is another tone.
            let (mut lit, mut of) = (0, 0);
            for x in (b.x.0..b.x.1).step_by(3) {
                let out = (s.rows.0..s.rows.1).step_by(3).filter(|&y| p.at(x, y) == OUT).count();
                let all = (s.rows.1 - s.rows.0).div_ceil(3);
                if out * 10 < all * 9 {
                    lit += out;
                    of += all;
                }
            }
            (base.lamp == f32::MAX || lit as f32 <= PIERCED * of as f32).then_some((s, b.x.0, along))
        })
        .map(|(s, at, along)| (s, at, along, Vec::new()))
        .collect();
    // Rows of one camera's pictures are as tall as each other: what is far smaller is edge print, a clip, a stain.
    let tall = held.iter().map(|h| h.0.rows.1 - h.0.rows.0).max().unwrap_or(0);
    held.retain(|h| (h.0.rows.1 - h.0.rows.0) * 5 > tall * 3);
    for h in &mut held {
        h.3 = h.0.scores();
    }
    Strips { size: (w, h), lean, held }
}

impl Strips {
    /// The scan's pictures told by itself alone, none unless each says enough.
    fn alone(&self) -> Vec<Frame> {
        let views = self.views(None);
        if self.worth() < SAID * views.len() as f32 { Vec::new() } else { several(views) }
    }

    /// How much of the scan is said by its best format, a frame at a time.
    fn worth(&self) -> f32 {
        let s = self.scores();
        s.iter().copied().fold(f32::MIN, f32::max)
    }

    /// What each format scores over every strip of the scan.
    fn scores(&self) -> Vec<f32> {
        // A format one step away is the same one, read a pixel longer.
        let near = |s: &[(f32, f32)], k: usize| s[k.saturating_sub(1)..(k + 2).min(RATIOS)].iter().map(|s| s.0).fold(-3.0, f32::max);
        (0..RATIOS).map(|k| self.held.iter().map(|(_, _, _, s)| near(s, k) + s[k].0.max(-3.0) * 0.1).sum()).collect()
    }

    /// The scan's own format, a step of `RATIOS`.
    fn format(&self) -> Option<usize> {
        let s = self.scores();
        (!self.held.is_empty()).then(|| (0..RATIOS).max_by(|a, b| s[*a].total_cmp(&s[*b])))?
    }

    /// The pictures of the scan, at its own format or the one the roll's other scans hold.
    fn views(&self, told: Option<usize>) -> Vec<Frame> {
        let Some(k) = told.or_else(|| self.format()) else { return Vec::new() };
        let mut out = Vec::new();
        for (s, at, along, scores) in &self.held {
            let near = (k.saturating_sub(2)..(k + 3).min(RATIOS)).max_by(|a, b| scores[*a].0.total_cmp(&scores[*b].0)).unwrap_or(k);
            for (from, to) in s.frames(near, scores[near].1, told.is_some()).unwrap_or_default() {
                let (x, y) = ((at + from, at + to), s.rows);
                out.push(place(if *along { (x, y) } else { (y, x) }, self.size, self.lean));
            }
        }
        in_order(&mut out, |f| *f);
        out
    }
}

/// The format a roll's scans hold together, where most of them surely show several pictures of it: what the others are read at.
fn shared(scans: &[&Strips]) -> Option<usize> {
    if scans.len() < 2 {
        return None;
    }
    let scores: Vec<Vec<f32>> = scans.iter().map(|s| s.scores()).collect();
    let sum: Vec<f32> = (0..RATIOS).map(|k| scores.iter().map(|s| s[k]).sum()).collect();
    let k = (0..RATIOS).max_by(|a, b| sum[*a].total_cmp(&sum[*b]))?;
    let sure = scans.iter().filter(|s| s.format().is_some_and(|f| f.abs_diff(k) < 4) && !s.alone().is_empty()).count();
    (sure * 2 > scans.len()).then_some(k)
}

/// A box of the upright plane as the scan holds it, inside the picture where that leans.
fn place((x, y): ((usize, usize), (usize, usize)), (w, h): (usize, usize), lean: f32) -> Frame {
    let t = f64::from(lean.to_radians().tan());
    let (cx, cy) = ((x.0 + x.1) as f64 / 2.0, (y.0 + y.1) as f64 / 2.0);
    let (mx, my) = (cx - t * (cy - h as f64 / 2.0), cy + t * (cx - w as f64 / 2.0));
    let (hw, hh) = ((x.1 - x.0) as f64 / 2.0, (y.1 - y.0) as f64 / 2.0);
    let (hw, hh) = (hw - t.abs() * hh, hh - t.abs() * hw);
    let share = |v: f64, of: usize| (v / of as f64).clamp(0.0, 1.0);
    Frame { left: share(mx - hw, w), top: share(my - hh, h), right: share(mx + hw, w), bottom: share(my + hh, h) }
}
