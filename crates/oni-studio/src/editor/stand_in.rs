//! What a photo opens on: its tile from the gallery, its RAW's own JPEG framed as the photo is, read off the interface
//! thread with its neighbours', until ONI's render lands and dissolves over it; in the editor the photo left is held.

use crate::studio::Studio;
use gpui::{Context, Div, ParentElement, RenderImage, Styled, Window, div};
use oni_engine::display::Screen;
use oni_settings::frame::Geometry;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The stand-in's dissolve once the render lands, `Motion.dissolve-in`.
pub const DISSOLVE: Duration = Duration::from_millis(240);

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
}

impl Standing {
    /// `stand` laid in the next frame, any landing of another photo hidden under it.
    fn lay(&mut self, stand: Stand) {
        self.stood.push(stand.kind);
        self.stand = Some((stand, None));
    }

    /// A render of `path` landed: the stand-in dissolves over it, at once under Reduce Motion.
    pub fn landed(&mut self, path: &str) {
        if path != self.open {
            return;
        }
        match &mut self.stand {
            _ if oni_engine::system::reduce_motion() => self.stand = None,
            Some((_, since @ None)) => *since = Some(Instant::now()),
            _ => {}
        }
    }

    /// The stand-in standing and its opacity, none once its dissolve has run.
    pub fn standing(&self) -> Option<(&Stand, f32)> {
        let (stand, since) = self.stand.as_ref()?;
        let gone = since.map_or(0.0, |t| t.elapsed().as_secs_f32() / DISSOLVE.as_secs_f32());
        (gone < 1.0).then_some((stand, 1.0 - gone))
    }

    /// The stand-in to draw over the canvas and its opacity, let go once its dissolve has run.
    fn over(&mut self) -> Option<(Stand, f32)> {
        let Some((stand, opacity)) = self.standing() else {
            self.stand = None;
            return None;
        };
        Some((stand.clone(), opacity))
    }

    /// Whether a landing of `path` stays hidden: one of another photo while a stand-in stands.
    pub fn hides(&self, path: &str) -> bool {
        self.stand.is_some() && path != self.open
    }

    /// The stand-in over a canvas `pixels` wide and high at `scale`, where the render will lie at fit on the screen's own
    /// pixels; a frame asked for each step of its dissolve.
    pub fn element(&mut self, (pixels, scale): ((u32, u32), f32), window: &mut Window) -> Option<Div> {
        let (s, opacity) = self.over()?;
        if opacity < 1.0 {
            window.request_animation_frame();
        }
        let (x, y, w, h) = oni_engine::viewport::Viewport::default().placement(s.size, (f64::from(pixels.0), f64::from(pixels.1))).image;
        let at = |v: f64| gpui::px((v / f64::from(scale)) as f32);
        Some(div().absolute().left(at(x)).top(at(y)).w(at(w)).h(at(h)).opacity(opacity).child(gpui::img(s.image).size_full()))
    }

    /// The editor left for the gallery: the next opening is one from it.
    pub fn left(&mut self) {
        self.open.clear();
        self.stand = None;
    }
}

/// `path`'s JPEG framed as `geometry` frames it, on the canvas's screen; none for a file carrying none.
fn read(path: &str, side: usize, geometry: &Geometry) -> Option<(Vec<u8>, usize, usize)> {
    oni_engine::scans::stand_in(Path::new(path), side, Screen::DisplayP3, geometry)
}

impl Studio {
    /// What the canvas shows as a photo opens: what stands for it until its render lands, and why its original is out
    /// of reach.
    pub fn opening_shown(&mut self, cx: &mut Context<Self>) {
        self.stand_in(cx);
        self.look_absent(cx);
    }

    /// The open photo's opening on the canvas: from the gallery its tile, its RAW's JPEG where one is kept under its
    /// framing, else read off this thread with its neighbours'; zoomed, the photo left held.
    pub fn stand_in(&mut self, cx: &mut Context<Self>) {
        let (path, geometry) = (self.path().to_string(), self.settings().geometry);
        let tile = self.gallery.tiles.get(&path).cloned();
        let fitted = self.editor.viewport.is_fitted();
        let wanted = self.around();
        let reading = self.canvas.update(cx, |c, cx| {
            let s = &mut c.standing;
            let from_gallery = s.open.is_empty();
            s.open = path.clone();
            if s.stand.as_ref().is_some_and(|(_, since)| since.is_some()) {
                s.stand = None;
            }
            // A JPEG no longer near the open photo leaves GPUI's atlas too, which keeps a picture until told.
            for p in s.kept.keys().filter(|p| !wanted.contains(p)).cloned().collect::<Vec<_>>() {
                if let Some((_, j)) = s.kept.remove(&p) {
                    cx.drop_image(j.image, None);
                }
            }
            let kept = s.kept.get(&path).filter(|(g, _)| *g == geometry).map(|(_, j)| j.clone());
            match (fitted, kept, tile) {
                (false, _, _) => s.stand = None,
                (true, Some(jpeg), _) => s.lay(jpeg),
                (true, None, Some(image)) if from_gallery => {
                    let size = image.size(0);
                    s.lay(Stand { path: path.clone(), image, size: (f64::from(size.width.0), f64::from(size.height.0)), kind: "tile" });
                }
                // From the gallery a photo with no tile yet opens on an empty canvas, never on the photo edited before.
                (true, None, _) if from_gallery && c.shown.as_ref().is_some_and(|l| l.path != path) => c.shown = None,
                _ => {}
            }
            cx.notify();
            wanted.into_iter().filter(|p| oni_decode::route(Path::new(p)) == oni_decode::Branch::Mosaic && !c.standing.kept.contains_key(p)).collect::<Vec<_>>()
        });
        self.read_jpegs(reading, geometry, cx);
    }

    /// The open photo's path, then its neighbours' in the order their JPEGs are read.
    pub(crate) fn around(&self) -> Vec<String> {
        let mut paths = vec![self.path().to_string()];
        paths.extend(AROUND.iter().filter_map(|&by| self.shown_from(self.index, by)).filter(|&i| i != self.index).filter_map(|i| self.paths.get(i).cloned()));
        paths.dedup();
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
                    let waiting = c.standing.open == path && c.shown.as_ref().is_none_or(|l| l.path != path) && c.standing.stand.as_ref().is_none_or(|(s, _)| s.kind != "jpeg" || s.path != path);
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
