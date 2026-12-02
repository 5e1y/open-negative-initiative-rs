//! A scratch's repair as the corrections that lay it: short parts of its path, each a patch of one repair made whole,
//! so where two overlap they hold the same pixels and no seam shows.

use super::{Correction, Scratch};
use crate::PipelineSettings;
use crate::id::Id;
use std::borrow::Cow;

impl Scratch {
    /// The columns between two points of a kept path, in pixels of the scan.
    pub const STEP: f64 = 60.0;
    /// The steps of a part: 480 pixels, a patch's tile holding 800.
    const STEPS: usize = 8;
    /// The brush a part is laid through, in pixels of the scan: its feather starts past the 4.5 a repair reaches, over
    /// pixels the patch holds as the scan does.
    pub const RADIUS: f64 = 11.0;

    /// The parts of the path, each starting where the last ends. A part's name is drawn from the scratch's and its
    /// place, so every render and every launch finds the same patches.
    pub fn parts(&self) -> impl Iterator<Item = Correction> + '_ {
        let steps = self.path.len().saturating_sub(1);
        (0..steps).step_by(Self::STEPS).map(move |from| {
            let to = (from + Self::STEPS).min(steps);
            let name = [self.id.0.as_bytes().as_slice(), &(from as u64).to_le_bytes()].concat();
            Correction { id: Id::of_bytes(&name), stroke: self.path[from..=to].to_vec(), radius: Self::RADIUS, gesture: Some(self.id) }
        })
    }
}

impl PipelineSettings {
    /// Everything laid on the scan before any stage, in its order: the scratches' parts, then the dust, whose patches
    /// are copied from film whose scratches are repaired.
    pub fn repairs(&self) -> impl Iterator<Item = Cow<'_, Correction>> {
        self.scratches.iter().flat_map(Scratch::parts).map(Cow::Owned).chain(self.corrections.iter().map(Cow::Borrowed))
    }

    /// The clear film `from` holds as this photo's decode does: the same film, its light moved by what this capture was
    /// exposed past that one.
    pub fn clear_film_from(&self, from: &PipelineSettings) -> Option<[f32; 3]> {
        let by = libm::exp2f(self.capture_stops - from.capture_stops);
        from.clear_film.map(|light| light.map(|l| l * by))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cg::Point;

    fn scratch(points: usize) -> Scratch {
        Scratch::new((0..points).map(|i| Point::new(i as f64 * 0.01, 0.2)).collect(), [0.4; 3])
    }

    #[test]
    fn a_scratchs_parts_join_cover_its_path_fit_a_tile_and_keep_their_names() {
        for points in [2, 9, 10, 73] {
            let s = scratch(points);
            let parts: Vec<Correction> = s.parts().collect();
            assert!(parts.windows(2).all(|w| w[0].stroke.last() == w[1].stroke.first()), "{points}: a part starts where the last ends");
            assert_eq!((parts[0].stroke.first(), parts.last().unwrap().stroke.last()), (s.path.first(), s.path.last()));
            assert!(parts.iter().all(|p| p.stroke.len() >= 2 && (p.stroke.len() - 1) as f64 * Scratch::STEP + 2.0 * Scratch::RADIUS < 800.0), "{points}");
            assert_eq!(s.parts().map(|p| p.id).collect::<Vec<_>>(), parts.iter().map(|p| p.id).collect::<Vec<_>>());
            let mut names: Vec<Id> = parts.iter().map(|p| p.id).collect();
            names.dedup();
            assert_eq!(names.len(), parts.len());
        }
        // Twin: the same path repaired again is another scratch, whose parts are none of these.
        let (a, b) = (scratch(73), scratch(73));
        assert!(a.parts().all(|p| b.parts().all(|q| p.id != q.id)));
        assert!(scratch(1).parts().next().is_none() && scratch(0).parts().next().is_none());
    }

    #[test]
    fn a_clear_film_is_carried_to_another_capture_as_its_decode_holds_it() {
        let from = PipelineSettings { clear_film: Some([0.4, 0.2, 0.1]), capture_stops: 0.5, ..PipelineSettings::default() };
        let brighter = PipelineSettings { capture_stops: 1.5, ..PipelineSettings::default() };
        let carried = brighter.clear_film_from(&from).unwrap();
        assert!([0.8, 0.4, 0.2].iter().zip(carried).all(|(w, c)| (w - c).abs() < 1e-6), "{carried:?}");
        // Twins: exposed alike it is the same light, not the brighter one's, and none carries none.
        assert_eq!(from.clear_film_from(&from), from.clear_film);
        assert_ne!(Some(carried), from.clear_film);
        assert_eq!(from.clear_film_from(&brighter), None);
    }

    #[test]
    fn the_scratches_are_laid_before_the_dust() {
        let dust = Correction::new(vec![Point::new(0.5, 0.5)]);
        let s = PipelineSettings { scratches: vec![scratch(10)], corrections: vec![dust.clone()], ..PipelineSettings::default() };
        let laid: Vec<Id> = s.repairs().map(|c| c.id).collect();
        assert_eq!((laid.len(), laid.last()), (3, Some(&dust.id)));
        // Twin: the dust alone is laid on a photo without a scratch.
        assert_eq!(PipelineSettings { scratches: vec![], ..s }.repairs().map(|c| c.id).collect::<Vec<_>>(), [dust.id]);
    }
}
