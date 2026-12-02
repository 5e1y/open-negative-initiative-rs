//! Scratches: a click on the photo looks for a long scratch there, Repair keeps its path, and the rows take one back.

use super::dedusting::{lay_picture, live};
use super::*;
use oni_measure::scratch::{self, Band, trace};
use oni_settings::cg::Point;
use oni_settings::frame::Scratch;

mod film;
mod sensitivity;

/// What the tool says above its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Said {
    #[default]
    Click,
    Reading,
    Found,
    Nothing,
    Already,
    Unread,
}

/// The tool on the open photo, which another photo starts again.
#[derive(Default)]
pub(in crate::app) struct Scratching {
    said: Said,
    /// The line followed from the last click, not repaired yet, and the light it lets through, which the slider answers.
    followed: Option<(Scratch, f64)>,
    /// How faint a line is shown, 0 to 1, kept across photos, and the slider's hand.
    sensitivity: f32,
    sensitivity_start: Option<f32>,
    sensitivity_pressed_at: Option<Instant>,
    /// A click waiting on the full resolution, in fractions of the scan.
    asked: Option<Point>,
    /// The searches asked: one that lands behind a later ask is dropped.
    ask: u64,
    /// The clear film's key pressed: the photo's next click picks it.
    armed: bool,
    /// The repaired scratch its row is under the hand for.
    shown: Option<oni_settings::id::Id>,
}

/// Two paths nearer than this across them, in pixels of the scan, are one scratch.
const SAME: f64 = 6.0;
/// How far off a scratch its lines are drawn: this many of the scan's pixels, and never nearer than so many points.
const BESIDE: (f64, f64) = (9.0, 5.0);

impl Ctl {
    pub(in crate::app) fn wire_scratches(me: &Rc<Ctl>, window: &MainWindow) {
        let s = window.global::<crate::Scratches>();
        let p = me.clone();
        s.on_repair(move || p.repair_scratch());
        Ctl::wire_scratch_sensitivity(me, &s);
        let p = me.clone();
        s.on_remove(move |row| p.remove_scratch(usize::try_from(row).unwrap_or(usize::MAX)));
        let p = me.clone();
        s.on_shown(move |row| p.show_scratch(row));
        let p = me.clone();
        s.on_act(move |action| p.act(action));
        let p = me.clone();
        s.on_film_toggled(move || p.clear_film_toggled());
        let p = me.clone();
        window.global::<Canvas>().on_scratch_clicked(move |x, y| p.scratch_clicked(f64::from(x), f64::from(y)));
    }

    /// The Scratches pane open on a photo in the editor: a click on the canvas looks for one.
    pub(super) fn scratching(&self) -> bool {
        let Some(w) = self.window() else { return false };
        !w.global::<App>().get_gallery() && w.global::<PanelState>().get_tab() == crate::PanelTab::Scratches && self.state.borrow().frame.is_some() && !self.together_shown()
    }

    /// What the tool says, its lines on the canvas and its rows, from the open frame.
    pub(super) fn publish_scratches(&self, w: &MainWindow) {
        let (c, g) = (w.global::<Canvas>(), w.global::<crate::Scratches>());
        if !self.scratching() {
            // Left, the tool forgets what it found: nothing of it was kept.
            self.state.borrow_mut().scratching.leave();
            c.set_scratching(false);
            return;
        }
        {
            let mut s = self.state.borrow_mut();
            if s.scratching.asked.is_some() && s.open_path().is_some_and(|p| s.full_failed.contains(p)) {
                (s.scratching.asked, s.scratching.said) = (None, Said::Unread);
            }
        }
        self.publish_clear_film(&g);
        let frame = self.image_frame(false);
        let (note, found, rows, lines, laid) = {
            let s = self.state.borrow();
            let settings = s.store.settings();
            let key = oni_pipeline::corrections::PatchKey::under(settings);
            let t = &s.scratching;
            let refused = refusal(settings);
            let note = refused.unwrap_or_else(|| t.words());
            let row = |(i, one): (usize, &Scratch)| crate::ScratchRow {
                label: tr!("Scratch {n}", n = i + 1).into(),
                failed: one.parts().any(|part| s.dust.unhealable.contains(&key(&part))),
                pending: one.parts().any(|part| !s.dust.patched.contains(&key(&part))),
            };
            let rows: Vec<crate::ScratchRow> = settings.scratches.iter().enumerate().map(row).collect();
            let shown = t.shown.and_then(|id| settings.scratches.iter().find(|one| one.id == id));
            let lines = match (shown.or(t.found()), frame, s.placing(), s.full_size()) {
                (Some(one), Some(f), Some(placing), Some(full)) => {
                    let points: Vec<(f64, f64)> = one.path.iter().map(|p| placing.on_frame(*p)).map(|p| (p.x, p.y)).collect();
                    beside(&points, f, (BESIDE.0 * f.2 / full.0.max(1.0)).max(BESIDE.1))
                }
                _ => String::new(),
            };
            (note, refused.is_none() && t.found().is_some(), rows, lines, (shown.is_some(), t.sensitivity))
        };
        let (laid, sensitivity) = laid;
        g.set_sensitivity(sensitivity);
        g.set_sensitivity_text(crate::fields::Readout::Percent.format(sensitivity).into());
        g.set_note(note.into());
        g.set_found(found);
        g.set_uncropped(self.state.borrow().store.settings().geometry.crop != oni_settings::cg::Rect::UNIT);
        if g.get_rows().iter().ne(rows.iter().cloned()) {
            g.set_rows(ModelRc::new(VecModel::from(rows)));
        }
        lay_picture(&c, frame);
        c.set_scratch_lines(lines.into());
        c.set_scratch_laid(laid);
        c.set_scratching(true);
        self.seek_asked();
    }

    /// A click on the photo: the scratch found before goes, and one is looked for there.
    fn scratch_clicked(self: &Rc<Self>, x: f64, y: f64) {
        let Some(f) = self.image_frame(false) else { return };
        let at = Point::new((x - f.0) / f.2, (y - f.1) / f.3);
        if !self.scratching() || !on_picture(at) {
            return;
        }
        {
            let mut s = self.state.borrow_mut();
            // No picture of this photo has landed yet: the click lies on none.
            let Some(at) = s.placed().and_then(|_| s.placing()).map(|p| p.on_scan(at)) else { return };
            // A straightened scan leaves corners of the whole view bare.
            if refusal(s.store.settings()).is_some() || !on_picture(at) {
                return;
            }
            let t = &mut s.scratching;
            t.ask += 1;
            (t.followed, t.said, t.asked) = (None, Said::Reading, Some(at));
        }
        // The search reads the whole decode: its landing publishes the tool, which then seeks.
        self.ensure_full();
        self.publish_dedust();
    }

    /// The click waiting, once the full resolution is there: searched off this thread, both ways across the scan.
    fn seek_asked(&self) {
        let (path, full, at, base, ask) = {
            let mut s = self.state.borrow_mut();
            let Some((path, full)) = s.frame.as_ref().and_then(|f| Some((f.path.clone(), f.full.clone()?))) else { return };
            let Some(base) = scratch::base::light(s.store.settings()) else { return };
            let Some(at) = s.scratching.asked.take() else { return };
            (path, full, at, base, s.scratching.ask)
        };
        let engine = self.engine.clone();
        std::thread::spawn(move || {
            let e = full.extent();
            let read = |window: [usize; 4]| engine.lock()?.scan_region(&full, window.map(|v| v as u32));
            let found = sought((e.w as usize, e.h as usize), at, read);
            with_shell(move |ctl| ctl.scratch_sought(&path, ask, found.map(|found| found.map(|(path, light)| (Scratch::new(path, base), light)))));
        });
    }

    fn scratch_sought(self: &Rc<Self>, path: &str, ask: u64, found: Result<Option<(Scratch, f64)>, String>) {
        if !self.scratching() {
            return;
        }
        {
            let mut s = self.state.borrow_mut();
            if s.frame_for(path).is_none() || s.scratching.ask != ask {
                return;
            }
            // A scan that could not be read says so, never that the film holds no scratch there.
            let found = match found {
                Ok(found) => found,
                Err(e) => {
                    crate::timing::line(&format!("scratch: the scan was not read: {e}"));
                    s.scratching.said = Said::Unread;
                    drop(s);
                    return self.publish_dedust();
                }
            };
            let size = s.negative().map(|n| n.full()).unwrap_or((1.0, 1.0));
            let already = found.as_ref().is_some_and(|(one, _)| s.store.settings().scratches.iter().any(|kept| same(one, kept, size)));
            let t = &mut s.scratching;
            t.said = if already { Said::Already } else if found.is_some() { Said::Found } else { Said::Nothing };
            t.followed = found.filter(|_| !already);
        }
        self.publish_dedust();
    }

    /// The scratch found kept on the photo, one undo step: the write asks the render, which makes its patches.
    fn repair_scratch(self: &Rc<Self>) {
        let next = {
            let mut s = self.state.borrow_mut();
            let Some(found) = s.scratching.found().cloned() else { return };
            s.scratching.followed = None;
            s.scratching.said = Said::Click;
            let Some(next) = keeping(s.store.settings(), found) else { return };
            next
        };
        self.write(Command::Write(Box::new(next)));
        self.publish_dedust();
    }

    /// A repair taken back, one undo step: its patches go from the cache, and from the engine off this thread.
    fn remove_scratch(self: &Rc<Self>, row: usize) {
        let held = self.state.borrow().store.settings().clone();
        let mut next = held.clone();
        if row >= next.scratches.len() {
            return;
        }
        let gone = next.scratches.remove(row);
        // Named under the settings that held it, the scratches before it included.
        let keys: Vec<_> = gone.parts().map(|part| oni_pipeline::corrections::PatchKey::of(&held, &part)).collect();
        for key in &keys {
            let _ = std::fs::remove_file(crate::patches::file(&crate::patches::caches(), *key));
        }
        {
            let mut s = self.state.borrow_mut();
            s.scratching.shown = None;
            s.dust.patched.retain(|k| !keys.contains(k));
            s.dust.unhealable.retain(|k| !keys.contains(k));
        }
        let engine = self.engine.clone();
        std::thread::spawn(move || {
            if let Ok(mut e) = engine.lock() {
                keys.into_iter().for_each(|key| e.forget_patch(key));
            }
        });
        self.write(Command::Write(Box::new(next)));
        self.publish_dedust();
    }

    /// The row under the hand, -1 for none: the canvas shows its scratch's lines.
    fn show_scratch(self: &Rc<Self>, row: i32) {
        let id = usize::try_from(row).ok().and_then(|r| self.state.borrow().store.settings().scratches.get(r).map(|one| one.id));
        if std::mem::replace(&mut self.state.borrow_mut().scratching.shown, id) != id {
            self.publish_dedust();
        }
    }
}

impl Scratching {
    /// The tool left, or its photo, or the way it is read: started again, the count of its searches going on, so one
    /// under way never answers a later click.
    pub(in crate::app) fn leave(&mut self) {
        let ask = self.ask + 1;
        *self = Scratching { ask, sensitivity: self.sensitivity, ..Scratching::default() };
    }
}

impl Scratching {
    fn words(&self) -> &'static str {
        match self.said {
            Said::Click => tr("Click a long scratch on the photo."),
            Said::Reading => tr("Looking for a scratch there…"),
            Said::Found if self.found().is_some() => tr("Check that the lines follow the scratch, then repair it."),
            Said::Found | Said::Nothing if self.sensitivity < 1.0 => tr("No scratch was found there. Click right on it, or raise Sensitivity."),
            Said::Found | Said::Nothing => tr("No scratch was found there, even at full Sensitivity. Click right on it."),
            Said::Already => tr("This scratch is already repaired."),
            Said::Unread => tr("Scratches are looked for at full size, and this photo could not be read at that size."),
        }
    }
}

/// Whether a place in fractions of a picture, or of the scan, lies on it.
fn on_picture(p: Point) -> bool {
    (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y)
}

/// Why no scratch of this photo can be repaired; none when one can.
fn refusal(s: &oni_settings::PipelineSettings) -> Option<&'static str> {
    if s.mode.is_digital() || s.mode.invert_flag() <= 0.5 {
        return Some(tr("Scratches are repaired on scanned negatives."));
    }
    scratch::base::light(s).is_none().then(|| tr("Pick the clear film first: a scratch is measured against it."))
}

/// `s` with the scratch `found` kept, measured against the base as it stands now: an undo may have moved it since.
fn keeping(s: &oni_settings::PipelineSettings, found: Scratch) -> Option<oni_settings::PipelineSettings> {
    let base = scratch::base::light(s)?;
    let mut next = s.clone();
    next.scratches.push(Scratch { base, ..found });
    Some(next)
}

/// The scratch through `at`, in fractions of a scan of `size` that `read` gives back by left, top, width and height: the
/// stronger of its paths along and across the scan, with its light however faint, read on green, the most lit; an
/// error where the scan could not be read.
fn sought(size: (usize, usize), at: Point, read: impl Fn([usize; 4]) -> Result<Vec<[f32; 4]>, String>) -> Result<Option<(Vec<Point>, f64)>, String> {
    let (w, h) = size;
    let (x, y) = (at.x * w as f64, at.y * h as f64);
    let reach = |middle: f64, of: usize| {
        let from = (middle as usize).saturating_sub(trace::HALF);
        (from, (middle as usize + trace::HALF + 1).min(of) - from)
    };
    let ((top, rows), (left, columns)) = (reach(y, h), reach(x, w));
    let least = trace::asked(1.0);
    let log = |p: &[f32; 4]| f64::from(p[1].max(1e-6)).ln();
    let pixels = read([0, top, w, rows])?;
    let along = trace::traced(&Band { width: w, log: pixels.iter().map(log).collect() }, x, y - top as f64 - 0.5, least);
    let pixels = read([left, 0, columns, h])?;
    let band = Band { width: h, log: (0..columns).flat_map(|c| pixels.iter().skip(c).step_by(columns).map(log)).collect() };
    let across = trace::traced(&band, y, x - left as f64 - 0.5, least);
    // A row counts from its middle, where the trace reads it.
    let on = |along: f64, across: f64, from: usize| (along, across + from as f64 + 0.5);
    let strength = |t: &Option<trace::Traced>| t.as_ref().map_or(0.0, |t| t.strength);
    let light = strength(&along).max(strength(&across));
    let points: Option<Vec<(f64, f64)>> = if strength(&along) >= strength(&across) {
        along.map(|t| t.points.into_iter().map(|(a, c)| on(a, c, top)).collect())
    } else {
        across.map(|t| t.points.into_iter().map(|(a, c)| on(a, c, left)).map(|(a, c)| (c, a)).collect())
    };
    Ok(points.map(|points| (points.into_iter().map(|(x, y)| Point::new(x / w as f64, y / h as f64)).collect(), light)))
}

/// Whether two scratches of a scan of `size` run in the same place: half of the points of one lie on the other.
fn same(one: &Scratch, other: &Scratch, size: (f64, f64)) -> bool {
    let pixels = |s: &Scratch| s.path.iter().map(|p| (p.x * size.0, p.y * size.1)).collect::<Vec<_>>();
    let (a, b) = (pixels(one), pixels(other));
    let off = |p: &(f64, f64)| b.windows(2).map(|w| distance(*p, w[0], w[1])).fold(f64::INFINITY, f64::min);
    !a.is_empty() && a.iter().filter(|p| off(p) < SAME).count() * 2 >= a.len()
}

fn distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// A line either side of a path on the picture `f`, `by` points off it, square to the way it runs as a whole.
fn beside(points: &[(f64, f64)], f: (f64, f64, f64, f64), by: f64) -> String {
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return String::new() };
    let (dx, dy) = ((last.0 - first.0) * f.2, (last.1 - first.1) * f.3);
    let length = dx.hypot(dy);
    if length <= 0.0 {
        return String::new();
    }
    let (ox, oy) = (-dy / length * by, dx / length * by);
    [1.0, -1.0].map(|side| live::traced(points, (f.0 + ox * side, f.1 + oy * side, f.2, f.3))).join(" ")
}

#[cfg(test)]
mod tests;
