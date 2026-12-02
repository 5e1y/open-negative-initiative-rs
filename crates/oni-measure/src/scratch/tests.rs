use super::*;

const WIDTH: usize = 900;
const HEIGHT: usize = 64;
const BASE: f64 = 10.7;

/// The same grain at every call: sums of twelve draws, near enough normal.
fn grain(seed: u64) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        let mut draw = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (state >> 33) as f64 / f64::from(1u32 << 31)
        };
        (0..12).map(|_| draw()).sum::<f64>() - 6.0
    }
}

/// A slightly slanted path, and film over it: bare for `bare` columns, then 1.5 of silver with a slow tone, all grained.
fn film(bare: usize) -> (Band, Vec<f64>) {
    let mut noise = grain(7);
    let silver = |x: usize| if x < bare { 0.0 } else { 1.5 + 0.3 * (x as f64 / 140.0).sin() };
    let log = (0..HEIGHT).flat_map(|_| (0..WIDTH).map(|x| (x, noise())).collect::<Vec<_>>()).map(|(x, n)| BASE - silver(x) + n * if x < bare { 0.03 } else { 0.1 });
    let path = (0..WIDTH).map(|x| 30.3 + x as f64 * 0.004).collect();
    (Band { width: WIDTH, log: log.collect() }, path)
}

/// The scratch laid on `clean`: a share of its silver gone, varying along the path, off its path and wider than the fit's.
fn scratched(clean: &Band, path: &[f64]) -> Band {
    let mut log = clean.log.clone();
    for (i, v) in log.iter_mut().enumerate() {
        let (x, y) = (i % WIDTH, i / WIDTH);
        let d = y as f64 - path[x] - 0.2;
        let share = 0.2 + 0.06 * (x as f64 / 90.0).cos();
        *v += share * (-d * d / 2.0 / 1.21).exp() * (BASE - *v).max(0.0);
    }
    Band { width: WIDTH, log }
}

/// The root mean square of `a - b` over the path's three rows, averaged over 15 columns at a time: what shows as a line.
fn line(a: &[f64], b: &[f64], path: &[f64], columns: std::ops::Range<usize>) -> f64 {
    let off = |x: usize| (-1isize..=1).map(|o| ((path[x].round() as isize + o) as usize) * WIDTH + x).map(|i| a[i] - b[i]).sum::<f64>() / 3.0;
    let runs: Vec<f64> = columns.collect::<Vec<_>>().chunks_exact(15).map(|c| c.iter().map(|&x| off(x)).sum::<f64>() / 15.0).collect();
    (runs.iter().map(|r| r * r).sum::<f64>() / runs.len() as f64).sqrt()
}

#[test]
fn a_scratch_goes_from_end_to_end_and_the_films_own_grain_stays() {
    let (clean, path) = film(0);
    let hurt = scratched(&clean, &path);
    let out = repaired(&hurt, &path, BASE, [false; 2]).unwrap();
    for part in [0..60, 60..WIDTH - 60, WIDTH - 60..WIDTH] {
        let (before, after) = (line(&hurt.log, &clean.log, &path, part.clone()), line(&out, &clean.log, &path, part.clone()));
        // Twin: the same measure sees the scratch before its repair.
        assert!(before > 0.15, "{part:?}: {before}");
        assert!(after < before / 5.0, "{part:?}: {before} to {after}");
    }
    // The grain under the path is the film's own: a tone laid over it would tell nothing of the clean film's.
    let fine = |v: &[f64]| -> Vec<f64> { (1..WIDTH).map(|x| path[x].round() as usize * WIDTH + x).map(|i| v[i] - v[i - 1]).collect() };
    let same = |a: &[f64], b: &[f64]| {
        let dot = |p: &[f64], q: &[f64]| p.iter().zip(q).map(|(p, q)| p * q).sum::<f64>();
        dot(a, b) / (dot(a, a) * dot(b, b)).sqrt()
    };
    let (own, other) = (fine(&clean.log), fine(&film_of(11).log));
    assert!(same(&fine(&out), &own) > 0.97, "{}", same(&fine(&out), &own));
    // Twin: another film's grain, as a fill would bring, is told apart.
    assert!(same(&other, &own) < 0.2, "{}", same(&other, &own));
}

/// The same film under another grain.
fn film_of(seed: u64) -> Band {
    let mut noise = grain(seed);
    Band { width: WIDTH, log: (0..WIDTH * HEIGHT).map(|_| BASE - 1.5 + noise() * 0.1).collect() }
}

#[test]
fn nothing_moves_off_the_path_nor_on_bare_film() {
    let bare = 200;
    let (clean, path) = film(bare);
    let hurt = scratched(&clean, &path);
    let out = repaired(&hurt, &path, BASE, [false; 2]).unwrap();
    let mut moved = 0;
    for (i, (a, b)) in hurt.log.iter().zip(&out).enumerate() {
        let (x, y) = (i % WIDTH, i / WIDTH);
        if x < bare - 1 || (y as f64 - path[x]).abs() > REACH {
            assert_eq!(a, b, "column {x}, row {y}");
        } else {
            moved += usize::from(a != b);
        }
    }
    // Twin: the repair did reach the picture.
    assert!(moved > 3 * (WIDTH - bare), "{moved}");
}

#[test]
fn bare_film_beside_the_picture_never_bends_its_edge() {
    // Bare film a hair under its base, as a scan's is, ending inside a piece.
    let bare = 203;
    let (mut clean, path) = film(bare);
    for (i, v) in clean.log.iter_mut().enumerate() {
        let (x, y) = (i % WIDTH, i / WIDTH);
        if x < bare {
            *v -= if (y as f64 - path[x]).abs() < 2.0 { 0.16 } else { 0.0 };
        }
    }
    let hurt = scratched(&clean, &path);
    let edge = bare + 2..bare + 62;
    let error = |limit: f64| line(&repaired_above(&hurt, &path, BASE, [false; 2], limit).unwrap(), &clean.log, &path, edge.clone());
    let (ours, unguarded) = (error(SILVER), error(-1.0));
    assert!(ours < 0.06, "{ours}");
    // Twin: fitted on the bare film too, the edge of the picture is bent.
    assert!(unguarded > 2.0 * ours, "{unguarded} against {ours}");
}

#[test]
fn film_with_no_scratch_is_hardly_touched() {
    let (clean, path) = film(0);
    let moved = line(&repaired(&clean, &path, BASE, [false; 2]).unwrap(), &clean.log, &path, 0..WIDTH);
    assert!(moved < 0.02, "{moved}");
    // Twin: the same repair on a scratch moves far more.
    let hurt = scratched(&clean, &path);
    assert!(line(&repaired(&hurt, &path, BASE, [false; 2]).unwrap(), &hurt.log, &path, 0..WIDTH) > 0.15);
}

#[test]
fn a_path_it_cannot_measure_is_refused() {
    let (clean, path) = film(0);
    let off = |by: f64| path.iter().map(|y| y + by).collect::<Vec<_>>();
    assert!(repaired(&clean, &off(40.0), BASE, [false; 2]).is_none(), "past the band");
    assert!(repaired(&clean, &off(f64::NAN), BASE, [false; 2]).is_none(), "nowhere");
    assert!(repaired(&clean, &path[1..], BASE, [false; 2]).is_none(), "another width");
    assert!(repaired(&film(WIDTH).0, &path, BASE, [false; 2]).is_none(), "bare film alone");
    let short = Band { width: 2 * PIECE, log: (0..HEIGHT).flat_map(|y| clean.log[y * WIDTH..y * WIDTH + 2 * PIECE].to_vec()).collect() };
    assert!(repaired(&short, &path[..2 * PIECE], BASE, [false; 2]).is_none(), "two pieces, whose noise nothing tells");
    // Twin: the path itself is measured.
    assert!(repaired(&clean, &path, BASE, [false; 2]).is_some());
}

#[test]
fn a_repair_fades_out_at_an_end_within_the_film_and_goes_to_the_films_own() {
    let (clean, path) = film(0);
    let hurt = scratched(&clean, &path);
    let taken = |open: [bool; 2]| {
        let out = repaired(&hurt, &path, BASE, open).unwrap();
        let by: Vec<f64> = (0..WIDTH).map(|x| path[x].round() as usize * WIDTH + x).map(|at| hurt.log[at] - out[at]).collect();
        move |columns: std::ops::Range<usize>| by[columns].iter().sum::<f64>()
    };
    let (whole, first, last) = (taken([false; 2]), taken([true, false]), taken([false, true]));
    assert!(first(0..6).abs() < 0.2 * whole(0..6).abs() && last(WIDTH - 6..WIDTH).abs() < 0.2 * whole(WIDTH - 6..WIDTH).abs());
    // Past the fade each is the whole repair, and so is the other end. Twin: the first end, whole, takes the scratch away.
    assert_eq!((first(60..WIDTH), last(0..WIDTH - 60)), (whole(60..WIDTH), whole(0..WIDTH - 60)));
    assert!(whole(0..6) > 0.1, "{}", whole(0..6));
}
