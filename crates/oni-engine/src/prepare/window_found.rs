//! Where a negative's picture lies on its scan, read off its preview: inside the holder, the perforations and the film's
//! bare edge, so a photo is measured on its picture alone.

use crate::across::each;
use crate::display::Screen;
use oni_settings::cg::Rect;
use oni_settings::frame::Geometry;
use oni_settings::geometry::proposal;
use std::path::Path;

mod frames;
#[cfg(test)]
mod tests;
use frames::{one_frame, squared};

/// The side the preview is read at: a rebate a hundredth of the scan wide holds six pixels.
const SIDE: usize = 640;
/// The share of the film's light under which a pixel lets none through, the holder's.
const OPAQUE: f32 = 0.06;
/// The light under which a pixel says nothing of the film's, and the one past which it is the bare lamp's.
const BLACK: f32 = 0.004;
const LAMP: f32 = 0.7;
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
/// How far inside the holder it stands where no film's edge says where the picture starts.
const UNSURE: f64 = 0.06;
/// The share of a side just past the holder that is bare film where the film runs on under the two others.
const MOST: f32 = 0.12;
/// How much clearer in blue than the bare film a pixel of a perforation is, which shows the lamp: no picture on a negative is.
const PUNCHED: f32 = 0.2;
/// The share of a side's lines a row of perforations lights, 42 % of a 35 mm film's length, and the one its last pixels do.
const ROW: std::ops::RangeInclusive<f32> = 0.2..=0.7;
const ROW_ENDS: f32 = 0.02;
/// How deep a row of perforations is looked for, a share of the scan.
const DEEPEST: usize = 3;
/// The bare film between a 35 mm film's perforations and its picture, 0.7 mm, as shares of what parts its two rows,
/// 25.4 mm, and of a perforation's own depth, 2.8 mm.
const PAST_ROWS: f32 = 0.7 / 25.4;
const PAST_ROW: f32 = 0.7 / 2.8;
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

    fn facing(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
            Side::Top => Side::Bottom,
            Side::Bottom => Side::Top,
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

/// The window inside the picture a negative's scan holds, `lights` its linear pixels in rows, top first; clear of the
/// holder alone where no bare film shows round the picture; none on a scan cropped to it, which shows neither.
fn picture(lights: &[[f32; 3]], w: usize, h: usize) -> Option<Rect> {
    if w.min(h) < 64 {
        return None;
    }
    let lit = lights.iter().map(|p| p[0]).filter(|v| *v > BLACK).collect::<Vec<_>>();
    let film = if lit.is_empty() { return None } else { rank(lit, 0.6) };
    // The holder lets no light through; where the film lies on a bare lamp, the lamp's white stands round it.
    let around = |p: &[f32; 3]| p[0] < film * OPAQUE || p.iter().all(|v| *v > LAMP);
    let holder = SIDES.map(|side| {
        let (lines, deep) = side.size(w, h);
        let depth = |l: usize| (0..deep).take_while(|&d| around(&lights[side.at(l, d, w, h)])).count();
        let on_lamp = |l: usize, depth: usize| depth > 0 && lights[side.at(l, depth - 1, w, h)].iter().all(|v| *v > LAMP);
        // The lines that cross the film, its ends left out: the film may be a strip, or lie off the middle.
        let open: Vec<(usize, bool)> = (0..lines).map(|l| (l, depth(l))).filter(|(_, d)| d * 5 < deep * 4).map(|(l, d)| (d, on_lamp(l, d))).collect();
        let middle = &open[open.len() / 6..open.len() - open.len() / 6];
        // Lamp on some lines alone is a row of perforations the scan's edge cuts, the film's own and no holder.
        let punched = ROW.contains(&(middle.iter().filter(|(_, lamp)| *lamp).count() as f32 / middle.len().max(1) as f32));
        let held: Vec<f32> = middle.iter().filter(|(_, lamp)| !(punched && *lamp)).map(|(d, _)| *d as f32).collect();
        if held.is_empty() { 0 } else { rank(held, HELD) as usize }
    });
    framed(lights, (w, h), holder).or_else(|| {
        let open = (w.saturating_sub(holder[0] + holder[1]), h.saturating_sub(holder[2] + holder[3]));
        let held = holder.iter().any(|d| *d > RUN) && open.0 * 10 > w * 3 && open.1 * 10 > h * 3;
        held.then(|| inside(squared(holder, holder.map(|d| d > RUN), (w, h)), (w, h), UNSURE))
    })
}

/// The rectangle `edge` leaves of a scan, left, right, top and bottom in pixels, `inset` of its size farther in.
fn inside(edge: [usize; 4], (w, h): (usize, usize), inset: f64) -> Rect {
    let (x, y) = (edge[0] as f64 / w as f64, edge[3] as f64 / h as f64);
    let (width, height) = (1.0 - x - edge[1] as f64 / w as f64, 1.0 - y - edge[2] as f64 / h as f64);
    Rect { x: x + inset * width, y: y + inset * height, width: width * (1.0 - 2.0 * inset), height: height * (1.0 - 2.0 * inset) }
}

/// The picture inside the bare film that stands past the `holder`; none where no bare film shows.
fn framed(lights: &[[f32; 3]], (w, h): (usize, usize), holder: [usize; 4]) -> Option<Rect> {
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
    let over = |bare: [f32; 3]| lights.iter().map(|p| [0, 1, 2].map(|c| -(p[c].max(1e-4) / bare[c]).log10())).collect::<Vec<_>>();
    let mut density = over(bare);
    let mut rows = SIDES.map(|side| perforations(side, &density, (w, h), held(side), lines(side)));
    // A film is perforated one way alone, the nearest the scan's edge: anything else that clear is the photo's own.
    let nearest = |a: Side, b: Side| [a, b].into_iter().filter_map(|s| rows[s as usize]).map(|(from, _)| from).min().unwrap_or(usize::MAX);
    let along = nearest(Side::Top, Side::Bottom) <= nearest(Side::Left, Side::Right);
    let others = if along { [Side::Left, Side::Right] } else { [Side::Top, Side::Bottom] };
    others.into_iter().for_each(|s| rows[s as usize] = None);
    let clear = SIDES.map(|side| {
        let Some((_, inner)) = rows[side as usize] else { return 0 };
        let facing = side.facing();
        let gap = match rows[facing as usize] {
            Some((_, other)) => (side.size(w, h).1 - held(side) - held(facing) - inner - other) as f32 * PAST_ROWS,
            None => rows[side as usize].map_or(0, |(from, to)| to - from) as f32 * PAST_ROW,
        };
        inner + gap.round() as usize
    });
    // Where the film runs past the scan its edges hold its neighbours' pictures: bare for sure is past its perforations.
    let sure: Vec<[f32; 3]> = SIDES
        .iter()
        .filter_map(|s| rows[*s as usize].map(|(_, inner)| (*s, inner + 1..clear[*s as usize].max(inner + 2))))
        .flat_map(|(s, deep)| lines(s).flat_map(move |l| deep.clone().map(move |d| (l, d))).map(move |(l, d)| lights[s.at(l, held(s) + d, w, h)]))
        .collect();
    if !sure.is_empty() && others.into_iter().any(|s| held(s) <= RUN) {
        density = over([0, 1, 2].map(|c| rank(sure.iter().map(|p| p[c]).collect(), 0.5)));
    }
    // The bare film is the lightest of it: where the picture holds lighter, what stood round it was no film's edge.
    let from = |side: Side| held(side) + band.max(clear[side as usize]);
    if from(Side::Left) + from(Side::Right) >= w || from(Side::Top) + from(Side::Bottom) >= h {
        return None;
    }
    let (across, down) = (from(Side::Left)..w - from(Side::Right), from(Side::Top)..h - from(Side::Bottom));
    let lighter = down.clone().map(|y| across.clone().filter(|x| density[y * w + x].iter().all(|d| *d < -0.05)).count()).sum::<usize>();
    if lighter * 20 > across.len() * down.len() {
        return None;
    }
    let starts = SIDES.map(|side| past(side, &density, (w, h), held(side), lines(side), band, clear[side as usize]));
    let edge = SIDES.map(|side| held(side) + starts[side as usize].0 + 1);
    // Where nothing stands round the film nor marks the picture's start, the film runs on past the scan.
    let ends = SIDES.map(|side| held(side) > RUN || starts[side as usize].1);
    let edge = one_frame(edge, ends, rows.iter().any(Option::is_some), &density, (w, h));
    let found = inside(edge, (w, h), INSET);
    (found.width > 0.3 && found.height > 0.3).then_some(found)
}

/// The bare film's light in `ring`, each side's pixels just past the holder: the lightest that three sides share, or two
/// facing ones hold for the most part, the film running on under the others; the perforations are neither.
fn bare_film(ring: &[Vec<[f32; 3]>; 4]) -> Option<[f32; 3]> {
    let logs = ring.each_ref().map(|side| side.iter().map(|p| p.map(|v| v.max(1e-4).log10())).collect::<Vec<_>>());
    let all: Vec<[f32; 3]> = logs.iter().flatten().copied().collect();
    if all.is_empty() {
        return None;
    }
    let lightest = |lamp: bool| {
        [0.98, 0.95, 0.9, 0.8, 0.7, 0.6, 0.5].into_iter().find_map(|share| {
            let level = rank(all.iter().map(|p| p[2]).collect(), share);
            let at: Vec<_> = all.iter().filter(|p| (p[2] - level).abs() < SAME / 2.0).collect();
            let light = [0, 1, 2].map(|c| rank(at.iter().map(|p| p[c]).collect(), 0.5));
            let holds = logs.each_ref().map(|side| side.iter().filter(|p| (0..3).all(|c| (p[c] - light[c]).abs() < SAME)).count() as f32 / side.len().max(1) as f32);
            let facing = |a: Side, b: Side| holds[a as usize].min(holds[b as usize]) > MOST;
            let shared = holds.iter().filter(|s| **s * 12.0 >= 1.0).count() >= 3;
            let light = light.map(|l| 10f32.powf(l));
            // The perforations show the bare lamp, on every side too.
            let film = light.iter().any(|v| *v < LAMP);
            (film != lamp && (shared || film && (facing(Side::Left, Side::Right) || facing(Side::Top, Side::Bottom)))).then_some(light)
        })
    };
    // A film as clear as the lamp is taken for it only where nothing darker stands round the picture.
    lightest(false).or_else(|| lightest(true))
}

/// The row of perforations along `side`, from its first depth past the holder to the one past its last; none where no
/// line shows the lamp again and again.
fn perforations(side: Side, density: &[[f32; 3]], (w, h): (usize, usize), holder: usize, lines: std::ops::Range<usize>) -> Option<(usize, usize)> {
    let lit = |d: usize| lines.clone().filter(|l| density[side.at(*l, holder + d, w, h)][2] < -PUNCHED).count() as f32 / lines.len().max(1) as f32;
    let lights: Vec<f32> = (0..(side.size(w, h).1 / DEEPEST).saturating_sub(holder)).map(lit).collect();
    let from = lights.windows(RUN / 2).position(|on| on.iter().all(|s| ROW.contains(s)))?;
    let on = lights[from..].iter().take_while(|s| **s > ROW_ENDS).count();
    // Lamp to the depth looked at is no row: the film ends there.
    (from + on < lights.len()).then_some((from, from + on))
}

/// How far past the holder `side`'s picture starts: where most of its lines turn dense on one line, else `perforated`,
/// clear of its perforations, the picture there as clear as the film; and whether bare film stands before it.
fn past(side: Side, density: &[[f32; 3]], (w, h): (usize, usize), holder: usize, lines: std::ops::Range<usize>, band: usize, perforated: usize) -> (usize, bool) {
    let reach = perforated + (REACH * (side.size(w, h).1 - holder - perforated) as f32) as usize + band / 2;
    // Each line with its two neighbours, so the film's grain is no edge.
    let at = |l: usize, d: usize, c: usize| (l.max(lines.start + 1) - 1..=(l + 1).min(lines.end - 1)).map(|k| density[side.at(k, holder + d, w, h)][c]).sum::<f32>() / 3.0;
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
        let start = rank(on(from).map(|t| *t as f32).collect(), HELD) as usize;
        (start, start > perforated)
    } else {
        (perforated.max(4), false)
    }
}
