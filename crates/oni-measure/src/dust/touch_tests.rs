use super::*;

/// A frame's light at density `ground`, its grain a small repeatable spread, and `drawn` laid over it.
fn frame(side: usize, ground: f32, drawn: impl Fn(usize, usize) -> Option<f32>) -> Vec<[f32; 4]> {
    (0..side * side)
        .map(|i| {
            let (x, y) = (i % side, i / side);
            let grain = ((x * 7919 + y * 104_729) % 17) as f32 / 17.0 * 0.02;
            let v = 10f32.powf(-(drawn(x, y).unwrap_or(ground) + grain));
            [v, v, v, 1.0]
        })
        .collect()
}

fn limits() -> Limits {
    Limits { densest: [1.0; 3], opaque_below: [0.1; 3], gain: [1.0; 3], pedestal: 0.0, guard: 1e-6 }
}

#[test]
fn a_tap_finds_the_speck_it_means_white_or_black() {
    let dot = |x: usize, y: usize, at: (usize, usize)| x.abs_diff(at.0).pow(2) + y.abs_diff(at.1).pow(2) <= 9;
    let scratch = |x: usize, y: usize| (100..200).contains(&y) && x.abs_diff(60) <= 1;
    let pixels = frame(260, 0.7, |x, y| if dot(x, y, (150, 60)) { Some(1.6) } else if scratch(x, y) { Some(0.3) } else { None });
    let at = |tap, reach| touched(&pixels, 260, &limits(), tap, reach).map(|s| s.bounds);
    let white = at((160.0, 70.0), 30.0).expect("the dust beside the finger");
    assert!(white[0].abs_diff(147) <= 1 && white[1].abs_diff(57) <= 1 && white[2].abs_diff(154) <= 1, "{white:?}");
    let black = at((70.0, 150.0), 30.0).expect("the scratch beside the finger");
    assert!(black[0].abs_diff(59) <= 1 && black[1].abs_diff(100) <= 1 && black[3].abs_diff(200) <= 1, "{black:?}");
    // Twin: far from both, nothing is found, and grain is no speck.
    assert_eq!(at((200.0, 200.0), 30.0), None);
}

#[test]
fn what_stands_among_edges_like_its_own_is_not_proposed() {
    let dot = |x: usize, y: usize| x.abs_diff(150).pow(2) + y.abs_diff(150).pow(2) <= 9;
    let one = frame(300, 0.5, |x, y| dot(x, y).then_some(1.6));
    assert_eq!(proposed(&one, 300, &limits()).len(), 1);
    // Twin: the same speck beside spokes as bright as it is.
    let spoke = |x: usize, y: usize| y.abs_diff(150) <= 60 && (x.abs_diff(150) == 24 || x.abs_diff(150) == 34);
    let many = frame(300, 0.5, |x, y| (dot(x, y) || spoke(x, y)).then_some(1.6));
    assert!(read(&many, 300, &limits(), 300).at(0.5).iter().any(|s| s.bounds[0] > 140 && s.bounds[2] < 160), "the reading finds it");
    assert!(proposed(&many, 300, &limits()).is_empty());
}

#[test]
fn a_speck_read_at_half_size_is_patched_as_wide_as_on_the_whole_frame() {
    let speck = |scale: u32| {
        let (from, to) = (100 * scale, 106 * scale);
        Speck { area: 36 * scale * scale, runs: (from..to).map(|row| Run { row, start: from, end: to }).collect(), bounds: [from, from, to, to] }
    };
    let placing = PipelineSettings::rest(oni_settings::ConversionMode::Negative, true).placing((800.0, 600.0));
    let whole = corrections(&[&speck(2)], 800, 600, &placing);
    let half = corrections_on(&[&speck(1)], 400, 300, 0.5, &placing);
    assert_eq!((whole.len(), half.len()), (1, 1));
    assert!((whole[0].radius - half[0].radius).abs() <= 1.5, "{} for {}", half[0].radius, whole[0].radius);
    // Twin: read as a whole frame's, the same speck is patched half as wide.
    let wrong = corrections(&[&speck(1)], 400, 300, &placing);
    assert!((whole[0].radius - wrong[0].radius).abs() > 1.5, "{}", wrong[0].radius);
}
