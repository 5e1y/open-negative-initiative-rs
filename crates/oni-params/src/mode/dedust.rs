//! The brush that heals dust and scratches: a stroke painted on the photo is kept on the scan, cut into parts a patch
//! can cover, and each part healed by a matching patch of the same photo.

use super::{Found, Gesture, Hand, Laying, Mode, Picked, Veil};
use crate::{Eyes, Prefs, Tab};
use oni_measure::dust;
use oni_settings::PipelineSettings;
use oni_settings::cg::Point;
use oni_settings::frame::Correction;
use oni_settings::geometry::Placing;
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

    /// Auto De-dust: the specks past the window's dense end, a speck asked less of as Sensitivity rises.
    fn finder(&self) -> Option<&'static str> {
        Some("DETECT")
    }

    fn find(&self, framed: &[[f32; 4]], width: usize, s: &PipelineSettings, placing: &Placing) -> Option<Box<dyn Found>> {
        let reading = dust::read(framed, width, &dust::Limits::of(s), MASK_SIDE);
        Some(Box::new(Specks { reading, placing: placing.clone() }))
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

/// The mask's long side the reading draws, about a 6K window's picture.
const MASK_SIDE: usize = 3072;

/// The specks a reading found, kept with the map from the framed frame back to the scan.
struct Specks {
    reading: dust::Reading,
    placing: Placing,
}

impl Found for Specks {
    fn count(&self, sensitivity: f32) -> usize {
        self.reading.at(sensitivity).len()
    }

    fn rings(&self, sensitivity: f32) -> Vec<[f64; 4]> {
        dust::rings(&self.reading.at(sensitivity), self.reading.width, self.reading.height)
    }

    fn lay(&self, sensitivity: f32, s: &PipelineSettings) -> PipelineSettings {
        let mut next = s.clone();
        next.corrections.extend(dust::corrections(&self.reading.at(sensitivity), self.reading.width, self.reading.height, &self.placing));
        next
    }

    fn veil(&self, sensitivity: f32) -> Option<Veil<'_>> {
        let map = &self.reading.map;
        Some(Veil { width: map.width, height: map.height, texels: &map.texels, notch: dust::notch(sensitivity) })
    }
}
