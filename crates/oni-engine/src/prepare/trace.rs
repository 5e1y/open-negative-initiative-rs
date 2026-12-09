//! A histogram as the measure's screens draw it.

use super::*;
use crate::display::Screen;
use oni_measure::roll::Measured;
use oni_settings::frame::RollReference;

/// The columns drawn: the editor's 1024 bins summed eight at a time.
pub const BINS: usize = 128;
/// The tallest bin's share of the screen's height, so a peak never touches the rim.
pub const HEADROOM: f32 = 0.9;

/// A histogram as a screen draws it: per bin the red, green and blue heights, 0 to 1, and for the
/// roll each channel's black and white on the same 0…1 axis.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub bins: Vec<[f32; 3]>,
    pub ends: Option<[[f32; 2]; 3]>,
}

impl Drawn {
    /// The tile counted as the editor counts its picture, on the measure's thread.
    pub fn of(tile: &oni_measure::tiles::Picture, screen: Screen) -> Option<Drawn> {
        if tile.width == 0 || tile.height == 0 {
            return None;
        }
        let h = crate::histogram::measure(&tile.pixels, tile.width, tile.height, screen);
        Some(Drawn::stacked((0..3).map(|c| crate::histogram::coarsened(&h.channel(c), BINS)).collect(), None))
    }

    /// The roll so far, as `combined` reads it: its frames summed at its gains, its black and white.
    pub fn roll(frames: &[Measured], roll: &RollReference, mode: ConversionMode) -> Drawn {
        let sum = roll::summed(frames, roll, mode, BINS);
        let ends = [0, 1, 2].map(|c| [roll.black[c], roll.white[c]]);
        Drawn::stacked((0..3).map(|c| sum.iter().map(|b| b[c]).collect()).collect(), Some(ends))
    }

    /// Each channel's counts scaled to its own peak, as the editor's histogram scales them.
    pub fn stacked(channels: Vec<Vec<f32>>, ends: Option<[[f32; 2]; 3]>) -> Drawn {
        let heights: Vec<Vec<f32>> = channels.iter().map(|c| crate::histogram::heights(c)).collect();
        let n = heights.iter().map(Vec::len).min().unwrap_or(0);
        Drawn { bins: (0..n).map(|i| [heights[0][i], heights[1][i], heights[2][i]]).collect(), ends }
    }

    /// A flat histogram where `to`'s ends stand: the first one rises from it.
    pub fn floor(to: &Drawn) -> Drawn {
        Drawn { bins: vec![[0.0; 3]; to.bins.len()], ends: to.ends }
    }

    /// `k` of the way from this histogram to `to`.
    pub fn mixed(&self, to: &Drawn, k: f32) -> Drawn {
        let at = |a: f32, b: f32| a + (b - a) * k;
        let bins = to.bins.iter().enumerate().map(|(i, b)| self.bins.get(i).map_or(*b, |a| std::array::from_fn(|c| at(a[c], b[c])))).collect();
        let ends = match (self.ends, to.ends) {
            (Some(a), Some(b)) => Some(std::array::from_fn(|c| [at(a[c][0], b[c][0]), at(a[c][1], b[c][1])])),
            (_, b) => b,
        };
        Drawn { bins, ends }
    }
}

/// Cubic ease in and out, 0 to 1 over 0 to 1.
pub fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

/// A channel's top edge in the screen's points, smoothed through the bins' midpoints, and the area
/// closed under it.
pub fn shapes(bins: &[[f32; 3]], channel: usize, size: (f32, f32)) -> (String, String) {
    use std::fmt::Write;
    let (w, h) = size;
    let n = bins.len();
    if n < 2 || w <= 0.0 || h <= 0.0 {
        return (String::new(), String::new());
    }
    let point = |i: usize| ((i as f32 + 0.5) / n as f32 * w, h - bins[i][channel].clamp(0.0, 1.0) * h * HEADROOM);
    let mut edge = String::with_capacity(n * 24);
    let (_, y0) = point(0);
    let _ = write!(edge, "M 0 {y0:.2}");
    for i in 0..n - 1 {
        let ((x, y), (nx, ny)) = (point(i), point(i + 1));
        let _ = write!(edge, " Q {x:.2} {y:.2} {:.2} {:.2}", (x + nx) / 2.0, (y + ny) / 2.0);
    }
    let (_, yn) = point(n - 1);
    let _ = write!(edge, " L {w:.2} {yn:.2}");
    let area = format!("{edge} L {w:.2} {h:.2} L 0 {h:.2} Z");
    (area, edge)
}
