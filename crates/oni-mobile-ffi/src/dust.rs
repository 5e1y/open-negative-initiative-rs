//! Dust and scratches under the finger: the specks found on the open photo, taken away with the hand's agreement, and
//! the corrections the desktop keeps, so a photo dusted on one opens clean on the other.

use crate::roll::{Photo, Window};
use crate::screen::Square;
use crate::{Core, Done, Picture, State, failed};
use oni_core::command::Command;
use oni_engine::render::{Negative, Reading};
use oni_measure::dust::{self, Limits};
use oni_settings::PipelineSettings;
use oni_settings::cg::Point;
use oni_settings::frame::Correction;
use oni_settings::geometry::Placing;
use oni_settings::id::Id;
use std::collections::HashSet;

/// What a search for the speck under a finger reads past the finger's reach, in the pixels read: a hair's length.
const PAST: f64 = 160.0;

/// What Compare's reference is made without where it leaves out the dust's corrections alone.
pub(crate) const KEY: &str = "dust";
/// The bands a search reads the photo in, each told as it lands.
const BANDS: usize = 8;
/// How much wider than a defect its picture is, and the least it shows, in full-resolution pixels.
const PICTURE: (f64, f64) = (1.9, 56.0);

/// A defect of the open photo: one the search found, or a place the hand corrected.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Spot {
    /// The same whether it is there or taken away.
    pub id: String,
    /// Where it lies, in fractions of the picture shown.
    pub at: Window,
    /// Taken away.
    pub gone: bool,
    /// Taken away, and the photo drawn without it, or as near as it will be.
    pub healed: bool,
}

/// The dust of the open photo.
#[derive(uniffi::Record, Clone, Debug, Default, PartialEq)]
pub struct Dust {
    /// Whether `find_dust` has read this photo as it stands.
    pub searched: bool,
    /// The defects found, the photo's left first, then the other places corrected.
    pub spots: Vec<Spot>,
    /// The widest brush's radius, in fractions of the picture's width.
    pub widest: f64,
}

/// A search under way.
#[derive(uniffi::Record, Clone, Debug, Default, PartialEq)]
pub struct DustSearch {
    /// The share of the photo searched, from its left; none while it is still being decoded.
    pub share: Option<f32>,
    /// The defects found so far.
    pub spots: Vec<Spot>,
}

/// What a tap or a stroke met.
#[derive(uniffi::Record)]
pub struct Touched {
    pub photo: Photo,
    /// The defect under it, none where nothing stands.
    pub spot: Option<Spot>,
    /// It has just been taken away; else it already was.
    pub taken: bool,
}

/// A defect seen close, as it was scanned.
#[derive(uniffi::Record)]
pub struct SpotPicture {
    pub picture: Picture,
    /// The part of the picture shown it is taken from.
    pub at: Window,
}

/// The dust read on the photo at `path` through `limits`, each speck as the corrections that take it away.
pub(crate) struct Found {
    path: String,
    limits: Limits,
    specks: Vec<Vec<Correction>>,
}

/// The search under way, and the ticket of the last one asked, which ends those before it.
#[derive(Default)]
pub(crate) struct Seeking {
    ticket: u64,
    told: Option<DustSearch>,
}

/// A defect of the open photo with the corrections that take it away.
struct Known {
    parts: Vec<Correction>,
    gone: bool,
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

    /// The defects of the photo: those of `found`, then the places corrected that are none of them. One a longer stroke
    /// has since covered is that stroke's.
    fn known(&self, found: Option<&Found>) -> Vec<Known> {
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
    fn away(&self, window: &Window, (x, y): (f64, f64)) -> f64 {
        let off = |at: f64, from: f64, side: f64| (from - at).max(at - from - side).max(0.0);
        off(x, window.x, window.width).hypot(off(y, window.y, window.height) * self.shown.1 / self.shown.0)
    }

    /// The nearest of `known` within `reach` of the point.
    fn nearest<'a>(&self, known: impl Iterator<Item = &'a Known>, at: (f64, f64), reach: f64) -> Option<&'a Known> {
        let away = known.map(|k| (k, self.away(&self.bounds(&k.parts), at)));
        away.filter(|(_, d)| *d <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(k, _)| k)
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
        let (searched, known) = self.known_on(&open);
        Ok(Dust { searched, spots: known.iter().map(|k| self.spot(&open, k)).collect(), widest: Correction::RADIUS_RANGE.1 / open.shown.0 })
    }

    /// The open photo searched for its dust, and what stands then: a second or so, on the calling thread, the photo and its
    /// controls free meanwhile, `dust_search` telling how far it is. A digital photo's film holds none.
    pub fn find_dust(&self) -> Done<Dust> {
        let open = Open::of(&mut self.lock())?;
        if !self.known_on(&open).0 {
            let limits = Limits::of(&open.settings);
            let specks = if open.settings.mode.is_digital() { Vec::new() } else { self.searched(&open, &limits)? };
            *self.found.lock().unwrap_or_else(|e| e.into_inner()) = Some(Found { path: open.path.clone(), limits, specks });
        }
        // Each is ready to go by the time a hand agrees to it.
        let there = self.known_on(&open).1.into_iter().filter(|k| !k.gone).flat_map(|k| k.parts).collect();
        self.screens.heal_ahead(&open.path, there);
        self.dust()
    }

    /// The search `find_dust` runs, as far as it has gone; none while none does.
    pub fn dust_search(&self) -> Option<DustSearch> {
        self.seeking().told.clone()
    }

    /// The dust's tool put down: a search under way ends, and nothing more is made ready.
    pub fn leave_dust(&self) {
        let mut seeking = self.seeking();
        (seeking.ticket, seeking.told) = (seeking.ticket + 1, None);
        drop(seeking);
        self.screens.heal_ahead("", Vec::new());
    }

    /// The defects `ids` taken away as one step.
    pub fn remove_dust(&self, ids: Vec<String>) -> Done<Photo> {
        let mut st = self.lock();
        let open = Open::of(&mut st)?;
        let parts = self.known_on(&open).1.into_iter().filter(|k| !k.gone && ids.contains(&k.id())).flat_map(|k| k.parts).collect::<Vec<_>>();
        self.corrected(st, open, |list| list.extend(parts))
    }

    /// The defect `id` given back as it was scanned; it stays among those known.
    pub fn restore_dust(&self, id: String) -> Done<Photo> {
        let mut st = self.lock();
        let open = Open::of(&mut st)?;
        let known = self.known_on(&open).1.into_iter().find(|k| k.gone && k.id() == id);
        let gone: HashSet<Id> = known.iter().flat_map(|k| k.parts.iter().map(|c| c.id)).collect();
        if let (Some(k), Some(found)) = (known, self.found.lock().unwrap_or_else(|e| e.into_inner()).as_mut().filter(|f| f.path == open.path))
            && !found.specks.iter().flatten().any(|c| gone.contains(&c.id))
        {
            found.specks.push(k.parts);
        }
        self.corrected(st, open, |list| list.retain(|c| !gone.contains(&c.id)))
    }

    /// A tap at `x`, `y`, fractions of the picture shown: the defect found or seen within `reach` of it, in fractions of its
    /// width, is taken away; one already gone is told, and nothing is healed where nothing stands.
    pub fn touch_dust(&self, x: f64, y: f64, reach: f64) -> Done<Touched> {
        let open = Open::of(&mut self.lock())?;
        let known = self.known_on(&open).1;
        let gone = |reach: f64| open.nearest(known.iter().filter(|k| k.gone), (x, y), reach);
        let there = || open.nearest(known.iter().filter(|k| !k.gone), (x, y), reach).map(|k| k.parts.clone());
        let (met, parts) = match gone(0.0) {
            Some(k) => (Some(k), None),
            // Searched with the photo free, as the finger's next move may already draw.
            None => match there().map_or_else(|| self.speck_at(&open, (x, y), reach), |p| Ok(Some(p)))? {
                // The scan holds still what is already healed on the photo.
                Some(p) if !p.iter().all(|c| open.settings.corrections.iter().any(|o| open.meet(o, c))) => (None, Some(p)),
                _ => (gone(reach), None),
            },
        };
        let mut st = self.lock();
        let now = Open::of(&mut st)?;
        // A photo turned meanwhile keeps its dust.
        let Some(parts) = parts.filter(|_| now.path == open.path) else {
            let spot = met.filter(|_| now.path == open.path).map(|k| self.spot(&open, k));
            return Ok(Touched { photo: st.photo()?, spot, taken: false });
        };
        self.taken(st, now, parts)
    }

    /// What lies under a finger's stroke healed: `points` are its places on the picture shown, x then y, `brush` its radius
    /// in fractions of the width.
    pub fn paint_dust(&self, points: Vec<f64>, brush: f64) -> Done<Touched> {
        let mut st = self.lock();
        let open = Open::of(&mut st)?;
        let points: Vec<(f64, f64)> = points.chunks_exact(2).map(|p| (p[0], p[1])).collect();
        if points.is_empty() {
            return Ok(Touched { photo: st.photo()?, spot: None, taken: false });
        }
        let parts = open.stroke(&points, brush);
        self.taken(st, open, parts)
    }

    /// The defect `id` seen close as it was scanned, a square of `side` pixels, whether it is gone or not; none once the
    /// photo no longer holds it.
    pub fn spot_picture(&self, id: String, side: u32) -> Done<Option<SpotPicture>> {
        let (open, negative) = {
            let mut st = self.lock();
            (Open::of(&mut st)?, st.negative()?)
        };
        let told = self.seeking().told.as_ref().and_then(|s| s.spots.iter().find(|s| s.id == id).map(|s| s.at));
        let Some(b) = told.or_else(|| self.known_on(&open).1.iter().find(|k| k.id() == id).map(|k| open.bounds(&k.parts))) else { return Ok(None) };
        let (w, h) = open.shown;
        let across = (PICTURE.0 * (b.width * w).max(b.height * h)).max(PICTURE.1).min(w.min(h));
        let (half_w, half_h) = (across / w / 2.0, across / h / 2.0);
        let (x, y) = ((b.x + b.width / 2.0).clamp(half_w, 1.0 - half_w), (b.y + b.height / 2.0).clamp(half_h, 1.0 - half_h));
        let settings = PipelineSettings { corrections: Vec::new(), ..open.settings.clone() };
        let (scan, _) = self.scan(&open)?;
        let square = Square { x, y, scale: f64::from(side) / across, side };
        let (source, placed) = self.apart.lock()?.magnified(&negative, &settings, &square.view(open.shown, Some(scan)))?;
        let picture = self.square(&source, placed, side)?;
        Ok(Some(SpotPicture { picture, at: Window { x: x - half_w, y: y - half_h, width: 2.0 * half_w, height: 2.0 * half_h } }))
    }

    /// Waits until the corrections laid so far are on the frames asked, so what the finger drew over them may go.
    pub fn await_healed(&self) {
        self.screens.healed();
    }
}

impl Known {
    fn id(&self) -> String {
        self.parts.first().map(|c| c.id.to_string()).unwrap_or_default()
    }
}

impl Core {
    fn seeking(&self) -> std::sync::MutexGuard<'_, Seeking> {
        self.seeking.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether `open` was searched as it stands, and its defects.
    fn known_on(&self, open: &Open) -> (bool, Vec<Known>) {
        let found = self.found.lock().unwrap_or_else(|e| e.into_inner());
        let found = found.as_ref().filter(|f| f.path == open.path && f.limits == Limits::of(&open.settings));
        (found.is_some(), open.known(found))
    }

    fn spot(&self, open: &Open, k: &Known) -> Spot {
        Spot { id: k.id(), at: open.bounds(&k.parts), gone: k.gone, healed: k.gone && self.screens.settled(&open.settings, &k.parts) }
    }

    /// `parts`, one defect's, laid as one step and told.
    fn taken(&self, st: std::sync::MutexGuard<'_, State>, open: Open, parts: Vec<Correction>) -> Done<Touched> {
        let known = Known { parts, gone: true };
        let spot = self.spot(&open, &known);
        let photo = self.corrected(st, open, |list| list.extend(known.parts))?;
        Ok(Touched { photo, spot: Some(spot), taken: true })
    }

    /// The half decode of `open` and the scale it stands at; refused once another photo is open.
    fn scan(&self, open: &Open) -> Done<(oni_graph::Source, f64)> {
        let wanted = || self.lock().path().is_ok_and(|p| p == open.path);
        let scan = self.screens.wholes.of(&open.path, &Reading::of(&open.settings), wanted)?.ok_or_else(|| failed(oni_i18n::tr("Another photo was asked.")))?;
        let at = (f64::from(scan.extent().w) / open.full.0).min(1.0);
        Ok((scan, at))
    }

    /// Every speck of `open`, read band after band on the engine apart so the screen's frames never wait on it, each told
    /// as it is found; refused once another search is asked or the tool is put down.
    fn searched(&self, open: &Open, limits: &Limits) -> Done<Vec<Vec<Correction>>> {
        let ticket = {
            let mut seeking = self.seeking();
            (seeking.ticket, seeking.told) = (seeking.ticket + 1, Some(DustSearch::default()));
            seeking.ticket
        };
        let specks = self.in_bands(open, limits, ticket);
        let mut seeking = self.seeking();
        if seeking.ticket == ticket {
            seeking.told = None;
        }
        specks
    }

    fn in_bands(&self, open: &Open, limits: &Limits, ticket: u64) -> Done<Vec<Vec<Correction>>> {
        let (scan, at) = self.scan(open)?;
        // One gesture's, so no patch is copied from a speck still there.
        let gesture = Some(Id::new());
        let mut search: Option<dust::Search> = None;
        let mut specks: Vec<(dust::Speck, Vec<Correction>)> = Vec::new();
        for band in 0..BANDS {
            let edge = |side: u32, band: usize| (side as usize * band / BANDS) as u32;
            let framed = self.apart.lock()?.framed_region((&scan, at), &open.settings, |e| oni_graph::Rect::new(e.x + edge(e.w, band) as i32, e.y, edge(e.w, band + 1) - edge(e.w, band), e.h))?;
            let (w, h) = framed.frame;
            let search = search.get_or_insert_with(|| dust::Search::new(w, h, *limits));
            search.band(framed.width, &framed.pixels);
            // A speck told keeps its corrections, so what stands for it on the screen stays its own.
            specks = search
                .dust()
                .into_iter()
                .map(|s| match specks.iter().find(|(known, _)| known.bounds == s.bounds) {
                    Some(known) => known.clone(),
                    None => (s.clone(), dust::corrections_on(&[s], w, h, at, &open.placing).into_iter().map(|c| Correction { gesture, ..c }).collect()),
                })
                .collect();
            let mut seeking = self.seeking();
            if seeking.ticket != ticket {
                return Err(failed(oni_i18n::tr("Another photo was asked.")));
            }
            let spots = specks.iter().map(|(_, parts)| Known { parts: parts.clone(), gone: false }).map(|k| Spot { id: k.id(), at: open.bounds(&k.parts), gone: false, healed: false });
            seeking.told = Some(DustSearch { share: Some(search.share()), spots: spots.collect() });
        }
        Ok(specks.into_iter().map(|(_, parts)| parts).collect())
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
