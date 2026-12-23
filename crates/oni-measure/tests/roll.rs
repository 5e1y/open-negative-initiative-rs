//! `RollReference.selfCheck`'s combining claims: the roll outvotes one bad frame, a picked base is
//! every channel's black, gains and medians move as the tails do; each claim beside its twin.

use oni_core::balance::written;
use oni_measure::auto_levels::shift;
use oni_measure::roll::{Measured, combined, rebased, summed};
use oni_pipeline::conversion::{colour_factor, decompression_weights};
use oni_settings::axis::density_axis;
use oni_settings::frame::{Lights, RollReference, Whites};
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
    let reference = RollReference { id: Id::new(), stops: [0.0; 3], black: [0.19, 0.23, 0.31], white: [0.53, 0.58, 0.67], ..Default::default() };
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

/// A base picked on a film no frame was read for carries each white that film's span above its black; a roll read keeps
/// its whites on its lights.
#[test]
fn an_unread_roll_s_white_follows_its_picked_black_and_a_read_one_s_stays_on_its_lights() {
    let generic = oni_measure::roll::generic(None, NEGATIVE).expect("the generic set ships");
    let span = [0, 1, 2].map(|c| generic.white[c] - generic.black[c]);
    let picked = [0.2, 0.25, 0.3];
    let on = rebased(&generic, picked, NEGATIVE);
    for c in 0..3 {
        assert!((on.white[c] - on.black[c] - span[c]).abs() < 1e-5, "channel {c}: {on:?}");
    }
    assert!(!on.awaiting_base && on.generic);
    // Twin: read, the same roll keeps its white whatever black is picked.
    let read = RollReference { whites: Whites::Extremes, lights: Some(Lights::At(generic.white)), ..generic.clone() };
    let read = rebased(&read, picked, NEGATIVE);
    assert_eq!(read.white, generic.white);
    assert!((0..3).any(|c| (read.white[c] - read.black[c] - span[c]).abs() > 0.01));
}

/// A measure gives a roll standing on its film the lights its frames read, moved to its own gains: its id, its base and its
/// film stay, and either choice of whites is then laid with no frame read again.
#[test]
fn a_measure_gives_the_roll_its_lights_and_leaves_its_base_and_its_film() {
    let on = rebased(&oni_measure::roll::generic(Some("kodak-gold200"), NEGATIVE).unwrap(), [0.2, 0.25, 0.3], NEGATIVE);
    let read = RollReference { id: Id::new(), stops: [0.2, 0.0, -0.3], black: [0.1; 3], white: [0.6, 0.7, 0.8], lights: Some(Lights::At([0.6, 0.7, 0.8])), ..Default::default() };
    let measured = oni_measure::roll::measured_on(&on, &read, Whites::Extremes, NEGATIVE);
    assert_eq!((measured.id, measured.base, measured.black, measured.film), (on.id, on.base, on.black, on.film));
    let want = [0, 1, 2].map(|c| read.white[c] + shift(-read.stops[c], NEGATIVE));
    assert!((0..3).all(|c| (measured.white[c] - want[c]).abs() < 1e-6), "{:?} for {want:?}", measured.white);
    // Twin: lights left at the gains they were read at stand elsewhere.
    assert!((0..3).any(|c| (measured.white[c] - read.white[c]).abs() > 0.01));
    let on_film = oni_measure::span::placed(RollReference { whites: Whites::Film, ..measured.clone() });
    let spans = [0, 1, 2].map(|c| on_film.white[c] - on_film.black[c]);
    let film = on.film.unwrap();
    assert!((spans[0] / spans[1] - film[0] / film[1]).abs() < 1e-4 || on_film.white.contains(&1.0), "{spans:?} of {film:?}");
    assert_eq!(oni_measure::span::placed(RollReference { whites: Whites::Extremes, ..on_film }), measured, "and back");
    // A roll whose base was never answered stands on the blacks its frames read.
    let waiting = oni_measure::roll::generic(None, NEGATIVE).unwrap();
    let skipped = oni_measure::roll::measured_on(&waiting, &read, Whites::Film, NEGATIVE);
    assert!(skipped.awaiting_base && (skipped.black[0] - (0.1 + shift(-0.2, NEGATIVE))).abs() < 1e-6);
}

/// The matrix turned asks the base again on the decode it lays, and turned back finds the pick and the lights it left; the
/// choice of whites follows the hand.
#[test]
fn a_decode_turned_back_finds_the_pick_and_the_lights_it_left() {
    use oni_measure::roll::on_decode;
    let on = RollReference { lights: Some(Lights::At([0.6, 0.7, 0.8])), ..rebased(&oni_measure::roll::generic(None, NEGATIVE).unwrap(), [0.2, 0.25, 0.3], NEGATIVE) };
    let on = oni_measure::span::placed(on);
    let off = on_decode(&on, true);
    assert!(off.camera_channels && off.awaiting_base && off.base.is_none() && off.lights.is_none() && off.film == on.film);
    let picked = rebased(&off, [0.3, 0.2, 0.1], NEGATIVE);
    let back = on_decode(&picked, false);
    assert_eq!(RollReference { kept: None, ..back.clone() }, on);
    let again = on_decode(&back, true);
    assert_eq!(RollReference { kept: None, ..again }, RollReference { kept: None, ..picked.clone() });
    assert_eq!(on_decode(&on, false), on, "already there");
    let chosen = on_decode(&oni_measure::span::placed(RollReference { whites: Whites::Extremes, ..picked }), false);
    assert_eq!((chosen.whites, chosen.white), (Whites::Extremes, [0.6, 0.7, 0.8]));
    // Twin: a decode with nothing kept starts from no pick.
    assert!(on_decode(&RollReference { kept: None, ..chosen }, true).base.is_none());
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

/// A roll scanned by a camera under white light stands on what that camera reads of a grey: red shorter and blue longer
/// than the sheets' Status M densities, green's span and the black the generic film's.
#[test]
fn a_roll_scanned_under_white_light_stands_on_its_camera_s_proportions() {
    let span = |r: &RollReference| [0, 1, 2].map(|c| r.white[c] - r.black[c]);
    let generic = oni_measure::roll::generic(None, NEGATIVE).unwrap();
    let laid = oni_measure::roll::generic(Some("generic-color-negative-white-light"), NEGATIVE).unwrap();
    let (was, now) = (span(&generic), span(&laid));
    assert!(laid.generic && !laid.sheet && laid.black == generic.black);
    assert!((now[1] - was[1]).abs() < 1e-6 && (now[0] / now[1] - 0.783).abs() < 1e-4 && (now[2] / now[1] - 1.12).abs() < 1e-4, "{now:?}");
    // Twin: the generic film's own proportions are not a camera's.
    assert!(was[0] / was[1] > 0.9 && was[2] / was[1] < 1.1, "{was:?}");
    // A roll already laid stands where it was until it is laid again, its film's spans its own.
    assert_eq!(span(&oni_measure::span::placed(generic.clone())), was);
    // Lights read scale the film whole: a grey keeps its proportions.
    let lit = oni_measure::span::placed(RollReference { whites: Whites::Film, lights: Some(Lights::At([0, 1, 2].map(|c| laid.black[c] + 0.3))), ..laid });
    let on = span(&lit);
    assert!((on[0] / on[1] - 0.783).abs() < 1e-4 && (on[2] / on[1] - 1.12).abs() < 1e-4, "{on:?}");
}

/// A reference laid with no frame read carries no gain: its film's own is folded into the black, its span staying.
#[test]
fn a_reference_laid_with_no_frame_read_folds_its_gains_into_its_black() {
    let (film, _) = oni_settings::virtual_film::StockReference::laid_roll(None, false).unwrap();
    let laid = oni_measure::roll::generic(None, NEGATIVE).unwrap();
    assert_eq!(laid.stops, [0.0; 3]);
    let by = film.stops.map(|s| shift(s, NEGATIVE));
    for c in 0..3 {
        assert!((laid.black[c] + by[c] - film.black[c]).abs() < 1e-6 && (laid.white[c] - laid.black[c] - film.spans()[c]).abs() < 1e-6, "{c}");
    }
    // Twin: a black that kept its place would differ from the one the gain is folded into.
    assert!((0..3).any(|c| (laid.black[c] - film.black[c]).abs() > 0.05), "{by:?}");
}
