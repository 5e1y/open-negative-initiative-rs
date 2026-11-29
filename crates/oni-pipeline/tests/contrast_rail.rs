//! Contrast runs two grades either way, its slope at the grey 4^contrast: at -200 % the print stays monotone and holds
//! the window's black and white; a value of the former rail keeps its print.

use oni_pipeline::conversion;
use oni_pipeline::negative::{self, GRADE_BASE};
use oni_render::cpu;
use oni_settings::tone::Print;
use oni_settings::{ConversionMode, PipelineSettings, VirtualStock};

/// The print's luma of tone `t` of the frame's window.
fn printed(s: &PipelineSettings, t: f32) -> f32 {
    let k = conversion::stage47(s);
    let (bare, densest) = oni_pipeline::paper::film_ends(s);
    let d: [f32; 3] = std::array::from_fn(|c| bare[c] + t * (densest[c] - bare[c]));
    let pedestal = oni_settings::axis::density_axis::pedestal(conversion::rendered_ceiling(s));
    let light: [f32; 3] = std::array::from_fn(|c| 10f32.powf(-d[c]) / s.gains.stops[c].exp2() - pedestal);
    let v = cpu::stage47([light[0], light[1], light[2], 1.0], &k);
    0.2627 * v[0] + 0.678 * v[1] + 0.0593 * v[2]
}

fn contrasted(s: &PipelineSettings, contrast: f32) -> PipelineSettings {
    PipelineSettings { print: Print { contrast, ..s.print }, ..s.clone() }
}

fn photos() -> Vec<(&'static str, PipelineSettings)> {
    vec![
        ("a colour negative", PipelineSettings::rest(ConversionMode::Negative, true)),
        ("a digital photo", PipelineSettings::rest(ConversionMode::Digital, true)),
        ("a black and white roll", PipelineSettings::rest(ConversionMode::Monochrome, true)),
        ("a photo on HP5", PipelineSettings::rest(ConversionMode::Digital, true).picking(VirtualStock::of("ilford-hp5-plus"))),
    ]
}

#[test]
fn at_minus_200_the_print_stays_monotone_and_holds_its_ends() {
    assert_eq!(Print::CONTRAST_RANGE, (-2.0, 2.0));
    for (label, s) in photos() {
        let soft = contrasted(&s, Print::CONTRAST_RANGE.0);
        let tones: Vec<f32> = (0..=80).map(|i| printed(&soft, i as f32 / 80.0)).collect();
        assert!(tones.windows(2).all(|w| w[1] >= w[0] - 1e-6), "{label}: the print turns back at -200 %");
        for t in [0.0, 1.0] {
            let (at, rest) = (printed(&soft, t), printed(&s, t));
            assert!((at - rest).abs() <= 1e-4 * rest.max(1e-3), "{label}: tone {t} at {at}, its rest {rest}");
        }
        // Twin: between its held ends the softest Contrast moves the tones toward the grey.
        let (low, rest_low) = (printed(&soft, 0.2), printed(&s, 0.2));
        assert!((low - rest_low).abs() > 0.01 * rest_low.max(1e-3), "{label}: -200 % moved nothing at a fifth: {low} against {rest_low}");
    }
}

#[test]
fn a_value_of_the_former_rail_keeps_its_print_to_the_bit() {
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    for c in [-0.5f32, -0.2, 0.4, 1.3, 2.0] {
        let k = conversion::stage47(&contrasted(&s, c));
        let n = negative::negative(&contrasted(&s, c), &k).expect("Contrast lays on the negative");
        assert_eq!(n.slope.map(f32::to_bits), [GRADE_BASE.powf(c).to_bits(); 3], "{c}: the slope its value always laid");
    }
    // Twin: a value past the former rail's foot is a softer slope, as no former value laid.
    let k = conversion::stage47(&contrasted(&s, -1.5));
    assert!(negative::negative(&contrasted(&s, -1.5), &k).unwrap().slope[1] < GRADE_BASE.powf(-0.5));
}
