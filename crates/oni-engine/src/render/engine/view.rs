//! The canvas's render: the region the view shows, at the scale it shows it, kept as one texture.

use super::*;
use oni_i18n::tr;

impl Engine {
    /// `Pipeline.apply` left on the GPU in one texture for the display kernel to read. With a view,
    /// only its visible region, from the full frame once built, else the preview, each reduced once to
    /// the scale shown, so a notch computes no hidden pixel.
    pub fn resident(&mut self, negative: &Negative, settings: &PipelineSettings, view: Option<&View>) -> Result<(Source, Option<Placed>), String> {
        self.fitted.provisional = false;
        // Another photo's scans go as it opens.
        self.fitted.photo_of(Image::new(&negative.preview).key());
        let (image, region, placed) = self.composed(negative, settings, view, true)?;
        // A pan keeps the recipe: the last render's pixels the new region still covers are copied, the rest rendered.
        let key = image.key();
        let before = self.fitted.shown.iter().find(|(k, _)| *k == key).map(|(_, s)| s.clone());
        let source = match (before, region) {
            (Some(before), Some(region)) if before.extent() == region => before,
            (Some(before), Some(region)) => self.graph.materialise_over(&image, region, &before).map_err(|e| e.to_string())?,
            _ => self.one_texture(&image, region)?,
        };
        self.fitted.shown.retain(|(k, _)| *k != key);
        if self.fitted.shown.len() == SHOWN {
            self.fitted.shown.remove(0);
        }
        self.fitted.shown.push((key, source.clone()));
        Ok((source, placed))
    }

    /// Compare's before, `resident` on `reference`, kept while its recipe and region hold, so a notch
    /// renders it again only when what it reads moved; none drops the kept one. The reference keeps the
    /// geometry, so the region and its place are the after's, which the canvas lays once for both.
    pub fn before(&mut self, negative: &Negative, reference: Option<&PipelineSettings>, view: Option<&View>) -> Result<Option<Source>, String> {
        let Some(reference) = reference else {
            self.fitted.before = None;
            return Ok(None);
        };
        let (image, region, _) = self.composed(negative, reference, view, false)?;
        let key = (image.key(), region);
        if let Some((k, source)) = &self.fitted.before
            && *k == key
        {
            return Ok(Some(source.clone()));
        }
        let source = self.one_texture(&image, region)?;
        self.fitted.before = Some((key, source.clone()));
        Ok(Some(source))
    }

    /// What `view` shows of the photo on `settings` from what is resident, the preview or the full frame it carries,
    /// and where it lands: a loupe's, kept apart so the canvas's renders stay; never the full frame built.
    pub fn magnified(&mut self, negative: &Negative, settings: &PipelineSettings, view: &View) -> Result<(Source, Option<Placed>), String> {
        let (image, region, placed) = self.composed(negative, settings, Some(view), false)?;
        let key = (image.key(), region);
        if let Some((k, source)) = &self.fitted.loupe
            && *k == key
        {
            return Ok((source.clone(), placed));
        }
        let source = self.one_texture(&image, region)?;
        self.fitted.loupe = Some((key, source.clone()));
        Ok((source, placed))
    }

    /// The recipe `resident` materialises, the region it keeps and where it lands.
    fn composed(&mut self, negative: &Negative, settings: &PipelineSettings, view: Option<&View>, primary: bool) -> Result<(Image, Option<Rect>, Option<Placed>), String> {
        let request = Request { full_width: Some(negative.full_width), ..Request::default() };
        self.read_custom(settings);
        let digital = settings.mode.is_digital();
        let Some(view) = view else {
            let preview = match digital {
                true => self.scanned(negative, settings, None, primary)?.0,
                false => negative.preview.clone(),
            };
            let image = match digital {
                true => self.pipeline.on_scan(&mut self.graph, &preview, settings, &request, &Inputs { seed: negative.seed, plate: Some(&preview), ..Inputs::default() }),
                false => {
                    let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, Some(&negative.preview));
                    self.pipeline.image(&mut self.graph, &negative.preview, settings, &request, &inputs)
                }
            };
            let image = image.map_err(|e| e.to_string())?;
            return Ok((self.proof.laid(&mut self.graph, image, settings)?, None, None));
        };
        let ratio = negative.size().0 as f64 / negative.full_width;
        let full = negative.shown(settings);
        let vp = view.viewport;
        let scale = vp.effective_scale(full, view.size);
        let placement = vp.placement(full, view.size);
        // One size a view, the visible part's with a margin each side, so a pan shows no bare edge before the next
        // render lands; a control under a hand leaves the view still, so its notches render no margin.
        let pan_margin = if view.edit { 0.0 } else { PAN_MARGIN };
        let lighter = lighter(view.coarse, view.size, pan_margin, self.hand_share);
        // A digital photo is read off its scan, made once while its film's settings hold, as a scanned negative is;
        // its full scan only once the view asks past the preview's resolution, as at 100 %.
        let (preview, scan_full) = match digital {
            true => self.scanned(negative, settings, view.full.as_ref().filter(|_| scale * lighter > ratio), primary)?,
            false => (negative.preview.clone(), view.full.clone()),
        };
        let (base, base_ratio) = match &scan_full {
            Some(f) => (f.clone(), 1.0),
            None => (preview.clone(), ratio),
        };
        let e = base.extent();
        let long = e.w.max(e.h) as usize;
        // While a hand moves the view the region is rendered at most GESTURE_PIXELS and shown stretched,
        // so a 5K canvas costs a gesture what a small window does; the sharp render follows the stop.
        let side = ((long as f64 * (scale * lighter / base_ratio).min(1.0)).round() as usize).max(1);
        // Reduced on the way in, so the chain pulls only the region's share of the level it reads; a
        // reduction the canvas nearly holds whole is kept, so a notch at fit reads it ready.
        let (source, reduce) = match side < long {
            true => {
                let (level, reduce) = self.level(&base, side, long)?;
                let e = level.extent();
                let whole = f64::from(e.w) * f64::from(e.h) * reduce * reduce;
                if kept_whole(whole, view.size, lighter) { (self.reduced(&level, reduce)?, 1.0) } else { (level, reduce) }
            }
            false => (base, 1.0),
        };
        let request = Request { scale: reduce, ..request };
        let image = match digital {
            true => self.pipeline.on_scan(&mut self.graph, &source, settings, &request, &Inputs { seed: negative.seed, plate: Some(&preview), ..Inputs::default() }),
            false => {
                let inputs = inputs_of(&self.patches, &self.custom, settings, negative.seed, Some(&negative.preview));
                self.pipeline.image(&mut self.graph, &source, settings, &request, &inputs)
            }
        };
        let image = image.map_err(|e| e.to_string())?;
        let image = self.proof.laid(&mut self.graph, image, settings)?;
        let extent = image.extent();
        let stretch = scale * full.0 / extent.w as f64;
        let (vx, vy, vw, vh) = placement.visible;
        let span = |v: f64, len: f64, origin: i32, end: i32| {
            let margin = (len / stretch * pan_margin).ceil() as i32;
            let size = ((len / stretch).ceil() as i32 + 1 + 2 * margin).min(end - origin);
            let start = (origin + (v / stretch).floor() as i32 - margin).clamp(origin, end - size);
            (start, start + size)
        };
        // The last region stands while it still covers the visible part and a sliver past it, so most pan frames lay
        // the picture already rendered and only a pan near its edge renders the next one, centred again.
        let covers = |v: f64, len: f64, at: i32, end: i32, origin: i32, far: i32| {
            let keep = (len / stretch * PAN_KEEP).ceil() as i32;
            let (from, to) = (origin + (v / stretch).floor() as i32, (origin + ((v + len) / stretch).ceil() as i32).min(far));
            (at <= from - keep || (at == origin && at <= from)) && (end >= to + keep || (end == far && end >= to))
        };
        let last = self.fitted.region.filter(|(e, s, r)| {
            !view.edit
                && *e == extent
                && *s == stretch.to_bits()
                && covers(vx, vw, r.x, r.right(), extent.x, extent.right())
                && covers(vy, vh, r.y, r.bottom(), extent.y, extent.bottom())
        });
        let region = match last {
            Some((.., r)) => r,
            None => {
                let ((x0, x1), (y0, y1)) = (span(vx, vw, extent.x, extent.right()), span(vy, vh, extent.y, extent.bottom()));
                Rect::from_corners(x0, y0, x1, y1)
            }
        };
        if primary && !view.edit {
            self.fitted.region = Some((extent, stretch.to_bits(), region));
        }
        if region.is_empty() {
            return Err(tr("the image is off the canvas").into());
        }
        let placed = Placed {
            x: placement.image.0 + f64::from(region.x - extent.x) * stretch,
            y: placement.image.1 + f64::from(region.y - extent.y) * stretch,
            width: f64::from(region.w) * stretch,
            height: f64::from(region.h) * stretch,
            full,
            whole: region == extent,
            at_full_resolution: scan_full.is_some(),
        };
        Ok((image, Some(region), Some(placed)))
    }

    pub(super) fn one_texture(&mut self, image: &Image, region: Option<Rect>) -> Result<Source, String> {
        let region = region.unwrap_or_else(|| image.extent());
        let source = self.graph.materialise_cached(image, region, Some(&mut self.cache)).map_err(|e| e.to_string())?;
        if source.view().is_none() {
            return Err(tr("the render is wider than one texture").into());
        }
        Ok(source)
    }

    /// The smallest halving of `base` still at or past `side` on its long side, and the factor left to
    /// reach `side` from it, under two: a zoom's every step reads a level near the screen's size.
    pub(super) fn level(&mut self, base: &Source, side: usize, long: usize) -> Result<(Source, f64), String> {
        let id = base.id();
        let at = match self.fitted.halves.iter().position(|(k, _)| *k == id) {
            Some(at) => at,
            None => {
                if self.fitted.halves.len() >= BASES {
                    self.fitted.halves.remove(0);
                }
                self.fitted.halves.push((id, Vec::new()));
                self.fitted.halves.len() - 1
            }
        };
        let (mut from, mut from_long) = (base.clone(), long);
        for level in 0.. {
            if from_long / 2 < side.max(MIN_HALF) {
                break;
            }
            if self.fitted.halves[at].1.len() == level {
                let half = self.graph.materialise_half(&Image::new(&from).lanczos(0.5)).map_err(|e| e.to_string())?;
                self.fitted.halves[at].1.push(half);
            }
            from = self.fitted.halves[at].1[level].clone();
            let e = from.extent();
            from_long = e.w.max(e.h) as usize;
        }
        Ok((from, side as f64 / from_long as f64))
    }

    /// `level` reduced by `reduce` whole, the last one kept.
    fn reduced(&mut self, level: &Source, reduce: f64) -> Result<Source, String> {
        let key = (level.id(), reduce.to_bits());
        if let Some((k, source)) = &self.fitted.kept
            && *k == key
        {
            return Ok(source.clone());
        }
        let source = self.graph.materialise(&Image::new(level).lanczos(reduce)).map_err(|e| e.to_string())?;
        self.fitted.kept = Some((key, source.clone()));
        Ok(source)
    }
}

/// The scale a view renders at, relative to the screen's: under a hand, `share` of its pixels with `margin` past each
/// side, `GESTURE_PIXELS` at most.
fn lighter(coarse: bool, size: (f64, f64), margin: f64, share: f64) -> f64 {
    let pixels = size.0 * size.1 * (1.0 + 2.0 * margin).powi(2);
    if coarse { (share.min(GESTURE_PIXELS / pixels)).sqrt().min(1.0) } else { 1.0 }
}

/// A reduction holding `whole` pixels is made whole and kept when it holds at most `KEPT_WHOLE` canvases
/// rendered `lighter`: one exact scale is kept, so a gesture reducing more each step would never reuse it.
fn kept_whole(whole: f64, size: (f64, f64), lighter: f64) -> bool {
    whole <= KEPT_WHOLE * size.0 * size.1 * lighter * lighter
}

/// The share of the view rendered past each of its sides, which a pan reveals before its render lands.
const PAN_MARGIN: f64 = 0.125;
/// The share of the view a kept region must still cover past each side the view moves toward.
const PAN_KEEP: f64 = 0.03;
/// The pixels a view rendered during a gesture holds at most, about what a 1440p window's view does.
const GESTURE_PIXELS: f64 = 4.0e6;
/// A reduction kept whole when it holds at most this many canvases of pixels.
const KEPT_WHOLE: f64 = 2.0;

/// The smallest halving kept: under it a reduction costs little from the level above.
const MIN_HALF: usize = 64;
/// The bases whose halvings are kept: the preview and the full frame, so neither evicts the other.
const BASES: usize = 2;
/// The canvas's renders kept for a pan: the lighter one a gesture shows and the sharp one it ends on.
const SHOWN: usize = 2;

/// The halvings of the bases the canvas reads, and the last whole reduction made from one.
#[derive(Default)]
pub(crate) struct Fitting {
    pub(super) halves: Vec<(u64, Vec<Source>)>,
    pub(super) kept: Option<((u64, u64), Source)>,
    /// Compare's before, with the recipe it was made from.
    pub(super) before: Option<((u64, Option<Rect>), Source)>,
    /// A loupe's region, with the recipe it was made from, apart from the canvas's renders.
    pub(super) loupe: Option<((u64, Option<Rect>), Source)>,
    /// The canvas's last renders, each with its recipe.
    pub(super) shown: Vec<(u64, Source)>,
    /// The canvas's last region, with the extent and the stretch it was laid for.
    pub(super) region: Option<(Rect, u64, Rect)>,
    /// A digital photo's scans, from the preview and from the full frame, each with its recipe, and whether the last
    /// render stood the preview's scan in for a full one.
    pub(super) scan: Option<(u64, Source)>,
    /// The full scans kept, each by its recipe: the after's and Compare's before's.
    pub(super) full_scans: Vec<(u64, Source)>,
    /// The full scan under way, a band at a time, with the recipe it is kept under.
    pub(super) building: Option<(u64, oni_graph::HalfBuild)>,
    /// The preview scan's stages a film notch leaves as they are, a band each, so the notch reruns only what follows.
    pub(super) scan_stages: Vec<oni_graph::Cache>,
    /// Preview scans made ahead for the notches beside the hand's, the photo's whose preview key is `ahead_for`.
    pub(super) ahead: Vec<(u64, Source)>,
    pub(super) ahead_for: Option<u64>,
    /// The scan ahead under way, a band at a time, with the recipe it is kept under.
    pub(super) ahead_build: Option<(u64, oni_graph::HalfBuild)>,
    pub(super) provisional: bool,
    /// The scans made since the engine began, preview and full: a pan makes none.
    pub(super) made: u32,
}

/// The preview scans kept ahead, a notch either side of each scanned field: twelve hold about 255 MB on a 47 Mpx photo.
pub const AHEAD: usize = 12;

/// The full scans kept, the after's and Compare's before's: about 376 MB each on a 47 Mpx photo.
pub(super) const FULL_SCANS: usize = 2;

impl Fitting {
    /// Another photo's scans dropped as `photo` renders: those made ahead, the full ones kept and the one under way.
    pub(super) fn photo_of(&mut self, photo: u64) {
        if self.ahead_for != Some(photo) {
            self.ahead.clear();
            self.ahead_build = None;
            self.full_scans.clear();
            self.building = None;
            self.ahead_for = Some(photo);
        }
    }

    /// A scan kept ahead, the oldest let go past `AHEAD`.
    pub(super) fn keep_ahead(&mut self, scan: (u64, Source)) {
        self.ahead.retain(|(k, _)| *k != scan.0);
        if self.ahead.len() == AHEAD {
            self.ahead.remove(0);
        }
        self.ahead.push(scan);
    }
}

#[cfg(test)]
mod tests;
