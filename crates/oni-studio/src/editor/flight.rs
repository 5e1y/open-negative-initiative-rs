//! A photo's flights between the gallery and the canvas: opened from its tile, its preview flies to where the canvas
//! lays it, the tile first cross-fading into it in the tile's place; left, the canvas's picture flies back into the tile,
//! which cross-fades in over it there.

use crate::ds::{geom, motion};
use crate::editor::canvas::CanvasView;
use crate::editor::canvas::walk::{Flight, Travel, share};
use crate::editor::stand_in::{Picture, guessed_full};
use crate::studio::Studio;
use gpui::{AnyElement, App, Bounds, IntoElement, ParentElement, Pixels, Styled, div, point, size};
use oni_engine::viewport::{Size, Viewport};

/// The open photo flying back into its tile: which photo, the canvas's picture and its shape, where the canvas laid it
/// and the canvas's room in the window as it left, and its travel, resting in the tile while the tile cross-fades in.
#[derive(Clone)]
pub struct Homing {
    pub index: usize,
    pub path: String,
    pub picture: Picture,
    aspect: f64,
    from: Bounds<Pixels>,
    room: Bounds<Pixels>,
    pub travel: Travel,
}

/// The picture the canvas shows of `path` and the full size it lays the photo at: its render, else what stands for it.
pub(crate) fn canvas_picture(c: &CanvasView, path: &str) -> Option<(Picture, Size)> {
    if let Some(l) = c.shown.as_ref().filter(|l| l.path == path) {
        let (x, y, w, h) = l.view.0.placement(l.full, l.view.1).image;
        let (px, py, pw, ph) = l.placed;
        let (w, h) = (w.max(1.0), h.max(1.0));
        return Some((Picture::Render(l.buffer.clone(), ((px - x) / w, (py - y) / h, pw / w, ph / h)), l.full));
    }
    let (s, _) = c.standing.standing().filter(|(s, _)| s.path == path)?;
    Some((s.picture.clone(), guessed_full(s.size, c.last_full)))
}

/// Where the canvas `c`, lying at `room` in the window, lays a photo of `full` under `viewport`.
pub(crate) fn on_canvas(c: &CanvasView, viewport: Viewport, full: Size, room: Bounds<Pixels>) -> Bounds<Pixels> {
    let ((w, h), scale) = c.size.get();
    let (x, y, pw, ph) = viewport.placement(full, (f64::from(w), f64::from(h))).image;
    // The photo lies on the screen's own pixels, finer than the points every other length keeps to.
    let at = |v: f64| gpui::px((v / f64::from(scale)) as f32);
    Bounds { origin: point(room.origin.x + at(x), room.origin.y + at(y)), size: size(at(pw), at(ph)) }
}

impl Studio {
    /// The open photo's flight back into its tile as the editor is left: the canvas's picture from where the canvas lays
    /// it; none without a tile drawn to land in, with frames together or under Reduce Motion.
    pub(crate) fn homing(&self, cx: &App) -> Option<Homing> {
        self.gallery.tiles.get(self.path()).filter(|_| !self.together() && self.editor.split.is_none())?;
        let c = self.canvas.read(cx);
        let (picture, full) = canvas_picture(c, self.path())?;
        let room = geom::get("canvas")?;
        let from = on_canvas(c, self.editor.viewport, full, room);
        let travel = Travel::start(motion::TRAVEL, 0.1)?.resting(motion::CROSS_FADE.get());
        Some(Homing { index: self.index, path: self.path().to_string(), picture, aspect: full.0 / full.1.max(1.0), from, room, travel })
    }

    /// A photo opened from the gallery on its way from its tile to where the canvas will lay it, over the whole window
    /// and shown within its tile at first, within the canvas at last; or the way back, into its tile as the grid lays it.
    pub fn flight_view(&self, cx: &App) -> Vec<AnyElement> {
        let now = motion::now();
        if let Some(h) = self.gallery.homing.as_ref() {
            let Some(gone) = h.travel.gone() else { return Vec::new() };
            // The grid's first frame lays the tile: until then the next frame is asked, the tile held blank.
            let Some(tile) = geom::get(&format!("tile-{}", h.index)) else { return vec![motion::next_frame().into_any_element()] };
            let (laid, seen) = Flight { tile, travel: h.travel, crossing: None }.at(h.aspect, h.from, h.room, 1.0 - gone);
            // Landed, the photo rests in its tile as the tile cross-fades in over it.
            let shown = share(h.travel.arrives(), now, motion::CROSS_FADE.get());
            return self.flown(&h.picture, (laid, seen), (&h.path, tile, shown));
        }
        let c = self.canvas.read(cx);
        let Some(((flight, gone), (stand, _))) = c.standing.flying().zip(c.standing.standing()) else { return Vec::new() };
        let Some(room) = geom::get("canvas") else { return Vec::new() };
        let to = on_canvas(c, self.editor.viewport, guessed_full(stand.size, c.last_full), room);
        let (laid, seen) = flight.at(stand.size.0 / stand.size.1.max(1.0), to, room, gone);
        self.flown(&stand.picture, (laid, seen), (&stand.path, flight.tile, flight.tile_shown(now)))
    }

    /// A flying `picture` laid at `laid`, cut to `seen`, both in the window, the next frame asked; over it, `path`'s tile
    /// drawn as the grid draws it at `tile`, `shown` of the way in.
    fn flown(&self, picture: &Picture, (laid, seen): (Bounds<Pixels>, Bounds<Pixels>), (path, tile, shown): (&str, Bounds<Pixels>, f32)) -> Vec<AnyElement> {
        let inner = div().absolute().left(laid.origin.x - seen.origin.x).top(laid.origin.y - seen.origin.y).w(laid.size.width).h(laid.size.height);
        let seen = div().absolute().left(seen.origin.x).top(seen.origin.y).w(seen.size.width).h(seen.size.height).overflow_hidden();
        let mut drawn = vec![seen.child(inner.child(picture.element())).child(motion::next_frame()).into_any_element()];
        if let Some(t) = self.gallery.tiles.get(path).filter(|_| shown > 0.0) {
            let over = div().absolute().left(tile.origin.x).top(tile.origin.y).w(tile.size.width).h(tile.size.height).opacity(shown);
            drawn.push(over.child(self.tile_picture(t.clone(), path)).into_any_element());
        }
        drawn
    }
}
