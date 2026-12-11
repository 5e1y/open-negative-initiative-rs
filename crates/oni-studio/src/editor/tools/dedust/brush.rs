//! De-dust's brush: a stroke painted on the photo is kept on the scan, cut into parts a patch can cover, and each part
//! healed by a matching patch of the same photo; a press alone lays a dot.

use crate::studio::Studio;
use gpui::Context;
use oni_core::Command;
use oni_settings::PipelineSettings;
use oni_settings::cg::Point;
use oni_settings::frame::Correction;
use oni_settings::id::Id;

/// A press alone lays a dot: a stroke this long, in fractions of the scan.
const DOT: f64 = 1e-4;

/// The photo with a stroke through `points` on the scan of `scan` pixels, its brush `radius` full-resolution pixels.
fn painted(s: &PipelineSettings, mut points: Vec<Point>, radius: f64, scan: (f64, f64)) -> Option<PipelineSettings> {
    let last = *points.last()?;
    if points.len() == 1 {
        points.push(Point::new(last.x + DOT, last.y));
    }
    let stroke = Correction { id: Id::new(), stroke: points, radius, gesture: None };
    let mut next = s.clone();
    next.corrections.extend(stroke.split(scan));
    Some(next)
}

impl Studio {
    /// A stroke through `points` on a scan of `scan` pixels, laid as one step.
    pub fn paint(&mut self, points: Vec<Point>, scan: (f64, f64), cx: &mut Context<Self>) {
        if let Some(next) = painted(self.settings(), points, self.prefs.brush, scan) {
            self.command(Command::Write(Box::new(next)), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oni_settings::ConversionMode;

    #[test]
    fn a_stroke_lays_its_corrections_on_the_scan_and_a_press_a_dot() {
        let s = PipelineSettings::rest(ConversionMode::Negative, true);
        let scan = (6000.0, 4000.0);
        let next = painted(&s, vec![Point::new(0.4, 0.6)], 12.0, scan).expect("a dot");
        assert_eq!(next.corrections.len(), s.corrections.len() + 1);
        let c = next.corrections.last().expect("a correction");
        assert_eq!((c.stroke.len(), c.radius), (2, 12.0));
        assert!((c.stroke[0].x - 0.4).abs() < 1e-9 && (c.stroke[0].y - 0.6).abs() < 1e-9);
        // A stroke across a fifth of the scan spans far more than a patch covers: it is cut into parts of one gesture.
        let long = (0..=200).map(|i| Point::new(0.3 + f64::from(i) * 0.001, 0.5)).collect();
        let cut = painted(&s, long, 12.0, scan).expect("a stroke");
        let parts = &cut.corrections[s.corrections.len()..];
        assert!(parts.len() > 3 && parts.iter().all(|p| p.gesture.is_some() && p.gesture == parts[0].gesture));
        // Twin: a gesture with no point on the photo lays nothing.
        assert!(painted(&s, Vec::new(), 12.0, scan).is_none());
    }
}
