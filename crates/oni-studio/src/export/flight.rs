//! The open photo's flight between the canvas and the export's lone preview: in as the export opens, held on the
//! preview until its render lands under it, then faded; back onto the canvas as the export closes.

use crate::ds::{geom, motion};
use crate::editor::canvas::walk::{Flight, Travel};
use crate::editor::stand_in::Stand;
use crate::studio::Studio;
use gpui::{AnyElement, App, Bounds, Context, IntoElement, ParentElement, Pixels, RenderImage, Styled, div, point, size};
use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The probe on the lone line's picture, where the photo lands and leaves from.
pub const LONE: &str = "export-lone";

/// The photo flying in: its tile's picture, where the canvas laid it and the canvas's room, its travel, and since when
/// the preview's render stands under it.
pub struct Flying {
    image: Arc<RenderImage>,
    from: Bounds<Pixels>,
    room: Bounds<Pixels>,
    travel: Travel,
    ready: Cell<Option<Instant>>,
}

/// Where the flight stands: on its way, held on the preview until its render lands, or fading over it.
pub enum Leg {
    Flying(f64),
    Held,
    Handing(f32),
}

impl Leg {
    /// The leg's name, which a check reads.
    pub fn name(&self) -> &'static str {
        match self {
            Leg::Flying(_) => "flying",
            Leg::Held => "held",
            Leg::Handing(_) => "handing",
        }
    }

    /// Whether the picture moves, asking the next frame: held, it waits on the render's landing, which draws again.
    fn moves(&self) -> bool {
        !matches!(self, Leg::Held)
    }
}

/// The leg at `now` of a flight `gone` of its way, landing at `arrives`, its preview's render standing since `ready`:
/// held until both stand, then faded over `quick` from the later; none once faded.
fn leg(gone: Option<f64>, arrives: Instant, ready: Option<Instant>, now: Instant, quick: Duration) -> Option<Leg> {
    if let Some(gone) = gone {
        return Some(Leg::Flying(gone));
    }
    let Some(ready) = ready else { return Some(Leg::Held) };
    let faded = now.saturating_duration_since(ready.max(arrives)).as_secs_f32() / quick.as_secs_f32().max(f32::EPSILON);
    (faded < 1.0).then_some(Leg::Handing(faded))
}

impl Flying {
    fn leg(&self, now: Instant) -> Option<Leg> {
        leg(self.travel.gone(), self.travel.arrives(), self.ready.get(), now, motion::QUICK.get())
    }
}

/// `gone` of the way from `a` to `b`.
fn between(a: Bounds<Pixels>, b: Bounds<Pixels>, gone: f64) -> Bounds<Pixels> {
    let mix = |p: Pixels, q: Pixels| p + (q - p) * gone as f32;
    Bounds { origin: point(mix(a.origin.x, b.origin.x), mix(a.origin.y, b.origin.y)), size: size(mix(a.size.width, b.size.width), mix(a.size.height, b.size.height)) }
}

/// A picture of `aspect` whole in `b`, centred.
fn whole(b: Bounds<Pixels>, aspect: f32) -> Bounds<Pixels> {
    let w = b.size.width.min(b.size.height * aspect);
    let shape = size(w, w / aspect);
    Bounds { origin: point(b.center().x - shape.width / 2.0, b.center().y - shape.height / 2.0), size: shape }
}

impl Studio {
    /// The open photo set off from the canvas as the export opens on it alone; none from the gallery, from photos
    /// edited together, or under Reduce Motion.
    pub(super) fn fly_into_export(&mut self, cx: &App) {
        self.export.flight = self.export_flight(cx);
    }

    fn export_flight(&self, cx: &App) -> Option<Flying> {
        let lone = self.editing && !self.together() && self.editor.split.is_none() && self.targets() == [self.path().to_string()];
        let image = self.gallery.tiles.get(self.path()).cloned().filter(|_| lone)?;
        let c = self.canvas.read(cx);
        let shown = c.shown.as_ref().filter(|l| l.path == self.path())?;
        let room = geom::get("canvas")?;
        let ((w, h), scale) = c.size.get();
        let (x, y, pw, ph) = self.editor.viewport.placement(shown.full, (f64::from(w), f64::from(h))).image;
        // The photo lies on the screen's own pixels, finer than the points every other length keeps to.
        let at = |v: f64| gpui::px((v / f64::from(scale)) as f32);
        let from = Bounds { origin: point(room.origin.x + at(x), room.origin.y + at(y)), size: size(at(pw), at(ph)) };
        Some(Flying { image, from, room, travel: Travel::start(motion::TRAVEL, 0.1)?, ready: Cell::new(None) })
    }

    /// The preview's render landed where the photo lands, or never will: the photo fades over it once it stands there.
    pub(super) fn lone_ready(&self) {
        let f = self.export.flight.as_ref().filter(|f| f.ready.get().is_none());
        f.into_iter().for_each(|f| f.ready.set(Some(motion::now())));
    }

    /// The flight's leg, which a check reads.
    pub(crate) fn export_leg(&self) -> Option<Leg> {
        self.export.flight.as_ref().and_then(|f| f.leg(motion::now()))
    }

    /// The photo in flight over the export's room, clipped by the canvas as it leaves and by the preview as it lands.
    pub(super) fn export_flight_view(&self) -> Option<AnyElement> {
        let f = self.export.flight.as_ref()?;
        let leg = f.leg(motion::now())?;
        // The room's first frame lays it, and the preview: until then the next frame is asked.
        let Some(room) = geom::get("export-room") else { return Some(motion::next_frame().into_any_element()) };
        let aspect = f32::from(f.from.size.width) / f32::from(f.from.size.height).max(1.0);
        let to = geom::get(LONE).map_or(f.from, |slot| whole(slot, aspect));
        let (laid, seen, opacity) = match leg {
            Leg::Flying(gone) => (between(f.from, to, gone), between(f.room, to, gone), 1.0),
            Leg::Held => (to, to, 1.0),
            Leg::Handing(faded) => (to, to, 1.0 - faded),
        };
        let picture = div().absolute().left(laid.origin.x - seen.origin.x).top(laid.origin.y - seen.origin.y).w(laid.size.width).h(laid.size.height);
        let picture = picture.child(gpui::img(f.image.clone()).size_full());
        let seen = div().absolute().left(seen.origin.x - room.origin.x).top(seen.origin.y - room.origin.y).w(seen.size.width).h(seen.size.height);
        let next = leg.moves().then(motion::next_frame);
        Some(seen.overflow_hidden().opacity(opacity).child(picture).children(next).into_any_element())
    }

    /// The photo set off from the lone preview back to where the canvas lays it, as the export closes onto the editor;
    /// the canvas's own picture stands under it on landing.
    pub(super) fn fly_out_of_export(&mut self, cx: &mut Context<Self>) {
        self.export.flight = None;
        let alone = self.export.sheet.open && self.editing && !self.together() && self.editor.split.is_none() && self.export.sheet.line.paths.len() == 1;
        let (Some(slot), Some(image)) = (geom::get(LONE).filter(|_| alone), self.gallery.tiles.get(self.path()).cloned()) else { return };
        let side = image.size(0);
        let stand = Stand { path: self.path().to_string(), image, size: (f64::from(side.width.0), f64::from(side.height.0)), kind: "export" };
        let viewport = self.editor.viewport;
        self.canvas.update(cx, |c, cx| {
            let Some(flight) = Flight::from(slot) else { return };
            // Its dissolve spent on landing, so the canvas's own picture shows at once under it.
            let spent = flight.travel.arrives().checked_sub(motion::DISSOLVE_IN.full());
            (c.standing.stand, c.standing.flight, c.viewport) = (Some((stand, spent)), Some(flight), viewport);
            cx.notify();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::px;

    fn at(x: f32, y: f32, w: f32, h: f32) -> Bounds<Pixels> {
        Bounds { origin: point(px(x), px(y)), size: size(px(w), px(h)) }
    }

    /// A 3:2 photo lands whole in a taller slot, centred on its height; twin: not stretched over the slot.
    #[test]
    fn the_photo_lands_whole_in_the_preview() {
        let slot = at(100.0, 50.0, 300.0, 300.0);
        assert_eq!(whole(slot, 1.5), at(100.0, 100.0, 300.0, 200.0));
        assert_ne!(whole(slot, 1.5), slot);
    }

    /// Held until its preview's render lands, the photo asks no frame, then fades from the later of its landing and the
    /// render's; twin: a fade counted from a render ready mid-flight would have ended before the photo stood.
    #[test]
    fn the_photo_waits_on_the_preview_s_render_unseen_and_fades_once_both_stand() {
        let (t0, quick) = (Instant::now(), Duration::from_millis(200));
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let held = leg(None, at(400), None, at(900), quick);
        assert!(matches!(held, Some(Leg::Held)) && !held.is_some_and(|l| l.moves()), "waiting, nothing moves");
        let late = leg(None, at(400), Some(at(800)), at(900), quick);
        assert!(matches!(late, Some(Leg::Handing(f)) if (f - 0.5).abs() < 1e-3), "a render landed after the photo fades from there");
        let early = leg(None, at(400), Some(at(100)), at(500), quick);
        assert!(matches!(early, Some(Leg::Handing(f)) if (f - 0.5).abs() < 1e-3), "a render ready mid-flight fades as the photo lands");
        assert!(at(500) - at(100) >= quick && early.is_some(), "twin: counted from the render alone, the fade would be over");
        assert!(leg(None, at(400), Some(at(100)), at(700), quick).is_none());
        assert!(Leg::Flying(0.5).moves() && Leg::Handing(0.5).moves());
    }

    /// Halfway, the photo and its clip stand halfway between where they left and where they land; twin: not at either end.
    #[test]
    fn halfway_the_photo_stands_halfway() {
        let (a, b) = (at(0.0, 0.0, 100.0, 100.0), at(100.0, 200.0, 300.0, 100.0));
        assert_eq!(between(a, b, 0.5), at(50.0, 100.0, 200.0, 100.0));
        assert_ne!(between(a, b, 0.5), a);
        assert_eq!(between(a, b, 1.0), b);
    }
}
