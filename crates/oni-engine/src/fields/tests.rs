use super::*;

#[test]
fn every_readout_writes_its_number_one_way() {
    assert_eq!(Field::Exposure.spec().readout.format(1.5), "+1.50 EV");
    assert_eq!(Field::ColorDensity.spec().readout.format(-0.25), "\u{2212}25%");
    assert_eq!(Field::Temperature.readout(1.0), "Warm +1.00 EV");
    assert_eq!(Field::Tint.readout(-1.5), "Green \u{2212}1.50 EV");
    assert_eq!((Field::Highlights.readout(0.25), Field::Shadows.readout(-0.5)), ("+25%".to_string(), "\u{2212}50%".to_string()));
    assert_eq!(Field::Contrast.readout(0.15), "+15%");
    assert_eq!(Field::Chrome.spec().readout.format(0.5), "50%");
    assert_eq!(Field::SharpenRadius.spec().readout.format(2.092), "2.1 px");
    assert_eq!(Field::Angle.spec().readout.format(-1.0), "\u{2212}1.00°");
    // Every slider names what its number counts, the ceiling's bare density, the compression's bare strength, a lens
    // correction's share of its slider and Secret Sauce's own value aside.
    let bare = |text: &str| text.ends_with(|c: char| c.is_ascii_digit());
    let lens = [Field::Distortion, Field::FringeRed, Field::FringeBlue, Field::LensVignetting];
    for f in Field::ALL {
        let shown = f.readout(f.spec().range.1);
        assert_eq!(bare(&shown), f == Field::DensityCeiling || f == Field::ColourCompression || f == Field::Shoulder || lens.contains(&f), "{f:?} reads {shown}");
    }
    assert_eq!((Field::Distortion.readout(-37.4), Field::LensVignetting.readout(0.3)), ("\u{2212}37".into(), "0".into()));
    // Twin: a number written without its unit is caught.
    assert!(bare(&number(0.25, 2, true, Unit::Bare)));
    // The black point reads in the sense its slider moves: stored negative, shown positive.
    assert!(Field::BlackPoint.readout(-0.1).starts_with('+'), "{}", Field::BlackPoint.readout(-0.1));
    // Twin: the stored value's own sign is what the slider never shows.
    assert!(Field::BlackPoint.spec().readout.format(-0.1).starts_with('\u{2212}'));
}

#[test]
fn a_colour_readout_names_the_end_it_leans_to_beside_its_true_unit() {
    assert_eq!((Field::Temperature.readout(-0.3), Field::Tint.readout(0.12)), ("Cool \u{2212}0.30 EV".into(), "Magenta +0.12 EV".into()));
    assert_eq!((Field::FlatTemperature.readout(0.2), Field::FlatTint.readout(-0.05)), ("Warm +20%".into(), "Green \u{2212}5%".into()));
    // At rest, or rounding to it, the readout leans nowhere and names no end.
    assert_eq!((Field::Temperature.readout(0.0), Field::Tint.readout(-0.004)), ("0.00 EV".into(), "0.00 EV".into()));
    // Only a colour axis names an end: Exposure's stops lean toward no hue.
    assert_eq!(Field::Exposure.readout(0.3), "+0.30 EV");
    // Twin: the stops alone, as the formatter writes them, leave the side to the reader.
    assert_eq!(Field::Temperature.spec().readout.format(-0.3), "\u{2212}0.30 EV");
}

#[test]
fn a_value_at_rest_reads_without_a_sign() {
    // The black point rests a hair off zero: it reads 0%, never a signed zero.
    assert_eq!(Field::BlackPoint.readout(Print::RESTING_BLACK_POINT), "0%");
    assert_eq!((Field::Exposure.readout(0.0), Field::Exposure.readout(-0.0)), ("0.00 EV".to_string(), "0.00 EV".to_string()));
    assert_eq!(number(-0.004, 2, true, Unit::Bare), "0.00");
    assert_eq!(number(-0.006, 2, true, Unit::Bare), "\u{2212}0.01");
    // Twin: shown, the rest is a negative zero, which Rust's own signed format writes with a hyphen.
    let shown = Field::BlackPoint.shown(Print::RESTING_BLACK_POINT) * 100.0;
    assert_eq!(format!("{shown:+.0}%"), "-0%");
}

#[test]
fn every_unit_sits_where_the_others_do() {
    assert_eq!(number(85.0, 0, false, Unit::Percent), "85%");
    assert_eq!(number(-4.0, 0, true, Unit::Degrees), "\u{2212}4°");
    assert_eq!(number(2.0, 2, false, Unit::Times), "2.00×");
    assert_eq!(number(12.0, 0, false, Unit::Pixels), "12 px");
    assert_eq!(number(0.3, 1, true, Unit::Stops), "+0.3 EV");
    // Twin: the percent spaced from its number is the old way, no longer written.
    assert_ne!(Readout::Percent.format(0.85), "85 %");
}

#[test]
fn a_value_rests_on_the_frames_own_import_state_and_measure() {
    use oni_settings::{ConversionMode, PipelineSettings};
    let slide = PipelineSettings::rest(ConversionMode::Positive, true);
    assert_eq!(Field::DensityCeiling.base(&slide), slide.density_ceiling);
    let negative = PipelineSettings::rest(ConversionMode::Negative, true);
    let plain = PipelineSettings::rest(ConversionMode::Negative, false);
    assert_eq!(Field::DensityCeiling.base(&plain), plain.density_ceiling);
    // Twin: the two rests differ, so a base read for the plain file alone fails on the slide.
    assert_ne!(slide.density_ceiling, plain.density_ceiling);
    // Exposure rests at zero in every mode: the departure from its pipe's rest.
    assert_eq!((Field::Exposure.base(&negative), Field::Exposure.base(&slide)), (0.0, 0.0));
    let mut measured = negative.clone();
    let id = oni_settings::Id::new();
    measured.roll_reference = Some(oni_settings::frame::RollReference { id, stops: [0.3, 0.0, -0.2], black: [0.0; 3], white: [1.0; 3],
        base: None, median: None, awaiting_base: false, camera_channels: false });
    assert_eq!(Field::GainRed.base(&measured), 0.3, "a gain rests on the roll's stops");
    // Twin: the frame's own stops are not its rest.
    measured.gains.stops = [0.5, 0.0, 0.0];
    assert_eq!(Field::GainRed.base(&measured), 0.3);
    // A slide's temperature and tint rest on its measured gains'.
    let mut gained = slide.clone();
    gained.measured_gains = Some([0.4, 0.1, -0.2]);
    assert!((Field::GainTemperature.base(&gained) - 0.3).abs() < 1e-6 && (Field::GainTint.base(&gained) - 0.0).abs() < 1e-6);
    assert!(Field::GainTint.base(&PipelineSettings { measured_gains: Some([0.0, 0.3, 0.0]), ..slide }) > 0.29, "twin: green raised reads as tint");
}
#[test]
fn the_black_point_runs_the_other_way() {
    let f = Field::BlackPoint;
    assert_eq!(f.track(), (-Print::POINT_RANGE.1, -Print::POINT_RANGE.0));
    assert_eq!(f.shown(0.1), -0.1);
    assert_eq!(Field::WhitePoint.shown(0.1), 0.1);
}

#[test]
fn frames_together_read_as_their_span_in_the_slider_s_sense() {
    assert_eq!(Field::Temperature.span_readout(0.37, 1.21), "Warm +0.37 \u{2026} +1.21 EV");
    assert_eq!(Field::Tint.span_readout(-0.4, -0.1), "Green \u{2212}0.40 \u{2026} \u{2212}0.10 EV");
    // Across rest the signs tell the ends apart, and no end is named.
    assert_eq!(Field::Temperature.span_readout(-0.2, 0.4), "\u{2212}0.20 \u{2026} +0.40 EV");
    // Frames reading the same show one value.
    assert_eq!(Field::Exposure.span_readout(0.5, 0.501), "+0.50 EV");
    // The black point runs the other way: its lowest shown is its highest stored.
    assert_eq!(Field::BlackPoint.span_readout(-0.1, 0.2), "\u{2212}20 \u{2026} +10%");
    // Twin: read in the stored sense, the black point's span would run the wrong way.
    assert_ne!(Field::BlackPoint.span_readout(-0.1, 0.2), Field::WhitePoint.span_readout(-0.1, 0.2));
}

#[test]
fn on_a_paper_a_filter_moved_moves_the_negative_and_leaves_the_enlargers_dial() {
    use oni_core::knob::{Channel, Knob};
    let rest = oni_settings::PipelineSettings::rest(oni_settings::ConversionMode::Digital, true);
    let s = oni_settings::PipelineSettings { print_paper: Some(oni_settings::PaperStock::of("kodak-endura-premier")), ..rest };
    let dial = |s: &oni_settings::PipelineSettings| oni_pipeline::conversion::printing(s).expect("on its paper").filtration;
    let own = |s: &oni_settings::PipelineSettings| oni_pipeline::conversion::stage47(s).negative.map_or([0.0; 3], |n| n.own_shift);
    for c in [Channel::Red, Channel::Green, Channel::Blue] {
        let moved = Knob::Filtration(c).set(&s, Knob::Filtration(c).get(&s) + 0.2);
        assert_eq!(dial(&moved), dial(&s), "{c:?}: the enlarger at its rest");
        let stops = own(&moved).map(|v| v / std::f32::consts::LOG10_2);
        let filters = moved.print.filters();
        assert!((0..3).all(|k| (stops[k] - filters[k]).abs() < 1e-5) && filters != [0.0; 3], "{c:?}: {stops:?}");
        // Twin: at rest the negative takes no filter.
        assert_eq!(own(&s), [0.0; 3]);
    }
}
