use super::*;

/// sRGB's code of a light, the twin's mistake: a code read as light.
fn code(y: f32) -> f32 {
    if y <= 0.003_130_8 { 12.92 * y } else { 1.055 * y.powf(1.0 / 2.4) - 0.055 }
}

/// A map of zones laid out row by row, every cell covered.
fn laid(cols: u32, zones: &[u8]) -> ZoneMap {
    let rows = zones.len() as u32 / cols;
    ZoneMap { grid: [cols, rows], cells: zones.iter().map(|z| Some(*z)).collect(), shares: [0.0; ZONES] }
}

#[test]
fn the_zones_step_at_every_fifth_of_lightness_from_black_to_paper_white() {
    let given = [0.0055, 0.0191, 0.0442, 0.0850, 0.1454, 0.2293, 0.3405, 0.4828, 0.6601, 0.8762];
    for (z, y) in (1..ZONES).zip(given) {
        assert!((limit(z) - y).abs() < 5e-5, "zone {z} begins at {}, not {y}", limit(z));
        assert!((lightness(limit(z)) - (10.0 * z as f32 - 5.0)).abs() < 1e-3);
        assert_eq!(zone(limit(z)), z as u8);
        assert_eq!(zone(limit(z) * 0.999), z as u8 - 1);
    }
    assert_eq!((zone(0.0), zone(1.0), zone(-0.1), zone(4.0)), (0, 10, 0, 10), "0 is black, X paper white and past it");
    assert_eq!(zone(0.184), 5, "the middle grey is zone V");
    // Twin: the grey's screen code read as light lands two zones up.
    assert_eq!(zone(code(0.184)), 7);
}

#[test]
fn a_cell_takes_the_zone_of_its_covered_light_and_the_shares_weigh_its_cover() {
    // Sums of alpha times light, alpha and pixels: a grey, a deep shadow half covered, a corner a quarter covered.
    let sums = [[0.184 * 100.0, 100.0, 100.0, 0.0], [0.01 * 50.0, 50.0, 100.0, 0.0], [0.9 * 25.0, 25.0, 100.0, 0.0], [0.0; 4]];
    let map = ZoneMap::of([2, 2], &sums);
    assert_eq!(map.cells, vec![Some(5), Some(1), None, None], "a cell under half covered, or empty, holds no zone");
    assert!((map.shares[5] - 100.0 / 150.0).abs() < 1e-6 && (map.shares[1] - 50.0 / 150.0).abs() < 1e-6);
    assert_eq!(map.shares[10], 0.0);
    // Twin: the light spread over the clear pixels too reads the half covered shadow a zone down.
    assert_eq!(zone(sums[1][0] / sums[1][2]), 0);
}

#[test]
fn areas_join_by_their_sides_alone_and_their_lines_run_merged() {
    // A diagonal of V over IV: four areas, never two.
    let checker = laid(2, &[5, 4, 4, 5]);
    assert_eq!(areas(&checker).1, 4);
    let joined_by_corners = 2;
    assert_ne!(areas(&checker).1, joined_by_corners, "twin: corners would join the diagonals");
    // Two zones side by side over three rows: one line down, merged.
    let halves = laid(2, &[3, 6, 3, 6, 3, 6]);
    assert_eq!(outline(&halves), "M 1 0 L 1 3");
    assert_eq!(areas(&halves).1, 2);
    // A clear cell draws no line beside it; equal zones none between them.
    let corner = ZoneMap { cells: vec![None, Some(6), Some(6), Some(6)], ..laid(2, &[0; 4]) };
    assert_eq!(outline(&corner), "");
    let steps = laid(3, &[1, 1, 2, 1, 2, 2]);
    assert_eq!(outline(&steps), "M 1 1 L 2 1 M 1 1 L 1 2 M 2 0 L 2 1");
}

#[test]
fn a_numeral_sits_deepest_in_its_area_even_where_its_centroid_lies_outside() {
    // A ring of V two cells wide around a hole of III: the ring's centroid lies in the hole.
    #[rustfmt::skip]
    let ring = laid(7, &[
        5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5,
        5, 5, 3, 3, 3, 5, 5,
        5, 5, 3, 3, 3, 5, 5,
        5, 5, 3, 3, 3, 5, 5,
        5, 5, 5, 5, 5, 5, 5,
        5, 5, 5, 5, 5, 5, 5,
    ]);
    let placed = labels(&ring);
    assert_eq!(placed.len(), 2);
    let five = placed.iter().find(|l| l.zone == 5).expect("the ring's numeral");
    let at = |l: &Label| ((l.x - 0.5) as usize, (l.y - 0.5) as usize);
    assert_eq!(ring.cells[at(five).1 * 7 + at(five).0], Some(5), "the ring's numeral sits on the ring: {five:?}");
    assert_eq!(five.room, 1, "the ring is two cells wide: its numeral has one cell");
    // Twin: the centroid's own cell is the hole's.
    assert_eq!(ring.cells[3 * 7 + 3], Some(3));
    let three = placed.iter().find(|l| l.zone == 3).expect("the hole's numeral");
    assert_eq!((at(three), three.room), ((3, 3), 3), "the hole's centre, three cells of room");
    // A tie in depth goes to the cell nearest the centroid, then to the first in row order.
    let bar = laid(4, &[2, 2, 2, 2]);
    assert_eq!(at(&labels(&bar)[0]), (1, 0));
}

#[test]
fn a_print_reaches_the_zones_between_its_black_and_its_white() {
    assert_eq!(reachable(0.0, 1.0), [true; ZONES], "pure ends reach every zone");
    let lifted = reachable(0.02, 0.8);
    assert_eq!(lifted.iter().filter(|r| !**r).count(), 3);
    assert!(!lifted[0] && !lifted[1] && lifted[2], "a black at 0.02 lies in zone II");
    assert!(!lifted[10] && lifted[9], "a white at 0.8 lies in zone IX");
    // A black on a limit begins its zone; a white on one reaches it.
    assert!(!reachable(limit(1), 1.0)[0] && reachable(limit(1), 1.0)[1]);
    assert!(reachable(0.0, limit(10))[10]);
}
