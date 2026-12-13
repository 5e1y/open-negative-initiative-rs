//! `Histogram`: counts per bin over the graduation window, and the ends an area reading carries.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Histogram {
    pub rgb: Vec<[f32; 3]>,
    pub luma: Vec<f32>,
    /// Per channel, where the data starts and stops as a reading carried by an area says it does, on
    /// the counted 0…1 window; `None` when the counts alone place the ends.
    pub ends: Option<Vec<[f32; 2]>>,
}

impl Histogram {
    pub fn is_empty(&self) -> bool {
        self.rgb.len() < 2
    }

    pub fn channel(&self, c: usize) -> Vec<f32> {
        self.rgb.iter().map(|b| b[c]).collect()
    }

    /// The counts of `all`, read on one window, added bin by bin, their ends spanning every one's; none when they
    /// count on different bins.
    pub fn summed(all: &[Histogram]) -> Option<Histogram> {
        let first = all.first()?;
        if all.iter().any(|h| h.rgb.len() != first.rgb.len() || h.luma.len() != first.luma.len()) {
            return None;
        }
        let mut sum = Histogram { rgb: vec![[0.0; 3]; first.rgb.len()], luma: vec![0.0; first.luma.len()], ends: None };
        for h in all {
            sum.rgb.iter_mut().zip(&h.rgb).for_each(|(s, b)| (0..3).for_each(|c| s[c] += b[c]));
            sum.luma.iter_mut().zip(&h.luma).for_each(|(s, b)| *s += b);
        }
        let ends: Option<Vec<&Vec<[f32; 2]>>> = all.iter().map(|h| h.ends.as_ref()).collect();
        sum.ends = ends.map(|ends| {
            let span = |c: usize| ends.iter().filter_map(|e| e.get(c)).fold([f32::INFINITY, f32::NEG_INFINITY], |[lo, hi], e| [lo.min(e[0]), hi.max(e[1])]);
            (0..ends[0].len()).map(span).collect()
        });
        Some(sum)
    }
}

#[cfg(test)]
mod tests {
    use super::Histogram;

    #[test]
    fn counts_summed_add_bin_by_bin_and_their_ends_span_them_all() {
        let a = Histogram { rgb: vec![[1.0, 0.0, 0.0], [0.0, 0.0, 0.0]], luma: vec![1.0, 0.0], ends: Some(vec![[0.1, 0.8]; 3]) };
        let b = Histogram { rgb: vec![[0.0, 0.0, 0.0], [0.0, 2.0, 0.0]], luma: vec![0.0, 2.0], ends: Some(vec![[0.2, 0.9]; 3]) };
        let sum = Histogram::summed(&[a.clone(), b.clone()]).unwrap();
        assert_eq!(sum.rgb, [[1.0, 0.0, 0.0], [0.0, 2.0, 0.0]]);
        assert_eq!(sum.luma, [1.0, 2.0]);
        assert_eq!(sum.ends, Some(vec![[0.1, 0.9]; 3]), "the ends span both");
        // Twins: the first count alone is not the sum; one count placing no ends leaves the sum's to the counts.
        assert_ne!(sum, a);
        assert_eq!(Histogram::summed(&[a.clone(), Histogram { ends: None, ..b }]).unwrap().ends, None);
        assert_eq!(Histogram::summed(&[a, Histogram { rgb: vec![[0.0; 3]; 3], ..Histogram::default() }]), None, "different bins add up to nothing");
    }
}
