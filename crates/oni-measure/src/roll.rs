//! `RollReference`'s measuring: each frame's own Classic, then the roll from its frames, so a light
//! leak or a fogged first frame never sets the roll's range; and the frames Prepare the Roll writes.

use crate::auto_levels;
use crate::histogram::Histogram;
use oni_core::parameters;
use oni_settings::cg::Rect;
use oni_settings::frame::{FlatField, Profile, RollReference};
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
    let reference = RollReference { id: Id::new(), stops, black, white, base: None, median, awaiting_base: false, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: None };
    Some(base.map_or_else(|| reference.clone(), |picked| rebased(&reference, picked, mode)))
}

/// The roll's reference on the bare film picked: each channel's black on it, moved to the roll's gains, the scene's own
/// zero and neutral by construction; its white held a span above, a generic roll's carried with its black, as no light
/// of its frames placed it. The same roll, its id kept.
pub fn rebased(reference: &RollReference, picked: [f32; 3], mode: ConversionMode) -> RollReference {
    let base = [0, 1, 2].map(|c| picked[c] + auto_levels::shift(reference.stops[c], mode));
    let black = base.map(|b| b.max(0.0).min(1.0 - auto_levels::MINIMUM_SPAN));
    let held = |c: usize| if reference.generic { black[c] + reference.white[c] - reference.black[c] } else { reference.white[c] };
    let white = [0, 1, 2].map(|c| held(c).max(black[c] + auto_levels::MINIMUM_SPAN).min(1.0));
    RollReference { black, white, base: Some(base), awaiting_base: false, ..reference.clone() }
}

/// The settings a frame of the roll is measured from: the look at rest, framing, flat-field and dust

/// A negative roll on `stock`, colour or black and white as `mode` says, laid with no frame read: its sheet's reference or the generic film's
/// (`StockReference::laid_roll`), its base waiting on the pick, read on the camera's matrix until the roll says otherwise; none while neither ships.
pub fn generic(stock: Option<&str>, mode: ConversionMode) -> Option<RollReference> {
    let (g, sheet) = oni_settings::virtual_film::StockReference::laid_roll(stock, mode == ConversionMode::Monochrome)?;
    let g = ungained(g, mode);
    let (stops, black, white) = (g.stops, g.black, g.white);
    Some(RollReference { id: Id::new(), stops, black, white, base: None, median: None, awaiting_base: true, camera_channels: false, generic: true, sheet, plain: false, stock: stock.map(str::to_string), kept: None })
}

/// `g` with no gain: a gain is an exact translation of the densities, so its shift is folded into its black and white
/// and the picture a pick lays is the same one.
pub fn ungained(g: StockReference, mode: ConversionMode) -> StockReference {
    let by = g.stops.map(|s| auto_levels::shift(s, mode));
    StockReference { stops: [0.0; 3], black: [0, 1, 2].map(|c| g.black[c] - by[c]), white: [0, 1, 2].map(|c| g.white[c] - by[c]) }
}

/// The colour negative roll on `stock` on the profile `want`, each with the pick it last had and the others kept
/// beside it, the latest left first; a profile never laid is made fresh, the generic from its stock, the plain from the
/// roll's own base; none where the measured profile is asked of a roll never measured.
pub fn profiled(reference: &RollReference, want: Profile, stock: Option<&str>) -> Option<RollReference> {
    if reference.profile() == want {
        return Some(reference.clone());
    }
    let mut others: Vec<RollReference> = reference.profiles().map(|r| RollReference { kept: None, ..r.clone() }).collect();
    let target = match others.iter().position(|r| r.profile() == want) {
        Some(at) => others.remove(at),
        None => match want {
            Profile::Generic => self::generic(stock, ConversionMode::Negative)?,
            Profile::Plain => plain(reference),
            Profile::Measured => return None,
        },
    };
    let chain = others.into_iter().rev().fold(None, |kept, r| Some(Box::new(RollReference { kept, ..r })));
    Some(RollReference { kept: chain, ..target })
}

/// `reference` with no curve of any film: its pick the black and every channel the mean of its spans, no gain.
fn plain(reference: &RollReference) -> RollReference {
    // The base is stored moved by the gains, so the pick itself is that less their shift.
    let picked = reference.base.map_or(reference.black, |b| [0, 1, 2].map(|c| b[c] - auto_levels::shift(reference.stops[c], ConversionMode::Negative)));
    let black = picked.map(|b| b.clamp(0.0, 1.0 - auto_levels::MINIMUM_SPAN));
    let span = (0..3).map(|c| reference.white[c] - reference.black[c]).sum::<f32>() / 3.0;
    let white = black.map(|b| (b + span).clamp(b + auto_levels::MINIMUM_SPAN, 1.0));
    RollReference { id: Id::new(), stops: [0.0; 3], black, white, median: None, camera_channels: reference.generic && reference.camera_channels, generic: true, sheet: false, plain: true, kept: None, ..reference.clone() }
}
/// carried over, on the roll's film, window and mask.
pub fn start(before: &PipelineSettings, film: ConversionMode, window: Rect, mask: Option<&FlatField>, capture_stops: f32) -> PipelineSettings {
    let mut s = parameters::imported(before).carried(film);
    // A roll is measured on the RAW's own channels, whatever matrix a generic roll laid.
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

