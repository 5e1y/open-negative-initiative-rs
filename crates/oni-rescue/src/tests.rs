use super::*;
use tones::lightness;

const W: usize = 240;
const H: usize = 160;

/// A picture's densities: a few objects of three colours under a slow light, `grain` on each layer, inside a holder's dense
/// edge; `film` lays its defect.
fn scan(grain: f32, film: impl Fn([f32; 3], f32, f32) -> [f32; 3]) -> Densities {
    let mut state = 7u32;
    let mut noise = move || {
        // The sum of uniform draws, near enough a normal law.
        (0..4).map(|_| { state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223); (state >> 8) as f32 / (1 << 24) as f32 - 0.5 }).sum::<f32>() * 1.7
    };
    let v = (0..W * H).map(|i| {
        let (x, y) = ((i % W) as f32 / W as f32, (i / W) as f32 / H as f32);
        let object = ((x * 6.0) as usize + 2 * (y * 4.0) as usize) % 5;
        let tone = [0.15, 0.75, 0.35, 0.95, 0.55][object] * (0.8 + 0.2 * x);
        let hue = [[1.0, 0.9, 0.8], [0.9, 1.0, 1.0], [1.0, 1.0, 0.7], [1.0, 1.0, 1.0], [0.8, 1.0, 1.0]][object];
        let d = film(hue.map(|c| c * tone), x, y);
        if x < 0.05 || y < 0.05 { [3.0; 3] } else { d.map(|v| v + grain * noise()) }
    });
    Densities { w: W, h: H, seen: [24, 20, W, H], v: v.collect() }
}

/// The lightness's range over the picture, between its hundredths.
fn reach(u: &Plane<[f32; 3]>) -> f32 {
    let r = math::ranked(lightness(u).sampled(1).collect(), &[0.01, 0.99]);
    r[1] - r[0]
}

/// How far the layers' medians stand from one another.
fn cast(u: &Plane<[f32; 3]>) -> f32 {
    let m: [f32; 3] = std::array::from_fn(|c| math::median(u.sampled(1).map(|v| v[c])));
    m.iter().copied().fold(f32::MIN, f32::max) - m.iter().copied().fold(f32::MAX, f32::min)
}

/// `d` between the ends of a sound film, no recipe.
fn plain(d: &Densities) -> Plane<[f32; 3]> {
    d.map(|v| v)
}

#[test]
fn each_recipe_fills_its_shares_whatever_is_left_of_the_film() {
    for (left, veil) in [(0.12, 0.0), (0.4, 0.5), (1.5, 0.3)] {
        let d = scan(0.004, |v, _, _| v.map(|v| veil + left * v));
        for r in Recipe::ALL {
            let u = shares(r, &d);
            assert!(u.v.iter().flatten().all(|v| v.is_finite()), "{r:?}");
            assert!((0.5..1.6).contains(&reach(&u)), "{r:?} reaches {} of {left}", reach(&u));
            let middle = math::median(lightness(&u).sampled(1));
            assert!((0.15..0.6).contains(&middle), "{r:?} lays the middle on {middle}");
        }
    }
    // Twin: the film as it is holds a tenth of it.
    assert!(reach(&plain(&scan(0.004, |v, _, _| v.map(|v| 0.12 * v)))) < 0.15);
}

#[test]
fn grain_is_calmed_where_it_shows_and_edges_kept() {
    let d = scan(0.02, |v, _, _| v.map(|v| 0.3 * v));
    // The same stretch with its grain left.
    let raw = recipes::extremes(&d);
    let u = recipes::finished(&raw);
    let share = |u: &Plane<[f32; 3]>| tones::grain(&lightness(u)) / reach(u);
    assert!(share(&u) < 0.6 * share(&raw), "{} of {}", share(&u), share(&raw));
    assert!(reach(&u) > 0.6);
}

#[test]
fn what_drifts_across_the_picture_is_taken_off() {
    let leak = |x: f32| 0.6 * (-(x - 0.95).powi(2) / 0.02).exp();
    let struck = scan(0.004, |v, x, _| {
        let v = v.map(|v| 0.1 + 0.8 * v);
        [v[0] + leak(x), v[1] + 0.6 * leak(x), v[2] + 0.2 * leak(x)]
    });
    // Red over blue on the struck side, against the other one.
    let tint = |u: &Plane<[f32; 3]>| {
        let side = |from: usize, to: usize| math::median((0..H).flat_map(|y| (from..to).map(move |x| (x, y))).map(|(x, y)| u.v[y * W + x]).map(|v| v[0] - v[2]));
        side(W * 9 / 10, W) - side(W / 5, W / 2)
    };
    let (cleared, left) = (tint(&shares(Recipe::Places, &struck)), tint(&shares(Recipe::Middles, &struck)));
    assert!(cleared.abs() < 0.6 * left.abs(), "{cleared} from {left}");
}

#[test]
fn crossed_layers_come_back_together_tone_by_tone() {
    let d = scan(0.004, |v, _, _| [0.2 + 0.4 * v[0], 0.3 + 0.9 * v[1].powf(1.5), 0.6 + 0.7 * v[2].powf(0.6)]);
    let of = |r| cast(&shares(r, &d));
    let ends = of(Recipe::Ends);
    for r in [Recipe::Ranks, Recipe::Middles, Recipe::Greys] {
        assert!(of(r) < 0.6 * ends, "{r:?}: {} from {ends}", of(r));
    }
}

#[test]
fn the_votes_hold_a_cast_the_ends_would_take_off() {
    // One light: its red reaches two thirds of the way the two others do, over the same steps.
    let d = scan(0.002, |v, _, _| [0.2 + 0.66 * v[0].min(0.6), 0.2 + v[1], 0.2 + v[2]]);
    let red = |u: &Plane<[f32; 3]>| math::ranked(u.sampled(1).map(|v| v[0] - v[1]).collect(), &[0.99])[0];
    assert!(red(&shares(Recipe::Votes, &d)) < red(&shares(Recipe::Ends, &d)));
}

#[test]
fn a_layer_that_holds_grain_alone_is_drawn_from_the_others() {
    let d = scan(0.01, |v, _, _| [0.8 * v[0], 0.8 * v[1], 0.4 + 0.01 * v[2]]);
    let blue = |u: &Plane<[f32; 3]>| tones::grain(&u.map(|v| v[2]));
    assert!(blue(&recipes::pair(&d)) < 0.5 * blue(&recipes::extremes(&d)), "its grain was all it held");
}

#[test]
fn silver_holds_one_grey() {
    let d = scan(0.01, |v, _, _| [0.5 * v[0], 0.8 * v[1], 0.05 * v[2]]);
    assert!(shares(Recipe::Silver, &d).v.iter().all(|v| v[0] == v[1] && v[1] == v[2]));
    assert!(shares(Recipe::Ends, &d).v.iter().any(|v| v[0] != v[1]));
}

#[test]
fn a_holder_s_edge_sets_no_tone() {
    let film = |v: [f32; 3], _: f32, _: f32| v.map(|v| 0.1 + 0.5 * v);
    let clear = scan(0.004, film);
    let holed = Densities { v: clear.v.iter().map(|v| if v[0] > 2.0 { [-0.4; 3] } else { *v }).collect(), ..clear.clone() };
    // The point-wise recipe, read well inside the picture, past any blur's reach.
    let inside = |d: &Densities| shares(Recipe::Ends, d).v[(H / 2) * W + W / 2..][..W / 3].to_vec();
    let most = |a: &[[f32; 3]], b: &[[f32; 3]]| a.iter().flatten().zip(b.iter().flatten()).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(most(&inside(&clear), &inside(&holed)) < 0.01);
    // Twin: read whole, the edge moves every tone.
    let whole = |d: &Densities| Densities { seen: [0, 0, W, H], ..d.clone() };
    assert!(most(&inside(&whole(&clear)), &inside(&whole(&holed))) > 0.05);
}

#[test]
fn the_map_holds_the_shares_it_was_drawn_from() {
    let d = scan(0.01, |v, _, _| v.map(|v| 0.6 * v));
    for r in Recipe::ALL {
        let (u, m) = (shares(r, &d), map(r, &d));
        let off = u.v.iter().zip(&m.v).zip(&d.v).flat_map(|((u, m), d)| (0..3).map(move |c| (u[c] - m[c] - m[3] * light(*d)).abs())).fold(0.0, f32::max);
        assert!(off < 1e-4, "{r:?} by {off}");
        assert!(m.v.iter().all(|m| (0.0..=STEEPEST).contains(&m[3])));
    }
}
