use super::*;
use oni_settings::frame::RollReference;
use oni_settings::id::Id;
use oni_settings::{ConversionMode, PipelineSettings};

fn at(rows: impl Fn(f64) -> f64) -> Scratch {
    Scratch::new((0..=20).map(|i| f64::from(i) / 20.0).map(|x| Point::new(x, rows(x))).collect(), [0.4; 3])
}

#[test]
fn a_scratch_found_again_is_the_one_repaired_and_one_beside_it_is_not() {
    let size = (4000.0, 3000.0);
    let one = at(|x| 0.2 + x * 0.01);
    // The same place read a row off, or kept the other way round.
    assert!(same(&at(|x| 0.2 + x * 0.01 + 1.0 / 3000.0), &one, size));
    assert!(same(&Scratch::new(one.path.iter().rev().copied().collect(), one.base), &one, size));
    // Twins: one 20 rows away, and one that only crosses it.
    assert!(!same(&at(|x| 0.2 + x * 0.01 + 20.0 / 3000.0), &one, size));
    assert!(!same(&at(|x| x), &one, size));
}

#[test]
fn the_lines_run_either_side_of_a_scratch_whichever_way_it_runs() {
    let f = (10.0, 20.0, 400.0, 200.0);
    assert_eq!(beside(&[(0.0, 0.5), (1.0, 0.5)], f, 5.0), "M 10.00 125.00 L 410.00 125.00 M 10.00 115.00 L 410.00 115.00");
    assert_eq!(beside(&[(0.5, 0.0), (0.5, 1.0)], f, 5.0), "M 205.00 20.00 L 205.00 220.00 M 215.00 20.00 L 215.00 220.00");
    // Twin: lines laid on the scratch itself would hide it.
    assert_ne!(beside(&[(0.0, 0.5), (1.0, 0.5)], f, 5.0), beside(&[(0.0, 0.5), (1.0, 0.5)], f, 0.0));
    assert_eq!(beside(&[(0.5, 0.5)], f, 5.0), "");
}

#[test]
fn a_photo_says_why_its_scratches_cannot_be_repaired() {
    let roll = |base| RollReference { id: Id::new(), stops: [0.0; 3], black: [0.2; 3], white: [0.6; 3], base, median: None, awaiting_base: false };
    let negative = PipelineSettings { roll_reference: Some(roll(Some([0.2; 3]))), ..PipelineSettings::rest(ConversionMode::Negative, true) };
    assert_eq!(refusal(&negative), None);
    let skipped = PipelineSettings { roll_reference: Some(roll(None)), ..negative.clone() };
    let slide = PipelineSettings::rest(ConversionMode::Positive, true);
    assert!(refusal(&skipped).is_some() && refusal(&slide).is_some());
    // Twin: the two refusals say different things to do.
    assert_ne!(refusal(&skipped), refusal(&slide));
}

#[test]
fn a_tool_started_again_never_takes_an_earlier_search_for_its_own() {
    let mut t = Scratching { ask: 3, said: Said::Reading, asked: Some(Point::new(0.5, 0.5)), followed: Some((at(|_| 0.5), 12.0)), sensitivity: 0.7, ..Default::default() };
    let under_way = t.ask;
    t.leave();
    assert!(t.asked.is_none() && t.followed.is_none() && t.said == Said::Click);
    assert_eq!(t.sensitivity, 0.7, "the slider stays where the hand left it");
    // The next click's own number is none a search under way holds.
    assert!(t.ask + 1 > under_way && t.ask != under_way);
    // Twin: a count begun again gives a later click the number of one under way.
    assert!((1..=under_way).contains(&(Scratching::default().ask + 1)));
}

#[test]
fn a_scratch_is_kept_on_the_base_as_it_stands_at_its_repair() {
    let roll = |base| RollReference { id: Id::new(), stops: [0.0; 3], black: [0.2; 3], white: [0.6; 3], base, median: None, awaiting_base: false };
    let on = |base| PipelineSettings { roll_reference: Some(roll(base)), ..PipelineSettings::rest(ConversionMode::Negative, true) };
    let light = |s: &PipelineSettings| scratch::base::light(s).expect("a base");
    let (before, now) = (on(Some([0.2; 3])), on(Some([0.3; 3])));
    let found = Scratch::new(at(|_| 0.5).path, light(&before));
    let kept = keeping(&now, found.clone()).expect("a base to measure against");
    assert_eq!((kept.scratches[0].base, &kept.scratches[0].path, kept.scratches[0].id), (light(&now), &found.path, found.id));
    // Twin: the two bases differ, so the one it was found on would show.
    assert_ne!(light(&before), light(&now));
    assert!(keeping(&on(None), found).is_none(), "no base, nothing kept");
}

#[test]
fn the_slider_shows_and_hides_the_line_followed_without_losing_it() {
    let light = (trace::asked(0.5) + trace::asked(0.8)) / 2.0;
    let mut t = Scratching { said: Said::Found, followed: Some((at(|_| 0.5), light)), sensitivity: 0.5, ..Default::default() };
    let hidden = t.words();
    assert!(t.found().is_none() && t.followed.is_some());
    t.sensitivity = 0.8;
    // Twin: the same line, asked for less light, is shown and says so.
    assert!(t.found().is_some() && t.words() != hidden);
    t.sensitivity = 0.5;
    assert!(t.found().is_none() && t.words() == hidden);
    // At full Sensitivity nothing is said of raising it.
    (t.followed, t.sensitivity) = (None, 1.0);
    assert_ne!(t.words(), hidden);
}

#[test]
fn a_scan_that_cannot_be_read_is_told_so_and_never_taken_for_film_without_a_scratch() {
    let lost = |_: [usize; 4]| -> Result<Vec<[f32; 4]>, String> { Err("the render engine failed earlier".into()) };
    assert!(sought((2400, 600), Point::new(0.5, 0.5), lost).is_err());
    // Twin: the same scan read, even film with no scratch on it, finds none.
    let even = |window: [usize; 4]| -> Result<Vec<[f32; 4]>, String> { Ok(vec![[0.2, 0.2, 0.2, 1.0]; window[2] * window[3]]) };
    assert!(matches!(sought((2400, 600), Point::new(0.5, 0.5), even), Ok(None)));
}
