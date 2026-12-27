//! The open photo as a gesture on its dust reads it, and the defects known on it.

use super::Found;
use crate::roll::Window;
use crate::{Done, State};
use oni_engine::render::Negative;
use oni_settings::PipelineSettings;
use oni_settings::cg::Point;
use oni_settings::frame::Correction;
use oni_settings::geometry::Placing;
use oni_settings::id::Id;
use std::collections::HashSet;

/// A defect of the open photo with the corrections that take it away.
pub(super) struct Known {
    pub parts: Vec<Correction>,
    pub gone: bool,
}

impl Known {
    pub fn id(&self) -> String {
        self.parts.first().map(|c| c.id.to_string()).unwrap_or_default()
    }
}

/// The open photo as a gesture on its dust reads it.
pub(super) struct Open {
    pub path: String,
    pub settings: PipelineSettings,
    /// The scan's own size, whose pixels a correction's radius counts.
    pub full: (f64, f64),
    /// The picture shown, its film's edge included, and where the photo lies on it, in fractions.
    pub shown: (f64, f64),
    photo: [f64; 4],
    pub placing: Placing,
}

impl Open {
    pub fn of(st: &mut State) -> Done<Open> {
        let (path, settings) = (st.path()?, st.settings().clone());
        let negative = st.negative()?;
        Ok(Self::on(path, settings, &negative))
    }

    pub fn on(path: String, settings: PipelineSettings, negative: &Negative) -> Open {
        let (full, shown) = (negative.full(), negative.shown(&settings));
        let placing = settings.placing(full);
        let photo = oni_engine::render::photo_in(full, &settings);
        Open { path, settings, full, shown, photo, placing }
    }

    /// The point `x`, `y` of the picture shown on the photo itself, as is `reach`, in fractions of their widths.
    pub fn on_photo(&self, (x, y): (f64, f64), reach: f64) -> ((f64, f64), f64) {
        let [px, py, w, h] = self.photo;
        (((x - px) / w, (y - py) / h), reach / w)
    }

    /// Where `parts`, one speck's or one stroke's, lie on the picture shown.
    pub fn bounds(&self, parts: &[Correction]) -> Window {
        let [x, y, w, h] = self.photo;
        let on_shown = |p: Point| Point { x: x + p.x * w, y: y + p.y * h };
        let edges = parts.iter().flat_map(|c| {
            let by = (c.radius / self.shown.0, c.radius / self.shown.1);
            c.stroke.iter().map(move |p| (on_shown(self.placing.on_frame(*p)), by))
        });
        let b = edges.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, (p, by)| [b[0].min(p.x - by.0), b[1].min(p.y - by.1), b[2].max(p.x + by.0), b[3].max(p.y + by.1)]);
        Window { x: b[0], y: b[1], width: b[2] - b[0], height: b[3] - b[1] }
    }

    /// The corrections laid, each with those its gesture laid touching it: what one tap takes back.
    pub fn laid(&self) -> Vec<Vec<Correction>> {
        let mut out: Vec<Vec<Correction>> = Vec::new();
        for c in self.settings.corrections.iter().filter(|c| !c.stroke.is_empty()) {
            let joins = |group: &Vec<Correction>| group.iter().any(|o| c.gesture.is_some() && o.gesture == c.gesture && self.meet(o, c));
            match out.iter_mut().rev().find(|group| joins(group)) {
                Some(group) => group.push(c.clone()),
                None => out.push(vec![c.clone()]),
            }
        }
        out
    }

    /// Whether two strokes cover each other's ground somewhere.
    pub fn meet(&self, a: &Correction, b: &Correction) -> bool {
        let px = |p: &Point| (p.x * self.full.0, p.y * self.full.1);
        a.stroke.iter().any(|p| b.stroke.iter().any(|q| (px(p).0 - px(q).0).hypot(px(p).1 - px(q).1) <= a.radius.max(b.radius)))
    }

    /// The defects of the photo: those of `found`, then the places corrected that are none of them. One a longer stroke
    /// has since covered is that stroke's.
    pub fn known(&self, found: Option<&Found>) -> Vec<Known> {
        let laid: HashSet<Id> = self.settings.corrections.iter().map(|c| c.id).collect();
        let covered = |parts: &[Correction]| parts.iter().all(|p| self.settings.corrections.iter().any(|c| self.meet(c, p)));
        let own = |parts: &[Correction]| parts.iter().any(|c| laid.contains(&c.id));
        let specks = found.map_or(&[][..], |f| &f.specks);
        let known = specks.iter().filter(|p| own(p) || !covered(p)).map(|p| Known { parts: p.clone(), gone: own(p) });
        let ids: HashSet<Id> = specks.iter().flatten().map(|c| c.id).collect();
        let others = self.laid().into_iter().filter(|p| p.iter().all(|c| !ids.contains(&c.id))).map(|parts| Known { parts, gone: true });
        let seen = |w: Window| w.x < 1.0 && w.y < 1.0 && w.x + w.width > 0.0 && w.y + w.height > 0.0;
        known.chain(others).filter(|k| seen(self.bounds(&k.parts))).collect()
    }

    /// How far `window` lies from the point `x`, `y` of the picture, in fractions of its width; 0 inside.
    pub fn away(&self, window: &Window, (x, y): (f64, f64)) -> f64 {
        let off = |at: f64, from: f64, side: f64| (from - at).max(at - from - side).max(0.0);
        off(x, window.x, window.width).hypot(off(y, window.y, window.height) * self.shown.1 / self.shown.0)
    }

    /// The nearest of `known` within `reach` of the point.
    pub fn nearest<'a>(&self, known: impl Iterator<Item = &'a Known>, at: (f64, f64), reach: f64) -> Option<&'a Known> {
        let away = known.map(|k| (k, self.away(&self.bounds(&k.parts), at)));
        away.filter(|(_, d)| *d <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(k, _)| k)
    }

    /// The brush `brush` wide on the picture, as a correction's radius.
    pub fn radius(&self, brush: f64) -> f64 {
        (brush * self.shown.0).clamp(Correction::RADIUS_RANGE.0, Correction::RADIUS_RANGE.1)
    }

    /// A stroke through `points` of the picture, as corrections on the scan.
    pub fn stroke(&self, points: &[(f64, f64)], brush: f64) -> Vec<Correction> {
        let on_scan = |&at: &(f64, f64)| {
            let ((x, y), _) = self.on_photo(at, 0.0);
            self.placing.on_scan(Point { x, y })
        };
        let mut stroke: Vec<Point> = points.iter().map(on_scan).collect();
        // A stroke holds two points at least: a press alone is a dot.
        if let [p] = stroke[..] {
            stroke.push(Point { x: p.x + 1e-4, ..p });
        }
        Correction { radius: self.radius(brush), ..Correction::new(stroke) }.split(self.full)
    }
}
