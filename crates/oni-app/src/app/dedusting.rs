//! De-dust: the brush, its strokes, the patches and the corrections list on the canvas.

use super::*;

pub(super) mod live;
mod auto;
mod dust;
mod hands;
mod models;
mod originals;

pub(in crate::app) use dust::Dust;
use models::{held, same_row};

impl Ctl {
    // MARK: - De-dust

    /// The De-dust pane open on a photo in the editor: a drag on the canvas paints.
    pub(super) fn painting(&self) -> bool {
        let Some(w) = self.window() else { return false };
        !w.global::<App>().get_gallery() && w.global::<PanelState>().get_tab() == crate::PanelTab::Dedust && self.state.borrow().frame.is_some() && !self.together_shown()
    }

    /// The brush, the corrections' rows and the canvas's marks from the open frame; a stroke's
    /// moves skip it and grow the stroke's path alone.
    pub(super) fn publish_dedust(&self) {
        let Some(w) = self.window() else { return };
        self.publish_scratches(&w);
        let c = w.global::<Canvas>();
        // Tiles, marks and strokes show in De-dust alone: a notch or a zoom elsewhere builds none of them.
        if !self.painting() {
            // A stroke goes with its overlay, whose release Slint never sends once the overlay is gone.
            if let Some(f) = self.state.borrow_mut().frame.as_mut() {
                f.painting_stroke.clear();
            }
            c.set_painting(false);
            self.publish_found(None);
            c.set_space_held(false);
            return;
        }
        let frame = self.image_frame(false);
        type Shape = (Vec<(f64, f64)>, f64);
        let (rows, marks, radius, stroke, rendered, sources, lines, waiting) = {
            let mut s = self.state.borrow_mut();
            let corrections = s.store.settings().corrections.clone();
            for c in &corrections {
                if !s.dust.numbers.contains_key(&c.id) {
                    let n = s.dust.next_number;
                    s.dust.numbers.insert(c.id, n);
                    s.dust.next_number += 1;
                }
            }
            if let (Some(f), Some(open)) = (frame, s.frame.as_mut()) {
                open.painting_stroke.relaid(f);
            }
            if s.dust.shown.is_some_and(|id| !corrections.iter().any(|c| c.id == id)) {
                s.dust.shown = None;
            }
            let s = &*s;
            // A heal waiting on the frame's full-resolution build is already under way.
            let healing = s.healing() || s.open_path().is_some_and(|p| s.building_full.as_ref().is_some_and(|(b, ..)| b == p));
            let key = oni_pipeline::corrections::PatchKey::under(s.store.settings());
            let pending = |c: &oni_settings::frame::Correction| healing && !s.dust.patched.contains(&key(c)) && !s.dust.unhealable.contains(&key(c));
            // Every stroke and source as the canvas shows them, mapped once from the scan.
            let placing = s.placing();
            let on_frame = dust::on_frame(&corrections, |_| (0.0, 0.0), placing.as_ref());
            let copied = dust::on_frame(&corrections, |c| s.dust.sources.get(&c.id).copied().unwrap_or_default(), placing.as_ref());
            let rows: Vec<crate::CorrectionRow> = corrections
                .iter()
                .map(|c| crate::CorrectionRow {
                    label: s.dust.numbers.get(&c.id).map_or(tr("Correction").to_string(), |n| tr!("Correction {n}", n = n)).into(),
                    number: s.dust.numbers.get(&c.id).map_or(0, |&n| n as i32),
                    pending: pending(c),
                    fallback: s.dust.fallback.contains(&c.id),
                    original: originals::original(c.id),
                })
                .collect();
            // One correction shown alone, its source with it; else every marker and no source at all.
            let shown = |c: &oni_settings::frame::Correction| s.dust.shown.is_none_or(|id| id == c.id);
            let sourced = |c: &&oni_settings::frame::Correction| s.dust.shown == Some(c.id);
            let rendered = s.full_size();
            let marks: Vec<(f64, f64, f64, f64, usize)> = match (frame, rendered) {
                (Some(f), Some(r)) => on_frame
                    .iter()
                    .filter(|c| !c.stroke.is_empty() && shown(c))
                    .map(|c| {
                        let (x, y, wd, ht) = bounding(c, r);
                        (f.0 + x * f.2, f.1 + y * f.3, wd * f.2, ht * f.3, s.dust.numbers.get(&c.id).copied().unwrap_or(0))
                    })
                    .collect(),
                _ => Vec::new(),
            };
            // `correctionMarks`: the line from the stroke shown to its source, and a ring where it was copied from.
            let sources: Vec<(f64, f64, f64, f64, usize)> = match (frame, rendered) {
                (Some(f), Some(r)) => copied
                    .iter()
                    .filter(sourced)
                    .filter(|c| s.dust.sources.contains_key(&c.id))
                    .map(|c| {
                        let (x, y, wd, ht) = bounding(c, r);
                        (f.0 + x * f.2, f.1 + y * f.3, wd * f.2, ht * f.3, 0)
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let centre = |c: &oni_settings::frame::Correction| live::bounding_centre(c.stroke.iter().map(|p| (p.x, p.y)));
            let lines: Vec<((f64, f64), (f64, f64))> = on_frame
                .iter()
                .zip(&copied)
                .filter(|(c, _)| sourced(c) && s.dust.sources.contains_key(&c.id))
                .filter_map(|(c, from)| Some((centre(c)?, centre(from)?)))
                .collect();
            // A stroke stays painted until its patch lands, so the dust is never shown bare meanwhile.
            let waiting: Vec<Shape> = on_frame.iter().filter(|c| pending(c)).map(|c| (c.stroke.iter().map(|p| (p.x, p.y)).collect(), c.radius)).collect();
            let stroke = s.frame.as_ref().map(|f| SharedString::from(f.painting_stroke.commands())).unwrap_or_default();
            (rows, marks, s.brush, stroke, rendered, sources, lines, waiting)
        };
        let d = w.global::<crate::Dedust>();
        let (low, high) = oni_settings::frame::Correction::RADIUS_RANGE;
        d.set_fraction(((f64::from(radius) - low) / (high - low)) as f32);
        let text: SharedString = crate::fields::number(f64::from(radius), 0, false, crate::fields::Unit::Pixels).into();
        d.set_readout(text.clone());
        d.set_value_text(text);
        if let Some(rows) = held(&d.get_rows(), rows, same_row) {
            d.set_rows(rows);
        }
        // No correction shown, a removal or another photo since: no tile stays under the hand.
        if self.state.borrow().dust.shown.is_none() {
            d.set_hovered_row(-1);
        }
        c.set_painting(true);
        self.publish_found(frame);
        lay_picture(&c, frame);
        // `strokeLineWidth`: the radius in full-resolution pixels as a width on the canvas.
        let width = |radius: f64| match (frame, rendered) {
            (Some(f), Some(r)) => (radius * 2.0 * f.2 / r.0.max(1.0)) as f32,
            _ => 0.0,
        };
        c.set_brush_diameter(width(f64::from(radius)));
        c.set_stroke_width(width(f64::from(radius)));
        c.set_stroke(stroke);
        let laid = |list: Vec<(f64, f64, f64, f64, usize)>| -> Vec<Mark> {
            list.into_iter().map(|(x, y, wd, ht, number)| Mark { x: x as f32, y: y as f32, width: wd as f32, height: ht as f32, number: number as i32 }).collect()
        };
        if let Some(marks) = held(&c.get_marks(), laid(marks), Mark::eq) {
            c.set_marks(marks);
        }
        if let Some(sources) = held(&c.get_source_marks(), laid(sources), Mark::eq) {
            c.set_source_marks(sources);
        }
        let path = live::traced;
        let shapes = |list: &[Shape]| match frame {
            Some(f) => list.iter().map(|(points, radius)| (path(points, f).into(), width(*radius))).collect::<Vec<(SharedString, f32)>>(),
            None => Vec::new(),
        };
        if let Some(waiting) = held(&c.get_pending_strokes(), shapes(&waiting), |a, b| a == b) {
            c.set_pending_strokes(waiting);
        }
        let line_commands = frame.map(|f| lines.iter().map(|(a, b)| live::dashed(*a, *b, f)).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")).unwrap_or_default();
        c.set_source_lines(line_commands.into());
    }

    /// A press or a move on the canvas: a point on the picture joins the stroke, and the canvas's
    /// path grows by that one segment, so a move costs the same at any length of stroke.
    pub(super) fn paint_at(&self, x: f32, y: f32, start: bool) {
        let Some(w) = self.window() else { return };
        let Some(f) = self.image_frame(false) else { return };
        let commands = {
            let mut s = self.state.borrow_mut();
            let Some(stroke) = s.frame.as_mut().map(|o| &mut o.painting_stroke) else { return };
            if start {
                stroke.clear();
            }
            let p = ((f64::from(x) - f.0) / f.2, (f64::from(y) - f.1) / f.3);
            let on = (0.0..=1.0).contains(&p.0) && (0.0..=1.0).contains(&p.1);
            (on && stroke.push(p, f)).then(|| SharedString::from(stroke.commands()))
        };
        if let Some(commands) = commands {
            w.global::<Canvas>().set_stroke(commands);
        }
    }

    /// `appendCorrection`: a stroke becomes a correction kept on the scan, a click a dot of the brush's size, a long
    /// stroke one for each part of it, one undo step; the write asks the render, which starts their patches and shows them pending.
    pub(super) fn paint_end(self: &Rc<Self>) {
        let (mut stroke, radius, placing, scan) = {
            let mut s = self.state.borrow_mut();
            (s.frame.as_mut().map(|f| f.painting_stroke.take()).unwrap_or_default(), s.brush, s.placing(), s.negative().map(|n| n.full()))
        };
        let (Some(&(x, y)), Some(placing), Some(scan)) = (stroke.last(), placing, scan) else { return self.publish_dedust() };
        if stroke.len() == 1 {
            stroke.push((x + DOT, y));
        }
        let correction = oni_settings::frame::Correction {
            id: oni_settings::id::Id::new(),
            stroke: stroke.iter().map(|&(x, y)| placing.on_scan(oni_settings::cg::Point { x, y })).collect(),
            radius: f64::from(radius),
            gesture: None,
        };
        let mut next = self.state.borrow().store.settings().clone();
        next.corrections.extend(correction.split(scan));
        self.write(Command::Write(Box::new(next)));
    }

    /// `deleteCorrection`: gone from the settings, its patch from the cache and the engine; the
    /// engine forgets it off this thread, as a render may hold it for a while.
    pub(super) fn remove_correction(self: &Rc<Self>, row: usize) {
        let mut next = self.state.borrow().store.settings().clone();
        if row >= next.corrections.len() {
            return;
        }
        let gone = next.corrections.remove(row);
        let key = oni_pipeline::corrections::PatchKey::of(&next, &gone);
        let _ = std::fs::remove_file(crate::patches::file(&crate::patches::caches(), key));
        let engine = self.engine.clone();
        std::thread::spawn(move || {
            if let Ok(mut e) = engine.lock() {
                e.forget_patch(key);
            }
        });
        {
            let mut s = self.state.borrow_mut();
            s.dust.fallback.remove(&gone.id);
            s.dust.patched.retain(|k| k.id != gone.id);
            s.dust.sources.remove(&gone.id);
        }
        self.write(Command::Write(Box::new(next)));
    }

    /// The list's tile under the hand, `row` -1 for none: the canvas shows that correction alone with its source.
    pub(super) fn show_correction(self: &Rc<Self>, row: i32) {
        let id = usize::try_from(row).ok().and_then(|r| self.state.borrow().store.settings().corrections.get(r).map(|c| c.id));
        if std::mem::replace(&mut self.state.borrow_mut().dust.shown, id) != id {
            self.publish_dedust();
        }
    }

    /// `negative.fullIfReady`, built for the open frame alone once it serves: De-dust, or a view showing more pixels
    /// than the preview holds (about 390 MB a 24 Mpx frame).
    pub(super) fn ready_full(self: &Rc<Self>) {
        let Some(w) = self.window() else { return };
        if w.global::<App>().get_gallery() || self.together_shown() {
            return;
        }
        let due = {
            let s = self.state.borrow();
            let near_done = s.near_done.load(Ordering::Relaxed) >= s.asks.near.latest();
            let past = self.canvas_size().is_some_and(|size| s.reads_past_preview(size));
            let wanted = self.painting() || self.scratching() || crate::render::FULL_DECODE.load(Ordering::Relaxed);
            s.rendered() != 0 && ahead(wanted, s.hands.load(Ordering::Relaxed) > 0, past, s.viewport.scale.is_some(), near_done)
        };
        if due {
            self.ensure_full();
        }
    }
}

impl State {
    /// Whether the open frame, viewed on a canvas of `size` drawable pixels, shows more of its pixels than its preview holds.
    fn reads_past_preview(&self, size: (f64, f64)) -> bool {
        let Some(f) = self.frame.as_ref() else { return false };
        let (Some(placed), Some(negative)) = (f.placed, f.negative.as_ref()) else { return false };
        past_preview(self.viewport.effective_scale(placed.full, size), f64::from(negative.size().0) / negative.full_width)
    }

    /// A repair of the open frame, a scratch's part or a correction, with no patch on disk under its settings nor a failed generation;
    /// a patch seen once is not looked for again, so a notch stats no file.
    pub(super) fn unhealed(&mut self) -> bool {
        let settings = self.store.settings();
        let key = oni_pipeline::corrections::PatchKey::under(settings);
        let lacking: Vec<oni_pipeline::corrections::PatchKey> = settings
            .repairs()
            .filter(|c| !c.stroke.is_empty())
            .map(|c| key(&c))
            .filter(|k| !self.dust.patched.contains(k) && !self.dust.unhealable.contains(k))
            .collect();
        let mut caches = None;
        for key in lacking {
            if !crate::patches::file(caches.get_or_insert_with(crate::patches::caches), key).exists() {
                return true;
            }
            self.dust.patched.insert(key);
        }
        false
    }
}

/// Where the picture lies on the canvas, for a tool whose hand works over it alone.
pub(super) fn lay_picture(c: &Canvas, frame: Option<(f64, f64, f64, f64)>) {
    let (x, y, width, height) = frame.unwrap_or_default();
    c.set_picture_x(x as f32);
    c.set_picture_y(y as f32);
    c.set_picture_width(width as f32);
    c.set_picture_height(height as f32);
}

/// A click's dot, in fractions of the frame shown: under a pixel of any scan, as a stroke holds two points.
const DOT: f64 = 1e-4;

/// `boundingFraction`: a stroke on the frame shown, its extent padded by its radius, in fractions of
/// the frame rendered at `full` pixels.
fn bounding(c: &oni_settings::frame::Correction, full: (f64, f64)) -> (f64, f64, f64, f64) {
    let (rx, ry) = (c.radius / full.0, c.radius / full.1);
    let (x0, x1) = c.stroke.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.x), b.max(p.x)));
    let (y0, y1) = c.stroke.iter().fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p.y), b.max(p.y)));
    (x0 - rx, y0 - ry, x1 - x0 + 2.0 * rx, y1 - y0 + 2.0 * ry)
}

/// Whether a view drawing `shown` screen pixels to each of the frame's reads past a preview holding `ratio` of them.
fn past_preview(shown: f64, ratio: f64) -> bool {
    shown.is_finite() && shown > ratio
}

/// Whether the open frame's full resolution is built now: never under a hand; at once for De-dust, the whole decode
/// Settings asks, or a view zoomed past the preview; past it at fit, as on a large screen, once the neighbours are done.
fn ahead(wanted: bool, held: bool, past: bool, zoomed: bool, near_done: bool) -> bool {
    !held && (wanted || past && (zoomed || near_done))
}

#[cfg(test)]
mod ahead_tests {
    use super::*;

    #[test]
    fn the_full_resolution_is_built_once_it_serves_and_never_for_a_frame_looked_at() {
        assert!(!ahead(false, false, false, false, true), "a frame looked at at fit on its preview builds nothing");
        assert!(ahead(false, false, true, true, false), "a zoom past the preview builds at once");
        assert!(!ahead(false, false, true, false, false), "at fit past the preview, the neighbours first");
        assert!(ahead(false, false, true, false, true), "twin: then the full resolution");
        assert!(ahead(true, false, false, false, false), "De-dust or the whole decode builds at once");
        assert!(!ahead(true, true, true, true, true), "never under a hand");
    }

    #[test]
    fn a_view_reads_past_the_preview_once_it_shows_more_pixels_than_it_holds() {
        // A 6048 px frame read at half size: fit in a 2200 px canvas shows 0.36 of its pixels, 100 % all of them.
        assert!(!past_preview(2200.0 / 6048.0, 0.5));
        assert!(past_preview(1.0, 0.5), "twin: 100 % reads past the half-size preview");
        assert!(past_preview(4800.0 / 6048.0, 0.5), "a 5K canvas at fit reads past it too");
        assert!(!past_preview(f64::NAN, 0.5), "no placement read, nothing built");
    }
}
