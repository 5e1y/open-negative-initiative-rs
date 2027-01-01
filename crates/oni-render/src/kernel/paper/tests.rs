use super::*;

static CURVES: std::sync::LazyLock<[V3; PAPER_CURVE_NODES]> =
    std::sync::LazyLock::new(|| std::array::from_fn(|i| { let d = 0.01 * i as f32; [d, 2.0 * d, 3.0 * d] }));

/// A linear curve on each layer over the window's share, its pick and white apart, pure dyes on no D-min.
fn narrow() -> Paper {
    Paper {
        curves: *CURVES,
        curve_low: -0.5,
        curve_step: 0.01,
        floor: [0.0; 3],
        crosstalk: IDENTITY,
        primaries: IDENTITY,
        reads: IDENTITY,
        pick: [0.01, 0.02, 0.03],
        white: [0.8, 0.85, 0.9],
        luma: false,
    }
}

#[test]
fn the_curves_hold_their_ends_and_run_between_their_nodes_on_the_windows_share() {
    let k = narrow();
    assert_eq!(k.amounts([-5.0, -5.0, -5.0]), [0.0; 3], "held under the first node");
    let top = k.amounts([5.0; 3]);
    assert!((top[2] - 3.0 * 0.01 * (PAPER_CURVE_NODES - 1) as f32).abs() < 1e-4, "held past the last: {top:?}");
    let mid = k.amounts([0.005; 3]);
    assert!((mid[0] - 0.505).abs() < 1e-5 && (mid[2] - 1.515).abs() < 1e-4, "between two nodes: {mid:?}");
    // Each layer reads its own channel's share alone.
    let apart = k.amounts([0.0, 0.5, 1.0]);
    assert!((apart[0] - 0.5).abs() < 1e-5 && (apart[1] - 2.0).abs() < 1e-4 && (apart[2] - 4.5).abs() < 1e-4, "{apart:?}");
    // Twin: the node below read alone misses the half step.
    assert!((k.amounts([0.0; 3])[0] - 0.505).abs() > 4e-3);
}

#[test]
fn the_ends_lay_the_pick_on_black_and_the_papers_white_on_white_exactly() {
    let k = narrow();
    assert_eq!((k.ended(k.pick), k.ended(k.white)), ([0.0; 3], [1.0; 3]), "to the bit");
    // Between them a straight line in light, the middle of the range at one half, rising throughout; under the pick
    // none, past the white a straight line on.
    let mid = map(k.pick, |c, b| b + 0.5 * (k.white[c] - b));
    assert!(k.ended(mid).iter().all(|v| (v - 0.5).abs() < 1e-6), "{:?}", k.ended(mid));
    let tones: Vec<V3> = (0..=200).map(|i| k.ended(map(k.white, |_, w| w * 1.1 * i as f32 / 200.0))).collect();
    assert!(tones.windows(2).all(|w| (0..3).all(|c| w[1][c] >= w[0][c])), "monotone");
    assert_eq!(k.ended(map(k.pick, |_, v| v * 0.5)), [0.0; 3]);
    assert!(k.ended(map(k.white, |_, v| v + 0.1)).iter().all(|v| *v > 1.0));
    // Twin: a print whose pick is no light and whose white is one passes as it is.
    let plain = Paper { pick: [0.0; 3], white: [1.0; 3], ..k };
    assert_eq!(plain.ended(mid), mid);
    assert!((0..3).any(|c| (k.ended(mid)[c] - mid[c]).abs() > 0.05));
}

#[test]
fn the_print_reads_each_dye_on_its_own_channel_and_a_black_and_white_print_its_luma() {
    let k = narrow();
    let out = k.viewed([0.5, 1.0, 2.0]);
    let expected = [0.5f32, 1.0, 2.0].map(|d| 10f32.powf(-d));
    assert!((0..3).all(|c| (out[c] - expected[c]).abs() < 1e-6), "{out:?}");
    // Each dye moves its own channel alone.
    for c in 0..3 {
        let mut denser = [0.5, 1.0, 2.0];
        denser[c] += 0.3;
        let moved = k.viewed(denser);
        assert!((0..3).all(|i| (moved[i] == out[i]) == (i != c)), "dye {c}: {moved:?}");
    }
    // Twin: a dye absorbing a tenth in its neighbour's channel darkens that channel too.
    let crossed = |d: V3| map(d, |c, v| 10f32.powf(-(v + 0.1 * d[(c + 1) % 3])));
    assert!((crossed([0.5, 1.3, 2.0])[0] - out[0]).abs() > 1e-3);
    // The primaries lay each density's light in the working space; twin: the identity keeps it.
    let turned = Paper { primaries: [[0.6, 0.3, 0.1], [0.1, 0.8, 0.1], [0.0, 0.1, 0.9]], ..k };
    let mixed = turned.viewed([0.5, 1.0, 2.0]);
    assert!((mixed[0] - (0.6 * out[0] + 0.3 * out[1] + 0.1 * out[2])).abs() < 1e-7 && (mixed[0] - out[0]).abs() > 0.05, "{mixed:?}");
    // A black and white print reads its luma on every channel.
    let mono = Paper { luma: true, ..k }.printed([0.3, 0.6, 0.9]);
    assert!(mono[0] == mono[1] && mono[1] == mono[2]);
    assert_ne!(k.printed([0.3, 0.6, 0.9])[0], k.printed([0.3, 0.6, 0.9])[1]);
}

#[test]
fn each_channel_reads_its_own_dye_and_the_others_crosstalk_over_the_d_min() {
    let crossed = [[1.0, 0.07, 0.01], [0.11, 1.0, 0.09], [0.04, 0.09, 1.0]];
    let k = Paper { floor: [0.08, 0.1, 0.06], crosstalk: crossed, ..narrow() };
    let a = [0.5, 1.0, 1.5];
    let d = k.dyed(a);
    let want = [0.08 + 0.5 + 0.07 + 0.015, 0.1 + 0.055 + 1.0 + 0.135, 0.06 + 0.02 + 0.09 + 1.5];
    assert!((0..3).all(|c| (d[c] - want[c]).abs() < 1e-6), "{d:?}");
    // Twin: the crosstalk turned, a row read as a column, reads other densities.
    let turned: [V3; 3] = std::array::from_fn(|r| std::array::from_fn(|c| crossed[c][r]));
    assert!((Paper { crosstalk: turned, ..k }.dyed(a)[0] - d[0]).abs() > 0.05);
    // Pure dyes on no D-min print the amounts as the densities, to the bit.
    let pure = narrow();
    for shares in [[-0.4, 0.2, 0.9], [0.3, 1.0, 1.4], [3.0, -3.0, 0.5]] {
        assert_eq!(pure.dyed(pure.amounts(shares)), pure.amounts(shares), "{shares:?}");
        assert_eq!(pure.printed(shares), viewed(pure.amounts(shares)));
    }
}

#[test]
fn the_shares_are_read_in_the_space_the_curves_were_measured_in() {
    let reads = [[1.66, -0.59, -0.07], [-0.12, 1.13, -0.01], [-0.02, -0.1, 1.12]];
    let k = Paper { reads, ..narrow() };
    for u in [0.0, 0.03, 0.4, 1.0, 1.3] {
        assert!(k.read([u; 3]).iter().all(|v| (v - u).abs() < 2e-6), "a grey stays: {u} {:?}", k.read([u; 3]));
    }
    let (shares, light) = ([0.7, 0.3, 0.02], |v: V3| map(v, |_, s| decoded(s)));
    let (got, from) = (light(k.read(shares)), light(shares));
    assert!((0..3).all(|c| (got[c] - dot(reads[c], from)).abs() < 1e-6), "the light carried: {got:?}");
    assert!(k.read([0.0, 0.9, 0.0])[0] < 0.0, "a colour out of that space goes on under none");
    assert_eq!(k.printed(shares), k.viewed(k.dyed(k.amounts(k.read(shares)))));
    // Twins: the identity reads the shares as they are, and the matrix laid on the shares' codes is another colour.
    assert_eq!(narrow().read(shares), shares);
    assert!((dot(reads[0], shares) - k.read(shares)[0]).abs() > 0.05);
}
