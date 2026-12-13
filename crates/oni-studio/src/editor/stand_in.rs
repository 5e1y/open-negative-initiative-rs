//! What a photo opens on: its preview, a RAW's own JPEG or any other file read small, framed as the photo is and read
//! off the interface thread with its neighbours', until ONI's render lands and dissolves over it; a photo with none
//! opens on an empty canvas, never on its gallery tile, never on another photo.

use crate::ds::motion;
use crate::editor::canvas::walk::{Flight, Walk};
use crate::editor::canvas::{Buffer, Shown};
use crate::studio::Studio;
use gpui::{AnyElement, Bounds, Context, Div, IntoElement, ParentElement, Pixels, RenderImage, Styled, Window, canvas, div, point, size};
use oni_engine::viewport::{Rect, Size, Viewport};
use oni_settings::frame::Geometry;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

pub use crate::editor::flight::Homing;

/// The photos either side of the open one whose previews are read ahead, the next first.
const AROUND: [isize; 4] = [1, -1, 2, -2];

/// What stands for a photo or flies: a preview's picture, or a render's buffer lying on `part` of the photo, its
/// corner and size as shares of the photo's width and height.
#[derive(Clone)]
pub enum Picture {
    Preview(Arc<RenderImage>),
    Render(Buffer, Rect),
}

impl Picture {
    /// The picture filling an element laid where the whole photo lies.
    pub fn element(&self) -> AnyElement {
        match self {
            Picture::Preview(image) => gpui::img(image.clone()).size_full().into_any_element(),
            Picture::Render(buffer, part) => {
                let (buffer, (x, y, w, h)) = (buffer.clone(), *part);
                let paint = move |b: Bounds<Pixels>, _: (), window: &mut Window, _: &mut gpui::App| {
                    let at = point(b.origin.x + b.size.width * x as f32, b.origin.y + b.size.height * y as f32);
                    buffer.paint(window, Bounds { origin: at, size: size(b.size.width * w as f32, b.size.height * h as f32) });
                };
                canvas(|_, _, _| (), paint).size_full().into_any_element()
            }
        }
    }

    /// Its kind, which a check reads.
    pub fn name(&self) -> &'static str {
        match self {
            Picture::Preview(_) => "preview",
            Picture::Render(..) => "render",
        }
    }
}

/// A picture standing for a photo: whose, the picture and its size in pixels, and its kind: `jpeg` a RAW's own, `read`
/// any other file read small, `export` the photo flying back from the export.
#[derive(Clone)]
pub struct Stand {
    pub path: String,
    pub picture: Picture,
    pub size: (f64, f64),
    pub kind: &'static str,
}

/// The canvas's openings: the photo open, the picture standing for it and since when its render dissolves over it, the
/// previews read under the framing they were read at, and each kind laid, which the flows read.
#[derive(Default)]
pub struct Standing {
    pub open: String,
    pub stand: Option<(Stand, Option<Instant>)>,
    pub kept: HashMap<String, (Geometry, Stand)>,
    pub stood: Vec<&'static str>,
    /// A photo opened from the gallery flying with its preview, the canvas's own picture standing back under it.
    pub flight: Option<Flight>,
    /// The tile a photo opened from the gallery flies from once its preview lands; none once its render has.
    pub armed: Option<Bounds<Pixels>>,
}

impl Standing {
    /// `stand` laid in the next frame, any landing of another photo hidden under it; from the gallery, it sets off.
    pub(crate) fn lay(&mut self, stand: Stand) {
        self.stood.push(stand.kind);
        self.stand = Some((stand, None));
        self.flight = self.armed.take().and_then(Flight::from_tile);
    }

    /// A render of the open photo landed: the stand-in dissolves over it, at once under Reduce Motion; a preview landing
    /// after it flies no more.
    pub fn landed(&mut self) {
        self.armed = None;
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
        Some(d.child(s.picture.element()))
    }
}

/// The full size of a photo seen only as a picture of `size`: its shape at the long side of `last`, the photo shown
/// before, a roll's frames sharing a camera; the picture's own size when none was shown.
pub(crate) fn guessed_full(size: Size, last: Option<Size>) -> Size {
    let Some(last) = last else { return size };
    let k = last.0.max(last.1) / size.0.max(size.1).max(1.0);
    (size.0 * k, size.1 * k)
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

impl Studio {
    /// What the canvas shows as a photo opens: what stands for it until its render lands, and why its original is out
    /// of reach; `around` is the open photo and its neighbours, as `around` lists them.
    pub fn opening_shown(&mut self, around: &[String], cx: &mut Context<Self>) {
        self.stand_in(around, cx);
        self.look_absent(cx);
    }

    /// The open photo's opening on the canvas: its preview where one is kept under its framing, else nothing until one
    /// is read, off this thread with its neighbours' in `around`; from the gallery it flies from its tile, in the
    /// editor the photo left steps aside the walk's way.
    pub fn stand_in(&mut self, around: &[String], cx: &mut Context<Self>) {
        let (path, geometry, viewport) = (self.path().to_string(), self.settings().geometry, self.editor.viewport);
        let place = |p: &str| self.paths.iter().position(|q| q == p);
        let tile_at = place(&path).and_then(|i| crate::ds::geom::get(&format!("tile-{i}")));
        let reading: Vec<(String, Option<Geometry>)> = self.canvas.update(cx, |c, cx| {
            // The canvas shows the open photo alone: the photo left's render goes, its walk keeping its own picture.
            let (was, s) = (c.shown.take(), &mut c.standing);
            c.viewport = viewport;
            let from_gallery = s.open.is_empty();
            let left = std::mem::replace(&mut s.open, path.clone());
            // What stands for another photo, or dissolves over a render already, goes with it.
            s.stand = s.stand.take().filter(|(st, since)| since.is_none() && st.path == path);
            (s.flight, s.armed) = (None, if from_gallery { tile_at } else { None });
            let kept = s.kept.get(&path).filter(|(g, _)| *g == geometry).map(|(_, j)| j.clone());
            if let Some(stand) = kept {
                s.lay(stand);
            }
            // In the editor the photo left steps aside as the one walked to is laid, a photo with no preview yet opening
            // on an empty canvas, never on another photo.
            let way = if place(&path) < place(&left) { -1.0 } else { 1.0 };
            let walks = !from_gallery && left != path && s.stand.is_some();
            c.walk = was.filter(|_| walks).and_then(|l| Walk::start(Shown::of(&l), way));
            cx.notify();
            // The open photo's preview kept under another framing is read again under its own.
            let fresh = |p: &String| c.standing.kept.get(p).is_some_and(|(g, _)| *p != path || *g == geometry);
            around.iter().filter(|p| !fresh(p)).map(|p| (p.clone(), (*p == path).then_some(geometry))).collect()
        });
        crate::editor::previews::ask(around.to_vec(), reading);
    }

    /// The open photo's path, then its neighbours' in the order their previews are read.
    pub(crate) fn around(&self) -> Vec<String> {
        let mut paths = vec![self.path().to_string()];
        paths.extend(neighbours(&self.shown(), self.index).into_iter().filter_map(|i| self.paths.get(i).cloned()));
        paths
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
