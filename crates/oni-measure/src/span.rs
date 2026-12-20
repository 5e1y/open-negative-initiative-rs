//! A photo's window width read from the photo alone: each channel's white past the black its base laid, by its own high
//! tail or by its reference's spans scaled onto the longest channel; no other photo of the roll is read.

use crate::auto_levels::MINIMUM_SPAN;
use oni_settings::axis::graduation;
use oni_settings::PipelineSettings;

/// How a photo's whites are placed past its blacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Each channel's white on its own high tail.
    Extremes,
    /// The reference's spans, their proportions kept, scaled so the longest channel reaches its tail.
    Preset,
}

/// Each channel's white, a share of the axis, for a photo whose high tails stand at `tails` over its `black`, `preset`
/// being the reference's spans; no white is under its black by `MINIMUM_SPAN` or past the axis' end.
pub fn whites(method: Method, black: [f32; 3], preset: [f32; 3], tails: [f32; 3]) -> [f32; 3] {
    let reach = |c: usize| (tails[c] - black[c]).max(MINIMUM_SPAN);
    let span = |c: usize| match method {
        Method::Extremes => reach(c),
        Method::Preset => {
            let scale = (0..3).map(|k| reach(k) / preset[k].max(MINIMUM_SPAN)).fold(0.0f32, f32::max);
            preset[c] * scale
        }
    };
    [0, 1, 2].map(|c| (black[c] + span(c)).min(1.0))
}

/// `s` with each channel's window white at `whites`, its black kept: the density the shares stand on.
pub fn laid(s: &PipelineSettings, whites: [f32; 3]) -> PipelineSettings {
    let mut out = s.clone();
    let mode = s.mode;
    for (levels, white) in [&mut out.levels.red, &mut out.levels.green, &mut out.levels.blue].into_iter().zip(whites) {
        levels.set_white(graduation::value(white, mode));
    }
    out
}

/// The share of a roll's photos, darkest tail first, whose tails give the roll's: a few photos' lights stay past it, as
/// a roll's own whites stand (`roll::DEPTH`).
const ROLL_TAIL: f32 = crate::roll::DEPTH[1];

/// The value at share `p` of `values`, the nearest rank.
fn rank(mut values: Vec<f32>, p: f32) -> f32 {
    values.sort_by(|a, b| a.total_cmp(b));
    values[((p * (values.len() - 1) as f32).round() as usize).min(values.len() - 1)]
}

/// The spans a roll's photos take, each channel's, from their `blacks` and the high `tails` each read: the roll's tail
/// is where `ROLL_TAIL` of them end, its black the median, the way `method` places the whites between them; `None` for
/// no photo. A photo then stands that far over its own black.
pub fn roll_spans(method: Method, blacks: &[[f32; 3]], preset: [f32; 3], tails: &[[f32; 3]]) -> Option<[f32; 3]> {
    if blacks.is_empty() || blacks.len() != tails.len() {
        return None;
    }
    let black = [0, 1, 2].map(|c| rank(blacks.iter().map(|b| b[c]).collect(), 0.5));
    let tail = [0, 1, 2].map(|c| rank(tails.iter().map(|t| t[c]).collect(), ROLL_TAIL));
    let white = whites(method, black, preset, tail);
    Some([0, 1, 2].map(|c| white[c] - black[c]))
}

/// A photo's whites on `spans` over its own `black`, none past the axis' end.
pub fn over(black: [f32; 3], spans: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|c| (black[c] + spans[c]).min(1.0))
}
