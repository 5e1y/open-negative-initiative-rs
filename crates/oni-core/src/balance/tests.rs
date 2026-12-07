use super::*;
use oni_settings::Id;

fn reference() -> RollReference {
    RollReference { id: Id::new(), stops: [0.2, 0.0, -0.3], black: [0.1, 0.12, 0.15], white: [0.8, 0.82, 0.9], base: None, median: None, awaiting_base: false, camera_channels: false }
}

#[test]
fn a_kept_outcome_reads_back_whole_for_its_fingerprint_alone() {
    let outcome = Outcome { reference: Some(RollReference { median: Some([0.4, 0.5, 0.6]), ..reference() }), filters: [0.31, 0.06, -0.37] };
    let kept = Kept::new("a1".into(), &outcome);
    let back = Kept::of(&kept.stored());
    assert_eq!(back.outcome_for("a1"), Some(outcome));
    // Twin: kept for another fingerprint, it is never served.
    assert_eq!(back.outcome_for("a2"), None);
}

#[test]
fn a_frame_written_onto_its_roll_takes_the_rolls_gains_and_windows() {
    let r = reference();
    let rest = PipelineSettings::rest(ConversionMode::Negative, true);
    let on = written(&r, &rest);
    assert_eq!(on.gains.stops, r.stops);
    assert_eq!(on.levels.blue.black, graduation::value(0.15, ConversionMode::Negative));
    assert_eq!(on.roll_reference.as_ref(), Some(&r));
    // Twin: the same fraction placed in positive mode lands elsewhere on the axis.
    assert_ne!(on.levels.blue.black, graduation::value(0.15, ConversionMode::Positive));
}

#[test]
fn soft_lays_half_of_neutral_and_warm_and_cold_move_its_temperature() {
    let outcome = Outcome { reference: Some(reference()), filters: [0.37, -0.11, -0.26] };
    let s = PipelineSettings::rest(ConversionMode::Negative, true);
    let [_, neutral, soft, warm, cold] = Auto::ALL.map(|a| pressed(&outcome, &s, a));
    assert_eq!(neutral.print.filters(), outcome.filters);
    assert_eq!(soft.print.filters(), neutral.print.filters().map(|f| f * 0.5), "Soft is exactly half of Neutral");
    let temperature = |p: &PipelineSettings| p.print.filters()[0] - p.print.filters()[2];
    let tint = |p: &PipelineSettings| (p.print.filters()[0] + p.print.filters()[2]) / 2.0 - p.print.filters()[1];
    assert!((temperature(&warm) - temperature(&neutral) - WARMTH).abs() < 1e-6 && (tint(&warm) - tint(&neutral)).abs() < 1e-6);
    assert!((temperature(&cold) - temperature(&neutral) + WARMTH).abs() < 1e-6 && (tint(&cold) - tint(&neutral)).abs() < 1e-6);
    for (p, a) in [(&neutral, Auto::Neutral), (&soft, Auto::Soft), (&warm, Auto::Warm), (&cold, Auto::Cold)] {
        assert_eq!((p.balance_filters, p.auto_balance_mode()), (Some(outcome.filters), Some(a)), "{a:?} keeps the bare correction and shows itself");
    }
    // Twins: Warm is not Neutral, and a filter the hand moves shows no choice.
    assert_ne!(warm.print.filters(), neutral.print.filters());
    let moved = crate::knob::Knob::Temperature.set(&warm, 0.1);
    assert_eq!(moved.auto_balance_mode(), None);
}

#[test]
fn average_gives_every_frame_the_mean_and_an_unreadable_frame_stops_the_run() {
    let r = reference();
    let frames: Vec<(String, PipelineSettings)> =
        ["a", "b"].iter().map(|p| (p.to_string(), PipelineSettings::default())).collect();
    let measure = |path: &str, _: &PipelineSettings| {
        Some(Outcome { reference: Some(r.clone()), filters: if path == "a" { [0.2, 0.0, 0.0] } else { [0.4, 0.0, 0.0] } })
    };
    let each = run(&frames, Strategy::Each, &measure).0;
    let mean = run(&frames, Strategy::Average, &measure).0;
    assert_eq!((each[0].1.filters[0], each[1].1.filters[0]), (0.2, 0.4));
    assert!((mean[0].1.filters[0] - 0.3).abs() < 1e-6 && mean[0].1.filters == mean[1].1.filters);
    // Twin: an unreadable frame stops Each after the frames before it, and Average before any.
    let blind = |path: &str, s: &PipelineSettings| if path == "b" { None } else { measure(path, s) };
    let (landed, failure) = run(&frames, Strategy::Each, &blind);
    assert_eq!((landed.len(), failure), (1, Some(Unmeasurable("b".into()))));
    assert!(run(&frames, Strategy::Average, &blind).0.is_empty());
}

#[test]
fn a_frame_never_balanced_opens_with_its_window_proposed_and_armed() {
    let mut fresh = PipelineSettings::rest(ConversionMode::Negative, true);
    assert!(opening_window(&mut fresh));
    assert_eq!(fresh.geometry.measure_window, Some(proposal(fresh.geometry.crop, false)));
    // A slide, never measured, opens as it stands: no window proposed, none armed.
    let mut slide = PipelineSettings::rest(ConversionMode::Positive, true);
    assert!(unbalanced(&slide) && !opening_window(&mut slide) && slide.geometry.measure_window.is_none());
    let mut balanced = written(&reference(), &PipelineSettings::rest(ConversionMode::Negative, true));
    assert!(!unbalanced(&balanced));
    assert!(!opening_window(&mut balanced) && balanced.geometry.measure_window.is_none(), "a balanced frame opens as it was");
    let mut named = PipelineSettings::rest(ConversionMode::Negative, true);
    named.balance_method = Some("balance".into());
    assert!(!unbalanced(&named), "a key named is a balance");
    // A sheet reads its grid: the margin an earlier opening proposed is dropped, never proposed again.
    let mut sheet = PipelineSettings::rest(ConversionMode::Negative, true);
    sheet.sheet = Some(oni_settings::frame::ContactSheetGrid { columns: 2, rows: 1, frames: 2, tile: oni_settings::cg::Size { width: 1.0, height: 1.0 }, margin: 0.0, windows: None });
    sheet.geometry.measure_window = Some(proposal(sheet.geometry.crop, false));
    assert!(!opening_window(&mut sheet));
    assert_eq!(sheet.geometry.measure_window, None);
    // Twin: a window the hand drew on the sheet stays.
    let drawn = oni_settings::cg::Rect { x: 0.2, y: 0.2, width: 0.3, height: 0.3 };
    sheet.geometry.measure_window = Some(drawn);
    opening_window(&mut sheet);
    assert_eq!(sheet.geometry.measure_window, Some(drawn));
}

#[test]
fn a_photo_opens_on_its_own_choice_or_the_default_and_the_hand_s_balance_stays() {
    let (read, again) = (Outcome { reference: None, filters: [0.3, -0.1, -0.2] }, Outcome { reference: None, filters: [-0.2, 0.0, 0.2] });
    let on_roll = PipelineSettings { roll_reference: Some(reference()), ..PipelineSettings::rest(ConversionMode::Negative, true) };
    let opened_warm = opened(&on_roll, Some(&read), Some(Auto::Warm)).expect("a photo never balanced takes the default");
    assert_eq!(opened_warm, pressed(&read, &on_roll, Auto::Warm));
    let cold = pressed(&read, &on_roll, Auto::Cold);
    assert_eq!(opened(&cold, Some(&again), Some(Auto::Warm)), Some(pressed(&again, &cold, Auto::Cold)), "a choice follows its reading");
    assert_eq!(opened(&cold, Some(&read), Some(Auto::Warm)), None, "the same reading lays nothing");
    // Twins: no default, the hand's filters, a slide, a monochrome photo, a roll waiting on its base or a frame on none.
    assert_eq!(opened(&on_roll, Some(&read), None), None);
    assert_eq!(opened(&crate::knob::Knob::Temperature.set(&cold, 0.1), Some(&again), Some(Auto::Warm)), None);
    let awaiting = RollReference { awaiting_base: true, ..reference() };
    for s in [
        PipelineSettings { mode: ConversionMode::Positive, ..on_roll.clone() },
        PipelineSettings { mode: ConversionMode::Monochrome, ..on_roll.clone() },
        PipelineSettings { roll_reference: Some(awaiting), ..on_roll.clone() },
        PipelineSettings::rest(ConversionMode::Negative, true),
    ] {
        assert_eq!(opened(&s, Some(&Outcome { reference: Some(reference()), ..read.clone() }), Some(Auto::Warm)), None, "{:?}", s.mode);
    }
}

/// Original lays the filters at rest to the bit, reads nothing, writes no roll and shows itself; a photo on it opens on it
/// again, and Settings' Original lays with no reading. Twins: Warm moves the filters, and waits on a reading.
#[test]
fn original_lays_the_filters_at_rest_to_the_bit_and_a_photo_on_it_opens_on_it() {
    let outcome = Outcome { reference: Some(reference()), filters: [0.37, -0.11, -0.26] };
    let rest = PipelineSettings::rest(ConversionMode::Negative, true);
    let on_roll = PipelineSettings { roll_reference: Some(reference()), ..rest.clone() };
    let bits = |p: &PipelineSettings| p.print.filters().map(f32::to_bits);
    let warm = pressed(&outcome, &on_roll, Auto::Warm);
    let back = pressed(&outcome, &warm, Auto::Original);
    assert_eq!(bits(&back), bits(&rest), "the filters at rest, to the bit");
    assert_eq!((back.auto_balance_mode(), back.balance_filters), (Some(Auto::Original), warm.balance_filters), "shown, the correction kept");
    assert_eq!(pressed(&outcome, &rest, Auto::Original).roll_reference, None, "no roll written");
    assert_ne!(bits(&warm), bits(&back), "twin: Warm moves them");
    for read in [Some(&outcome), None] {
        assert_eq!(opened(&back, read, Some(Auto::Warm)), None, "a photo on Original opens on it");
    }
    let laid = opened(&on_roll, None, Some(Auto::Original)).expect("Settings' Original lays with no reading");
    assert_eq!((laid.auto_balance_mode(), bits(&laid)), (Some(Auto::Original), bits(&rest)));
    assert_eq!(opened(&on_roll, None, Some(Auto::Warm)), None, "twin: Warm waits on a reading");
}

/// A Reset lays the choice on the reading kept for the photo as it rests, as a press does, to the bit, on a roll or on
/// none, where a press writes the roll its reading measured. Twin: laid on the correction the photo kept, it differs.
#[test]
fn a_reset_lays_its_choice_on_the_reading_as_a_press_does() {
    let bits = |p: &PipelineSettings| p.print.filters().map(f32::to_bits);
    let stale = Outcome { reference: None, filters: [0.1, 0.0, -0.1] };
    for (rest, read) in [
        (PipelineSettings { roll_reference: Some(reference()), ..PipelineSettings::rest(ConversionMode::Negative, true) }, Outcome { reference: None, filters: [0.3, -0.1, -0.2] }),
        (PipelineSettings::rest(ConversionMode::Negative, true), Outcome { reference: Some(reference()), filters: [0.3, -0.1, -0.2] }),
    ] {
        let kept_rest = pressed(&stale, &rest, Auto::Warm);
        let click = pressed(&read, &rest, Auto::Warm);
        let reset = rest_read(kept_rest.clone(), Some(&read));
        assert_eq!((bits(&reset), &reset), (bits(&click), &click), "a Reset and a press on Warm, one picture");
        assert_ne!(bits(&rest_read(kept_rest, None)), bits(&click), "twin: the kept correction is another picture");
    }
}

#[test]
fn a_roll_measured_again_moves_each_frame_by_what_the_roll_moved_and_keeps_the_hands_moves() {
    let old = reference();
    let new = RollReference { stops: [0.5, 0.0, 0.4], black: [0.12, 0.13, 0.11], white: [0.81, 0.84, 0.86], camera_channels: true, ..old.clone() };
    let mode = ConversionMode::Negative;
    let mut hand = written(&old, &PipelineSettings::rest(mode, true));
    hand.gains.stops[2] += 0.25;
    hand.levels.blue.black = graduation::value(0.15 - 0.03, mode);
    hand.levels.blue.mid = 0.62;
    hand.print.exposure = 0.4;
    let moved = remeasured(&old, &new, &hand);
    assert!((moved.gains.stops[2] - (0.4 + 0.25)).abs() < 1e-6, "{:?}", moved.gains.stops);
    assert!((graduation::fraction(moved.levels.blue.black, mode) - (0.11 - 0.03)).abs() < 1e-5);
    assert!((graduation::fraction(moved.levels.green.white, mode) - 0.84).abs() < 1e-5);
    assert_eq!((moved.levels.blue.mid, moved.print.exposure), (0.62, 0.4));
    assert!(moved.camera_channels && moved.roll_reference.as_ref() == Some(&new));
    // Twin: laid as a base pick lays a reference, the hand's blue black and gains would be lost.
    let based = rebased(&new, &hand);
    assert!((graduation::fraction(based.levels.blue.black, mode) - 0.11).abs() < 1e-5);
    assert_ne!(based.gains.stops, moved.gains.stops);
}
