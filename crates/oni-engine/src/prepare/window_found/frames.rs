//! One frame told from its neighbours where a scan shows more of the film than its picture.

use super::{RUN, SAME, Side};

/// The long side over the short one of the frames cameras make, and how far, in its logarithm, a frame may stand from one.
const FORMATS: [f32; 8] = [1.0, 1.24, 1.35, 1.5, 2.0, 2.4, 2.7, 3.0];
const FITS: f32 = 0.05;
/// The longest opening, 24 mm tall on a perforated film, that holds one frame alone: 36 mm and the bare film round it,
/// the next frame's picture starting 38 mm away.
const LONGEST: f32 = 1.65;
/// The leans the bare film between two frames is looked for at, a share of its length, upright first.
const LEANS: [f32; 7] = [0.0, 0.006, -0.006, 0.012, -0.012, 0.018, -0.018];

/// `edge` drawn in to one frame, to the bare film between it and its neighbours: on both sides, or on one where the opening
/// is no camera's format. `ends` says the sides that stop within the scan, `perforated` a 35 mm film, `edge` at its height.
pub(super) fn one_frame(edge: [usize; 4], ends: [bool; 4], perforated: bool, density: &[[f32; 3]], (w, h): (usize, usize)) -> [usize; 4] {
    let off = |e: &[usize; 4]| {
        let (a, b) = ((w - e[0] - e[1]) as f32, (h - e[2] - e[3]) as f32);
        FORMATS.iter().map(|f| ((a.max(b) / a.min(b)) / f).ln().abs()).fold(f32::MAX, f32::min)
    };
    if edge[0] + edge[1] + RUN > w || edge[2] + edge[3] + RUN > h {
        return edge;
    }
    let (mut between, mut beside) = ((FITS, None), (FITS, None));
    for (near, far) in [(Side::Left, Side::Right), (Side::Top, Side::Bottom)] {
        let gaps = [near, far].map(|side| gaps(side, edge, density, (w, h)));
        let whole = [near, far].map(|side| ends[side as usize].then_some(edge[side as usize]));
        let from = |k: usize| gaps[k].iter().map(|d| (*d, true)).chain(whole[k].map(|d| (d, false))).collect::<Vec<_>>();
        for (a, one) in from(0) {
            for (b, two) in from(1) {
                let mut cut = edge;
                (cut[near as usize], cut[far as usize]) = (a, b);
                let best = if one && two { &mut between } else { &mut beside };
                if (one || two) && off(&cut) < best.0 {
                    *best = (off(&cut), Some(cut));
                }
            }
        }
    }
    let (across, down) = ((w - edge[0] - edge[1]) as f32, (h - edge[2] - edge[3]) as f32);
    let one = if perforated { across.max(down) <= across.min(down) * LONGEST } else { off(&edge) < FITS };
    let fits = one.then_some(edge);
    between.1.or(fits.filter(|_| ends == [true; 4])).or(beside.1).or(fits).unwrap_or_else(|| squared(edge, ends, (w, h)))
}

/// `edge` where the film runs on past the scan both ways and nothing parts its frames: drawn in to the square in the
/// middle, which lies in the picture of every camera's format.
pub(super) fn squared(edge: [usize; 4], ends: [bool; 4], (w, h): (usize, usize)) -> [usize; 4] {
    let open = [w - edge[0] - edge[1], h - edge[2] - edge[3]];
    let mut cut = edge;
    for (k, side) in [(0, 0), (1, 2)] {
        if !ends[side] && !ends[side + 1] && open[k] > open[1 - k] {
            let by = (open[k] - open[1 - k]) / 2;
            (cut[side], cut[side + 1]) = (edge[side] + by, edge[side + 1] + by);
        }
    }
    cut
}

/// Where a frame starts past the bare film that parts it from its neighbour, on the way in from `side`: a line clear from
/// end to end with a picture beyond it, so a clear wall round what the photo shows is none.
fn gaps(side: Side, edge: [usize; 4], density: &[[f32; 3]], (w, h): (usize, usize)) -> Vec<usize> {
    let ((first, last), (all, deep)) = (side.ends(), side.size(w, h));
    let lines = edge[first as usize] + 2..all - edge[last as usize] - 2;
    let middle = (lines.start + lines.end) as f32 / 2.0;
    let clear = |l: usize, d: f32| density[side.at(l, (d.max(0.0) as usize).min(deep - 1), w, h)].iter().all(|v| v.abs() < SAME);
    // A scan laid aslant leans the line, which carries its far end this much deeper.
    let bare = |d: usize| {
        let crossed = |lean: f32| lines.clone().filter(|&l| clear(l, d as f32 + lean * (l as f32 - middle))).count() * 20 >= lines.len() * 19;
        LEANS.into_iter().find(|lean| crossed(*lean)).map(|lean| (lean.abs() * lines.len() as f32 / 2.0) as usize)
    };
    let (mut found, mut beyond, mut under) = (Vec::new(), 0, None);
    for d in edge[side as usize]..deep / 2 {
        match (bare(d), under) {
            (Some(by), _) => under = Some(d + by + 2),
            (None, Some(start)) => {
                if beyond > RUN {
                    found.push(start);
                }
                (beyond, under) = (beyond + 1, None);
            }
            (None, None) => beyond += 1,
        }
    }
    found
}
