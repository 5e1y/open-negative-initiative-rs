//! What a photo opens on: its RAW's own JPEG framed as the photo is, read off the interface thread with its neighbours',
//! else its tile, until ONI's render lands and dissolves over it; never another photo.

use crate::ds::motion;
use crate::editor::canvas::Shown;
use crate::editor::canvas::walk::{Flight, Walk};
use crate::studio::Studio;
use gpui::{AnyElement, App, Bounds, Context, Div, IntoElement, ParentElement, Pixels, RenderImage, Styled, Window, div, point, size};
use oni_engine::display::Screen;
use oni_engine::viewport::{Size, Viewport};
use oni_settings::frame::Geometry;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// The longest side a JPEG is framed at: a 5K canvas reads it a little soft, for a quarter of a second.
const SIDE: usize = 2560;

/// The photos either side of the open one whose JPEGs are read ahead, the next first.
const AROUND: [isize; 4] = [1, -1, 2, -2];

/// A picture standing for a photo: whose, the picture and its size in pixels, and its kind, `tile` or `jpeg`.
#[derive(Clone)]
pub struct Stand {
    pub path: String,
    pub image: Arc<RenderImage>,
    pub size: (f64, f64),
    pub kind: &'static str,
}

/// The canvas's openings: the photo open, the picture standing for it and since when its render dissolves over it, the
/// JPEGs read under the framing they were read at, and each kind laid, which the flows read.
#[derive(Default)]
pub struct Standing {
    pub open: String,
    pub stand: Option<(Stand, Option<Instant>)>,
    pub kept: HashMap<String, (Geometry, Stand)>,
    pub stood: Vec<&'static str>,
    /// A photo opened from the gallery flying from its tile, the canvas's own picture standing back under it.
    pub flight: Option<Flight>,
}

impl Standing {
    /// `stand` laid in the next frame, any landing of another photo hidden under it.
    fn lay(&mut self, stand: Stand) {
        self.stood.push(stand.kind);
        self.stand = Some((stand, None));
    }

    /// A render of the open photo landed: the stand-in dissolves over it, at once under Reduce Motion.
    pub fn landed(&mut self) {
        // A flight under way lands first, the render dissolving in once it has.
        let now = motion::now();
        let from = self.flight.map_or(now, |f| f.travel.arrives().max(now));
        match &mut self.stand {
            _ if motion::DISSOLVE_IN.get().is_zero() => self.stand = None,
            Some((_, since @ None)) => *since = Some(from),
            _ => {}
        }
    }

    /// The stand-in standing and its opacity, none once its dissolve has run.
    pub fn standing(&self) -> Option<(&Stand, f32)> {
        let (stand, since) = self.stand.as_ref()?;
        let gone = since.map_or(0.0, |t| motion::now().saturating_duration_since(t).as_secs_f32() / motion::DISSOLVE_IN.full().as_secs_f32());
        (gone < 1.0).then_some((stand, 1.0 - gone))
    }

    /// The flight under way and how far it has gone, 0 to 1.
    pub fn flying(&self) -> Option<(Flight, f64)> {
        let f = self.flight?;
        f.travel.gone().map(|gone| (f, gone))
    }

    /// The stand-in to draw over the canvas and its opacity, let go once its dissolve has run.
    fn over(&mut self) -> Option<(Stand, f32)> {
        let Some((stand, opacity)) = self.standing() else {
            self.stand = None;
            return None;
        };
        Some((stand.clone(), opacity))
    }

    /// The stand-in over a canvas `pixels` wide and high at `scale`, where `viewport` will lay the render on the screen's
    /// own pixels, its size guessed from `last`, the photo rendered last; while a walk goes, stepping in from its side.
    pub fn element(&mut self, (pixels, scale): ((u32, u32), f32), last: Option<Size>, viewport: Viewport, walk: Option<(f64, f64)>, window: &mut Window) -> Option<Div> {
        if self.flying().is_some() {
            // The canvas is cached: drawn again each frame of the flight, it shows its own picture once the flight lands.
            window.request_animation_frame();
            return None;
        }
        let (s, opacity) = self.over()?;
        if opacity < 1.0 {
            window.request_animation_frame();
        }
        let full = guessed_full(s.size, last);
        let (x, y, w, h) = viewport.placement(full, (f64::from(pixels.0), f64::from(pixels.1))).image;
        let (shift, faded) = walk.map_or((0.0, 1.0), |(way, gone)| (way * crate::editor::canvas::walk::step(f64::from(scale)) * (1.0 - gone), gone));
        let at = |v: f64| gpui::px((v / f64::from(scale)) as f32);
        let d = div().absolute().left(at(x + shift)).top(at(y)).w(at(w)).h(at(h)).opacity(opacity * faded as f32);
        Some(d.child(gpui::img(s.image).size_full()))
    }
}

/// The full size of a photo seen only as a picture of `size`: its shape at the long side of `last`, the photo shown
/// before, a roll's frames sharing a camera; the picture's own size when none was shown.
fn guessed_full(size: Size, last: Option<Size>) -> Size {
    let Some(last) = last else { return size };
    let k = last.0.max(last.1) / size.0.max(size.1).max(1.0);
    (size.0 * k, size.1 * k)
}

/// The open photo flying back into its tile: which photo, its tile's picture and shape, where the canvas laid it and the
/// canvas's room in the window as it left, and its travel.
#[derive(Clone)]
pub struct Homing {
    pub index: usize,
    pub path: String,
    image: Arc<RenderImage>,
    aspect: f64,
    from: Bounds<Pixels>,
    room: Bounds<Pixels>,
    pub travel: crate::editor::canvas::walk::Travel,
}

/// Where the photo flying home stands `gone` of the way from the canvas to `tile` as the grid lays it now, whole in it,
/// and what shows of it, from the canvas's room to that tile: the flight from the tile run backwards.
fn homed(h: &Homing, tile: Bounds<Pixels>, gone: f64) -> (Bounds<Pixels>, Bounds<Pixels>) {
    Flight { tile, travel: h.travel }.at(h.aspect, h.from, h.room, 1.0 - gone)
}

/// A flying picture laid at `laid`, cut to `seen`, both in the window, the next frame asked.
fn flown(image: Arc<RenderImage>, laid: Bounds<Pixels>, seen: Bounds<Pixels>) -> AnyElement {
    let picture = div().absolute().left(laid.origin.x - seen.origin.x).top(laid.origin.y - seen.origin.y).w(laid.size.width).h(laid.size.height);
    let picture = picture.child(gpui::img(image).size_full());
    let seen = div().absolute().left(seen.origin.x).top(seen.origin.y).w(seen.size.width).h(seen.size.height).overflow_hidden();
    seen.child(picture).child(motion::next_frame()).into_any_element()
}

/// The photos either side of `index` among `shown` as `AROUND` orders them, each once and never `index`: near either end
/// of the roll several steps land on the same photo.
fn neighbours(shown: &[usize], index: usize) -> Vec<usize> {
    let mut near = Vec::new();
    for i in AROUND.iter().filter_map(|&by| crate::gallery::filter::stepped(shown, index, by)) {
        if i != index && !near.contains(&i) {
            near.push(i);
        }
    }
    near
}

/// `path`'s JPEG framed as `geometry` frames it, on the canvas's screen; none for a file carrying none.
fn read(path: &str, side: usize, geometry: &Geometry) -> Option<(Vec<u8>, usize, usize)> {
    oni_engine::scans::stand_in(Path::new(path), side, Screen::DisplayP3, geometry)
}

impl Studio {
    /// What the canvas shows as a photo opens: what stands for it until its render lands, and why its original is out
    /// of reach; `around` is the open photo and its neighbours, as `around` lists them.
    pub fn opening_shown(&mut self, around: &[String], cx: &mut Context<Self>) {
        self.stand_in(around, cx);
        self.look_absent(cx);
    }

    /// The open photo's opening on the canvas: its RAW's JPEG where one is kept under its framing, else its tile, the JPEG
    /// read off this thread with its neighbours' in `around`; in the editor the photo left steps aside the walk's way.
    pub fn stand_in(&mut self, around: &[String], cx: &mut Context<Self>) {
        let (path, geometry) = (self.path().to_string(), self.settings().geometry);
        let (tile, viewport) = (self.gallery.tiles.get(&path).cloned(), self.editor.viewport);
        let place = |p: &str| self.paths.iter().position(|q| q == p);
        let tile_at = place(&path).and_then(|i| crate::ds::geom::get(&format!("tile-{i}")));
        let reading = self.canvas.update(cx, |c, cx| {
            // The canvas shows the open photo alone: the photo left's render goes, its walk keeping its own picture.
            let (was, s) = (c.shown.take(), &mut c.standing);
            c.viewport = viewport;
            let from_gallery = s.open.is_empty();
            let left = std::mem::replace(&mut s.open, path.clone());
            // What stands for another photo, or dissolves over a render already, goes with it.
            s.stand = s.stand.take().filter(|(st, since)| since.is_none() && st.path == path);
            // A JPEG no longer near the open photo leaves GPUI's atlas too, which keeps a picture until told.
            for p in s.kept.keys().filter(|p| !around.contains(p)).cloned().collect::<Vec<_>>() {
                if let Some((_, j)) = s.kept.remove(&p) {
                    cx.drop_image(j.image, None);
                }
            }
            let kept = s.kept.get(&path).filter(|(g, _)| *g == geometry).map(|(_, j)| j.clone());
            let tile = tile.map(|image| {
                let size = image.size(0);
                Stand { path: path.clone(), image, size: (f64::from(size.width.0), f64::from(size.height.0)), kind: "tile" }
            });
            if let Some(stand) = kept.or(tile) {
                s.lay(stand);
            }
            // From the gallery what stands for the photo flies there from its tile; in the editor the photo left steps
            // aside as it is laid, a photo with no picture yet opening on an empty canvas, never on another photo.
            s.flight = if from_gallery && s.stand.is_some() { tile_at.and_then(Flight::from) } else { None };
            let way = if place(&path) < place(&left) { -1.0 } else { 1.0 };
            let walks = !from_gallery && left != path && s.stand.is_some();
            c.walk = was.filter(|_| walks).and_then(|l| Walk::start(Shown::of(&l), way));
            cx.notify();
            // The open photo's JPEG kept under another framing is read again under its own.
            let fresh = |p: &String| c.standing.kept.get(p).is_some_and(|(g, _)| *p != path || *g == geometry);
            around.iter().filter(|p| !fresh(p)).cloned().collect::<Vec<_>>()
        });
        self.read_jpegs(reading, geometry, cx);
    }

    /// The open photo's flight back into its tile as the editor is left: its tile's picture from where the canvas lays
    /// the photo; none without a tile drawn, with frames together or under Reduce Motion.
    pub(crate) fn homing(&self, cx: &App) -> Option<Homing> {
        let image = self.gallery.tiles.get(self.path()).cloned().filter(|_| !self.together() && self.editor.split.is_none())?;
        let c = self.canvas.read(cx);
        let shown = c.shown.as_ref().filter(|l| l.path == self.path())?;
        let room = crate::ds::geom::get("canvas")?;
        let ((w, h), scale) = c.size.get();
        let (x, y, pw, ph) = self.editor.viewport.placement(shown.full, (f64::from(w), f64::from(h))).image;
        // The photo lies on the screen's own pixels, finer than the points every other length keeps to.
        let at = |v: f64| gpui::px((v / f64::from(scale)) as f32);
        let from = Bounds { origin: point(room.origin.x + at(x), room.origin.y + at(y)), size: size(at(pw), at(ph)) };
        let side = image.size(0);
        let aspect = f64::from(side.width.0) / f64::from(side.height.0.max(1));
        let travel = crate::editor::canvas::walk::Travel::start(motion::TRAVEL, 0.1)?;
        Some(Homing { index: self.index, path: self.path().to_string(), image, aspect, from, room, travel })
    }

    /// A photo opened from the gallery on its way from its tile to where the canvas will lay it, over the whole window
    /// and shown within its tile at first, within the canvas at last; or the way back, into its tile as the grid lays it.
    pub fn flight_view(&self, cx: &App) -> Option<AnyElement> {
        if let Some(h) = self.gallery.homing.as_ref() {
            let gone = h.travel.gone()?;
            // The grid's first frame lays the tile: until then the next frame is asked, the tile held blank.
            let Some(tile) = crate::ds::geom::get(&format!("tile-{}", h.index)) else { return Some(motion::next_frame().into_any_element()) };
            let (laid, seen) = homed(h, tile, gone);
            return Some(flown(h.image.clone(), laid, seen));
        }
        let c = self.canvas.read(cx);
        let (flight, gone) = c.standing.flying()?;
        let (stand, _) = c.standing.standing()?;
        let room = crate::ds::geom::get("canvas")?;
        let ((w, h), scale) = c.size.get();
        let full = guessed_full(stand.size, c.last_full);
        let (x, y, pw, ph) = self.editor.viewport.placement(full, (f64::from(w), f64::from(h))).image;
        // The photo lies on the screen's own pixels, finer than the points every other length keeps to.
        let at = |v: f64| gpui::px((v / f64::from(scale)) as f32);
        let to = Bounds { origin: point(room.origin.x + at(x), room.origin.y + at(y)), size: size(at(pw), at(ph)) };
        let (laid, seen) = flight.at(stand.size.0 / stand.size.1.max(1.0), to, room, gone);
        Some(flown(stand.image.clone(), laid, seen))
    }

    /// The open photo's path, then its neighbours' in the order their JPEGs are read.
    pub(crate) fn around(&self) -> Vec<String> {
        let mut paths = vec![self.path().to_string()];
        paths.extend(neighbours(&self.shown(), self.index).into_iter().filter_map(|i| self.paths.get(i).cloned()));
        paths
    }

    /// `paths`' JPEGs read off this thread, the open photo's under `geometry` and its neighbours' under their sidecars',
    /// each kept as it lands and the open photo's laid while no render of it has landed.
    fn read_jpegs(&mut self, paths: Vec<String>, geometry: Geometry, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        let side = { let ((w, h), _) = self.size.get(); (w.max(h) as usize).clamp(1, SIDE) };
        let open = self.path().to_string();
        let (tx, mut rx) = futures::channel::mpsc::unbounded();
        cx.background_executor()
            .spawn(async move {
                for p in paths {
                    // A file LibRaw does not read carries no JPEG.
                    if oni_decode::route(Path::new(&p)) != oni_decode::Branch::Mosaic {
                        continue;
                    }
                    let framing = if p == open { geometry } else { oni_settings::sidecar::read(Path::new(&p), true).map_or(geometry, |l| l.settings.geometry) };
                    let made = read(&p, side, &framing).and_then(|(rgba, w, h)| Some((crate::gallery::picture(rgba, w, h)?, w, h)));
                    if tx.unbounded_send((p, framing, made)).is_err() {
                        return;
                    }
                }
            })
            .detach();
        let canvas = self.canvas.downgrade();
        cx.spawn(async move |_, cx| {
            use futures::StreamExt;
            while let Some((path, framing, made)) = rx.next().await {
                let Some((image, w, h)) = made else { continue };
                let stand = Stand { path: path.clone(), image, size: (w as f64, h as f64), kind: "jpeg" };
                let laid = canvas.update(cx, |c, cx| {
                    let waiting = c.standing.open == path && c.shown.is_none() && c.standing.stand.as_ref().is_none_or(|(s, _)| s.kind != "jpeg" || s.path != path);
                    if waiting {
                        c.standing.lay(stand.clone());
                        cx.notify();
                    }
                    if let Some((_, old)) = c.standing.kept.insert(path, (framing, stand)) {
                        cx.drop_image(old.image, None);
                    }
                });
                if laid.is_err() {
                    return;
                }
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stand_in_lies_where_the_zoom_will_put_its_photo() {
        let (view, zoomed) = ((1000.0, 800.0), Viewport { scale: Some(1.0), offset: (0.0, 0.0) });
        let full = (6048.0, 4032.0);
        let jpeg = guessed_full((960.0, 640.0), Some(full));
        assert_eq!(zoomed.placement(jpeg, view).image, zoomed.placement(full, view).image);
        // A portrait frame after a landscape one keeps the long side.
        assert_eq!(guessed_full((640.0, 960.0), Some(full)), (4032.0, 6048.0));
        // Twin: the JPEG's own size, zoomed, would show a tiny picture.
        assert_ne!(zoomed.placement((960.0, 640.0), view).image, zoomed.placement(full, view).image);
        assert_eq!(guessed_full((960.0, 640.0), None), (960.0, 640.0));
    }

    #[test]
    fn each_neighbour_is_read_once_the_next_first() {
        assert_eq!(neighbours(&[0, 1, 2, 3, 4], 2), [3, 1, 4, 0]);
        // In a roll of three the steps either side of the middle land twice on each end.
        assert_eq!(neighbours(&[0, 1, 2], 1), [2, 0]);
        assert_eq!(neighbours(&[0, 2, 4], 2), [4, 0], "among the photos shown alone");
        assert_eq!(neighbours(&[0, 1], 0), [1]);
        // Twin: consecutive duplicates alone taken away, the middle of three still reads each end twice.
        let mut deduped: Vec<usize> = AROUND.iter().filter_map(|&by| crate::gallery::filter::stepped(&[0, 1, 2], 1, by)).collect();
        deduped.dedup();
        assert_eq!(deduped, [2, 0, 2, 0]);
    }
}
