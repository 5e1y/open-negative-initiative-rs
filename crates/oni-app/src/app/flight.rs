//! A photo's flight between the screens: the editor opening on it from the gallery and the gallery coming
//! back to it, the export opening on it from the editor and closing back onto it; the window draws the
//! flight and lands it where the next screen lays the photo, Rust names its picture and where it leaves.

use super::*;
use crate::travels::{self, Travel};
use crate::{Flight, FlightRoute, Place, Walk};

impl Ctl {
    /// The tile of `path` where the grid lays it now, in the window's points, with its index; none while
    /// it lies outside the laid cells.
    pub(super) fn tile_in_window(&self, path: &str) -> Option<(usize, Place)> {
        let w = self.window()?;
        let lib = w.global::<Library>();
        let s = self.state.borrow();
        let i = s.order.iter().position(|p| p == path)?;
        if !s.visible.contains(&i) {
            return None;
        }
        let frame = s.layout.frame(i)?;
        Some((i, Place { x: lib.get_grid_x() + frame.x, y: lib.get_grid_y() + frame.y - s.scroll, width: frame.width, height: s.layout.tile.1 }))
    }

    /// Where the whole photo lies on the canvas now, in the window's points, past the canvas's edges when zoomed,
    /// with the canvas's room, which shows a part of it; none before it has placed one.
    fn photo_in_window(&self) -> Option<(Place, Place)> {
        let w = self.window()?;
        let (c, f) = (w.global::<Canvas>(), w.global::<Flight>());
        let (x, y) = (f.get_canvas_x(), f.get_canvas_y());
        let room = Place { x, y, width: c.get_width(), height: c.get_height() };
        (c.get_image_width() > 0.0 && c.get_image_height() > 0.0).then(|| {
            (Place { x: x + c.get_image_x(), y: y + c.get_image_y(), width: c.get_image_width(), height: c.get_image_height() }, room)
        })
    }

    /// Where the canvas shows its picture now, in the window's points; none before it has placed one.
    fn canvas_in_window(&self) -> Option<Place> {
        let w = self.window()?;
        let (c, f) = (w.global::<Canvas>(), w.global::<Flight>());
        (c.get_frame_width() > 0.0 && c.get_frame_height() > 0.0).then(|| Place {
            x: f.get_canvas_x() + c.get_frame_x(),
            y: f.get_canvas_y() + c.get_frame_y(),
            width: c.get_frame_width(),
            height: c.get_frame_height(),
        })
    }

    /// The flight of `path`'s thumbnail from `from`; none without a thumbnail or under Reduce Motion, the
    /// next screen then showing as it lands.
    fn fly(&self, path: &str, route: FlightRoute, (from, from_clip): (Place, Place), tile: Option<(usize, Place)>) {
        let Some(w) = self.window() else { return };
        let what = format!("{} of {}", flown(route), crate::anonymity::token(path));
        if w.global::<crate::Motion>().get_reduced() {
            return travels::refused(&format!("flight {what}"), "under Reduce Motion");
        }
        let picture = {
            let s = self.state.borrow();
            s.fingerprints.get(path).and_then(|f| s.thumbs.get(f))
        };
        let Some(picture) = picture else { return travels::refused(&format!("flight {what}"), "no thumbnail in memory") };
        let f = w.global::<Flight>();
        let (index, place) = tile.map_or((-1, Place::default()), |(i, p)| (i as i32, p));
        f.set_picture(picture);
        f.set_route(route);
        f.set_from(from);
        f.set_from_clip(from_clip);
        f.set_tile(index);
        f.set_tile_place(place);
        f.set_timed(false);
        f.set_arrived(false);
        f.set_serial(f.get_serial() + 1);
        f.set_flying(true);
        travels::started(Travel::Flight, f.get_serial(), format!("flight {} {what}", f.get_serial()));
    }

    /// The gallery's tile lifting into the canvas, started before the editor shows: only a tile on screen flies.
    pub(super) fn fly_into_editor(&self, path: &str) {
        match self.tile_in_window(path) {
            Some(tile) => self.fly(path, FlightRoute::IntoEditor, (tile.1.clone(), tile.1.clone()), Some(tile)),
            None => travels::refused(&format!("flight into the editor of {}", crate::anonymity::token(path)), "its tile not on screen"),
        }
    }

    /// The canvas's photo shrinking into its tile, whose place the grid lays as it shows (`aim_flight`).
    pub(super) fn fly_into_gallery(&self, path: &str) {
        if let Some(from) = self.photo_in_window() {
            self.fly(path, FlightRoute::IntoGallery, from, None);
        }
    }

    /// The canvas's photo moving onto the export's lone preview, started before the export shows.
    pub(super) fn fly_into_export(&self, path: &str) {
        if let Some(from) = self.photo_in_window() {
            self.fly(path, FlightRoute::IntoExport, from, None);
        }
    }

    /// The export's lone preview moving back onto the canvas, from where the export laid it.
    pub(super) fn fly_out_of_export(&self, path: &str) {
        let Some(w) = self.window() else { return };
        let from = w.global::<Flight>().get_slot();
        if from.width > 0.0 {
            self.fly(path, FlightRoute::OutOfExport, (from.clone(), from), None);
        }
    }

    /// The tile a flight back to the gallery lands in, each time the grid lays its cells.
    pub(super) fn aim_flight(&self) {
        let Some(w) = self.window() else { return };
        let f = w.global::<Flight>();
        if !f.get_flying() || f.get_route() != FlightRoute::IntoGallery {
            return;
        }
        let open = self.state.borrow().open_path().map(str::to_string);
        let Some((index, place)) = open.and_then(|p| self.tile_in_window(&p)) else { return };
        f.set_tile(index as i32);
        f.set_tile_place(place);
    }

    /// The way the editor walks to `to` from the photo open, in the gallery's order: 1 forward, -1 back; none, said in
    /// the log, where no walk plays.
    pub(super) fn walk_way(&self, to: &str) -> Option<i32> {
        let w = self.window()?;
        let refused = if w.global::<App>().get_gallery() {
            Some("from the gallery")
        } else if w.global::<crate::Exporting>().get_shown() {
            Some("from the export")
        } else if w.global::<crate::Motion>().get_reduced() {
            Some("under Reduce Motion")
        } else {
            None
        };
        if let Some(why) = refused {
            travels::refused(&format!("walk to {}", crate::anonymity::token(to)), why);
            return None;
        }
        let s = self.state.borrow();
        let left = s.open_path().filter(|p| *p != to)?;
        let at = |p: &str| s.order.iter().position(|o| o == p);
        Some(match (at(left), at(to)) {
            (Some(a), Some(b)) if b < a => -1,
            _ => 1,
        })
    }

    /// The photo left steps aside the `way` the walk to `to` goes: the picture the canvas shows, played once what comes
    /// is ready, so the walk never lands on an empty canvas.
    pub(super) fn walk_aside(&self, way: i32, to: &str) {
        let Some(w) = self.window() else { return };
        let Some(from) = self.canvas_in_window() else { return travels::refused(&format!("walk to {}", crate::anonymity::token(to)), "no picture on the canvas") };
        let (canvas, walk) = (w.global::<Canvas>(), w.global::<Walk>());
        walk.set_picture(canvas.get_frame());
        walk.set_clip_width(canvas.get_frame_clip_width());
        walk.set_clip_height(canvas.get_frame_clip_height());
        walk.set_from(from);
        walk.set_way(way);
        walk.set_timed(false);
        walk.set_serial(walk.get_serial() + 1);
        walk.set_walking(true);
        travels::started(Travel::Walk, walk.get_serial(), format!("walk {} to {}, {}", walk.get_serial(), crate::anonymity::token(to), if way < 0 { "back" } else { "forward" }));
    }

    /// Prepare takes the screen, as a photo of a roll never prepared opens it once its roll is read: a photo
    /// flying into the editor never lands on a canvas no longer shown.
    pub(super) fn flight_left(&self) {
        let Some(w) = self.window() else { return };
        let f = w.global::<Flight>();
        if f.get_route() == FlightRoute::IntoEditor {
            f.set_flying(false);
            f.set_landing(false);
        }
    }
}

/// A route's words in the log.
fn flown(route: FlightRoute) -> &'static str {
    match route {
        FlightRoute::IntoEditor => "into the editor",
        FlightRoute::IntoGallery => "into the gallery",
        FlightRoute::IntoExport => "into the export",
        FlightRoute::OutOfExport => "out of the export",
    }
}
