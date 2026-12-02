use super::*;

const WIDTH: usize = 2400;
const ROWS: usize = 181;

/// Grained film with slow tones, a straight edge of the picture, and lines of light at `rows`, each `bright` at its heart.
fn film(edge: bool, rows: &[(&dyn Fn(f64) -> f64, f64)]) -> Band {
    let mut state = 3u64;
    let mut draw = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as f64 / f64::from(1u32 << 31) - 0.5
    };
    let mut log = Vec::with_capacity(WIDTH * ROWS);
    for y in 0..ROWS {
        for x in 0..WIDTH {
            let (fx, fy) = (x as f64, y as f64);
            let side = if edge && fy > 120.0 { 0.8 } else { 0.0 };
            let light: f64 = rows.iter().map(|(row, bright)| bright * (-(fy - row(fx + 0.5)).powi(2) / 2.0).exp()).sum();
            log.push(9.0 + 0.2 * (fx / 300.0).sin() + side + light + 0.25 * (draw() + draw() + draw()));
        }
    }
    Band { width: WIDTH, log }
}

fn drifting(x: f64) -> f64 {
    84.0 + 9.0 * (x / 900.0).sin()
}

#[test]
fn a_click_on_a_scratch_follows_it_to_both_ends_and_one_on_clean_film_finds_none() {
    let hurt = film(true, &[(&drifting, 0.2)]);
    for (x, off) in [(50.0, 4.0), (900.0, -6.0), (1700.0, 0.0), (2390.0, 5.0)] {
        let path = traced(&hurt, x, drifting(x) + off, asked(0.5)).unwrap_or_else(|| panic!("{x}")).points;
        assert_eq!((path[0].0, path.last().unwrap().0), (0.0, WIDTH as f64));
        let miss: Vec<f64> = path.iter().map(|&(px, py)| (py - drifting(px)).abs()).collect();
        assert!(miss.iter().all(|m| *m < 1.5) && miss.iter().sum::<f64>() / (miss.len() as f64) < 0.5, "{x}: {miss:.2?}");
    }
    let clean = film(true, &[]);
    for x in [50.0, 900.0, 1700.0, 2390.0] {
        assert!(traced(&clean, x, drifting(x), asked(0.5)).is_none(), "{x}");
        // The picture's own straight edge lets light through on one side alone.
        assert!(traced(&clean, x, 121.0, asked(0.5)).is_none(), "{x}, on the edge");
    }
}

#[test]
fn a_click_beside_a_scratch_is_not_drawn_to_it_and_of_two_the_fainter_is_followed_when_clicked() {
    let hurt = film(false, &[(&drifting, 0.4)]);
    assert!(traced(&hurt, 1200.0, drifting(1200.0) - 32.0, asked(0.5)).is_none());
    // Twin: the strength alone takes that click for the scratch it was drawn to.
    let mut field = field(&hurt);
    field.iter_mut().flatten().for_each(|v| *v -= SHOWS);
    let cuts = field.len();
    let (left, right) = (ways(&field, 0..cuts, true), ways(&field, (0..cuts).rev(), true));
    let at = (drifting(1200.0) - 32.0).round() as usize - MARGIN;
    let row = (at - SNAP..=at + SNAP).max_by(|&i, &j| (left.sums[20][i] + right.sums[20][i] - field[20][i]).total_cmp(&(left.sums[20][j] + right.sums[20][j] - field[20][j]))).unwrap();
    assert!(left.sums[20][row] + right.sums[20][row] - field[20][row] > asked(0.5));

    let second = |x: f64| drifting(x) + 45.0;
    let both = film(false, &[(&drifting, 0.4), (&second, 0.2)]);
    let faint = traced(&both, 1200.0, second(1200.0), asked(0.5)).expect("the fainter of the two").points;
    assert!(faint.iter().all(|&(x, y)| (y - second(x)).abs() < 1.5), "{faint:.1?}");
}

#[test]
fn a_click_off_the_band_or_on_a_band_too_small_finds_none() {
    let hurt = film(false, &[(&drifting, 0.4)]);
    assert!(traced(&hurt, -1.0, 84.0, asked(1.0)).is_none() && traced(&hurt, 1200.0, ROWS as f64, asked(1.0)).is_none() && traced(&hurt, f64::NAN, 84.0, asked(1.0)).is_none());
    let short = Band { width: 2 * CUT, log: (0..ROWS).flat_map(|y| hurt.log[y * WIDTH..y * WIDTH + 2 * CUT].to_vec()).collect() };
    assert!(traced(&short, 60.0, 84.0, asked(1.0)).is_none());
    // Twin: the same click on the whole band finds it.
    assert!(traced(&hurt, 60.0, 84.0, asked(0.5)).is_some());
}

/// Where a line that shows over `columns` alone runs; off the band elsewhere.
fn over(columns: std::ops::Range<f64>) -> impl Fn(f64) -> f64 {
    move |x| if columns.contains(&x) { drifting(x) } else { -1000.0 }
}

#[test]
fn a_scratch_is_followed_as_far_as_it_shows_and_to_the_films_end_where_it_nears_it() {
    let (middle, start) = (over(900.0..1300.0), over(0.0..500.0));
    let hurt = film(false, &[(&middle, 0.3)]);
    for x in [930.0, 1100.0, 1270.0] {
        let path = traced(&hurt, x, drifting(x), asked(0.5)).unwrap_or_else(|| panic!("{x}")).points;
        let (first, last) = (path[0].0, path[path.len() - 1].0);
        assert!((600.0..=900.0).contains(&first) && (1300.0..=1620.0).contains(&last), "{x}: {first} to {last}");
        assert!(path.iter().filter(|p| (900.0..1300.0).contains(&p.0)).all(|&(px, py)| (py - drifting(px)).abs() < 1.5), "{path:.1?}");
        assert!(path.windows(2).all(|w| w[0].0 < w[1].0));
    }
    // Twins: where it shows no more a click finds none, and one that shows all along goes to both ends.
    assert!([200.0, 2200.0].iter().all(|&x| traced(&hurt, x, drifting(x), asked(0.5)).is_none()));
    let faded = |x: f64| if (1000.0..1300.0).contains(&x) { -1000.0 } else { drifting(x) };
    let across = traced(&film(false, &[(&faded, 0.3)]), 400.0, drifting(400.0), asked(0.5)).unwrap().points;
    assert_eq!((across[0].0, across[across.len() - 1].0), (0.0, WIDTH as f64), "through where it fades");
    let whole = traced(&film(false, &[(&drifting, 0.3)]), 1200.0, drifting(1200.0), asked(0.5)).unwrap().points;
    assert_eq!((whole[0].0, whole[whole.len() - 1].0), (0.0, WIDTH as f64));
    let path = traced(&film(false, &[(&start, 0.3)]), 300.0, drifting(300.0), asked(0.5)).unwrap().points;
    assert!(path[0].0 == 0.0 && (500.0..920.0).contains(&path[path.len() - 1].0), "{path:.1?}");
}

#[test]
fn a_higher_sensitivity_asks_less_and_follows_a_fainter_scratch_the_same_way() {
    assert!((asked(0.5) - 10.0).abs() < 1e-9 && asked(0.0) > asked(0.5) && asked(0.5) > asked(1.0));
    assert_eq!((asked(-1.0), asked(2.0)), (asked(0.0), asked(1.0)));
    let place = over(900.0..1500.0);
    let hurt = film(false, &[(&place, 0.3)]);
    let found = traced(&hurt, 1200.0, drifting(1200.0), asked(1.0)).unwrap();
    // What is asked decides whether it is told, never where it runs. Twin: asked more than it lets through, none is.
    assert_eq!(traced(&hurt, 1200.0, drifting(1200.0), found.strength), Some(found.clone()));
    assert!(traced(&hurt, 1200.0, drifting(1200.0), found.strength + 0.01).is_none());
}

#[test]
fn the_ends_of_a_stretch_drop_what_wanders_and_a_steady_drift_stays() {
    // Twelve cuts of a scratch, then twelve the grain leads aside by two rows at a time, each letting a little through.
    let rows: Vec<usize> = (0..24).map(|i| if i < 12 { 60 + i / 2 } else { 66 + 2 * (i % 2) }).collect();
    let mut field = vec![vec![-1.0; 157]; 24];
    rows.iter().enumerate().for_each(|(c, &y)| field[c][y] = if c < 12 { 2.0 } else { 0.4 });
    let l = || Line { first: 0, rows: rows.clone(), light: 28.8 };
    let kept = steady(&field, l(), 4).unwrap();
    assert_eq!((kept.first, kept.rows.len(), kept.light), (0, 12, 28.8));
    // A click just past its end is still its own, and one far along the grain is on no scratch. Twin: with nothing
    // asked of a move the whole path is kept, and that click would be told of the scratch it was led to.
    let gains: Vec<f64> = rows.iter().enumerate().map(|(c, &y)| field[c][y]).collect();
    assert_eq!(run(&gains, |_| 0.0).1, 0..24);
    assert!(steady(&field, l(), 11 + PAST).is_some_and(|l| l.rows.len() == 12));
    assert!(steady(&field, l(), 12 + PAST).is_none() && steady(&field, l(), 20).is_none());
}

#[test]
fn a_short_bright_run_is_not_taken_for_a_scratch_all_along_the_film() {
    let gains = |shown: usize| (0..72).map(|c| if c < shown { 3.0 } else { -0.5 }).collect::<Vec<f64>>();
    let long = |shown: usize| solid(&gains(shown)) as f64 >= LONG * 72.0;
    assert!(long(36) && !long(12));
    // Twin: counted with what its bright cuts lend around them, a shorter run would pass.
    assert!((14..36).any(|n| !long(n) && (solid(&gains(n)) + 2 * AROUND) as f64 >= LONG * 72.0));
}
