//! `RollReference.selfCheck`'s combining claims: the roll outvotes one bad frame, a picked base is
//! every channel's black, gains and medians move as the tails do; each claim beside its twin.

use oni_core::balance::written;
use oni_measure::auto_levels::shift;
use oni_measure::roll::{Measured, combined, rebased, summed};
use oni_pipeline::conversion::{colour_factor, decompression_weights};
use oni_settings::axis::density_axis;
use oni_settings::frame::RollReference;
use oni_settings::{ConversionMode, Id, PipelineSettings};

const NEGATIVE: ConversionMode = ConversionMode::Negative;

fn measured(stops: [f32; 3], tails: [[f32; 2]; 3], median: Option<[f32; 3]>) -> Measured {
    Measured { path: String::new(), stops, tails, median, counts: Vec::new() }
}

fn frame(white: f32, stops: [f32; 3]) -> Measured {
    measured(stops, [[0.10, white], [0.12, white], [0.15, white]], None)
}

#[test]
fn one_leaked_frame_of_four_is_outvoted_and_two_frames_drop_nothing() {
    let z = [0.0; 3];
    let leaked = combined(&[frame(0.61, z), frame(0.66, z), frame(0.64, z), frame(0.97, z)], NEGATIVE, None).unwrap();
    assert_eq!(leaked.white[0], 0.66, "the leak leaves the white on the next frame");
    // Twin: under three frames nothing is dropped, so the same leak sets it.
    assert_eq!(combined(&[frame(0.61, z), frame(0.97, z)], NEGATIVE, None).unwrap().white[0], 0.97);
}

#[test]
fn a_picked_base_is_every_channel_s_black_and_reaches_the_roll_s_gains() {
    let dark = |lows: [f32; 3], stops: [f32; 3]| measured(stops, [0, 1, 2].map(|c| [lows[c], 0.8]), None);
    let lows = [[0.12, 0.17, 0.16], [0.10, 0.12, 0.19], [0.03, 0.30, 0.30], [0.20, 0.22, 0.24]];
    let frames: Vec<Measured> = lows.iter().map(|l| dark(*l, [0.0; 3])).collect();
    let picked = [0.14, 0.09, 0.13];
    let bare = combined(&frames, NEGATIVE, None).unwrap();
    let based = combined(&frames, NEGATIVE, Some(picked)).unwrap();
    assert!(based.black == picked && based.base == Some(picked) && based.white == bare.white);
    // Twin: without it the roll's blacks stand off the film's own zero.
    assert!(bare.black != picked && bare.base.is_none(), "{:?}", bare.black);
    // Chroma off each channel's trimmed median, depth off green's 20th percentile.
    let expected = [0.085, 0.17, 0.19];
    assert!((0..3).all(|c| (bare.black[c] - expected[c]).abs() < 1e-6), "{:?}", bare.black);

    let gained: Vec<Measured> = lows.iter().map(|l| dark(*l, [0.5, 0.0, -0.3])).collect();
    let landed = combined(&gained, NEGATIVE, Some(picked)).unwrap().black;
    let expected = [picked[0] + shift(0.5, NEGATIVE), picked[1], picked[2] + shift(-0.3, NEGATIVE)];
    assert!((0..3).all(|c| (landed[c] - expected[c]).abs() < 1e-6), "{landed:?} against {expected:?}");
    // Twin: the base left at no gain would miss the roll's gains by a whole shift.
    assert!((landed[0] - picked[0]).abs() > 0.01);
}

#[test]
fn a_base_picked_after_the_measure_lays_what_the_measure_would_have_laid_on_the_same_roll() {
    let dark = |lows: [f32; 3]| measured([0.5, 0.0, -0.3], [0, 1, 2].map(|c| [lows[c], 0.8]), None);
    let frames: Vec<Measured> = [[0.12, 0.17, 0.16], [0.10, 0.12, 0.19], [0.20, 0.22, 0.24]].iter().map(|l| dark(*l)).collect();
    let picked = [0.14, 0.09, 0.13];
    let awaiting = RollReference { awaiting_base: true, ..combined(&frames, NEGATIVE, None).unwrap() };
    let later = rebased(&awaiting, picked, NEGATIVE);
    let at_once = combined(&frames, NEGATIVE, Some(picked)).unwrap();
    assert_eq!((later.black, later.white, later.base, later.stops), (at_once.black, at_once.white, at_once.base, at_once.stops));
    assert!(later.id == awaiting.id && !later.awaiting_base, "the same roll, its base no longer awaited");
    // Twin: the pick laid without the roll's gains misses the measure's black by a whole shift.
    let ungained = rebased(&RollReference { stops: [0.0; 3], ..awaiting }, picked, NEGATIVE);
    assert!((ungained.black[0] - at_once.black[0]).abs() > 0.01, "{:?} against {:?}", ungained.black, at_once.black);
}

#[test]
fn the_roll_s_gains_are_each_channel_s_median_and_the_tails_move_with_them() {
    let moved = combined(
        &[frame(0.70, [0.2, 0.0, -0.4]), frame(0.50, [0.6, 0.0, 0.0]), frame(0.80, [1.0, 0.0, 0.2])],
        NEGATIVE,
        None,
    )
    .unwrap();
    // The median frame's tail moved to the roll's gains, lifted as green's is to its 80th percentile.
    let expected = 0.70 + shift(0.6 - 0.2, NEGATIVE) + (0.80 - 0.70);
    assert_eq!(moved.stops, [0.6, 0.0, 0.0]);
    assert!((moved.white[0] - expected).abs() < 1e-6, "the tail moves to {expected}, not {}", moved.white[0]);
    // Twin: left where its own gains read it, the tail would stay at 0.70.
    assert_ne!(moved.white[0], 0.70);
}

#[test]
fn the_roll_s_median_is_the_middle_frame_s_moved_and_one_frame_without_its_own_gives_none() {
    let tails = [[0.1, 0.8]; 3];
    let centres = [
        measured([0.2, 0.0, 0.1], tails, Some([0.41, 0.43, 0.47])),
        measured([0.4, 0.0, -0.2], tails, Some([0.37, 0.39, 0.44])),
        measured([0.3, 0.0, 0.0], tails, Some([0.45, 0.42, 0.49])),
    ];
    let roll = combined(&centres, NEGATIVE, None).unwrap();
    let wanted = [0, 1, 2].map(|c| {
        let mut moved: Vec<f32> =
            centres.iter().map(|f| f.median.unwrap()[c] + shift(roll.stops[c] - f.stops[c], NEGATIVE)).collect();
        moved.sort_by(|a, b| a.total_cmp(b));
        moved[1]
    });
    let centre = roll.median.unwrap();
    assert!((0..3).all(|c| (centre[c] - wanted[c]).abs() < 1e-6), "{centre:?} against {wanted:?}");
    // Twin: one frame without its own leaves the roll without a median rather than a skewed one.
    let mut short = centres[..2].to_vec();
    short.push(measured([0.0; 3], tails, None));
    assert!(combined(&short, NEGATIVE, None).unwrap().median.is_none());
}

#[test]
fn a_frame_on_the_roll_s_window_carries_its_colour_whole_and_a_narrower_one_by_its_span() {
    let reference = RollReference { id: Id::new(), stops: [0.0; 3], black: [0.19, 0.23, 0.31], white: [0.53, 0.58, 0.67], base: None, median: None, awaiting_base: false, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: None };
    let base = PipelineSettings { density_ceiling: density_axis::MOSAIC_REST, ..PipelineSettings::default() };
    let on_roll = written(&reference, &base);
    assert_eq!(decompression_weights(&on_roll), (1.0, 0.0), "the windows' colour whole, the film's none");
    let mut narrowed = on_roll.clone();
    for w in [&mut narrowed.levels.red, &mut narrowed.levels.green, &mut narrowed.levels.blue] {
        w.white -= 0.37 * (w.white - w.black);
    }
    let factor = colour_factor(&narrowed);
    assert!((factor - 0.63).abs() < 1e-5, "narrowed to 63 % of the span, the factor is {factor}");
    // Twin: off the roll the same narrowed frame carries no factor at all.
    let mut off = narrowed.clone();
    off.roll_reference = None;
    assert_eq!(colour_factor(&off), 1.0);
}

#[test]
fn the_roll_s_histogram_sums_every_frame_moved_to_the_roll_s_gains() {
    // Five bins on 0…1, each frame lit in one; the roll's gains are the middle frame's.
    let lit = |at: usize, stops: f32| {
        let mut f = measured([stops; 3], [[0.1, 0.9]; 3], None);
        f.counts = (0..5).map(|i| if i == at { [4.0; 3] } else { [0.0; 3] }).collect();
        f
    };
    let frames = [lit(1, 0.0), lit(2, 0.0), lit(2, 0.0)];
    let roll = combined(&frames, NEGATIVE, None).unwrap();
    let sum = summed(&frames, &roll, NEGATIVE, 4);
    assert_eq!(sum.iter().map(|b| b[0]).sum::<f32>(), 12.0, "every frame's counts kept");
    assert_eq!((sum[1][0], sum[2][0]), (4.0, 8.0), "{sum:?}");
    // Twin: the last frame alone is a third of the roll, so a roll that kept one frame shows.
    let one = summed(&frames[2..], &roll, NEGATIVE, 4);
    assert_ne!(one, sum);
    // A frame off the roll's gains is moved as its tails are, by the shift between them.
    let off = [lit(2, 0.0), lit(2, 0.0), lit(2, 0.2)];
    let roll = combined(&off, NEGATIVE, None).unwrap();
    let moved = summed(&off, &roll, NEGATIVE, 400);
    let x = 0.5 + shift(roll.stops[0] - 0.2, NEGATIVE);
    assert!((0.0..1.0).contains(&x) && (x - 0.5).abs() > 0.005, "{x}");
    assert_eq!((moved[200][0], moved[(x * 400.0) as usize][0]), (8.0, 4.0));
}

#[test]
fn two_frames_with_a_tinted_black_leave_the_roll_s_black_neutral() {
    let dark = |lows: [f32; 3]| measured([0.0; 3], [0, 1, 2].map(|c| [lows[c], 0.8]), None);
    let neutral = [0.20, 0.21, 0.22, 0.23, 0.24, 0.25, 0.26, 0.27].map(|l| dark([l, l, l]));
    // Two frames whose darkest is warm: blue and green far below red.
    let mut frames: Vec<Measured> = neutral.to_vec();
    frames.extend([dark([0.20, 0.07, 0.05]), dark([0.21, 0.08, 0.06])]);
    let black = combined(&frames, NEGATIVE, None).unwrap().black;
    let spread = |b: [f32; 3]| b.iter().cloned().fold(f32::MIN, f32::max) - b.iter().cloned().fold(f32::MAX, f32::min);
    assert!(spread(black) < 0.03, "the roll's black stays neutral: {black:?}");
    // Twin: the second darkest frame per channel, as before, takes the warm frames' tint.
    let second = |c: usize| {
        let mut v: Vec<f32> = frames.iter().map(|f| f.tails[c][0]).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        v[1]
    };
    assert!(spread([second(0), second(1), second(2)]) > 0.1);
}

/// A base picked on the generic film carries each white a generic span above its black, no frame having placed it; a
/// measured roll's white stays where its frames read it.
#[test]
fn a_generic_roll_s_white_follows_its_picked_black_and_a_measured_one_s_stays() {
    let generic = oni_measure::roll::generic(None, NEGATIVE).expect("the generic set ships");
    let span = [0, 1, 2].map(|c| generic.white[c] - generic.black[c]);
    let picked = [0.2, 0.25, 0.3];
    let on = rebased(&generic, picked, NEGATIVE);
    for c in 0..3 {
        assert!((on.white[c] - on.black[c] - span[c]).abs() < 1e-5, "channel {c}: {on:?}");
    }
    assert!(!on.awaiting_base && on.generic);
    // Twin: measured, the same reference keeps its white whatever black is picked.
    let measured = rebased(&RollReference { generic: false, ..generic.clone() }, picked, NEGATIVE);
    assert_eq!(measured.white, generic.white);
    assert!((0..3).any(|c| (measured.white[c] - measured.black[c] - span[c]).abs() > 0.01));
}

/// A roll switched to its other profile keeps the one it left, picks included, and finds it again; a roll never measured
/// has no measured profile.
#[test]
fn a_profile_switched_keeps_the_other_and_finds_it_again() {
    use oni_measure::roll::profiled;
    use oni_settings::frame::Profile::{Generic, Measured};
    let generic = rebased(&oni_measure::roll::generic(None, NEGATIVE).unwrap(), [0.2, 0.25, 0.3], NEGATIVE);
    assert_eq!(profiled(&generic, Measured, None), None, "never measured");
    let measured = RollReference {
        id: Id::new(), stops: [0.2, 0.0, -0.3], black: [0.1, 0.12, 0.15], white: [0.8, 0.82, 0.9], base: None, median: None,
        awaiting_base: true, camera_channels: false, generic: false, sheet: false, plain: false, stock: None, kept: Some(Box::new(generic.clone())),
    };
    let back = profiled(&measured, Generic, None).expect("the generic kept");
    assert_eq!(RollReference { kept: None, ..back.clone() }, generic, "its pick with it");
    let again = profiled(&back, Measured, None).expect("the measured kept");
    assert_eq!(again, RollReference { kept: Some(Box::new(generic.clone())), ..measured.clone() });
    assert_eq!(profiled(&measured, Measured, None).as_ref(), Some(&measured), "already on it");
    // Twin: a measured roll with nothing kept gets a fresh generic, its base asked again.
    let fresh = profiled(&RollReference { kept: None, ..measured.clone() }, Generic, Some("kodak-gold200")).unwrap();
    assert!(fresh.generic && fresh.sheet && fresh.awaiting_base && fresh.base.is_none() && fresh.kept.is_some());
}

/// The plain profile lays the picked black and one span on every channel, no gain; a switch away and back finds each
/// profile it left with its own pick, three kept at once.
#[test]
fn the_plain_profile_is_the_picked_black_alone_and_the_three_profiles_are_kept_together() {
    use oni_measure::roll::profiled;
    use oni_settings::frame::Profile::{Generic, Measured, Plain};
    let generic = rebased(&oni_measure::roll::generic(Some("kodak-portra800"), NEGATIVE).unwrap(), [0.2, 0.25, 0.3], NEGATIVE);
    assert!(generic.stops == [0.0; 3], "a roll laid with no frame read carries no gain");
    let plain = profiled(&generic, Plain, None).unwrap();
    let span = |r: &RollReference| [0, 1, 2].map(|c| r.white[c] - r.black[c]);
    assert!(plain.plain && plain.generic && plain.stops == [0.0; 3] && plain.profile() == Plain);
    assert_eq!(plain.black, [0.2, 0.25, 0.3], "the picked base itself");
    assert!(span(&plain).iter().all(|s| (*s - span(&plain)[0]).abs() < 1e-6), "one span on every channel");
    // Twin: the sheet's profile spans differ by channel, so an equal span is the plain's doing.
    assert!(span(&generic)[0] != span(&generic)[2]);
    let measured = RollReference { generic: false, sheet: false, kept: None, awaiting_base: false, ..generic.clone() };
    let on_measured = RollReference { kept: Some(Box::new(generic.clone())), ..measured.clone() };
    let plain_of_measured = profiled(&on_measured, Plain, None).unwrap();
    assert_eq!(plain_of_measured.profiles().map(|r| r.profile()).collect::<Vec<_>>(), [Plain, Measured, Generic]);
    let back = profiled(&plain_of_measured, Generic, None).unwrap();
    assert_eq!(RollReference { kept: None, ..back.clone() }, generic, "the generic's pick with it");
    assert_eq!(back.profiles().map(|r| r.profile()).collect::<Vec<_>>(), [Generic, Plain, Measured]);
    assert_eq!(profiled(&back, Measured, None).unwrap().profiles().count(), 3, "none lost");
    // Twin: a roll never measured has no measured profile, the plain no help.
    assert_eq!(profiled(&plain, Measured, None), None);
}

/// A roll laid on a stock whose file sends it to its sheet carries that sheet's spans; any other stock, or none, the
/// generic film's.
#[test]
fn a_roll_laid_on_a_sheet_s_stock_carries_its_spans_and_another_the_generic_s() {
    let span = |r: &RollReference| [0, 1, 2].map(|c| r.white[c] - r.black[c]);
    let generic = oni_measure::roll::generic(None, NEGATIVE).unwrap();
    for (stock, want) in [("kodak-portra800", [0.3258f32, 0.354, 0.3823]), ("kodak-gold200", [0.3448, 0.3658, 0.3882])] {
        let laid = rebased(&oni_measure::roll::generic(Some(stock), NEGATIVE).unwrap(), [0.2, 0.25, 0.3], NEGATIVE);
        assert!(laid.generic && laid.sheet, "{stock}");
        let got = span(&laid);
        assert!((0..3).all(|c| (got[c] - want[c]).abs() < 0.002), "{stock}: {got:?}");
        // Twin: the sheet's spans are not the generic film's.
        assert!((0..3).any(|c| (got[c] - span(&generic)[c]).abs() > 0.01), "{stock}");
    }
    for stock in [None, Some("kodak-portra400"), Some("kodak-ultramax400"), Some("no-such-stock")] {
        let laid = oni_measure::roll::generic(stock, NEGATIVE).unwrap();
        assert!(!laid.sheet && laid.stops == generic.stops && span(&laid) == span(&generic), "{stock:?}");
    }
    // A black and white roll stands on the black and white films' mean, whatever colour stock it names.
    let silver = oni_measure::roll::generic(Some("kodak-portra800"), oni_settings::ConversionMode::Monochrome).unwrap();
    assert!(silver.generic && !silver.sheet);
    // Twin: its spans are not the colour negative's.
    assert!((0..3).any(|c| (span(&silver)[c] - span(&generic)[c]).abs() > 0.01), "{:?}", span(&silver));
}

/// A reference laid with no frame read carries no gain, and the black a pick lays is the pick itself; a gain folded
/// into the black and white instead would move the unpicked black by its shift, the span staying.
#[test]
fn a_reference_laid_with_no_frame_read_folds_its_gains_into_its_black() {
    use oni_settings::virtual_film::StockReference;
    let sheet = StockReference { stops: [-1.2, 0.0, 1.1], black: [0.28; 3], white: [0.6, 0.63, 0.66] };
    let flat = oni_measure::roll::ungained(sheet, NEGATIVE);
    assert_eq!(flat.stops, [0.0; 3]);
    let by = sheet.stops.map(|s| oni_measure::auto_levels::shift(s, NEGATIVE));
    for c in 0..3 {
        assert!((flat.black[c] + by[c] - sheet.black[c]).abs() < 1e-6 && (flat.white[c] - flat.black[c] - (sheet.white[c] - sheet.black[c])).abs() < 1e-6, "{c}");
    }
    // Twin: the gain moved the two ends, so a reference that kept its black would differ from one that folded it.
    assert!(by.iter().any(|b| b.abs() > 0.05) && (flat.black[0] - sheet.black[0]).abs() > 0.05);
}
