use super::*;
use oni_settings::Id;

fn reference() -> RollReference {
    RollReference { id: Id::new(), stops: [0.2, 0.0, -0.3], black: [0.1, 0.12, 0.15], white: [0.8, 0.82, 0.9], ..Default::default() }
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

/// A generic roll of an older format is read through the camera's matrix and a measured one on the RAW's channels; a frame
/// carried from one to the other keeps the hand's gains as moves off its roll's.
#[test]
fn a_generic_roll_left_on_the_matrix_and_a_frame_carried_keeps_the_hand_s_gains() {
    let mut raw = PipelineSettings::rest(ConversionMode::Negative, true);
    assert!(raw.camera_channels);
    let generic = RollReference { generic: true, stops: [0.0, 0.0, 0.1], ..reference() };
    assert!(!written(&generic, &raw).camera_channels);
    // Twin: a measured roll keeps the RAW's channels.
    assert!(written(&reference(), &raw).camera_channels);
    raw = written(&reference(), &raw);
    raw.gains.stops[0] += 0.25;
    let switched = carried(&generic, &raw);
    assert!(!switched.camera_channels && switched.roll_reference.as_ref() == Some(&generic));
    assert!((switched.gains.stops[0] - 0.25).abs() < 1e-6 && (switched.gains.stops[2] - 0.1).abs() < 1e-6, "{:?}", switched.gains.stops);
    let home = carried(&reference(), &switched);
    assert!(home.camera_channels && home.gains.stops == raw.gains.stops);
}

/// A generic roll laid on the camera's own channels reads every frame of it there, whichever step lays it, but a scan no
/// mosaic decodes, which has none; one an older format left on the matrix reads through it.
#[test]
fn a_generic_roll_reads_the_decode_its_reference_names() {
    let raw = PipelineSettings::rest(ConversionMode::Negative, true);
    let on_matrix = RollReference { generic: true, ..reference() };
    let in_channels = RollReference { camera_channels: true, ..on_matrix.clone() };
    for lay in [written, carried] {
        assert!(lay(&in_channels, &raw).camera_channels);
        assert!(!lay(&in_channels, &PipelineSettings::rest(ConversionMode::Negative, false)).camera_channels);
        assert!(!lay(&on_matrix, &raw).camera_channels, "twin: the matrix's");
    }
}

/// The hand's black, stretch and gain on a frame are moves off its roll: carried onto another reference and back they are
/// where the hand left them, however many times.
#[test]
fn a_frame_carried_and_back_stands_where_the_hand_left_it() {
    let (one, other) = (reference(), RollReference { black: [0.3, 0.2, 0.25], white: [0.55, 0.6, 0.5], ..reference() });
    let mut hand = written(&one, &PipelineSettings::rest(ConversionMode::Negative, true));
    hand.levels.green.black += 0.07;
    hand.levels.red.set_white(hand.levels.red.black + 0.6 * (hand.levels.red.white - hand.levels.red.black));
    hand.gains.stops[2] += 0.4;
    let mut turned = hand.clone();
    for _ in 0..40 {
        turned = carried(&one, &carried(&other, &turned));
    }
    for (a, b) in turned.levels.windows().iter().zip(hand.levels.windows()) {
        assert!((a.black - b.black).abs() < 1e-3 && (a.white - b.white).abs() < 1e-3, "{a:?} for {b:?}");
    }
    let there = carried(&other, &hand).levels;
    let share = |w: &oni_settings::levels::Levels, c: usize, r: &RollReference| (w.white - w.black) / ((r.white[c] - r.black[c]) * graduation::span());
    assert!((share(&there.red, 0, &other) - 0.6).abs() < 1e-4, "red's stretch is a share of its new span");
    // Twin: a frame laid anew takes the roll's windows, the hand's gone.
    assert!((share(&written(&other, &hand).levels.red, 0, &other) - 1.0).abs() < 1e-4);
}

/// A base picked on a frame lays its black at the gains the hand holds there; the same pick carried to another frame of the
/// roll moves its black as the roll's moved, by no gain of the first.
#[test]
fn a_pick_reads_the_gains_of_the_frame_it_was_made_on_alone() {
    let mode = ConversionMode::Negative;
    let rest = written(&reference(), &PipelineSettings::rest(mode, true));
    let mut gained = rest.clone();
    gained.gains.stops[0] += 0.5;
    let picked = RollReference { base: Some([0.2, 0.25, 0.3]), black: [0.2, 0.25, 0.3], ..reference() };
    let black = |s: &PipelineSettings| s.levels.red.black;
    let on = rebased(&picked, &gained);
    let want = graduation::value(0.2 + graduation::shift(0.5, mode), mode);
    assert!((black(&on) - want).abs() < 1e-5 && on.gains.stops == gained.gains.stops, "{} for {want}", black(&on));
    assert_eq!(black(&carried(&picked, &rest)), graduation::value(0.2, mode), "the roll's other frame, at rest");
    // Twin: the first frame's gain laid on the other would move its black off the film.
    assert!((want - graduation::value(0.2, mode)).abs() > 0.05);
}
