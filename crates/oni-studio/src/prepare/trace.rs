//! The measure's histograms as its screens draw them, made on the measure's thread: a frame's channels counted on the
//! screen's code, and the roll summed so far with its ends; one morphs into the next.

use oni_engine::display::Screen;
use oni_measure::roll::Measured;
use oni_settings::ConversionMode;
use oni_settings::frame::RollReference;

/// The columns drawn: the editor's 1024 bins summed eight at a time.
pub const BINS: usize = 128;
/// The editor's histogram's lift of its low counts, so a thin tail still reads.
const EXPONENT: f32 = 0.42;

/// A histogram as a screen draws it: per bin the red, green and blue heights, 0 to 1, and for the roll each channel's
/// black and white on the same 0…1 axis.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub bins: Vec<[f32; 3]>,
    pub ends: Option<[[f32; 2]; 3]>,
}

/// `values` summed `values.len() / target` at a time.
fn coarsened(values: &[f32], target: usize) -> Vec<f32> {
    if values.len() <= target || target == 0 {
        return values.to_vec();
    }
    values.chunks(values.len().div_ceil(target)).map(|g| g.iter().sum()).collect()
}

/// Each count over the peak, the two bins at either end left out of the peak's search, lifted as the editor lifts them.
fn heights(counts: &[f32]) -> Vec<f32> {
    let n = counts.len();
    let interior = if n > 4 { &counts[2..n - 2] } else { counts };
    let peak = interior.iter().copied().fold(0.0, f32::max);
    if peak <= 0.0 {
        return vec![0.0; n];
    }
    counts.iter().map(|c| (c.max(0.0) / peak).powf(EXPONENT).min(1.0)).collect()
}

impl Drawn {
    /// The tile counted as the editor counts its picture.
    pub fn of(tile: &oni_measure::tiles::Picture, screen: Screen) -> Option<Drawn> {
        if tile.width == 0 || tile.height == 0 {
            return None;
        }
        let h = oni_engine::histogram::measure(&tile.pixels, tile.width, tile.height, screen);
        Some(Drawn::stacked((0..3).map(|c| coarsened(&h.channel(c), BINS)).collect(), None))
    }

    /// The roll so far as its reference reads it: its frames summed at its gains, its black and white.
    pub fn roll(frames: &[Measured], roll: &RollReference, mode: ConversionMode) -> Drawn {
        let sum = oni_measure::roll::summed(frames, roll, mode, BINS);
        let ends = [0, 1, 2].map(|c| [roll.black[c], roll.white[c]]);
        Drawn::stacked((0..3).map(|c| sum.iter().map(|b| b[c]).collect()).collect(), Some(ends))
    }

    /// Each channel's counts scaled to its own peak.
    pub fn stacked(channels: Vec<Vec<f32>>, ends: Option<[[f32; 2]; 3]>) -> Drawn {
        let heights: Vec<Vec<f32>> = channels.iter().map(|c| heights(c)).collect();
        let n = heights.iter().map(Vec::len).min().unwrap_or(0);
        Drawn { bins: (0..n).map(|i| [heights[0][i], heights[1][i], heights[2][i]]).collect(), ends }
    }

    /// `k` of the way from this histogram to `to`; a bin this one lacks stands at `to`'s.
    pub fn mixed(&self, to: &Drawn, k: f32) -> Drawn {
        let at = |a: f32, b: f32| a + (b - a) * k;
        let bins = to.bins.iter().enumerate().map(|(i, b)| self.bins.get(i).map_or(*b, |a| std::array::from_fn(|c| at(a[c], b[c])))).collect();
        let ends = match (self.ends, to.ends) {
            (Some(a), Some(b)) => Some(std::array::from_fn(|c| [at(a[c][0], b[c][0]), at(a[c][1], b[c][1])])),
            (_, b) => b,
        };
        Drawn { bins, ends }
    }

    /// A flat histogram where `to`'s ends stand: the first one rises from it.
    pub fn floor(to: &Drawn) -> Drawn {
        Drawn { bins: vec![[0.0; 3]; to.bins.len()], ends: to.ends }
    }
}

/// Cubic ease in and out, 0 to 1 over 0 to 1.
pub fn eased(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 { 4.0 * t * t * t } else { 1.0 - (-2.0 * t + 2.0).powi(3) / 2.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A morph lands on the frame it goes to and starts on the one it leaves; the ends move with the bins. Twin: halfway,
    /// it stands on neither.
    #[test]
    fn a_histogram_morphs_from_the_last_frame_to_the_next() {
        let a = Drawn { bins: vec![[0.0, 0.2, 1.0]; 4], ends: Some([[0.1, 0.9]; 3]) };
        let b = Drawn { bins: vec![[1.0, 0.6, 0.0]; 4], ends: Some([[0.3, 0.7]; 3]) };
        assert_eq!(a.mixed(&b, 0.0), a);
        assert_eq!(a.mixed(&b, 1.0), b);
        let half = a.mixed(&b, eased(0.5));
        assert!((half.bins[0][0] - 0.5).abs() < 1e-6 && (half.ends.unwrap()[0][0] - 0.2).abs() < 1e-6);
        assert!(half != a && half != b, "twin: halfway is neither");
        assert_eq!(Drawn::floor(&b).bins, vec![[0.0; 3]; 4], "the first frame rises from the floor");
    }

    /// Each channel stands on its own peak, a spike at either end left out of it; twin: counted with the spike, the
    /// middle would flatten.
    #[test]
    fn each_channel_stands_on_its_own_peak_past_the_clipped_ends() {
        let counts = [1000.0, 0.0, 10.0, 40.0, 10.0, 0.0, 0.0];
        let h = heights(&counts);
        assert_eq!(h[3], 1.0, "the middle's peak is the top");
        assert!(h[0] == 1.0 && h[2] < 1.0);
        let flattened = (40.0f32 / 1000.0).powf(EXPONENT);
        assert!(flattened < 0.5, "twin: the spike as the peak would sink the middle to {flattened}");
        assert_eq!(coarsened(&[1.0; 1024], BINS).len(), BINS);
        assert_eq!(coarsened(&[1.0; 1024], BINS)[0], 8.0);
    }
}
