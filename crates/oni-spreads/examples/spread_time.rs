//! `spread_time [times]`: what the twenty readings of one picture cost, and what they say of it to the last bit, so a
//! faster one is known to read alike.

use oni_spreads::{Picture, SIDE, read};

fn main() {
    let times: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5);
    let (w, h) = (SIDE, SIDE * 2 / 3);
    let mut seed = 7u32;
    let mut grain = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) as f32 / 65536.0 - 0.5
    };
    let v = (0..w * h).map(|i| {
        let (x, y) = ((i % w) as f32, (i / w) as f32);
        let tone = 0.55 + 0.25 * (x / 37.0).sin() * (y / 29.0).cos() + 0.2 * ((x + 2.0 * y) / 61.0).sin();
        // Two materials, one light.
        let paint = if (i / w / 90 + i % w / 110) % 2 == 0 { [0.05, 0.0, -0.04] } else { [-0.03, 0.02, 0.06] };
        [0.8f32, 1.0, 1.1].iter().zip(paint).map(|(s, p)| s * (tone + p + 0.03 * grain())).collect::<Vec<_>>().try_into().expect("three layers")
    });
    let picture = Picture { w, h, v: v.collect() };
    let mut took: Vec<f64> = (0..times)
        .map(|_| {
            let at = std::time::Instant::now();
            std::hint::black_box(read(&picture, [0.8, 1.0, 1.1]));
            at.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    took.sort_by(f64::total_cmp);
    println!("{:.1} ms, the middle of {times}", took[times / 2]);
    for (i, r) in read(&picture, [0.8, 1.0, 1.1]).iter().enumerate() {
        println!("{i:>2} {}", r.map_or("-".into(), |r| format!("{:.12} {:.12}", r[0], r[1])));
    }
}
