//! A slide's gains: balanced by them alone, its windows at rest.

use oni_core::balance::{Balance, levelled};
use oni_measure::auto_levels;
use oni_measure::roll;
use oni_settings::frame::FlatField;
use oni_settings::{ConversionMode, PipelineSettings};

const POSITIVE: ConversionMode = ConversionMode::Positive;
const NEGATIVE: ConversionMode = ConversionMode::Negative;

/// A frame as the key finds it, gains an earlier balance left on it.
fn frame(mode: ConversionMode) -> PipelineSettings {
    let mut s = PipelineSettings::rest(mode, true);
    s.gains.stops = [0.4, 0.0, -0.7];
    s
}

#[test]
fn a_slide_balanced_on_its_gains_keeps_its_windows_at_rest() {
    let b = Balance { stops: [-0.2, 0.0, 0.3], levels: auto_levels::resting(POSITIVE, frame(POSITIVE).density_ceiling) };
    let on = levelled(&b, &frame(POSITIVE));
    let rest = PipelineSettings::rest(POSITIVE, true).levels;
    for (c, (got, want)) in on.levels.windows().iter().zip(rest.windows()).enumerate() {
        assert!((got.black - want.black).abs() < 1e-4 && (got.white - want.white).abs() < 1e-4, "channel {c}'s window at rest: {got:?}");
    }
    assert_eq!(on.gains.stops, [-0.2, 0.0, 0.3]);
}

#[test]
fn a_slide_joins_its_roll_on_its_window_unmeasured_its_earlier_roll_and_look_at_rest() {
    let mut before = PipelineSettings::rest(POSITIVE, true);
    before.gains.stops = [0.2, 0.0, -0.5];
    before.print.exposure = 0.7;
    before.roll_reference = Some(oni_settings::frame::RollReference {
        id: oni_settings::Id::new(),
        stops: [0.2, 0.0, -0.5],
        black: [0.2; 3],
        white: [0.8; 3],
        base: None,
        median: None,
        awaiting_base: false,
        camera_channels: false,
        generic: false,
        sheet: false,
        plain: false,
        stock: None,
        kept: None,
    });
    let mask = FlatField { amount: 0.5, ..FlatField::default() };
    let window = oni_settings::cg::Rect::new(0.1, 0.1, 0.8, 0.8);
    let s = roll::slide(&before, window, Some(&mask), 0.3);
    let rest = PipelineSettings::rest(POSITIVE, true);
    assert_eq!((s.mode, s.roll_reference.as_ref(), s.gains, s.levels), (POSITIVE, None, rest.gains, rest.levels));
    assert_eq!((s.print.exposure, s.capture_stops, s.flat_field.amount), (rest.print.exposure, 0.3, 0.5));
    assert_eq!(s.geometry.measure_window, Some(window), "the roll's window laid on the slide");
    // Twin: a negative's start keeps its roll and lays the window to measure on.
    let mut negative = before.clone();
    negative.mode = NEGATIVE;
    let n = roll::start(&negative, NEGATIVE, window, Some(&mask), 0.3);
    assert!(n.roll_reference.is_some() && n.geometry.measure_window == Some(window));
}

/// A slide prepared rests on ONI Flat, whatever paper it or the negative it was printed on; twin, a negative prepared
/// rests on ONI Default.
#[test]
fn a_slide_prepared_rests_on_oni_flat() {
    let window = oni_settings::cg::Rect::new(0.1, 0.1, 0.8, 0.8);
    let endura = Some(oni_settings::PaperStock::of("kodak-endura-premier"));
    for mode in [POSITIVE, NEGATIVE] {
        let before = PipelineSettings { print_paper: endura, ..PipelineSettings::rest(mode, true) };
        assert_eq!(roll::slide(&before, window, None, 0.0).print_paper, None, "{mode:?}");
    }
    let negative = PipelineSettings { print_paper: endura, ..PipelineSettings::rest(NEGATIVE, true) };
    assert_eq!(roll::start(&negative, NEGATIVE, window, None, 0.0).print_paper, Some(oni_settings::PaperStock::ONI_DEFAULT));
}
