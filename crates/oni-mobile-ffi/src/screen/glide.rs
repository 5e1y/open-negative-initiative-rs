//! A view an animation carries: the picture it lands on rendered ahead, so its frames lay pictures and render none.

use super::*;

/// A picture kept encoded, with the job it answers and where that laid it.
pub(super) struct Standing {
    pub(super) texture: wgpu::Texture,
    pub(super) encoded: Encoded,
}

/// The way from the photo fitted to a picture zoomed, in equal steps of scale, over which that picture comes in: under it
/// the fitted one still holds the screen's pixels, past it the zoomed one is shrunk too little to shimmer.
const COMES: (f64, f64) = (0.25, 0.6);

/// How much a picture taken `zoomed` across shows over the one taken `fitted` across, once the photo lies `now` across:
/// none at fit, whole well before its own scale, so both ends lay the very pixels rendered for them.
pub(super) fn share(fitted: f64, zoomed: f64, now: f64) -> f64 {
    let way = (now / fitted).ln() / (zoomed / fitted).ln();
    if way.is_finite() { ((way - COMES.0) / (COMES.1 - COMES.0)).clamp(0.0, 1.0) } else { 0.0 }
}

impl Encoded {
    /// Where its picture lies once the whole photo lies at `now`.
    fn at(&self, now: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
        let (was, laid, k) = (self.image, self.laid, now.2 / self.image.2);
        (now.0 + (laid.0 - was.0) * k, now.1 + (laid.1 - was.1) * k, laid.2 * k, laid.3 * k)
    }
}

impl Painter {
    /// Whether `t` is a picture kept standing, which no other render may be encoded over.
    pub(super) fn stands(&self, t: &wgpu::Texture) -> bool {
        [&self.fitted, &self.landing].into_iter().flatten().any(|s| s.texture == *t)
    }

    /// The pictures of `job`'s frame on the way to where it lands: the photo whole, which covers every view, under those
    /// zoomed; none off such a way, or before the photo whole stands.
    pub(super) fn glided(&self, job: &Job) -> Option<Vec<Layer>> {
        let to = job.to.filter(|_| job.coarse && job.before.is_none())?;
        let whole = self.fitted.as_ref().filter(|s| s.encoded.job.shows_as(job))?;
        let framing = Framing { full: whole.encoded.full, stage: job.stage, mat: job.mat };
        let now = framing.placed(&job.viewport);
        let mut layers = vec![Layer { photo: whole.texture.clone(), over: None, laid: whole.encoded.at(now), share: 1.0 }];
        let left = self.encoded.as_ref().zip(self.targets[0].as_ref()).filter(|(e, _)| !e.over).map(|(e, (_, t, _))| (e, t));
        let landing = self.landing.as_ref().filter(|s| s.encoded.job.viewport == to).map(|s| (&s.encoded, &s.texture));
        for (e, texture) in left.into_iter().chain(landing).filter(|(e, _)| e.job.shows_as(job)) {
            let share = share(whole.encoded.image.2, e.image.2, now.2);
            if share > 0.0 {
                layers.push(Layer { photo: texture.clone(), over: None, laid: e.at(now), share });
            }
        }
        Some(layers)
    }

    /// The picture `job`'s way lands on rendered sharp and kept, unless it stands already.
    pub(super) fn ready(&mut self, job: &Job) -> Result<(), String> {
        let Some(to) = job.to.filter(|_| job.before.is_none()) else {
            return Ok(());
        };
        let sharp = |s: &Standing| s.encoded.job.viewport == to && !s.encoded.job.coarse && !s.encoded.job.edit && s.encoded.job.shows_as(job);
        if [&self.fitted, &self.landing].into_iter().flatten().any(sharp) {
            return Ok(());
        }
        let job = Job { viewport: to, to: None, coarse: false, edit: false, ..job.clone() };
        let reading = Reading::of(&job.settings);
        let whole = self.whole(&job.path, &reading);
        let negative = self.negatives.of(&self.engine, &job.path, reading)?;
        let framing = Framing { full: negative.shown(&job.settings), stage: job.stage, mat: job.mat };
        let drawn = framing.drawn(&to, job.canvas);
        let view = render::View { viewport: framing.engine(&to, drawn), size: drawn.size, full: whole.clone(), coarse: false, edit: false };
        let (picture, placed) = {
            let mut engine = self.engine.lock()?;
            let made = engine.resident(&negative, &job.settings, Some(&view))?;
            self.rest.provisional |= engine.provisional();
            made
        };
        let Some(placed) = placed else {
            return Ok(());
        };
        self.landing = None;
        if placed.whole {
            self.fitted = None;
        }
        let texture = self.encoded(LANDING, &picture)?;
        if whole.is_none() && self.reads_past(&negative, &framing, &to, &placed) {
            self.building.put(job.clone());
        }
        let encoded = Encoded::of(&job, whole.is_some(), false, &placed, &framing, drawn);
        let kept = Some(Standing { texture, encoded });
        if placed.whole { self.fitted = kept } else { self.landing = kept }
        Ok(())
    }
}

#[uniffi::export]
impl Core {
    /// An animation is about to carry the view to `view`, as `set_view` takes it: the photo there is rendered ahead, so
    /// the way lays pictures alone. The frame `painted_frame` reaches once it stands, none with no surface to draw on.
    pub fn glide(&self, view: View) -> u64 {
        self.screens.view(|look| {
            let mut landed = look.clone();
            landed.set(view.scale, (view.cx, view.cy), false);
            look.to = Some(landed.viewport);
        });
        self.screens.again(true);
        let drawn = self.screens.canvas.lock().unwrap_or_else(PoisonError::into_inner).is_some();
        if drawn { self.asked_frame() } else { 0 }
    }

    /// A finger may be about to zoom the fitted photo: the full resolution 100 % reads is built ahead, where the preview
    /// holds fewer pixels.
    pub fn nears(&self) {
        let look = self.screens.look();
        if !look.viewport.is_fitted() || look.full.0.max(look.full.1) <= render::PREVIEW_SIDE as f64 {
            return;
        }
        if let Some(job) = self.screens.last.lock().ok().and_then(|l| l.clone()) {
            self.screens.building.put(job);
        }
    }
}
