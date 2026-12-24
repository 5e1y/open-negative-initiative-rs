//! The speck under a finger: dust, a hair or a scratch, denser or clearer than what it lies on, so whiter or blacker on the
//! print, which a tap near it means.

use super::{Limits, MAX_AREA, Run, Speck, gathered, speck};

/// Where a pixel's ground is read, in pixels each way: past the width of a hair or a scratch.
const GROUND: usize = 12;
/// The least a pixel rises over its ground to show a shape, in the frame's own spreads: grain passes 4 of them nowhere.
const SPREADS: f32 = 4.0;
/// The least rise a shape shows from, in density: under it a speck is not seen on the print.
const LEAST: f32 = 0.05;
/// What the farthest speck a finger reaches keeps of its jump against one right under it.
const FARTHEST: f64 = 0.5;

/// The speck a tap at `tap` means among those within `reach` pixels of it, on a framed frame's part: the one that stands
/// out most, one nearer the finger before one farther. None where nothing stands out as dust does.
pub fn touched(pixels: &[[f32; 4]], width: usize, limits: &Limits, tap: (f64, f64), reach: f64) -> Option<Speck> {
    // Seen through the inverse of its light, what is clearer than its ground is denser: one search finds both.
    let clear = Limits { gain: [1.0; 3], pedestal: 0.0, guard: f32::MIN_POSITIVE, ..*limits };
    let light = |p: &[f32; 4], c: usize| ((p[c] + limits.pedestal) * limits.gain[c]).max(limits.guard);
    let inverse: Vec<[f32; 4]> = pixels.iter().map(|p| [1.0 / light(p, 0), 1.0 / light(p, 1), 1.0 / light(p, 2), p[3]]).collect();
    let found = [(pixels, limits), (&inverse[..], &clear)].into_iter().flat_map(|(pixels, limits)| standing(pixels, width, limits, tap, reach));
    found.max_by(|a, b| a.1.total_cmp(&b.1)).map(|(speck, _)| speck)
}

/// The specks denser than their ground within `reach` of `tap`, each with its jump less what its distance takes.
fn standing(pixels: &[[f32; 4]], width: usize, limits: &Limits, tap: (f64, f64), reach: f64) -> Vec<(Speck, f64)> {
    let height = pixels.len() / width.max(1);
    // The least dense channel, which dust raises like the others and a colour alone does not.
    let density: Vec<f32> = pixels.iter().map(|p| (0..3).map(|c| limits.density(p, c)).fold(f32::INFINITY, f32::min)).collect();
    let mean = blurred(&density, width, height);
    let rise: Vec<f32> = density.iter().zip(&mean).map(|(d, m)| d - m).collect();
    let mut spread: Vec<f32> = rise.iter().map(|r| r.abs()).collect();
    let middle = spread.len() / 2;
    if spread.is_empty() {
        return Vec::new();
    }
    let least = (*spread.select_nth_unstable_by(middle, f32::total_cmp).1 * SPREADS).max(LEAST);
    let mut runs: Vec<Run> = Vec::new();
    for (i, _) in rise.iter().enumerate().filter(|(_, r)| **r > least) {
        let (row, x) = ((i / width) as u32, (i % width) as u32);
        match runs.last_mut() {
            Some(r) if r.row == row && r.end == x => r.end += 1,
            _ => runs.push(Run { row, start: x, end: x + 1 }),
        }
    }
    let away = |s: &Speck| {
        let off = |r: &Run| (f64::from(r.start) - tap.0).max(tap.0 - f64::from(r.end)).max(0.0).hypot((f64::from(r.row) - tap.1).max(tap.1 - f64::from(r.row + 1)).max(0.0));
        s.runs.iter().map(off).fold(f64::INFINITY, f64::min)
    };
    let near = gathered(&runs).into_iter().filter(|s| s.area <= MAX_AREA && away(s) <= reach);
    let judged = near.filter_map(|s| speck(&s, pixels, width, limits)).filter(|(s, _)| away(s) <= reach);
    judged.map(|(s, jump)| { let near = 1.0 - (1.0 - FARTHEST) * away(&s) / reach.max(1.0); (s, f64::from(jump) * near) }).collect()
}

/// Each pixel's mean over the square `GROUND` pixels each way, cut at the part's edges.
fn blurred(values: &[f32], width: usize, height: usize) -> Vec<f32> {
    let along = |line: &mut dyn Iterator<Item = f32>, out: &mut dyn FnMut(usize, f32)| {
        let mut sums = vec![0f64];
        for v in line {
            sums.push(sums[sums.len() - 1] + f64::from(v));
        }
        let n = sums.len() - 1;
        for i in 0..n {
            let (from, to) = (i.saturating_sub(GROUND), (i + GROUND + 1).min(n));
            out(i, ((sums[to] - sums[from]) / (to - from) as f64) as f32);
        }
    };
    let mut rows = vec![0f32; values.len()];
    for y in 0..height {
        along(&mut values[y * width..(y + 1) * width].iter().copied(), &mut |x, v| rows[y * width + x] = v);
    }
    let mut out = vec![0f32; values.len()];
    for x in 0..width {
        along(&mut (0..height).map(|y| rows[y * width + x]), &mut |y, v| out[y * width + x] = v);
    }
    out
}
