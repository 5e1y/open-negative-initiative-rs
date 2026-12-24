//! What a scan shows of its film: its bare tone, its lean, how dense it is over that tone, and the pieces it lies in.

/// The light under which a share of the film's own is the holder's, and the one past which every channel is the bare lamp's.
const OPAQUE: f32 = 0.05;
const LAMP: f32 = 0.9;
/// How far from the bare film's density a pixel is still bare film: the lamp's fall-off and the grain in it.
pub(super) const SAME: f32 = 0.065;
/// The lean a strip may lie at, in degrees, and the step it is looked for at.
const LEAN: f32 = 2.0;
const STEP: f32 = 0.1;

/// A plane of the scan turned upright.
pub(super) struct Plane {
    w: usize,
    h: usize,
    /// Over the bare film's: how dense the densest channel is; `OUT` past the film.
    d: Vec<f32>,
}

pub(super) const OUT: f32 = f32::NEG_INFINITY;
/// Too dense to tell the holder from the darkest of a picture: which one it is, the film round it says.
const BLOCKED: f32 = 9.0;

pub(super) fn rank(mut v: Vec<f32>, p: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let at = (p * (v.len() - 1) as f32).round() as usize;
    *v.select_nth_unstable_by(at, f32::total_cmp).1
}

/// What the scan's bare film may be: its tone, and which of the scan's light is none of the film's.
#[derive(Clone, Copy, Debug)]
pub(super) struct Base {
    tone: [f32; 3],
    /// The sum of the three logs past which a pixel is the lamp's.
    pub(super) lamp: f32,
    /// A slide's film is dark where nothing was shot, a negative's clear.
    slide: bool,
}

const BINS: usize = 400;

/// The tones the bare film may have, the likeliest first: the lightest a good part of the scan holds, the next one where that
/// is the lamp seen round the film, and the darkest, a slide's.
pub(super) fn bases(lights: &[[f32; 3]]) -> Vec<Base> {
    let lit = rank(lights.iter().map(|p| p[0]).filter(|v| *v > 0.004).collect(), 0.6);
    let logs = |p: &[f32; 3]| p.map(|v| v.max(1e-4).log10());
    let sum = |p: &[f32; 3]| p[0] + p[1] + p[2];
    let film: Vec<[f32; 3]> = lights.iter().step_by(3).filter(|p| p[0] > lit * OPAQUE && !p.iter().all(|v| *v > LAMP)).map(logs).collect();
    if film.len() < 64 {
        return Vec::new();
    }
    let binned = |v: &[[f32; 3]]| {
        let mut bins = vec![0usize; BINS];
        v.iter().for_each(|p| bins[(((sum(p) + 12.0) / 0.03) as usize).min(BINS - 1)] += 1);
        bins
    };
    let held = |bins: &[usize], b: usize| bins[b.saturating_sub(3)..(b + 4).min(BINS)].iter().sum::<usize>();
    let level = |b: usize| (b as f32 + 0.5) * 0.03 - 12.0;
    let tone = |v: &[[f32; 3]], at: f32| {
        let near: Vec<_> = v.iter().filter(|p| (sum(p) - at).abs() < 0.09).collect();
        [0, 1, 2].map(|c| 10f32.powf(rank(near.iter().map(|p| p[c]).collect(), 0.5)))
    };
    let bins = binned(&film);
    // The lightest step of the tones under `under` that a fortieth of the film shares.
    let lightest = |under: f32| {
        let from = (0..BINS).rev().find(|&b| level(b) < under && held(&bins, b) > film.len() / 40)?;
        (from.saturating_sub(8)..=from).max_by_key(|&b| held(&bins, b)).map(level)
    };
    let mut out = Vec::new();
    let Some(first) = lightest(f32::MAX) else { return out };
    out.push(Base { tone: tone(&film, first), lamp: f32::MAX, slide: false });
    if let Some(next) = lightest(first - 0.3) {
        out.push(Base { tone: tone(&film, next), lamp: (first + next) / 2.0, slide: false });
    }
    let all: Vec<[f32; 3]> = lights.iter().step_by(3).map(|p| p.map(|v| v.max(2e-3).log10())).collect();
    let bins = binned(&all);
    let orange = out.iter().any(|b| b.tone[0] > b.tone[2] * 1.7);
    if let Some(from) = (0..BINS).find(|&b| held(&bins, b) > all.len() / 40).filter(|_| !orange) {
        let at = (from..(from + 9).min(BINS)).max_by_key(|&b| held(&bins, b)).map_or(level(from), level);
        out.push(Base { tone: tone(&all, at), lamp: f32::MAX, slide: true });
    }
    out
}

/// The lean of the scan's straight edges, in degrees: where they pile up on the fewest lines.
pub(super) fn lean(logs: &[[f32; 3]], w: usize, h: usize) -> f32 {
    let k = (w.max(h) / 700).max(1);
    let (sw, sh) = (w / k, h / k);
    let v: Vec<f32> = (0..sw * sh).map(|i| logs[(i / sw) * k * w + (i % sw) * k][1].max(-2.0)).collect();
    // The steps that say something, across and down: a flat part of the scan leans no way.
    let (mut across, mut down) = (Vec::new(), Vec::new());
    for y in 1..sh - 1 {
        for x in 1..sw - 1 {
            let i = y * sw + x;
            let (gx, gy) = ((v[i + 1] - v[i - 1]).abs().min(0.3), (v[i + sw] - v[i - sw]).abs().min(0.3));
            if gx > 0.05 {
                across.push((x as f32, y as f32, gx));
            }
            if gy > 0.05 {
                down.push((y as f32, -(x as f32), gy));
            }
        }
    }
    let steps = (LEAN / STEP) as i32;
    let pad = (sw + sh) as f32 * 0.05;
    let score = |i: i32| {
        let t = (i as f32 * STEP).to_radians().tan();
        let piled = |edges: &[(f32, f32, f32)], over: usize| {
            let mut bins = vec![0f32; sw + sh];
            edges.iter().for_each(|(at, along, by)| bins[((at + t * along + pad).max(0.0) as usize).min(sw + sh - 1)] += by);
            bins.iter().map(|v| v * v).sum::<f32>() / over as f32
        };
        piled(&across, sh) + piled(&down, sw)
    };
    let best = (-steps..=steps).map(|i| (i, score(i))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |b| b.0);
    best as f32 * STEP
}

/// The scan's logs turned upright by `lean` degrees about their middle, `OUT` where the turn brings nothing.
pub(super) fn upright(logs: &[[f32; 3]], w: usize, h: usize, lean: f32) -> Vec<[f32; 3]> {
    let t = lean.to_radians().tan();
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (sx, sy) = ((x as f32 - t * (y as f32 - cy)).round(), (y as f32 + t * (x as f32 - cx)).round());
            let held = sx >= 0.0 && sy >= 0.0 && sx < w as f32 && sy < h as f32;
            out.push(if held { logs[sy as usize * w + sx as usize] } else { [OUT; 3] });
        }
    }
    out
}

impl Plane {
    /// The upright logs of a scan as densities over `base`.
    pub(super) fn new(logs: &[[f32; 3]], w: usize, h: usize, base: &Base) -> Plane {
        let bare = base.tone.map(|v| v.max(1e-4).log10());
        let (dark, light, lamp) = (OPAQUE.log10(), 1.45f32.log10(), LAMP.log10());
        let d = logs
            .iter()
            .map(|p| {
                if p[0] == OUT || p.iter().all(|v| *v > lamp) {
                    return OUT;
                }
                let over = [p[0] - bare[0], p[1] - bare[1], p[2] - bare[2]];
                if base.slide {
                    return over[0].max(over[1]).max(over[2]) - 0.1;
                }
                if p[0] + p[1] + p[2] > base.lamp || over.iter().all(|v| *v > light) {
                    OUT
                } else if over.iter().all(|v| *v < dark) {
                    BLOCKED
                } else {
                    -over[0].min(over[1]).min(over[2])
                }
            })
            .collect();
        Plane { w, h, d }
    }

    pub(super) fn turned(&self) -> Plane {
        let (w, h) = (self.h, self.w);
        let d = (0..w * h).map(|i| self.d[(i % w) * self.w + i / w]).collect();
        Plane { w, h, d }
    }

    pub(super) fn at(&self, x: usize, y: usize) -> f32 {
        self.d[y * self.w + x]
    }

    /// Whether a pixel is the picture's, denser than the bare film.
    pub(super) fn dense(&self, x: usize, y: usize) -> bool {
        self.at(x, y) > SAME
    }
}

/// A box of a plane, its right and bottom left out.
#[derive(Clone, Copy, Debug)]
pub(super) struct Piece {
    pub(super) x: (usize, usize),
    pub(super) y: (usize, usize),
}

/// The runs of `on` at least `least` long, breaks under `join` bridged.
pub(super) fn runs(on: &[bool], least: usize, join: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut from = None;
    for i in 0..=on.len() {
        match (i < on.len() && on[i], from) {
            (true, None) => from = Some(i),
            (false, Some(f)) => {
                match out.last_mut() {
                    Some(last) if f - last.1 <= join => last.1 = i,
                    _ => out.push((f, i)),
                }
                from = None;
            }
            _ => {}
        }
    }
    out.retain(|(a, b)| b - a >= least);
    out
}

/// The film's pieces a scan shows, parted where holder or lamp runs from side to side.
pub(super) fn pieces(p: &Plane) -> Vec<Piece> {
    let whole = Piece { x: (0, p.w), y: (0, p.h) };
    let least = p.w.max(p.h) / 40;
    let mut open = vec![(whole, 0)];
    let mut done = Vec::new();
    while let Some((b, seen)) = open.pop() {
        let film = |x: usize, y: usize| p.at(x, y) != OUT && p.at(x, y) != BLOCKED;
        let (bw, bh) = (b.x.1 - b.x.0, b.y.1 - b.y.0);
        let rows: Vec<bool> = (b.y.0..b.y.1).map(|y| (b.x.0..b.x.1).filter(|&x| film(x, y)).count() * 25 > bw).collect();
        let cols: Vec<bool> = (b.x.0..b.x.1).map(|x| (b.y.0..b.y.1).filter(|&y| film(x, y)).count() * 12 > bh).collect();
        let (r, c) = (runs(&rows, least, 1), runs(&cols, least, 1));
        let cut: Vec<Piece> = r.iter().flat_map(|r| c.iter().map(move |c| Piece { x: (b.x.0 + c.0, b.x.0 + c.1), y: (b.y.0 + r.0, b.y.0 + r.1) })).collect();
        if cut.len() == 1 && (seen > 0 && (cut[0].x == b.x && cut[0].y == b.y) || seen > 3) {
            done.push(cut[0]);
        } else {
            open.extend(cut.into_iter().filter(|_| seen < 6).map(|c| (c, seen + 1)));
        }
    }
    done
}
