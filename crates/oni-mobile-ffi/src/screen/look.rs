//! What the screen shows of the photo, and how a hand, a view set or another photo moves it.

use super::*;

/// What the screen shows of the photo: its view, the stage it is fitted in, the mat around it and the image's displayed
/// size in full pixels; the stage is the surface less the band the interface lays over one of its edges.
#[derive(Clone, Default)]
pub(super) struct Look {
    pub(super) viewport: Viewport,
    pub(super) stage: Stage,
    pub(super) mat: Mat,
    pub(super) full: (f64, f64),
    /// How far Compare's reference covers the photo, 0 to 1.
    pub(super) compare: f64,
    /// The split's seam, its x in surface pixels, and how far right of it the photo has come back, 0 to 1.
    pub(super) split: Option<(f64, f64)>,
    /// The control Compare's reference holds at rest, none for the photo before any edit.
    pub(super) without: Option<String>,
    pub(super) canvas: (f64, f64),
    pub(super) bands: Bands,
    /// The quarter turns and the mirror the last frame laid the photo with.
    pub(super) turn: Turn,
    /// The photo the look is laid for, which a frame of another photo still painting never resizes.
    pub(super) photo: Option<u32>,
    /// A pinch under way, from its first move to the view set or settled.
    pub(super) hand: Option<Hand>,
    /// The view an animation carries the photo to, until it lands or a hand takes over.
    pub(super) to: Option<Viewport>,
    /// How far, in surface pixels, a pan follows past an edge.
    pub(super) reach: f64,
    /// Where the watcher was last told the photo lies.
    pub(super) told: Option<Displayed>,
}

/// How a frame turns the photo: its quarter turns counter-clockwise, 0 to 3, and whether it is flipped left to right.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Turn {
    pub(super) quarters: u8,
    pub(super) mirrored: bool,
}

impl Turn {
    pub(crate) fn of(s: &PipelineSettings) -> Turn {
        Turn { quarters: s.geometry.quarter_turns.rem_euclid(4) as u8, mirrored: s.geometry.mirrored }
    }
}

impl Look {
    /// Whether a frame lays Compare's reference: it covers the photo by a share, or a split shows it.
    pub(super) fn compares(&self) -> bool {
        self.compare > 0.0 || self.split.is_some()
    }

    /// The split as the blit's uniform carries it.
    pub(super) fn split(&self) -> Option<(f32, f32)> {
        self.split.map(|(seam, after)| (seam as f32, after as f32))
    }
}

impl Look {
    pub(super) fn framing(&self) -> Framing {
        Framing { full: self.full, stage: self.stage, mat: self.mat }
    }

    /// The surface of `canvas` pixels with `bands` over its edges: the photo fitted in what is left, a view at rest held
    /// lawful there, a hand's loose one left to it.
    pub(super) fn stage_on(&mut self, canvas: (f64, f64), bands: Bands) {
        self.canvas = canvas;
        self.bands = bands;
        self.to = None;
        self.stage = Stage::of(canvas, bands);
        if self.hand.is_none() {
            self.viewport = self.framing().rest(&self.viewport);
        }
    }

    /// Where the photo now lies, when that is not where the watcher was last told.
    pub(super) fn moved(&mut self) -> Option<Displayed> {
        let now = self.displayed();
        (now.is_some() && now != self.told).then(|| {
            self.told = now;
            now
        })?
    }

    /// The view as the screen lays it; none while the image's size is unknown or no canvas is laid: fitted in nothing, the
    /// photo would be told as a stamp half past the top left corner.
    pub(super) fn displayed(&self) -> Option<Displayed> {
        (self.full.0 > 0.0 && self.canvas.0 > 0.0 && self.canvas.1 > 0.0).then(|| Displayed::of(&self.viewport, &self.framing(), self.turn))
    }

    /// A pinch of `zoom` about `at` and a drag of `by`, in surface pixels, as the hand feels them: past Fit or near the
    /// stop the scale gives way, past an edge the pan follows a third, and Fit and 100 % hold the scale a moment.
    pub(super) fn gesture(&mut self, zoom: f64, at: (f64, f64), by: (f64, f64)) -> Felt {
        let framing = self.framing();
        if self.full.0 <= 0.0 {
            return Felt { fitted: true, scale: 0.0, caught: None, bound: false, loose: false };
        }
        self.to = None;
        let (fit, current) = (framing.fit(), framing.scale(&self.viewport));
        let most = hand::most(fit);
        let mut held = self.hand.unwrap_or_else(|| {
            let raw = hand::raw(current, fit, most);
            Hand { raw, caught: hand::detent(raw, None, fit), bound: false }
        });
        let was = held.caught;
        held.raw = (held.raw * zoom).max(hand::floor(fit));
        held.caught = hand::detent(held.raw, held.caught, fit);
        let to = held.caught.map_or_else(|| hand::shown(held.raw, fit, most), |d| d.scale(fit));
        let anchored = framing.about(&self.viewport, to, self.stage.local(at));
        let limit = framing.limit(to);
        let raw = |shown: f64, by: f64, limit: f64| hand::pan_raw(shown, limit) + by;
        let pulled = (raw(anchored.0, by.0, limit.0), raw(anchored.1, by.1, limit.1));
        let offset = (hand::pan_shown(pulled.0, limit.0, self.reach), hand::pan_shown(pulled.1, limit.1, self.reach));
        self.viewport = Viewport { scale: (held.caught != Some(Detent::Fit)).then_some(to), offset };
        // A pan meets its stop pushed out past its whole overshoot, and stands on it until it moves back in.
        let spent = |pulled: f64, by: f64, limit: f64| {
            let past = pulled.abs() - limit;
            past > 0.0 && past >= self.reach / hand::DRAG - 1e-9 && (held.bound || (by != 0.0 && by.signum() == pulled.signum()))
        };
        let stopped = to >= most || spent(pulled.0, by.0, limit.0) || spent(pulled.1, by.1, limit.1);
        let felt = Felt {
            fitted: self.viewport.is_fitted(),
            scale: to,
            caught: held.caught.filter(|_| held.caught != was),
            bound: stopped && !held.bound,
            loose: framing.rest(&self.viewport) != self.viewport,
        };
        held.bound = stopped;
        self.hand = Some(held);
        felt
    }

    /// The view set whole: `scale` against the full resolution, none fitted, with the photo's point `cx`, `cy` at the
    /// stage's centre; `held` by an animation it may pass where a hand's pinch and pan reach, else it lies lawful.
    pub(super) fn set(&mut self, scale: Option<f64>, centre: (f64, f64), held: bool) {
        self.hand = None;
        let framing = self.framing();
        if self.full.0 <= 0.0 {
            self.viewport.fit();
            return;
        }
        let fit = framing.fit();
        if !held {
            let lawful = scale.filter(|s| *s > fit).map(|s| s.min(hand::most(fit)));
            self.viewport = framing.rest(&framing.at(lawful, centre));
            return;
        }
        let s = scale.map(|s| s.clamp(hand::least(fit), hand::most(fit)));
        let mut v = framing.at(s, centre);
        let limit = framing.limit(framing.scale(&v));
        let reach = |o: f64, l: f64| o.clamp(-(l + self.reach), l + self.reach);
        v.offset = (reach(v.offset.0, limit.0), reach(v.offset.1, limit.1));
        self.viewport = v;
    }

    /// The view as `set` takes it: its scale, none fitted, and the photo's point at the stage's centre.
    pub(super) fn view(&self) -> View {
        let (cx, cy) = self.framing().centred(&self.viewport);
        View { scale: self.viewport.scale, cx, cy }
    }

    /// The lawful view the one shown comes to rest at.
    pub(super) fn rest(&self) -> View {
        let framing = self.framing();
        let rest = framing.rest(&self.viewport);
        let (cx, cy) = framing.centred(&rest);
        View { scale: rest.scale, cx, cy }
    }

    /// The look laid for photo `index` of `full` pixels as its header reads, turned by `turn`: the view kept where the one
    /// shown was zoomed on a frame of the same shape, its scale and centre carried, else fitted.
    pub(super) fn opened(&mut self, index: u32, full: Option<(f64, f64)>, turn: Turn, keep: bool) {
        let (before, framing) = (self.viewport, self.framing());
        let kept = full.filter(|_| keep && !before.is_fitted() && self.full.0 > 0.0).and_then(|new| {
            let near = |a: f64, b: f64| (a / b - 1.0).abs() <= KEEP_SHAPE;
            let (old, now) = (self.full, Framing { full: new, ..framing });
            near(new.0 / new.1, old.0 / old.1).then(|| {
                let s = framing.scale(&before);
                let s = if near(new.0, old.0) && near(new.1, old.1) { s } else { s / framing.fit() * now.fit() };
                now.rest(&now.at(Some(s), framing.centred(&before)))
            })
        });
        self.viewport = kept.unwrap_or_default();
        (self.full, self.turn, self.photo, self.hand, self.to) = (full.unwrap_or_default(), turn, Some(index), None, None);
    }

    pub(super) fn toggle(&mut self, at: (f64, f64)) {
        (self.hand, self.to) = (None, None);
        if self.viewport.is_fitted() && self.full.0 > 0.0 {
            self.framing().zoom_to(&mut self.viewport, 1.0, self.stage.local(at));
        } else {
            self.viewport.fit();
        }
    }

    pub(super) fn on_photo(&self, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let p = self.displayed()?.photo;
        let (fx, fy) = ((x - p.left) / (p.right - p.left), (y - p.top) / (p.bottom - p.top));
        ((0.0..=1.0).contains(&fx) && (0.0..=1.0).contains(&fy)).then_some((fx, fy))
    }
}

/// A view as `set_view` takes it: its scale against the full resolution (1 at 100 %), none fitted, and the photo's point
/// at the stage's centre, in fractions from its top left.
#[derive(Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct View {
    pub scale: Option<f64>,
    pub cx: f64,
    pub cy: f64,
}

/// Another photo keeps the loupe where its shape, and to keep its scale its size, lies within 2 % of the one left.
const KEEP_SHAPE: f64 = 0.02;

/// The view's zoom, as the screen's readout says it.
#[derive(uniffi::Record)]
pub struct Zoom {
    pub fitted: bool,
    pub scale: f64,
}
