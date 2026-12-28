//! The fused conversion kernel: Lighting on the negative, then each channel's density read through its window, then what
//! shows the window's shares: nothing but the pure inversion, a paper they expose, or a measure the shares themselves.

use super::*;

/// What shows the window's shares, laid in the same GPU pass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shown {
    /// The shares as they are, through the chroma decompression, for a measure upstream of the print.
    Shares,
    /// A paper printing the shares in place of the curve.
    Paper(super::paper::Paper),
    /// No paper: the pure inversion, each share the display's code, bounded nowhere before the output clip.
    Inversion,
}

/// The fused kernel's arguments, named as the Metal kernel names them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage47 {
    pub gain: [f32; 3],
    pub red: [f32; 3],
    pub green: [f32; 3],
    pub blue: [f32; 3],
    pub invert: f32,
    pub pedestal: f32,
    pub log_guard: f32,
    pub window: f32,
    pub low_points: [f32; 3],
    pub high_points: [f32; 3],
    pub decompression: f32,
    pub balance_low: [f32; 3],
    pub balance_span: [f32; 3],
    pub film_share: f32,
    /// Lighting on the negative, in the pass the print reads; none while Lighting rests.
    pub negative: Option<super::negative::Negative>,
    pub shown: Shown,
    /// Hue bands then Colour sauce on the window's shares, before Secret Sauce; none for a measure.
    pub colour_sauce: super::colour_sauce::ColourSauce,
    /// Secret Sauce on the window's shares, before the paper or the pure inversion shows them; none for a measure.
    pub shoulder: super::shoulder::Shoulder,
    /// The print's finish past what shows the shares: its colours compressed, its black and white.
    pub finish: super::finish::Finish,
}

impl Stage47 {
    /// A negative at rest: no decompression, its shares shown as they are.
    pub fn rest() -> Self {
        Self {
            gain: [1.0; 3],
            red: [0.0, 2.0, 1.0],
            green: [0.0, 2.0, 1.0],
            blue: [0.0, 2.0, 1.0],
            invert: 1.0,
            pedestal: 0.0,
            log_guard: 1e-6,
            window: 3.0,
            low_points: [0.25; 3],
            high_points: [0.75; 3],
            decompression: 1.0,
            balance_low: [0.0; 3],
            balance_span: [1.0; 3],
            film_share: 0.0,
            negative: None,
            shown: Shown::Shares,
            colour_sauce: super::colour_sauce::ColourSauce::NONE,
            shoulder: super::shoulder::Shoulder::NONE,
            finish: super::finish::Finish::NONE,
        }
    }

    /// The paper printing the shares, where one does.
    pub fn paper(&self) -> Option<super::paper::Paper> {
        match self.shown {
            Shown::Paper(p) => Some(p),
            Shown::Shares | Shown::Inversion => None,
        }
    }

    /// What stage 4 reads past Lighting on the negative: density as light, at unit gain and no pedestal.
    pub fn after_negative(&self) -> Self {
        if self.negative.is_none() {
            return *self;
        }
        Self { gain: [1.0; 3], pedestal: 0.0, negative: None, ..*self }
    }

    /// The uniform block, every vector padded to four lanes as WGSL lays it out.
    pub fn packed(&self, count: u32) -> Packed {
        Packed {
            rows: [
                v3(self.gain, self.invert),
                v3(self.red, 0.0),
                v3(self.green, self.pedestal),
                v3(self.blue, self.log_guard),
                v3(self.low_points, self.window),
                v3(self.high_points, 0.0),
                [if self.shown == Shown::Shares { 0.0 } else { 1.0 }, self.film_share, 0.0, 0.0],
                v3(self.balance_low, 0.0),
                v3(self.balance_span, self.decompression),
            ],
            count: [count, 0, 0, 0],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Packed {
    rows: [[f32; 4]; 9],
    count: [u32; 4],
}

/// The window's share of density `e`, through its mid's power over the black, straight on under it: a paper reads a
/// density under the bare film as one.
fn apply_levels(e: f32, lv: V3) -> f32 {
    let n = (e - lv[0]) / (lv[1] - lv[0]).max(1e-4);
    if n > 0.0 { n.powf(lv[2]) } else { n }
}

fn apply_window(e: f32, lv: V3, c1: f32, c3: f32) -> f32 {
    let t = apply_levels(e, lv);
    if c1 == 0.25 && c3 == 0.75 {
        return t;
    }
    let u = t.clamp(0.0, 1.0);
    let v = 1.0 - u;
    let curve = c1 * (4.0 * u * v * v * v) + 0.5 * (6.0 * u * u * v * v) + c3 * (4.0 * u * u * u * v) + u * u * u * u;
    curve + (t - u)
}

/// How far Shadows and Highlights reach at their rail's end: a quarter of a travel lifts its peak, a third of the way
/// from black or from white, by 0.133 of the window, and the middle grey by 0.113.
pub(crate) const ZONE_REACH: f32 = 3.6;

/// One pass of Highlights or Shadows over the whole window, wide enough to move the middle tones: `t · 3.6 · p² (1 − p)`
/// over the grey's side toward white, `t · 3.6 · p (1 − p)²` toward black; its ends held, its slope over 0.1 at a quarter.
fn quarter_pass(p: f32, t: f32, high: bool) -> f32 {
    if high {
        p + t * ZONE_REACH * p * p * (1.0 - p)
    } else {
        p + t * ZONE_REACH * p * (1.0 - p) * (1.0 - p)
    }
}

pub(super) fn quartered(p: f32, travel: f32, high: bool) -> f32 {
    if travel.abs() <= 0.25 {
        return quarter_pass(p, travel, high);
    }
    let first = if travel > 0.0 { 0.25 } else { -0.25 };
    quarter_pass(quarter_pass(p, first, high), travel - first, high)
}

/// Lighting's mids bend on the display value, held inside 0 to 1.
pub(super) fn midded(p: f32, mids: f32) -> f32 {
    if mids == 0.0 || !(0.0..=1.0).contains(&p) {
        return p;
    }
    p + mids * 16.0 * p * p * (1.0 - p) * (1.0 - p)
}

/// Stages 4 to 7 on one pixel: Lighting on the negative, each channel's window, both sauces, then the pure inversion or
/// the paper, and the print's finish; a measure reads the shares through the chroma decompression.
pub fn stage47(s: [f32; 4], k: &Stage47) -> [f32; 4] {
    let s = match &k.negative {
        Some(n) => super::negative::negative(s, n),
        None => s,
    };
    let k = k.after_negative();
    let film = density(s, &k);
    let shares = window(film, &k);
    let sauced = || super::shoulder::shoulder(super::colour_sauce::colour_sauce(with_alpha(shares, s[3]), &k.colour_sauce), &k.shoulder);
    let shown = match &k.shown {
        Shown::Inversion => super::inversion::inversion(sauced()),
        Shown::Paper(p) => super::paper::paper(sauced(), p),
        Shown::Shares => with_alpha(decompressed(film, shares, &k), s[3]),
    };
    if k.finish == super::finish::Finish::NONE { shown } else { super::finish::finish(shown, &k.finish) }
}

/// Stage 4: each channel's density, turned over on a positive.
fn density(s: [f32; 4], k: &Stage47) -> V3 {
    let t = map([s[0], s[1], s[2]], |c, x| (x + k.pedestal) * k.gain[c]);
    let d = map(t, |_, x| -x.max(k.log_guard).log10());
    if k.invert > 0.5 { d } else { map(d, |_, x| k.window - x) }
}

fn window(film: V3, k: &Stage47) -> V3 {
    let lv = [k.red, k.green, k.blue];
    map(film, |c, x| apply_window(x, lv[c], k.low_points[c], k.high_points[c]))
}

/// Stages 4 and 5: each channel's density read through its window, the share both prints read.
pub fn windowed(s: [f32; 4], k: &Stage47) -> V3 {
    window(density(s, k), k)
}

/// The chroma decompression a measure reads the window's shares `e` of the density `film` through: the windows' colour
/// and the film's own, the luma held.
fn decompressed(film: V3, e: V3, k: &Stage47) -> V3 {
    if k.decompression == 1.0 && k.film_share == 0.0 {
        return e;
    }
    let place = map(film, |c, x| (x - k.balance_low[c]) / k.balance_span[c]);
    let mean = (place[0] + place[1] + place[2]) / 3.0;
    let neutral = map(k.balance_low, |c, x| x + mean * k.balance_span[c]);
    let toned = window(neutral, k);
    let held = map(toned, |c, x| x + k.decompression * (e[c] - x) + k.film_share * (film[c] - neutral[c]));
    let shift = dot(e, LUMA) - dot(held, LUMA);
    map(held, |_, x| x + shift)
}
