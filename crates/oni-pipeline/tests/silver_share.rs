//! A black and white photo develops on its window's share as a colour one does: its Contrast carried from the sheets'
//! curve to the value whose print lies nearest, its white held under Exposure, a colour photo's print as it was.

use oni_pipeline::conversion;
use oni_pipeline::negative::{self, Film};
use oni_render::{Stage47, cpu};
use oni_settings::migrate::silver_share::{DIGITAL, FORMER_FOOT, SCANNED, nearest};
use oni_settings::tone::Print;
use oni_settings::{ConversionMode, LegacyMachine, LegacyPrint, PipelineSettings, VirtualStock};

/// The print's luma, on a display gamma, of tone `t` of the window, Lighting developed again on `film`.
fn printed(s: &PipelineSettings, film: Film, t: f32) -> f32 {
    let k = conversion::stage47(s);
    let k = Stage47 { negative: negative::negative_on(s, &k, film), ..k };
    let (bare, densest) = oni_pipeline::paper::film_ends(s);
    let d: [f32; 3] = std::array::from_fn(|c| bare[c] + t * (densest[c] - bare[c]));
    let pedestal = oni_settings::axis::density_axis::pedestal(conversion::rendered_ceiling(s));
    let light: [f32; 3] = std::array::from_fn(|c| 10f32.powf(-d[c]) / s.gains.stops[c].exp2() - pedestal);
    let v = cpu::stage47([light[0], light[1], light[2], 1.0], &k);
    (0.2627 * v[0] + 0.678 * v[1] + 0.0593 * v[2]).clamp(0.0, 1.0).powf(1.0 / 2.2)
}

fn contrasted(s: &PipelineSettings, contrast: f32) -> PipelineSettings {
    PipelineSettings { print: Print { contrast, ..s.print }, ..s.clone() }
}

/// How far the print on the share at `new` lies from the print on the sheets' curve at `old`, over the window's tones.
fn apart(s: &PipelineSettings, old: f32, new: f32) -> f32 {
    let tones = (1..20).map(|i| i as f32 / 20.0);
    tones.map(|t| (printed(&contrasted(s, old), Film::Silver, t) - printed(&contrasted(s, new), Film::Share, t)).powi(2)).sum::<f32>().sqrt()
}

fn photos() -> [(&'static str, PipelineSettings, &'static [f32; 26]); 2] {
    let scanned = PipelineSettings::rest(ConversionMode::Monochrome, true);
    let shot = PipelineSettings::rest(ConversionMode::Digital, true).picking(VirtualStock::of("ilford-hp5-plus"));
    [("a scanned roll", scanned, &SCANNED), ("a photo on HP5", shot, &DIGITAL)]
}

#[test]
fn the_contrast_carried_prints_nearest_the_sheets_curve() {
    for (label, s, table) in photos() {
        assert_eq!(negative::Film::of(&s), Film::Share, "{label} develops on its share");
        for i in 0..26 {
            let old = FORMER_FOOT + 0.1 * i as f32;
            let carried = nearest(table, old);
            // The carried value is the nearest on the track: a step either way lies no nearer.
            let here = apart(&s, old, carried);
            for step in [-0.02f32, 0.02] {
                let beside = (carried + step).clamp(Print::CONTRAST_RANGE.0, Print::CONTRAST_RANGE.1);
                assert!(here <= apart(&s, old, beside) + 1e-4, "{label}, {old}: {carried} at {here}, {beside} nearer");
            }
            // Twin: the value left as it was lies farther, wherever the carried one differs from it.
            if (carried - old).abs() > 1e-6 {
                assert!(here < apart(&s, old, old), "{label}, {old}: carried {here}, left {}", apart(&s, old, old));
            }
        }
    }
}

#[test]
fn a_black_and_white_photo_lifted_a_stop_holds_its_white() {
    for (label, s, _) in photos() {
        let lit = PipelineSettings { print: Print { exposure: s.print.exposure + 1.0, ..s.print }, ..s.clone() };
        let white = printed(&lit, Film::Share, 1.0);
        let highest = (0..=40).map(|i| printed(&lit, Film::Share, i as f32 / 40.0)).fold(0.0f32, f32::max);
        assert!(highest <= white + 1e-4, "{label}: a tone at {highest} past the white at {white}");
        // Twin: a stop laid as a gain on the scan instead, ahead of the window, carries tones past the white.
        let k = conversion::stage47(&s);
        let gained = Stage47 { gain: k.gain.map(|g| g * 0.5), ..k };
        let (bare, densest) = oni_pipeline::paper::film_ends(&s);
        let pedestal = oni_settings::axis::density_axis::pedestal(conversion::rendered_ceiling(&s));
        let at = |t: f32, k: &Stage47| {
            let d: [f32; 3] = std::array::from_fn(|c| bare[c] + t * (densest[c] - bare[c]));
            let light: [f32; 3] = std::array::from_fn(|c| 10f32.powf(-d[c]) / s.gains.stops[c].exp2() - pedestal);
            cpu::stage47([light[0], light[1], light[2], 1.0], k)[1]
        };
        let white = at(1.0, &k);
        assert!((0..=40).any(|i| at(i as f32 / 40.0, &gained) > white + 1e-3), "{label}: a gain passes the white");
    }
}

#[test]
fn a_colour_photo_develops_as_it_did_and_a_legacy_black_and_white_print_on_the_sheets_curve() {
    let mut colour = PipelineSettings::rest(ConversionMode::Negative, true);
    (colour.print.contrast, colour.print.exposure, colour.print.highlights) = (0.4, 0.7, -0.2);
    let digital = PipelineSettings { print: colour.print, ..PipelineSettings::rest(ConversionMode::Digital, true) };
    for s in [colour, digital] {
        assert_eq!(negative::Film::of(&s), Film::Share);
        let k = conversion::stage47(&s);
        assert_eq!(negative::negative(&s, &k), negative::negative_on(&s, &k, Film::Share), "the colour print, to the bit");
    }
    let mut legacy = PipelineSettings::rest(ConversionMode::Monochrome, true);
    legacy.legacy_print = Some(LegacyPrint { machine: LegacyMachine::Frontier, d: 0, c: 0, m: 0, y: 0, w: 0, laid: true });
    assert_eq!(negative::Film::of(&legacy), Film::Silver, "a legacy print reads as the version that edited it");
    // Twin: off its legacy print the same photo develops on its share.
    legacy.legacy_print = None;
    assert_eq!(negative::Film::of(&legacy), Film::Share);
}
