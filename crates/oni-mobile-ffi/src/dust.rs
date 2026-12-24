//! Dust and scratches under the finger: the specks found on the open photo, taken away one at a time or all at once, and
//! the corrections the desktop keeps, so a photo dusted on one opens clean on the other.

use crate::roll::{Photo, Window};
use crate::{Core, Done, State, failed};
use oni_core::command::Command;
use oni_engine::render::{Negative, Reading};
use oni_measure::dust::{self, Limits};
use oni_settings::PipelineSettings;
use oni_settings::cg::Point;
use oni_settings::frame::Correction;
use oni_settings::geometry::Placing;
use oni_settings::id::Id;

/// What a search for the speck under a finger reads past the finger's reach, in the pixels read: a hair's length.
const PAST: f64 = 160.0;

/// The dust of the open photo, in fractions of the picture shown.
#[derive(uniffi::Record, Clone, Debug, Default, PartialEq)]
pub struct Dust {
    /// The specks found and still there; none before `find_dust` has read this photo.
    pub found: Option<Vec<Window>>,
    /// The places corrected.
    pub laid: Vec<Window>,
    /// The widest brush's radius, in fractions of the picture's width.
    pub widest: f64,
}

/// What a tap did.
#[derive(uniffi::Record)]
pub struct Touched {
    pub photo: Photo,
    /// A corrected place was given back as it was scanned, instead of a speck taken away.
    pub restored: bool,
}

/// The dust read on the photo at `path` through `limits`, each speck as the corrections that take it away.
pub(crate) struct Found {
    path: String,
    limits: Limits,
    specks: Vec<Vec<Correction>>,
}

/// The open photo as a gesture on its dust reads it.
struct Open {
    path: String,
    settings: PipelineSettings,
    /// The scan's own size, whose pixels a correction's radius counts.
    full: (f64, f64),
    shown: (f64, f64),
    placing: Placing,
}

impl Open {
    fn of(st: &mut State) -> Done<Open> {
        let (path, settings) = (st.path()?, st.settings().clone());
        let negative = st.negative()?;
        Ok(Self::on(path, settings, &negative))
    }

    fn on(path: String, settings: PipelineSettings, negative: &Negative) -> Open {
        let (full, shown) = (negative.full(), negative.shown(&settings));
        let placing = settings.placing(full);
        Open { path, settings, full, shown, placing }
    }

    /// Where `parts`, one speck's or one stroke's, lie on the picture shown.
    fn bounds(&self, parts: &[Correction]) -> Window {
        let edges = parts.iter().flat_map(|c| {
            let by = (c.radius / self.shown.0, c.radius / self.shown.1);
            c.stroke.iter().map(move |p| (self.placing.on_frame(*p), by))
        });
        let b = edges.fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, (p, by)| [b[0].min(p.x - by.0), b[1].min(p.y - by.1), b[2].max(p.x + by.0), b[3].max(p.y + by.1)]);
        Window { x: b[0], y: b[1], width: b[2] - b[0], height: b[3] - b[1] }
    }

    /// The corrections laid, each with those its gesture laid touching it: what one tap takes back.
    fn laid(&self) -> Vec<Vec<Correction>> {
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
    fn meet(&self, a: &Correction, b: &Correction) -> bool {
        let px = |p: &Point| (p.x * self.full.0, p.y * self.full.1);
        a.stroke.iter().any(|p| b.stroke.iter().any(|q| (px(p).0 - px(q).0).hypot(px(p).1 - px(q).1) <= a.radius.max(b.radius)))
    }

    /// The specks of `found` no correction laid since covers.
    fn left<'a>(&self, found: &'a Found) -> Vec<&'a Vec<Correction>> {
        let covered = |parts: &Vec<Correction>| parts.iter().all(|p| self.settings.corrections.iter().any(|c| self.meet(c, p)));
        found.specks.iter().filter(|parts| !covered(parts)).collect()
    }

    /// How far `window` lies from the point `x`, `y` of the picture, in fractions of its width; 0 inside.
    fn away(&self, window: &Window, (x, y): (f64, f64)) -> f64 {
        let off = |at: f64, from: f64, side: f64| (from - at).max(at - from - side).max(0.0);
        off(x, window.x, window.width).hypot(off(y, window.y, window.height) * self.shown.1 / self.shown.0)
    }

    /// The index of the nearest of `parts` within `reach` of the point.
    fn nearest(&self, parts: &[&Vec<Correction>], at: (f64, f64), reach: f64) -> Option<usize> {
        let away = parts.iter().map(|p| self.away(&self.bounds(p), at)).enumerate();
        away.filter(|(_, d)| *d <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    /// The brush `brush` wide on the picture, as a correction's radius.
    fn radius(&self, brush: f64) -> f64 {
        (brush * self.shown.0).clamp(Correction::RADIUS_RANGE.0, Correction::RADIUS_RANGE.1)
    }

    /// A stroke through `points` of the picture, as corrections on the scan.
    fn stroke(&self, points: &[(f64, f64)], brush: f64) -> Vec<Correction> {
        let mut stroke: Vec<Point> = points.iter().map(|&(x, y)| self.placing.on_scan(Point { x, y })).collect();
        // A stroke holds two points at least: a press alone is a dot.
        if let [p] = stroke[..] {
            stroke.push(Point { x: p.x + 1e-4, ..p });
        }
        Correction { radius: self.radius(brush), ..Correction::new(stroke) }.split(self.full)
    }
}

#[uniffi::export]
impl Core {
    /// The open photo's dust as it stands, nothing read.
    pub fn dust(&self) -> Done<Dust> {
        let open = Open::of(&mut self.lock())?;
        let found = self.found_on(&open, |found| open.left(found).into_iter().map(|p| open.bounds(p)).collect());
        Ok(Dust { found, laid: open.laid().iter().map(|p| open.bounds(p)).collect(), widest: Correction::RADIUS_RANGE.1 / open.shown.0 })
    }

    /// The open photo read for its dust, and what stands then: a second or so, on the calling thread, the photo and its
    /// controls free meanwhile. A digital photo's film holds none.
    pub fn find_dust(&self) -> Done<Dust> {
        let open = Open::of(&mut self.lock())?;
        if self.found_on(&open, |_| ()).is_none() {
            let limits = Limits::of(&open.settings);
            let specks = if open.settings.mode.is_digital() { Vec::new() } else { self.specks(&open, &limits)? };
            *self.found.lock().unwrap_or_else(|e| e.into_inner()) = Some(Found { path: open.path, limits, specks });
        }
        self.dust()
    }

    /// Every speck found taken away as one step.
    pub fn remove_dust(&self) -> Done<Photo> {
        let mut st = self.lock();
        let open = Open::of(&mut st)?;
        // One gesture's, so no patch is copied from a speck still there.
        let gesture = Some(Id::new());
        let all = self.found_on(&open, |found| open.left(found).into_iter().flatten().map(|c| Correction { id: Id::new(), gesture, ..c.clone() }).collect::<Vec<_>>());
        self.corrected(st, open, |list| list.extend(all.unwrap_or_default()))
    }

    /// A tap at `x`, `y`, fractions of the picture shown: a corrected place under it is given back, else the speck found or
    /// seen within `reach` of it is taken away, else a dot `brush` in radius is healed there, both in fractions of the width.
    pub fn touch_dust(&self, x: f64, y: f64, reach: f64, brush: f64) -> Done<Touched> {
        let open = Open::of(&mut self.lock())?;
        let laid = open.laid();
        let under = open.nearest(&laid.iter().collect::<Vec<_>>(), (x, y), 0.0);
        let parts = match under {
            Some(_) => None,
            None => Some(self.found_on(&open, |found| { let left = open.left(found); open.nearest(&left, (x, y), reach).map(|i| left[i].clone()) }).flatten()),
        };
        // Searched with the photo free, as the finger's next move may already draw.
        let parts = match parts {
            Some(None) => Some(self.speck_at(&open, (x, y), reach)?.unwrap_or_else(|| open.stroke(&[(x, y)], brush))),
            Some(found) => found,
            None => None,
        };
        let restored = parts.is_none();
        let mut st = self.lock();
        // A photo turned meanwhile keeps its dust.
        if st.path()? != open.path {
            return Ok(Touched { photo: st.photo()?, restored: false });
        }
        let now = Open::of(&mut st)?;
        let photo = self.corrected(st, now, |list| match (parts, under) {
            (Some(parts), _) => list.extend(parts.into_iter().map(|c| Correction { id: Id::new(), ..c })),
            (None, Some(i)) => list.retain(|c| laid[i].iter().all(|gone| gone.id != c.id)),
            (None, None) => {}
        })?;
        Ok(Touched { photo, restored })
    }

    /// What lies under a finger's stroke healed: `points` are its places on the picture shown, x then y, `brush` its radius.
    pub fn paint_dust(&self, points: Vec<f64>, brush: f64) -> Done<Photo> {
        let mut st = self.lock();
        let open = Open::of(&mut st)?;
        let points: Vec<(f64, f64)> = points.chunks_exact(2).map(|p| (p[0], p[1])).collect();
        let parts = if points.is_empty() { Vec::new() } else { open.stroke(&points, brush) };
        self.corrected(st, open, |list| list.extend(parts))
    }

    /// Waits until the corrections laid so far are on the frames asked, so what the finger drew over them may go.
    pub fn await_healed(&self) {
        self.screens.healed();
    }
}

impl Core {
    /// `read` on the dust found on `open`, none when none was read on it as it stands.
    fn found_on<T>(&self, open: &Open, read: impl FnOnce(&Found) -> T) -> Option<T> {
        let found = self.found.lock().unwrap_or_else(|e| e.into_inner());
        found.as_ref().filter(|f| f.path == open.path && f.limits == Limits::of(&open.settings)).map(read)
    }

    /// The half decode of `open` and the scale it stands at; refused once another photo is open.
    fn scan(&self, open: &Open) -> Done<(oni_graph::Source, f64)> {
        let wanted = || self.lock().path().is_ok_and(|p| p == open.path);
        let scan = self.screens.wholes.of(&open.path, &Reading::of(&open.settings), wanted)?.ok_or_else(|| failed(oni_i18n::tr("Another photo was asked.")))?;
        let at = (f64::from(scan.extent().w) / open.full.0).min(1.0);
        Ok((scan, at))
    }

    /// Every speck of `open`, read on the engine apart so the screen's frames never wait on it.
    fn specks(&self, open: &Open, limits: &Limits) -> Done<Vec<Vec<Correction>>> {
        let (scan, at) = self.scan(open)?;
        let framed = self.apart.lock()?.framed_region((&scan, at), &open.settings, |e| e)?;
        let (w, h) = framed.frame;
        let specks = dust::proposed(&framed.pixels, w, limits);
        Ok(specks.iter().map(|s| dust::corrections_on(&[s], w, h, at, &open.placing)).collect())
    }

    /// The speck a tap at `x`, `y` means within `reach` of it, as the corrections that take it away.
    fn speck_at(&self, open: &Open, (x, y): (f64, f64), reach: f64) -> Done<Option<Vec<Correction>>> {
        let (scan, at) = self.scan(open)?;
        let limits = Limits::of(&open.settings);
        let framed = self.apart.lock()?.framed_region((&scan, at), &open.settings, |e| {
            let far = reach * f64::from(e.w) + PAST;
            let cut = |centre: f64, side: u32| {
                let (from, to) = ((centre * f64::from(side) - far).max(0.0) as u32, ((centre * f64::from(side) + far).max(1.0) as u32).min(side));
                (from.min(side - 1), to.max(from.min(side - 1) + 1))
            };
            let ((x0, x1), (y0, y1)) = (cut(x, e.w), cut(y, e.h));
            oni_graph::Rect::new(e.x + x0 as i32, e.y + y0 as i32, x1 - x0, y1 - y0)
        })?;
        let ((left, top), (w, h)) = (framed.at, framed.frame);
        let tap = (x * w as f64 - left as f64, y * h as f64 - top as f64);
        let speck = dust::touched(&framed.pixels, framed.width, &limits, tap, reach * w as f64);
        Ok(speck.map(|s| dust::corrections_on(&[&s.moved(left as u32, top as u32)], w, h, at, &open.placing)))
    }

    /// The open photo's corrections changed by `change` as one step, written and drawn.
    fn corrected(&self, mut st: std::sync::MutexGuard<'_, State>, open: Open, change: impl FnOnce(&mut Vec<Correction>)) -> Done<Photo> {
        let mut next = open.settings;
        change(&mut next.corrections);
        if next != *st.settings() {
            st.store.part();
            st.store.apply(Command::Write(Box::new(next)));
            st.store.flush();
        }
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }
}

#[cfg(test)]
mod tests;
