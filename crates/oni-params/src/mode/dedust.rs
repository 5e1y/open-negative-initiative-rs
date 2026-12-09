//! The brush that heals dust and scratches: a stroke painted on the photo is kept on the scan, cut into parts a patch
//! can cover, and each part healed by a matching patch of the same photo.

use super::{Gesture, Hand, Laying, Mode, Picked};
use crate::{Eyes, Prefs, Tab};
use oni_settings::PipelineSettings;
use oni_settings::cg::Point;
use oni_settings::frame::Correction;
use oni_settings::id::Id;

/// A press alone lays a dot: a stroke this long, in fractions of the scan.
const DOT: f64 = 1e-4;

pub struct DeDust;

impl Mode for DeDust {
    fn id(&self) -> &'static str {
        "dedust.paint"
    }

    fn label(&self) -> &'static str {
        "De-dust"
    }

    fn hint(&self) -> &'static str {
        "Paint over a speck or a scratch: a matching patch of the same photo covers it."
    }

    fn step(&self) -> &'static str {
        "De-dust"
    }

    fn missed(&self) -> &'static str {
        self.hint()
    }

    fn tab(&self) -> Tab {
        Tab::Details
    }

    fn block(&self) -> &'static str {
        "De-dust"
    }

    fn offered(&self, _s: &PipelineSettings) -> bool {
        true
    }

    fn hand(&self) -> Hand {
        Hand::Stroke
    }

    fn stays(&self) -> bool {
        true
    }

    fn brush(&self, prefs: Prefs, _scan: (f64, f64)) -> Option<f64> {
        Some(prefs.brush)
    }

    /// Each part of a stroke a patch covers, one correction.
    fn laid(&self, s: &PipelineSettings) -> usize {
        s.corrections.len()
    }

    fn laid_label(&self) -> &'static str {
        "Correction {n}"
    }

    fn unlay(&self, s: &PipelineSettings, i: usize) -> Option<PipelineSettings> {
        let mut next = s.clone();
        (i < next.corrections.len()).then(|| drop(next.corrections.remove(i)))?;
        Some(next)
    }

    fn brush_sizes(&self) -> Option<(f64, f64, f64)> {
        let (least, most) = oni_settings::frame::Correction::RADIUS_RANGE;
        Some((least, most, oni_settings::frame::Correction::DEFAULT_RADIUS))
    }

    fn read(&self, _eyes: &dyn Eyes, _path: &str, _s: &PipelineSettings, gesture: &Gesture, prefs: Prefs) -> Option<Picked> {
        let mut g = gesture.clone();
        let last = *g.points.last()?;
        if g.points.len() == 1 {
            g.points.push(Point::new(last.x + DOT, last.y));
        }
        Some(Picked::Stroke(g, prefs.brush))
    }

    fn lay(&self, picked: &Picked, s: &PipelineSettings) -> Option<Laying> {
        let Picked::Stroke(g, radius) = picked else { return None };
        let stroke = Correction { id: Id::new(), stroke: g.points.clone(), radius: *radius, gesture: None };
        let mut next = s.clone();
        next.corrections.extend(stroke.split(g.scan));
        Some(Laying::Photo(Box::new(next)))
    }
}
