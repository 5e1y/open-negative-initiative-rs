//! Lighting on the negative, the one operation every pipe takes: a frame's density read back to the log exposure its
//! development lays, Contrast, the colour tools and the filters laid there, developed again, then Exposure on its tone
//! share, and its points, zones and mids; the print, ONI's or a paper, at its rest, so it bounds every colour the tools
//! lay. A negative, colour or black and white, scanned or a digital photo's, develops as its window's share's odds: no
//! film, its ends held.

use crate::finishing;
use crate::paper::{self, bisected, spanned};
use oni_render::{Development, LIGHTNESS_HIGH, LIGHTNESS_LOW, LIGHTNESS_NODES, LUMA, NEGATIVE_CURVE_NODES};
use oni_render::{Corners, Negative, Stage47, cpu};
use oni_settings::tone::color_density;
use oni_settings::PipelineSettings;
use std::sync::LazyLock;

type V3 = [f32; 3];

/// Contrast's slope on the layers' log exposure: this to its power, so the track's ends are a grade softer or harder.
pub const GRADE_BASE: f32 = 4.0;

/// The share from either end of the window inside which the filters and colour tools read a pixel: the odds stretch a
/// scan's grain without bound at the ends, and it reaches 0.03 near its white.
pub const SHARE_FOOT: f32 = 0.05;

/// The odds a log of exposure lays on the share's own development: a stop either side of the scene's grey moves its odds
/// as the pure inversion's code of twice and half that grey's light does, so a stop of Exposure reads as one.
pub(crate) fn share_odds() -> f32 {
    let code = |l: f32| 1.055 * l.powf(1.0 / 2.4) - 0.055;
    let odds = |u: f32| (u / (1.0 - u)).ln();
    let grey = crate::film::GREY;
    0.5 * (odds(code(2.0 * grey)) - odds(code(0.5 * grey))) / std::f32::consts::LOG10_2
}

/// The share's development, every negative's, colour or black and white, a slide's and a digital photo's: its window's
/// share as its odds, no film's curve, so a stock chosen moves no pixel and Prepare's black and white hold under every
/// move; its tables unread, its foot and its shoulder `SHARE_FOOT` in from its ends.
pub fn development() -> &'static Development {
    static SHARE: LazyLock<Development> = LazyLock::new(|| {
        let none = [[0.0; 3]; NEGATIVE_CURVE_NODES];
        let (foot, top) = ([SHARE_FOOT; 3], [1.0 - SHARE_FOOT; 3]);
        Development { normal: none, after: none, log_low: 0.0, log_step: 1.0, foot, top, couplers: [[0.0; 3]; 3], share: share_odds() }
    });
    &SHARE
}

/// Whether nothing lays on `s`'s negative: its print bypassed, or Lighting, the vignette and every colour tool at rest; a black
/// and white print has no colour for the tools to move.
pub fn rests(s: &PipelineSettings) -> bool {
    s.print.bypassed || (s.print.rests_on_negative() && s.vignette.stops == 0.0 && (s.is_monochrome() || colour_rests(s)))
}

fn colour_rests(s: &PipelineSettings) -> bool {
    s.density == color_density::BASE && finishing::spectrogram(&s.spectrogram).is_none() && finishing::saturation(&s.saturation).is_none()
}

/// The print's lightness, its luma on a display gamma, of a grey at each of the negative's lightness nodes, as `k`
/// prints it: the saturation curve's axis, the one the picture's histogram is drawn on.
pub fn lightness(n: &Negative, k: &Stage47) -> [f32; LIGHTNESS_NODES] {
    let print = k.after_negative();
    let step = (LIGHTNESS_HIGH - LIGHTNESS_LOW) / (LIGHTNESS_NODES - 1) as f32;
    std::array::from_fn(|i| {
        let v = cpu::stage47(n.grey(LIGHTNESS_LOW + step * i as f32), &print);
        (0..3).map(|c| LUMA[c] * v[c]).sum::<f32>().max(0.0).powf(1.0 / oni_settings::tone::Print::DISPLAY_GAMMA).clamp(0.0, 1.0)
    })
}

/// The frame's negative under its Lighting on `k`, stage 4-7's arguments with Lighting at rest; none while it rests.
/// The moves turn about the reference grey's exposure, so Contrast holds the grey and the print's rest is the bare film's.
pub fn negative(s: &PipelineSettings, k: &Stage47) -> Option<Negative> {
    if rests(s) {
        return None;
    }
    let positive = s.reads_positive();
    // Each channel's density above its bare film, as the window reads it: a scan's, or a digital photo's layers.
    let anchors = paper::anchors(s);
    let development = development();
    let span = anchors[1].map(spanned);
    // A positive is read from its densest, its black, as a negative from its bare film: its share rises to its backlight.
    let black = paper::printed_ends(s).0;
    let (sense, grey) = match positive {
        true => (-1.0, std::array::from_fn(|c| anchors[1][c] - anchors[2][c])),
        false => (1.0, anchors[2]),
    };
    // A negative's layers are its window's shares, so a grey, which every window reads alike, stays neutral under every
    // common move.
    let scale = span;
    let read = Read {
        gain: k.gain,
        pedestal: k.pedestal,
        log_guard: k.log_guard,
        black,
        sense,
        development,
        scale,
        pivot: development.exposures(std::array::from_fn(|c| grey[c] / scale[c])),
        span: span.map(|v| sense * v),
        origin: 0.0,
        grey,
    };
    moved(s, read)
}

/// How Lighting reads a film: the light coding each layer's density, its development, each layer's density over the
/// development's own, the log exposure the moves turn about, the density's tone share, `origin + density / span`, and
/// the reference grey's density Exposure is anchored on.
struct Read {
    gain: V3,
    pedestal: f32,
    log_guard: f32,
    black: V3,
    sense: f32,
    development: &'static Development,
    scale: V3,
    pivot: V3,
    span: V3,
    origin: f32,
    grey: V3,
}

/// The frame's Lighting and colour tools laid on the film `r` reads; none where they lay nothing.
fn moved(s: &PipelineSettings, r: Read) -> Option<Negative> {
    let print = &s.print;
    let mono = s.is_monochrome();
    let Read { development, scale, pivot, .. } = r;
    let own = |v: V3| if mono { [0.0; 3] } else { v };
    let (stops, vignette) = (print.exposure, s.vignette.stops);
    let shift = |hold: f32| [hold; 3];
    let slope = [GRADE_BASE.powf(print.contrast); 3];
    // Each channel's own moves turn about the grey as its layer develops it under the neutral ones.
    let own_pivot = development.inhibited(pivot);
    let filters = own(print.filters());
    let own_shift = filters.map(|f| f * std::f32::consts::LOG10_2);
    let own_slope = own(print.channel_contrast).map(|c| GRADE_BASE.powf(c));
    let points = print.channel_points(mono);
    let at = Negative {
        gain: r.gain,
        pedestal: r.pedestal,
        log_guard: r.log_guard,
        black: r.black,
        sense: r.sense,
        development,
        scale,
        pivot,
        slope,
        shift: shift(0.0),
        own_pivot,
        own_slope,
        own_shift,
        odds: 0.0,
        corners: Corners::NONE,
        spread: if mono { 1.0 } else { color_density::factor(s.density) },
        mixer: finishing::spectrogram(&s.spectrogram).filter(|_| !mono),
        curve: finishing::saturation(&s.saturation).filter(|_| !mono),
        lightness: [0.0; LIGHTNESS_NODES],
        span: r.span,
        origin: r.origin,
        points_black: points.map(|p| p.0),
        points_white: points.map(|p| p.1),
        zones: [print.shadows, print.highlights],
        mids: own(print.channel_mid),
    };
    // Moves a black and white print reads none of lay nothing.
    if !at.moves() && !at.tones() && !at.colours() && stops == 0.0 && vignette == 0.0 {
        return None;
    }
    let hold = if filters == [0.0; 3] {
        0.0
    } else {
        // A filter tints and the grey keeps its weight: one neutral stop holds its densities' luma as they print unfiltered.
        let grey = |n: &Negative| {
            let d = development.developed_on(n.owned(development.inhibited(n.moved(pivot))));
            (0..3).map(|c| LUMA[c] * d[c] * scale[c]).sum::<f32>()
        };
        let target = grey(&Negative { own_shift: [0.0; 3], ..at });
        bisected(-2.0, 2.0, target, |h| grey(&Negative { shift: shift(h), ..at }))
    };
    let lit = Negative { shift: shift(hold), ..at };
    if stops == 0.0 && vignette == 0.0 {
        return Some(lit);
    }
    let grey = r.grey;
    // Exposure held at the window's black and white: each stop the gain on every tone share's odds that the film's own
    // stop lays on the grey's mean share, so each end's tones scale about it as by a gain and a neutral stays one.
    let at_stop = |by: f32| {
        let d = Negative { shift: [hold + by * std::f32::consts::LOG10_2; 3], ..at }.redeveloped(grey);
        let u = (0..3).map(|c| r.origin + r.sense * d[c] / r.span[c]).sum::<f32>() / 3.0;
        let u = u.clamp(ODDS_HELD, 1.0 - ODDS_HELD);
        (u / (1.0 - u)).ln()
    };
    let per_stop = 0.5 * (at_stop(1.0) - at_stop(-1.0));
    // The vignette is that same exposure, its stops whole at the corner.
    Some(Negative { odds: stops * per_stop, corners: Corners { odds: vignette * per_stop, ..Corners::NONE }, ..lit })
}

/// The least tone share, from either end, a stop's odds are read at: a grey a stop pushes onto an end stays inside.
const ODDS_HELD: f32 = 1e-4;
