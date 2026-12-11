//! A slide roll's readings summed, from which its black is laid.

use super::trace::BINS;

/// The share of a slide roll's pixels under its black: the densest its scan still resolves, under it the sensor's noise.
const RESOLVED: f32 = 0.02;

/// A slide roll's screen so far: its slides' readings summed on the window's axis, a positive's.
#[derive(Default)]
pub struct SlideRoll {
    sum: Vec<[f32; 3]>,
    slides: usize,
}

impl SlideRoll {
    pub fn add(&mut self, counts: &[[f32; 3]]) {
        if self.sum.is_empty() {
            self.sum = vec![[0.0; 3]; BINS];
        }
        let last = counts.len().saturating_sub(1).max(1) as f32;
        for (i, b) in counts.iter().enumerate() {
            let at = ((i as f32 / last * BINS as f32) as usize).min(BINS - 1);
            (0..3).for_each(|c| self.sum[at][c] += b[c]);
        }
        self.slides += 1;
    }

    /// The roll's black on the window's axis: the densest each channel resolves, the least dense of the three laid on
    /// all of them, so the sensor's noise in one channel tints no shadow.
    pub fn black(&self) -> Option<f32> {
        let at = |c: usize| {
            let total: f32 = self.sum.iter().map(|b| b[c]).sum();
            let mut seen = 0.0;
            self.sum.iter().position(|b| {
                seen += b[c];
                seen >= RESOLVED * total
            })
        };
        (0..3).filter_map(at).max().map(|i| (i as f32 + 0.5) / BINS as f32)
    }

    /// The readings summed so far and the slides they hold, none until a slide was read.
    pub fn summed(&self) -> Option<(&[[f32; 3]], usize)> {
        (self.slides > 0).then_some((&self.sum[..], self.slides))
    }

}
