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
