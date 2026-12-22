//! Where a negative's picture lies on its scan, read off its preview: inside the holder, the perforations and the film's
//! bare edge, so a photo is measured on its picture alone.

use crate::display::Screen;
use oni_settings::cg::Rect;
use oni_settings::frame::Geometry;
use oni_settings::geometry::proposal;
use std::path::Path;

/// The side the preview is read at: a rebate a hundredth of the scan wide holds six pixels.
const SIDE: usize = 640;
/// The share of the film's light under which a pixel lets none through, the holder's.
const OPAQUE: f32 = 0.06;
/// The density over the bare film past which a pixel is the picture's, past the lamp's own fall-off.
const DENSE: f32 = 0.06;
/// How far two densities of the bare film may part, the lamp's fall-off across the scan and the film's grain in it.
const SAME: f32 = 0.06;
/// How many pixels in a row the picture's edge holds dense, so a speck or a scratch in the rebate is none.
const RUN: usize = 6;
/// The band past the holder the bare film is read in, and how much farther the picture's edge is looked for, as shares
/// of the scan: a frame inside the picture starts farther.
const BAND: f32 = 0.045;
const REACH: f32 = 0.10;
/// The share of a side's lines that turn dense on one line for it to be the picture's edge, and the room that line has
/// to lean in on a scan laid a little aslant.
const SHARE: f32 = 0.2;
const LEAN: f32 = 0.016;
/// How far inside the edges found the window stands, a share of the picture.
const INSET: f64 = 0.01;
/// The share of a roll's photos whose picture holds the roll's window, one misread leaving it whole.
const HELD: f32 = 0.9;

/// The window `path` is measured in, a share of its scan turned as `geometry` turns it: its picture where the film's edges
/// show, else clear of the frame's edges.
pub fn window_of(path: &Path, geometry: &Geometry) -> Rect {
    read(path, geometry).unwrap_or_else(|| proposal(geometry.crop, false))
}

/// The window a whole roll is measured in, the one the pictures of its `photos` hold, each turned as its geometry says;
/// none where no film's edge shows.
pub fn window_over(photos: &[(String, Geometry)]) -> Option<Rect> {
    let found: Vec<Rect> = each(photos, |(p, g)| read(Path::new(p), g)).into_iter().flatten().collect();
    if found.is_empty() {
        return None;
    }
    let deepest = |of: fn(&Rect) -> f64| f64::from(rank(found.iter().map(|r| of(r) as f32).collect(), HELD));
    let (left, low) = (deepest(|r| r.x), deepest(|r| r.y));
    let (right, high) = (deepest(|r| 1.0 - r.x - r.width), deepest(|r| 1.0 - r.y - r.height));
    Some(Rect { x: left, y: low, width: 1.0 - left - right, height: 1.0 - low - high })
}

/// `read` on every photo across the cores, in order: a preview takes some twenty milliseconds, a roll holds forty.
fn each<P: Sync, T: Send>(photos: &[P], read: impl Fn(&P) -> T + Sync) -> Vec<T> {
    let share = photos.len().div_ceil(std::thread::available_parallelism().map_or(1, |n| n.get())).max(1);
    let read = &read;
    std::thread::scope(|scope| {
        let parts: Vec<_> = photos.chunks(share).map(|of| scope.spawn(move || of.iter().map(read).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().expect("a share of the previews")).collect()
    })
}

fn read(path: &Path, geometry: &Geometry) -> Option<Rect> {
    let whole = Geometry { crop: Rect::UNIT, measure_window: None, ..*geometry };
    let (rgba, w, h) = crate::preview::preview(path, SIDE, Screen::Srgb, &whole)?;
    let light: [f32; 256] = std::array::from_fn(|c| {
        let v = c as f32 / 255.0;
        if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    });
    let lights: Vec<[f32; 3]> = rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2]].map(|c| light[c as usize])).collect();
    picture(&lights, w, h)
}

/// A side of the scan, walked from its edge inward.
#[derive(Clone, Copy)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

const SIDES: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

impl Side {
    /// The place, rows top first, of the pixel `depth` in from this side on its `line`.
    fn at(self, line: usize, depth: usize, w: usize, h: usize) -> usize {
        match self {
            Side::Left => line * w + depth,
            Side::Right => line * w + w - 1 - depth,
            Side::Top => depth * w + line,
            Side::Bottom => (h - 1 - depth) * w + line,
        }
    }

    /// How many lines this side has and how deep they run.
    fn size(self, w: usize, h: usize) -> (usize, usize) {
        match self {
            Side::Left | Side::Right => (h, w),
            Side::Top | Side::Bottom => (w, h),
        }
    }

    /// The sides this one's lines start and end on.
    fn ends(self) -> (Side, Side) {
        match self {
            Side::Left | Side::Right => (Side::Top, Side::Bottom),
            Side::Top | Side::Bottom => (Side::Left, Side::Right),
        }
    }
}

/// The value at share `p` of `values`, the nearest rank.
fn rank(mut values: Vec<f32>, p: f32) -> f32 {
    let at = (p * (values.len() - 1) as f32).round() as usize;
    *values.select_nth_unstable_by(at, f32::total_cmp).1
}

/// The window inside the picture a negative's scan holds, `lights` its linear pixels in rows, top first; none where no
/// bare film shows round it, as on a scan cropped to its picture.
fn picture(lights: &[[f32; 3]], w: usize, h: usize) -> Option<Rect> {
    if w.min(h) < 64 {
        return None;
    }
    let film = rank(lights.iter().map(|p| p[0]).collect(), 0.6);
    let holder = SIDES.map(|side| {
        let (lines, deep) = side.size(w, h);
        let middle = lines * 15 / 100..lines * 85 / 100;
        rank(middle.map(|l| (0..deep).take_while(|&d| lights[side.at(l, d, w, h)][0] < film * OPAQUE).count() as f32).collect(), HELD) as usize
    });
    let band = ((w.max(h) as f32 * BAND) as usize).max(RUN);
    let held = |s: Side| holder[s as usize];
    if held(Side::Left) + held(Side::Right) + 4 * band > w || held(Side::Top) + held(Side::Bottom) + 4 * band > h {
        return None;
    }
    // The lines clear of the holder at both their ends.
    let lines = |side: Side| {
        let (first, last) = side.ends();
        held(first) + 4..side.size(w, h).0 - held(last) - 4
    };
    let bare = bare_film(&SIDES.map(|s| lines(s).flat_map(|l| (3..band).map(move |d| (l, d))).map(|(l, d)| lights[s.at(l, held(s) + d, w, h)]).collect()))?;
    let density: Vec<[f32; 3]> = lights.iter().map(|p| [0, 1, 2].map(|c| -(p[c].max(1e-4) / bare[c]).log10())).collect();
    // The bare film is the lightest of it: where the picture holds lighter, what stood round it was no film's edge.
    let (across, down) = (held(Side::Left) + band..w - held(Side::Right) - band, held(Side::Top) + band..h - held(Side::Bottom) - band);
    let lighter = down.clone().map(|y| across.clone().filter(|x| density[y * w + x].iter().all(|d| *d < -0.05)).count()).sum::<usize>();
    if lighter * 20 > across.len() * down.len() {
        return None;
    }
    let edge = SIDES.map(|side| held(side) + past(side, &density, (w, h), held(side), lines(side), band) + 1);
    let (x, y) = (edge[0] as f64 / w as f64, edge[3] as f64 / h as f64);
    let (width, height) = (1.0 - x - edge[1] as f64 / w as f64, 1.0 - y - edge[2] as f64 / h as f64);
    (width > 0.3 && height > 0.3).then(|| Rect { x: x + INSET * width, y: y + INSET * height, width: width * (1.0 - 2.0 * INSET), height: height * (1.0 - 2.0 * INSET) })
}

/// The bare film's light in `ring`, each side's pixels just past the holder: the lightest that three sides share, the
/// perforations, lighter, being on two alone; none where none is shared.
fn bare_film(ring: &[Vec<[f32; 3]>; 4]) -> Option<[f32; 3]> {
    let logs = ring.each_ref().map(|side| side.iter().map(|p| p.map(|v| v.max(1e-4).log10())).collect::<Vec<_>>());
    let all: Vec<[f32; 3]> = logs.iter().flatten().copied().collect();
    if all.is_empty() {
        return None;
    }
    [0.98, 0.95, 0.9, 0.8, 0.7, 0.6, 0.5].into_iter().find_map(|share| {
        let level = rank(all.iter().map(|p| p[2]).collect(), share);
        let at: Vec<_> = all.iter().filter(|p| (p[2] - level).abs() < SAME / 2.0).collect();
        let light = [0, 1, 2].map(|c| rank(at.iter().map(|p| p[c]).collect(), 0.5));
        let held = |side: &Vec<[f32; 3]>| side.iter().filter(|p| (0..3).all(|c| (p[c] - light[c]).abs() < SAME)).count() * 12 >= side.len().max(1);
        (logs.iter().filter(|s| held(s)).count() >= 3).then(|| light.map(|l| 10f32.powf(l)))
    })
}

/// How far past the holder `side`'s picture starts: where most of its lines turn dense on one line, else past its
/// perforations, the picture there as clear as the film.
fn past(side: Side, density: &[[f32; 3]], (w, h): (usize, usize), holder: usize, lines: std::ops::Range<usize>, band: usize) -> usize {
    let reach = (REACH * (side.size(w, h).1 - holder) as f32) as usize + band / 2;
    // Each line with its two neighbours, so the film's grain is no edge.
    let at = |l: usize, d: usize, c: usize| (l.max(lines.start + 1) - 1..=(l + 1).min(lines.end - 1)).map(|k| density[side.at(k, holder + d, w, h)][c]).sum::<f32>() / 3.0;
    let punched: Vec<f32> = lines.clone().filter_map(|l| (0..band * 2).rev().find(|&d| at(l, d, 2) < -0.2).filter(|_| (0..band).any(|d| at(l, d, 2) < -0.2))).map(|d| d as f32 + 1.0).collect();
    let perforated = if punched.len() * 12 > lines.len() { rank(punched, HELD) as usize } else { 0 };
    let dense = |l: usize, d: usize| (0..3).any(|c| at(l, d, c) > DENSE);
    let turns: Vec<usize> = lines
        .clone()
        .filter_map(|l| {
            let row: Vec<bool> = (0..reach + RUN).map(|d| dense(l, d)).collect();
            // Past the holder's own shadow, the film reached; a line it never clears starts on the picture.
            let Some(clear) = (perforated..reach).find(|&d| !row[d]) else { return Some(perforated) };
            if clear > perforated + band {
                return None;
            }
            (clear..reach).find(|&d| row[d..d + RUN].iter().filter(|x| **x).count() >= RUN - 1)
        })
        .collect();
    let lean = ((LEAN * lines.len() as f32) as usize).max(RUN);
    let on = |from: usize| turns.iter().filter(move |t| (from..from + lean).contains(*t));
    let (from, count) = (0..reach).map(|o| (o, on(o).count())).fold((0, 0), |best, o| if o.1 > best.1 { o } else { best });
    if count as f32 >= SHARE * lines.len() as f32 {
        rank(on(from).map(|t| *t as f32).collect(), HELD) as usize
    } else {
        perforated.max(4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scan `w` by `h`: the opaque holder `held` pixels in, the bare film `rebate` more, perforated along its length,
    /// then `scene` of each pixel's place in the picture.
    fn scan(w: usize, h: usize, held: usize, rebate: usize, scene: impl Fn(f32, f32) -> [f32; 3]) -> Vec<[f32; 3]> {
        const FILM: [f32; 3] = [0.6, 0.26, 0.18];
        let inside = |v: usize, all: usize, by: usize| v >= by && v < all - by;
        (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                if !(inside(x, w, held) && inside(y, h, held)) {
                    return [0.001; 3];
                }
                if !(inside(x, w, held + rebate) && inside(y, h, held + rebate)) {
                    let punched = !inside(y, h, held + rebate / 2) && x % 40 < 14;
                    return if punched { [1.0; 3] } else { FILM };
                }
                let all = held + rebate;
                let d = scene((x - all) as f32 / (w - 2 * all) as f32, (y - all) as f32 / (h - 2 * all) as f32);
                [0, 1, 2].map(|c| FILM[c] * 10f32.powf(-d[c]))
            })
            .collect()
    }

    fn edges(r: Rect) -> [f64; 4] {
        [r.x, r.y, 1.0 - r.x - r.width, 1.0 - r.y - r.height]
    }

    #[test]
    fn the_window_stands_just_inside_the_picture_clear_of_the_holder_and_the_film_s_edge() {
        let (w, h) = (640, 430);
        let bright = scan(w, h, 12, 16, |x, y| [0.3 + 0.8 * x, 0.3 + 0.8 * y, 0.5 + 0.5 * x * y]);
        let found = edges(picture(&bright, w, h).expect("a film's edges"));
        for (got, all) in found.into_iter().zip([w, h, w, h]) {
            let edge = 28.0 / all as f64;
            assert!(got > edge && got < edge + 0.025, "{found:?} for {edge}");
        }
        // Twin: the holder and the bare film alone out of the way, the window stands on them.
        let nothing = scan(w, h, 0, 0, |x, y| [0.3 + 0.8 * x, 0.3 + 0.8 * y, 0.5 + 0.5 * x * y]);
        assert!(picture(&nothing, w, h).is_none_or(|r| edges(r)[0] < 28.0 / w as f64), "a scan cropped to its picture has no edge to find");
    }

    /// A night photo's edges are as clear as the bare film: the window clears the holder and the perforations, and a lit
    /// room inside the picture is no edge of it.
    #[test]
    fn a_night_photo_s_window_clears_the_holder_and_a_lit_room_in_it_is_no_edge() {
        let (w, h) = (640, 430);
        let lit = |from: f32| scan(w, h, 12, 16, move |x, y| if (from..1.0 - from).contains(&x) && (from..1.0 - from).contains(&y) { [1.0; 3] } else { [0.0; 3] });
        let found = edges(picture(&lit(0.25), w, h).expect("a film's edges"));
        assert!(found.iter().zip([w, h, w, h]).all(|(got, all)| *got > 13.0 / all as f64 && *got < 0.08), "{found:?}");
        // Twin: the same room up to the picture's edge is its edge.
        let edge = edges(picture(&lit(0.0), w, h).unwrap());
        assert!(edge.iter().zip(&found).all(|(a, b)| a >= b) && edge[0] > 28.0 / w as f64, "{edge:?}");
    }

    /// Real scans where `ONI_RAW_DIR` names a folder of negatives: no window holds a pixel of the holder.
    #[test]
    fn no_real_scan_s_window_holds_its_holder() {
        let Some(dir) = std::env::var_os("ONI_RAW_DIR") else { return eprintln!("SKIPPED: no ONI_RAW_DIR") };
        let paths: Vec<String> = std::fs::read_dir(dir).unwrap().filter_map(Result::ok).map(|e| e.path().to_string_lossy().into_owned()).filter(|p| !p.ends_with(".json")).collect();
        let dark = |p: &String, r: Rect| {
            let (rgba, w, h) = crate::preview::preview(Path::new(p), SIDE, Screen::Srgb, &Geometry::default())?;
            let inside = |v: usize, all: usize, from: f64, size: f64| (from..from + size).contains(&((v as f64 + 0.5) / all as f64));
            let seen: Vec<bool> = (0..w * h).filter(|i| inside(i % w, w, r.x, r.width) && inside(h - 1 - i / w, h, r.y, r.height)).map(|i| rgba[i * 4..i * 4 + 3].iter().all(|c| *c < 12)).collect();
            Some(seen.iter().filter(|d| **d).count() as f64 / seen.len() as f64)
        };
        let read: Vec<_> = each(&paths, |p| super::read(Path::new(p), &Geometry::default()).and_then(|r| Some((r, dark(p, r)?, dark(p, Rect::UNIT)?)))).into_iter().flatten().collect();
        assert!(read.len() * 10 >= paths.len() * 9, "{} of {} scans", read.len(), paths.len());
        assert!(read.iter().all(|(r, held, _)| *held < 0.01 && r.width > 0.75 && r.height > 0.75), "{read:?}");
        // Twin: the whole scan holds it.
        assert!(read.iter().filter(|(_, _, whole)| *whole > 0.02).count() * 2 > read.len());
        let photos: Vec<_> = paths.into_iter().map(|p| (p, Geometry::default())).collect();
        let roll = window_over(&photos).expect("the roll's window");
        assert!(roll.width > 0.75 && roll.height > 0.75, "{roll:?}");
    }
}
