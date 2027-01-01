//! Stages 4 to 7: the fused kernel's arguments as `Pipeline.apply` passes them, with the models they
//! read (the points reaching the windows, chroma decompression, the roll's factor).

use oni_render::{ColorMatrix, ColourSauce, Finish, HyperTone, Negative, Shoulder, Shown, Stage47};
use oni_settings::axis::{density_axis, graduation, pipeline};
use oni_settings::levels::Levels;
use oni_settings::tone::Print;
use oni_settings::PipelineSettings;

/// The light a positive read as its own negative is inverted about: a slide's densest film, about
/// 1e-3 of a camera scan's light, lands near a negative's clear base (owner's experiment).
pub const INVERSION: f32 = 5e-4;
/// The darkest light inverted, past which the sensor's black would read as endless density.
pub const INVERSION_FLOOR: f32 = INVERSION / 64.0;

mod decompression;

pub use decompression::*;

fn vector(w: &Levels) -> [f32; 3] {
    [w.black, w.white, w.gamma()]
}

/// A digital photo's scene, in the light its decode balanced, as a film balanced for its own white sees it: a grey under
/// that white reaches the layers neutral, so a tungsten film turns a daylight scene blue; none on a film keeping the scene's own.
pub fn scene_white(s: &PipelineSettings) -> Option<ColorMatrix> {
    let white = s.film()?.stock.white()?;
    let anchor = oni_settings::white::anchor(s.decoded_from_mosaic);
    let m = oni_settings::white::relative(oni_settings::white::uv(white), anchor);
    let row = |r: [f32; 3]| [r[0], r[1], r[2], 0.0];
    Some(ColorMatrix { r_vector: row(m[0]), g_vector: row(m[1]), b_vector: row(m[2]), ..ColorMatrix::default() })
}

/// The fused kernel's arguments, in `Pipeline.apply`'s order: Lighting on the negative, the windows, then the pure
/// inversion of their shares, or the frame's paper on them, the print's ends its own.
pub fn stage47(s: &PipelineSettings) -> Stage47 {
    printed(s).0
}

/// Shadows, Highlights and Hyper-Tone on the shares `k` shows; none at rest nor for a measure upstream of the print.
pub fn hyper_tone(s: &PipelineSettings, k: &Stage47) -> Option<HyperTone> {
    let whole = Print::QUARTER_RANGE.1;
    let laid = HyperTone { amount: s.print.hyper_tone, zones: [s.print.shadows / whole, s.print.highlights / whole] };
    (laid != HyperTone::default() && k.shown != Shown::Shares).then_some(laid)
}

/// The frame's paper and the enlarger's filtration, as stage 4-7 prints it; none where no paper prints.
pub fn printing(s: &PipelineSettings) -> Option<crate::paper::Printing> {
    printed(s).1
}

/// `k` printed on the frame's paper, with its printing, or shown as its pure inversion where it names none, either
/// under both sauces and finished; for a measure upstream of the print, as it is.
fn on_paper(s: &PipelineSettings, k: Stage47) -> (Stage47, Option<crate::paper::Printing>) {
    // A black and white picture's three shares are one silver, which holds no colour.
    let colour_sauce = if s.is_monochrome() { ColourSauce::NONE } else { ColourSauce { amount: s.print.colour_sauce, bands: s.print.hue_bands } };
    let shoulder = Shoulder { amount: s.print.shoulder };
    match crate::paper::printing(s, &k) {
        Some(p) => (Stage47 { shown: Shown::Paper(p.paper), colour_sauce, shoulder, finish: crate::paper::finish(s), ..k }, Some(p)),
        None if s.shows_inversion() && !s.print.bypassed => {
            (Stage47 { shown: Shown::Inversion, colour_sauce, shoulder, finish: crate::paper::finish(s), ..k }, None)
        }
        None => (k, None),
    }
}

/// Stage 4-7's arguments on the frame's print, the saturation curve reading the lightness that print gives a grey,
/// which no colour tool moves: read on the print without the curve.
fn printed(s: &PipelineSettings) -> (Stage47, Option<crate::paper::Printing>) {
    let k = lit(s);
    let Some(n) = k.negative.filter(|n| n.curve.is_some()) else { return on_paper(s, k) };
    let (plain, _) = on_paper(s, Stage47 { negative: Some(Negative { curve: None, ..n }), ..k });
    let lightness = crate::negative::lightness(&n, &plain);
    on_paper(s, Stage47 { negative: Some(Negative { lightness, ..n }), ..k })
}

/// Stage 4-7's arguments before any paper, Lighting and the colour tools on the negative.
fn lit(s: &PipelineSettings) -> Stage47 {
    let k = unprinted(&PipelineSettings { print: s.print.unlit(), ..s.clone() });
    Stage47 { negative: crate::negative::negative(s, &k), ..k }
}

/// Stage 4-7's arguments before any paper and Lighting: the reading and the windows.
fn unprinted(s: &PipelineSettings) -> Stage47 {
    let (decompression, film_share) = decompression_weights(s);
    let ceiling = s.density_ceiling;
    let pedestal = density_axis::pedestal(ceiling);
    let windows = s.levels.windows();
    Stage47 {
        gain: s.gains.stops.map(f32::exp2),
        red: vector(&s.levels.red),
        green: vector(&s.levels.green),
        blue: vector(&s.levels.blue),
        invert: s.invert_flag(),
        pedestal,
        log_guard: density_axis::log_guard(ceiling),
        window: pipeline::DMAX,
        low_points: windows.map(|w| w.shadow_ordinate()),
        high_points: windows.map(|w| w.highlight_ordinate()),
        decompression,
        balance_low: windows.map(|w| w.black),
        balance_span: windows.map(|w| signed_span(&w)),
        film_share,
        negative: None,
        shown: Shown::Shares,
        colour_sauce: ColourSauce::NONE,
        shoulder: Shoulder::NONE,
        finish: Finish::NONE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;

    #[test]
    fn a_slide_reads_its_own_ceiling_as_a_negative_does() {
        let mut s = PipelineSettings::rest(ConversionMode::Positive, true);
        assert_eq!(s.density_ceiling, density_axis::MOSAIC_REST, "a mosaic slide rests on a mosaic negative's ceiling");
        s.density_ceiling = 2.4;
        assert_eq!(stage47(&s).pedestal, density_axis::pedestal(2.4));
        // Twin: a negative reads its own alike, and another ceiling another pedestal.
        s.mode = ConversionMode::Negative;
        assert_eq!(stage47(&s).pedestal, density_axis::pedestal(2.4));
        assert_ne!(stage47(&s).pedestal, density_axis::pedestal(density_axis::base()));
    }
}
