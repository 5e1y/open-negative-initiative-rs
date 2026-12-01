//! The Frontier SP-3000's measured table, the source `scripts/paper-looks.py` bakes the Frontier paper from: its lattice
//! nodes the measured negatives reach, each a density above the bare film and the code the machine printed it at.

use serde::Deserialize;

/// The cube's lattice side.
const SIDE: usize = 27;
/// Past this spread between channels a node is mostly smoothing, not measurement.
const SPREAD: f64 = 0.6;

#[derive(Deserialize)]
struct Render {
    #[serde(rename = "densityRange")]
    density_range: [f64; 2],
    reached: [[f64; 3]; 2],
}

#[derive(Deserialize)]
struct Table {
    render: Render,
}

/// Every lattice node within the measured negatives' reach whose channels sit within `SPREAD` of each other, each read
/// by a measurement, as (density, the cube's code).
pub fn constrained() -> Vec<([f64; 3], [f64; 3])> {
    let table: Table = serde_json::from_slice(include_bytes!("../../resources/scanner/frontier.json")).expect("frontier.json");
    let cube = include_bytes!("../../resources/scanner/frontier.cube");
    let [low, high] = table.render.density_range;
    let node = |i: usize| low + (high - low) * i as f64 / (SIDE - 1) as f64;
    let code = |r: usize, g: usize, b: usize| {
        let at = ((b * SIDE + g) * SIDE + r) * 16;
        std::array::from_fn(|k| f64::from(f32::from_le_bytes(cube[at + 4 * k..at + 4 * k + 4].try_into().unwrap())))
    };
    let [from, to] = table.render.reached;
    let mut out = Vec::new();
    for b in 0..SIDE {
        for g in 0..SIDE {
            for r in 0..SIDE {
                let x = [r, g, b].map(node);
                let inside = (0..3).all(|c| x[c] >= from[c] - 1e-9 && x[c] <= to[c] + 1e-9);
                let spread = x.iter().cloned().fold(f64::MIN, f64::max) - x.iter().cloned().fold(f64::MAX, f64::min);
                if inside && spread < SPREAD {
                    out.push((x, code(r, g, b)));
                }
            }
        }
    }
    out
}

pub fn centile(v: &[f64], q: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s[((s.len() - 1) as f64 * q).round() as usize]
}

pub fn median(v: &[f64]) -> f64 {
    centile(v, 0.5)
}
