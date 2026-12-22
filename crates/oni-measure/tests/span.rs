//! A reference's whites, placed from its black, its film and the lights read for it alone, each with its twin.

use oni_measure::span::{placed, placed_on, roll_reach};
use oni_settings::frame::{Lights, RollReference, Whites};

const BLACK: [f32; 3] = [0.02, 0.05, 0.12];
const FILM: [f32; 3] = [0.345, 0.364, 0.398];

fn on_film(lights: [f32; 3]) -> [f32; 3] {
    placed_on(Whites::Film, BLACK, FILM, lights)
}

fn extremes(lights: [f32; 3]) -> [f32; 3] {
    placed_on(Whites::Extremes, BLACK, FILM, lights)
}

#[test]
fn extremes_place_each_white_on_its_own_light() {
    let lights = [0.40, 0.31, 0.50];
    assert_eq!(extremes(lights), lights);
    // Twin: the film's way moves the middle channel off its own light.
    assert_ne!(on_film(lights)[1], lights[1]);
}

#[test]
fn the_film_keeps_its_proportions_and_fits_the_longest_channel() {
    let lights = [0.20, 0.30, 0.45];
    let w = on_film(lights);
    let spans = [0, 1, 2].map(|c| w[c] - BLACK[c]);
    for c in 0..3 {
        assert!((spans[c] / spans[1] - FILM[c] / FILM[1]).abs() < 1e-5, "the proportions are the film's");
        assert!(w[c] >= lights[c] - 1e-6, "no light stands past its white");
    }
    let reach = |c: usize| (lights[c] - BLACK[c]) / FILM[c];
    let longest = (0..3).max_by(|&a, &b| reach(a).total_cmp(&reach(b))).unwrap();
    assert!((w[longest] - lights[longest]).abs() < 1e-6, "the longest channel's white is its light");
    // Twin: scaled onto the shortest channel, a light ends up past its white.
    let k = (0..3).map(reach).fold(f32::MAX, f32::min);
    assert!((0..3).any(|c| BLACK[c] + FILM[c] * k < lights[c] - 1e-6));
}

#[test]
fn a_channel_that_falls_short_keeps_the_films_place_not_its_own_light() {
    // A dark night frame: green's light stands at 40 % of its film while red's and blue's stand higher.
    let lights = [0.20, 0.14, 0.25];
    assert!(on_film(lights)[1] > lights[1] + 0.05, "green is not stretched onto its short light");
    // Twin: the extremes do stretch it there.
    assert_eq!(extremes(lights)[1], lights[1]);
}

#[test]
fn a_light_under_its_black_leaves_the_narrowest_window_and_none_passes_the_axis() {
    let flat = extremes([0.0; 3]);
    for c in 0..3 {
        assert!((flat[c] - BLACK[c] - 0.02).abs() < 1e-6);
    }
    assert!(on_film([2.0; 3]).iter().all(|w| *w <= 1.0));
    // Twin: a light well over its black is no narrowest window.
    assert!(extremes([0.5; 3])[0] - BLACK[0] > 0.3);
}

/// Every pick, choice and light laid in between leaves no trace: the same black, choice and lights place the same whites,
/// a black so dense the axis stopped its white included.
#[test]
fn whites_placed_again_never_read_the_ones_they_replace() {
    let at = |black: [f32; 3], whites: Whites, of: RollReference| placed(RollReference { black, whites, ..of });
    for lights in [None, Some(Lights::At([0.4, 0.45, 0.6])), Some(Lights::Over([0.3, 0.33, 0.4]))] {
        let first = placed(RollReference { black: BLACK, film: Some(FILM), lights, ..Default::default() });
        let mut turned = first.clone();
        for (black, whites) in [([0.9, 0.92, 0.95], Whites::Film), ([0.3; 3], Whites::Extremes), ([0.97; 3], Whites::Extremes), ([0.0; 3], Whites::Film)] {
            turned = at(black, whites, turned);
            assert!(turned.white.iter().all(|w| *w <= 1.0));
        }
        assert_eq!(at(BLACK, Whites::Film, turned.clone()), first, "{lights:?}");
        // Twin: a span carried from the whites last laid keeps what the axis cut from them.
        let dense = at([0.9, 0.92, 0.95], Whites::Film, first.clone());
        assert!((0..3).any(|c| (BLACK[c] + dense.white[c] - dense.black[c] - first.white[c]).abs() > 0.1));
    }
}

#[test]
fn lights_read_on_other_photos_follow_the_black_and_a_photos_own_stay() {
    let laid = |lights: Lights, black: [f32; 3]| {
        placed(RollReference { black, whites: Whites::Extremes, film: Some(FILM), lights: Some(lights), ..Default::default() }).white
    };
    let higher = BLACK.map(|b| b + 0.1);
    let over = [0.3, 0.33, 0.4];
    let moved = [0, 1, 2].map(|c| laid(Lights::Over(over), higher)[c] - laid(Lights::Over(over), BLACK)[c]);
    assert!(moved.iter().all(|m| (m - 0.1).abs() < 1e-6), "{moved:?}");
    // Twin: the photo's own lights are where its film was exposed, whatever black is picked.
    assert_eq!(laid(Lights::At([0.5; 3]), higher), laid(Lights::At([0.5; 3]), BLACK));
}

#[test]
fn a_film_with_no_light_read_stands_on_its_spans_as_they_are_whichever_is_chosen() {
    let laid = |whites: Whites| placed(RollReference { black: BLACK, whites, film: Some(FILM), ..Default::default() }).white;
    let want = [0, 1, 2].map(|c| BLACK[c] + FILM[c]);
    assert_eq!((laid(Whites::Film), laid(Whites::Extremes)), (want, want));
    // Twin: once a light is read the two part.
    assert_ne!(on_film([0.40, 0.31, 0.50]), extremes([0.40, 0.31, 0.50]));
}

#[test]
fn a_rolls_lights_stand_where_most_of_its_photos_end_not_on_a_dark_one() {
    let blacks = [BLACK; 5];
    let lights = [[0.15, 0.12, 0.18], [0.35, 0.40, 0.42], [0.38, 0.41, 0.45], [0.36, 0.39, 0.44], [0.37, 0.42, 0.46]];
    let reach = roll_reach(&blacks, &lights).unwrap();
    // The roll ends with its lights: the dark first photo leaves it unmoved, as the lights of the others stand.
    for c in 0..3 {
        assert!(reach[c] > lights[1][c] - BLACK[c] - 0.03, "channel {c}: {}", reach[c]);
    }
    // Twin: the darkest photo alone would give a far narrower roll.
    assert!(roll_reach(&blacks[..1], &lights[..1]).unwrap()[1] < reach[1] - 0.15);
    assert_eq!(roll_reach(&[], &[]), None);
}
