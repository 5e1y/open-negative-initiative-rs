//! `RollReference`'s measuring: each frame's own Classic, then the roll from its frames, so a light
//! leak or a fogged first frame never sets the roll's range; and the frames Prepare the Roll writes.

use crate::auto_levels;
use crate::histogram::Histogram;
use crate::span::placed;
use oni_core::parameters;
use oni_settings::cg::Rect;
use oni_settings::frame::{FlatField, Lights, RollReference, Whites};
use oni_settings::virtual_film::StockReference;
use oni_settings::{ConversionMode, Id, PipelineSettings};

/// The base pick's disc at rest, in pixels of the measuring copy: the pipette's narrowest, since the
/// bare film can be a border a few pixels wide.
pub const BASE_RADIUS: f64 = crate::pipette::RADIUS_RANGE.0;

/// A base pick's disc whose `pipette::Reading::spread` passes this reads grain, dust or the image, not bare film: bare
/// film's own grain lies well under it, an edge or a frame's detail far over.
pub const BASE_UNEVEN: f32 = 0.1;

/// The preference the base step's Picker Size is remembered under, in no sidecar or preset.
pub const BASE_RADIUS_KEY: &str = "rollBaseRadius";

/// One frame's part in the roll: the gains its own Classic brings it to, and the raw tails read there.
#[derive(Clone, Debug, PartialEq)]
pub struct Measured {
    pub path: String,
    pub stops: [f32; 3],
    /// Each channel's low and high tails at `stops`, before any clamp to the window.
    pub tails: [[f32; 2]; 3],
    /// Each channel's median at `stops`, off the same histogram as the tails.
    pub median: Option<[f32; 3]>,
    /// That histogram's counts, each bin at its index over the last on the counted 0…1 window.
    pub counts: Vec<[f32; 3]>,
}

/// A frame's Classic through `reading`, which renders it at the gains it stands on: no channel is moved onto another's.
pub fn measured(path: &str, settings: &PipelineSettings, mut reading: impl FnMut([f32; 3]) -> Histogram) -> Option<Measured> {
    let stops = settings.gains.stops;
    let after = reading(stops);
    if after.is_empty() {
        return None;
    }
    let tails = after.ends.as_ref().filter(|e| e.len() == 3).map(|e| [e[0], e[1], e[2]])?;
    // A frame with a channel too flat to place is no measure of the roll.
    auto_levels::placement(&after, 0.0)?;
    let scale = (after.rgb.len().saturating_sub(1)).max(1) as f32;
    let medians: Vec<f32> = (0..3).filter_map(|c| auto_levels::median(&after.channel(c)).map(|m| m / scale)).collect();
    let median = (medians.len() == 3).then(|| [medians[0], medians[1], medians[2]]);
    Some(Measured { path: path.to_string(), stops, tails, median, counts: after.rgb })
}

/// The roll's histogram as `combined` reads it: every frame's counts moved to the roll's gains, as
/// its tails are, and summed into `bins` over 0…1; a count moved past either end is dropped.
pub fn summed(frames: &[Measured], roll: &RollReference, mode: ConversionMode, bins: usize) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; bins];
    if bins == 0 {
        return out;
    }
    for f in frames {
        let last = f.counts.len().saturating_sub(1).max(1) as f32;
        for c in 0..3 {
            let s = auto_levels::shift(roll.stops[c] - f.stops[c], mode);
            for (i, b) in f.counts.iter().enumerate() {
                let x = i as f32 / last + s;
                if (0.0..=1.0).contains(&x) {
                    out[((x * bins as f32) as usize).min(bins - 1)][c] += b[c];
                }
            }
        }
    }
    out
}

fn middle(values: &mut [f32]) -> f32 {
    values.sort_by(|a, b| a.total_cmp(b));
    let m = values.len() / 2;
    if values.len().is_multiple_of(2) { (values[m - 1] + values[m]) / 2.0 } else { values[m] }
}

/// The share of frames left out at each end before the median gives an end's chroma.
pub(crate) const TRIM: f32 = 0.10;
/// Where the black and the white sit among the frames sorted darkest first: a few frames' shadows
/// and lights clipped for the roll's contrast, the Blacks slider there to take them back (owner's call).
pub const DEPTH: [f32; 2] = [0.20, 0.80];

/// The value at share `p` of the sorted values, the nearest rank.
fn at(sorted: &[f32], p: f32) -> f32 {
    sorted[((p * (sorted.len() - 1) as f32).round() as usize).min(sorted.len() - 1)]
}

/// The median once `TRIM` of the values, one at least from three up, is left out at each end.
fn trimmed_median(sorted: &[f32]) -> f32 {
    let n = sorted.len();
    let k = ((TRIM * n as f32) as usize).max(usize::from(n >= 3)).min((n - 1) / 2);
    let kept = &sorted[k..n - k];
    let m = kept.len();
    if m % 2 == 1 { kept[m / 2] } else { (kept[m / 2 - 1] + kept[m / 2]) / 2.0 }
}

/// Gains on the median, each end's chroma on the trimmed median and its
/// depth on `DEPTH`; a picked base is every channel's black, moved to the roll's gains.
pub fn combined(frames: &[Measured], mode: ConversionMode, base: Option<[f32; 3]>) -> Option<RollReference> {
    if frames.is_empty() {
        return None;
    }
    let stops = [0, 1, 2].map(|c| middle(&mut frames.iter().map(|f| f.stops[c]).collect::<Vec<_>>()));
    // A gain is an exact translation of the densities, so each frame's tails move to the roll's gains unread.
    let moved: Vec<[[f32; 2]; 3]> = frames
        .iter()
        .map(|f| {
            [0, 1, 2].map(|c| {
                let s = auto_levels::shift(stops[c] - f.stops[c], mode);
                [f.tails[c][0] + s, f.tails[c][1] + s]
            })
        })
        .collect();
    // Each end's chroma off the frames' trimmed median, its depth off the reference channel's
    // percentile: one tinted frame cannot tint the roll, and the roll keeps its contrast.
    let end = |e: usize| {
        let sorted = [0, 1, 2].map(|c| {
            let mut v: Vec<f32> = moved.iter().map(|m| m[c][e]).collect();
            v.sort_by(|a, b| a.total_cmp(b));
            v
        });
        let shape = [0, 1, 2].map(|c| trimmed_median(&sorted[c]));
        let lift = at(&sorted[auto_levels::REFERENCE], DEPTH[e]) - shape[auto_levels::REFERENCE];
        [0, 1, 2].map(|c| shape[c] + lift)
    };
    let mut black = end(0);
    let highs = end(1);
    let mut white = [0.0f32; 3];
    for c in 0..3 {
        black[c] = black[c].max(0.0).min(1.0 - auto_levels::MINIMUM_SPAN);
        white[c] = highs[c].max(black[c] + auto_levels::MINIMUM_SPAN).min(1.0);
    }
    // Read only when every frame carried its own, moved to the roll's gains as the tails are.
    let median = frames.iter().all(|f| f.median.is_some()).then(|| {
        [0, 1, 2].map(|c| {
            middle(
                &mut frames
                    .iter()
                    .map(|f| f.median.expect("checked above")[c] + auto_levels::shift(stops[c] - f.stops[c], mode))
                    .collect::<Vec<_>>(),
            )
        })
    });
    let (whites, lights) = (Whites::Extremes, Some(Lights::At(highs)));
    let reference = RollReference { id: Id::new(), stops, black, white, median, whites, lights, ..Default::default() };
    Some(match base {
        Some(picked) => rebased(&reference, picked, mode),
        None => reference,
    })
}

/// The roll's reference on the bare film picked: each channel's black on it, moved to the roll's gains, the scene's own
/// zero and neutral by construction; its whites placed over it anew (`span::placed`). The same roll, its id kept.
pub fn rebased(reference: &RollReference, picked: [f32; 3], mode: ConversionMode) -> RollReference {
    let base = [0, 1, 2].map(|c| picked[c] + auto_levels::shift(reference.stops[c], mode));
    let black = base.map(|b| b.max(0.0).min(1.0 - auto_levels::MINIMUM_SPAN));
    placed(RollReference { black, base: Some(base), awaiting_base: false, ..reference.clone() })
}

/// A negative roll laid with no frame read on `stock`'s sheet, else on the generic film of its `mode`: its base waits on
/// the pick, through the camera's matrix, with no gain, which would only move that black. None while neither film ships.
pub fn generic(stock: Option<&str>, mode: ConversionMode) -> Option<RollReference> {
    let (g, _) = StockReference::laid_roll(stock, mode == ConversionMode::Monochrome)?;
    let black = [0, 1, 2].map(|c| g.black[c] - auto_levels::shift(g.stops[c], mode));
    filmed(RollReference { id: Id::new(), black, awaiting_base: true, generic: true, ..Default::default() }, stock, mode)
}

/// `reference` on the film of `stock`, its black and the lights read for it kept; none while no film ships.
pub fn filmed(reference: RollReference, stock: Option<&str>, mode: ConversionMode) -> Option<RollReference> {
    let (g, sheet) = StockReference::laid_roll(stock, mode == ConversionMode::Monochrome)?;
    Some(placed(RollReference { film: Some(g.spans()), sheet, stock: stock.map(str::to_string), ..reference }))
}

/// The roll standing on `on` given what a measure of its frames `read` on the same decode: the lights and the median, and
/// the blacks where no base was picked, its whites standing as `whites` says.
pub fn measured_on(on: &RollReference, read: &RollReference, whites: Whites, mode: ConversionMode) -> RollReference {
    let moved = |of: [f32; 3]| [0, 1, 2].map(|c| of[c] + auto_levels::shift(on.stops[c] - read.stops[c], mode));
    let lights = read.lights.map(|l| match l {
        Lights::At(at) => Lights::At(moved(at)),
        over => over,
    });
    let black = if on.base.is_some() { on.black } else { moved(read.black) };
    placed(RollReference { black, median: read.median.map(moved), lights, whites, ..on.clone() })
}

/// The roll on its other decode, the camera's matrix off where `channels`, the one it leaves kept beside it: as it was last
/// left there, its choice of whites carried, else its base asked and no light read, since both read otherwise there.
pub fn on_decode(reference: &RollReference, channels: bool) -> RollReference {
    if reference.camera_channels == channels {
        return reference.clone();
    }
    let left = RollReference { kept: None, ..reference.clone() };
    let there = reference.kept.as_deref().filter(|k| k.camera_channels == channels).cloned();
    let fresh = || RollReference { camera_channels: channels, generic: true, awaiting_base: true, base: None, median: None, lights: None, ..left.clone() };
    placed(RollReference { whites: reference.whites, kept: Some(Box::new(left.clone())), ..there.unwrap_or_else(fresh) })
}

/// The settings a frame of the roll is measured from: the look at rest, framing, flat-field and dust
/// carried over, on the roll's film, window and mask.
pub fn start(before: &PipelineSettings, film: ConversionMode, window: Rect, mask: Option<&FlatField>, capture_stops: f32) -> PipelineSettings {
    let mut s = parameters::imported(before).carried(film);
    // A roll measured afresh is on the RAW's own channels, whatever decode it stood on.
    s.camera_channels = PipelineSettings::rest(film, before.decoded_from_mosaic).camera_channels;
    s.measured_gains = None;
    s.corrections = before.corrections.clone();
    s.capture_stops = capture_stops;
    s.primaries_converted = false;
    s.geometry.measure_window = Some(window);
    if let Some(m) = mask {
        s.flat_field = m.clone();
    }
    s
}

/// The settings a slide of the roll is levelled from, on no roll: the look and any earlier roll at
/// rest, framing, flat-field and dust carried over, on the roll's window and mask.
pub fn slide(before: &PipelineSettings, window: Rect, mask: Option<&FlatField>, capture_stops: f32) -> PipelineSettings {
    let mut bare = before.clone();
    bare.roll_reference = None;
    let mut s = parameters::imported(&bare).carried(ConversionMode::Positive);
    s.corrections = before.corrections.clone();
    s.capture_stops = capture_stops;
    s.primaries_converted = false;
    s.geometry.measure_window = Some(window);
    if let Some(m) = mask {
        s.flat_field = m.clone();
    }
    s
}

/// One frame Prepare the Roll was asked to read.
#[derive(Clone, Debug)]
pub struct Job {
    pub path: String,
    pub before: PipelineSettings,
    pub start: PipelineSettings,
}

