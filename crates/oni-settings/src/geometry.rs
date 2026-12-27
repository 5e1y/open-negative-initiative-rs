//! `Geometry`'s gestures: mirror, rotate, the remembered framing, the
//! measuring window, the straighten re-fit and the aspect ratio. The crop is in fractions of the
//! upright oriented box, origin bottom left, as Core Image reads it.

use crate::cg::Rect;
use crate::frame::{AspectRatio, Geometry};

pub mod handles;
mod pixels;
pub mod placing;

pub use placing::Placing;

/// A width and a height, in pixels.
pub type Size = (f64, f64);

/// Floor for one side of the crop frame: a frame closed on itself could not be reopened.
pub(crate) const MIN_CROP: f64 = 0.05;

/// The share of the measuring window's width and height no reading takes, on each side: the window is laid on the picture's
/// edge, and one laid a little past it, or aslant, still reads the picture alone, never the film's rebate nor the holder.
pub const MEASURE_MARGIN: f64 = 0.08;

fn max_x(r: Rect) -> f64 {
    r.x + r.width
}

fn max_y(r: Rect) -> f64 {
    r.y + r.height
}

fn intersection(a: Rect, b: Rect) -> Rect {
    let (x0, y0) = (a.x.max(b.x), a.y.max(b.y));
    let (x1, y1) = (max_x(a).min(max_x(b)), max_y(a).min(max_y(b)));
    if x1 <= x0 || y1 <= y0 {
        return Rect { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };
    }
    Rect { x: x0, y: y0, width: x1 - x0, height: y1 - y0 }
}

/// A ratio and its orientation remembered for the next photo; a free frame is none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    pub ratio: AspectRatio,
    pub portrait: bool,
}

impl Framing {
    pub fn new(ratio: Option<AspectRatio>, portrait: bool) -> Option<Framing> {
        Some(Framing { ratio: ratio?, portrait })
    }
}

/// Which side a ratio is held by: the one the hand drags.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Driving {
    Width,
    Height,
}

impl Geometry {
    /// The picture and the frame flipped together, so the crop keeps the content it was placed on; the angle, laid after the
    /// mirrors, turns the other way.
    pub fn mirror(&mut self) {
        self.mirrored = !self.mirrored;
        self.angle = 0.0 - self.angle;
        self.crop.x = 1.0 - max_x(self.crop);
        self.measure_window = self.measure_window.map(|w| Rect { x: 1.0 - max_x(w), ..w });
    }

    pub fn mirror_vertically(&mut self) {
        self.mirrored_vertically = !self.mirrored_vertically;
        self.angle = 0.0 - self.angle;
        self.crop.y = 1.0 - max_y(self.crop);
        self.measure_window = self.measure_window.map(|w| Rect { y: 1.0 - max_y(w), ..w });
    }

    /// The crop removed for the length of a crop gesture, the straightened bounding box shown.
    pub fn without_crop(&self) -> Geometry {
        Geometry { crop: Rect::UNIT, crop_bypassed: true, ..*self }
    }

    /// Whether a quarter turn, laid before the mirrors, shows the other way round.
    pub fn turns_back(&self) -> bool {
        self.mirrored != self.mirrored_vertically
    }

    /// The image and the frame rotated together, a locked ratio stood the other way up with them; `image` is raw.
    pub fn rotate(&mut self, quarters: i64, image: Size) {
        self.quarter_turns = (self.quarter_turns + quarters).rem_euclid(4);
        let shown = if self.turns_back() { -quarters } else { quarters };
        for _ in 0..shown.rem_euclid(4) {
            self.portrait ^= self.ratio.is_some();
            self.crop = rotated_crop(self.crop);
            self.measure_window = self.measure_window.map(rotated_crop);
        }
        self.apply_ratio(image, None, Driving::Width);
        self.fit_crop_inside_image(image);
    }

    /// The remembered framing taken whatever the frame held, the crop cut to it in place.
    pub fn adopt(&mut self, remembered: Framing, image: Size) {
        self.ratio = Some(remembered.ratio);
        self.portrait = remembered.portrait;
        self.apply_ratio(image, None, Driving::Width);
        self.fit_crop_inside_image(image);
    }

    /// What a reading takes of what stage 0 hands on, the crop or the whole frame while it is bypassed: the measuring
    /// window clear of its margin, the crop's own while none is laid; `None` when it leaves nothing out.
    pub fn read_in_crop(&self) -> Option<Rect> {
        let read = clear_of_margin(self.measure_window.unwrap_or(self.crop));
        let seen = relative(read, if self.crop_bypassed { Rect::UNIT } else { self.crop });
        (seen != Rect::UNIT).then_some(seen)
    }

    /// Arming an untouched window lays it on the crop it follows; a placed one is left alone.
    pub fn propose_measure_window(&mut self) {
        self.measure_window.get_or_insert(self.crop);
    }

    pub fn oriented_size(&self, image: Size) -> Size {
        if self.quarter_turns.rem_euclid(2) == 1 { (image.1, image.0) } else { image }
    }

    /// The frame kept inside the rotated photo with no void: under the threshold only the position
    /// clamps, past it both sides scale by one factor.
    pub fn fit_crop_inside_image(&mut self, image: Size) {
        self.normalise_crop();
        let size = self.oriented_size(image);
        if self.angle == 0.0 || size.0 <= 0.0 || size.1 <= 0.0 {
            return;
        }
        let t = f64::from(self.angle).to_radians();
        let (c, s) = (libm::cos(t), libm::sin(t));
        let crop = self.crop;
        let mut a = crop.width * size.0 / 2.0;
        let mut b = crop.height * size.1 / 2.0;
        let mut dx = (crop.x + crop.width / 2.0 - 0.5) * size.0;
        let mut dy = (crop.y + crop.height / 2.0 - 0.5) * size.1;
        let mut footprint = (a * c.abs() + b * s.abs(), a * s.abs() + b * c.abs());
        if footprint.0 <= 0.0 || footprint.1 <= 0.0 {
            return;
        }
        if footprint.0 > size.0 / 2.0 || footprint.1 > size.1 / 2.0 {
            let k = (size.0 / 2.0 / footprint.0).min(size.1 / 2.0 / footprint.1);
            a *= k;
            b *= k;
            footprint = (footprint.0 * k, footprint.1 * k);
        }
        // The centre is clamped in the image's own frame, rotated by −θ, then put back upright.
        let room = ((size.0 / 2.0 - footprint.0).max(0.0), (size.1 / 2.0 - footprint.1).max(0.0));
        let u = (dx * c + dy * s).clamp(-room.0, room.0);
        let v = (-dx * s + dy * c).clamp(-room.1, room.1);
        dx = u * c - v * s;
        dy = u * s + v * c;
        self.crop = Rect {
            x: (dx + size.0 / 2.0 - a) / size.0,
            y: (dy + size.1 / 2.0 - b) / size.1,
            width: 2.0 * a / size.0,
            height: 2.0 * b / size.1,
        };
    }

    /// One straightening gesture expressed on its starting frame, so the shrink never ratchets.
    pub fn straightened(&self, angle: f32, image: Size) -> Geometry {
        let mut fitted = *self;
        fitted.angle = angle;
        fitted.fit_crop_inside_image(image);
        fitted
    }

    /// The frame fitted to the ratio, `anchor` the point that stays put: the corner opposite the
    /// one dragged, or the centre; `image` is raw, oriented here.
    pub fn apply_ratio(&mut self, image: Size, anchor: Option<(f64, f64)>, driving: Driving) {
        let Some(ratio) = self.ratio else { return };
        let size = self.oriented_size(image);
        if size.0 <= 0.0 || size.1 <= 0.0 {
            return;
        }
        let wanted = if self.portrait { 1.0 / ratio.value() } else { ratio.value() };
        let target = wanted * size.1 / size.0;
        let crop = self.crop;
        let point = anchor.unwrap_or((crop.x + crop.width / 2.0, crop.y + crop.height / 2.0));
        let relative = (
            if crop.width > 0.0 { (point.0 - crop.x) / crop.width } else { 0.5 },
            if crop.height > 0.0 { (point.1 - crop.y) / crop.height } else { 0.5 },
        );
        let (mut width, mut height);
        match driving {
            Driving::Width => {
                width = crop.width;
                height = width / target;
                if height > 1.0 {
                    height = crop.height.min(1.0);
                    width = height * target;
                }
            }
            Driving::Height => {
                height = crop.height;
                width = height * target;
                if width > 1.0 {
                    width = crop.width.min(1.0);
                    height = width / target;
                }
            }
        }
        // The floor carries to the other side, never alone: crushing one side would break the ratio.
        if width < MIN_CROP {
            width = MIN_CROP;
            height = width / target;
        }
        if height < MIN_CROP {
            height = MIN_CROP;
            width = height * target;
        }
        self.crop = Rect { x: point.0 - relative.0 * width, y: point.1 - relative.1 * height, width: width.min(1.0), height: height.min(1.0) };
        self.normalise_crop();
    }

    pub(crate) fn normalise_crop(&mut self) {
        let mut c = self.crop;
        c.width = c.width.clamp(MIN_CROP, 1.0);
        c.height = c.height.clamp(MIN_CROP, 1.0);
        c.x = c.x.clamp(0.0, 1.0 - c.width);
        c.y = c.y.clamp(0.0, 1.0 - c.height);
        self.crop = c;
    }
}

/// `rect` seen from inside `base`; a rect missing `base`, or a side not a number, reads as the whole of it.
pub fn relative(rect: Rect, base: Rect) -> Rect {
    let cut = intersection(rect, base);
    if !(base.width > 0.0 && base.height > 0.0 && cut.width > 0.0 && cut.height > 0.0) {
        return Rect::UNIT;
    }
    Rect { x: (cut.x - base.x) / base.width, y: (cut.y - base.y) / base.height, width: cut.width / base.width, height: cut.height / base.height }
}

/// The inverse of `relative`.
pub fn absolute(rect: Rect, base: Rect) -> Rect {
    Rect { x: base.x + rect.x * base.width, y: base.y + rect.y * base.height, width: rect.width * base.width, height: rect.height * base.height }
}

/// What is read of a measuring `window`: all of it but its margin.
pub fn clear_of_margin(window: Rect) -> Rect {
    let (dx, dy) = (window.width * MEASURE_MARGIN, window.height * MEASURE_MARGIN);
    Rect { x: window.x + dx, y: window.y + dy, width: window.width - 2.0 * dx, height: window.height - 2.0 * dy }
}

/// The measuring window that reads `read`, past the scan where `read` comes near its edge: the inverse of `clear_of_margin`.
pub fn read_as(read: Rect) -> Rect {
    let whole = 1.0 - 2.0 * MEASURE_MARGIN;
    let (width, height) = (read.width / whole, read.height / whole);
    Rect { x: read.x - width * MEASURE_MARGIN, y: read.y - height * MEASURE_MARGIN, width, height }
}

/// The part of a measuring window that lies on the scan.
pub(crate) fn on_scan(window: Rect) -> Rect {
    intersection(window, Rect::UNIT)
}

pub fn rotated_crop(crop: Rect) -> Rect {
    Rect { x: 1.0 - max_y(crop), y: crop.x, width: crop.height, height: crop.width }
}

/// `Geometry.pixelLabel`.
pub fn pixel_label(size: Size) -> String {
    format!("{:.0} × {:.0} px", size.0, size.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: Size = (6000.0, 4000.0);

    fn close(a: Rect, b: Rect) -> bool {
        (a.x - b.x).abs() < 1e-9 && (a.y - b.y).abs() < 1e-9 && (a.width - b.width).abs() < 1e-9 && (a.height - b.height).abs() < 1e-9
    }

    #[test]
    fn a_mirror_keeps_the_crop_on_its_content() {
        let mut g = Geometry { crop: Rect { x: 0.1, y: 0.2, width: 0.3, height: 0.4 }, measure_window: Some(Rect { x: 0.0, y: 0.0, width: 0.5, height: 0.5 }), ..Geometry::default() };
        g.mirror();
        assert!(g.mirrored && close(g.crop, Rect { x: 0.6, y: 0.2, width: 0.3, height: 0.4 }));
        assert!(close(g.measure_window.unwrap(), Rect { x: 0.5, y: 0.0, width: 0.5, height: 0.5 }));
        g.mirror_vertically();
        assert!(close(g.crop, Rect { x: 0.6, y: 0.4, width: 0.3, height: 0.4 }));
        // Twin: mirroring twice is the frame it started from.
        g.mirror();
        g.mirror_vertically();
        assert!(!g.mirrored && close(g.crop, Rect { x: 0.1, y: 0.2, width: 0.3, height: 0.4 }));
    }

    /// Where a point of the raw scan, in fractions of it from its centre, y down, falls in the crop `g` keeps.
    fn in_crop(g: &Geometry, p: (f64, f64)) -> (f64, f64) {
        let at = g.placing(RAW).on_frame(crate::cg::Point::new(p.0, p.1));
        (at.x, at.y)
    }

    #[test]
    fn a_turn_and_a_mirror_keep_the_crop_and_the_angle_on_their_content() {
        let start = Geometry { crop: Rect { x: 0.3, y: 0.35, width: 0.2, height: 0.3 }, angle: 4.0, ..Geometry::default() };
        let points = [(0.35, 0.4), (0.45, 0.6), (0.4, 0.5)];
        let mut flipped = start;
        flipped.mirror();
        let mut turned = flipped;
        turned.rotate(1, RAW);
        for p in points {
            let (a, b, c) = (in_crop(&start, p), in_crop(&flipped, p), in_crop(&turned, p));
            assert!((b.0 - (1.0 - a.0)).abs() < 1e-3 && (b.1 - a.1).abs() < 1e-3, "flipped: {a:?} at {b:?}");
            // Mirrored, a turn counter-clockwise shows clockwise: the left edge rises to the top.
            assert!((c.0 - (1.0 - b.1)).abs() < 1e-3 && (c.1 - b.0).abs() < 1e-3, "turned: {b:?} at {c:?}");
            // Twin: the angle left as it was, the picture leans the other way in its frame.
            let leaning = in_crop(&Geometry { angle: 4.0, ..flipped }, p);
            assert!((leaning.0 - b.0).abs() + (leaning.1 - b.1).abs() > 1e-3 || p == (0.5, 0.5));
        }
    }

    #[test]
    fn a_turn_stands_a_locked_ratio_the_other_way_up_and_cuts_nothing() {
        let mut g = Geometry { ratio: Some(AspectRatio::ThreeTwo), ..Geometry::default() };
        g.apply_ratio(RAW, None, Driving::Width);
        assert_eq!(g.crop, Rect::UNIT);
        g.rotate(1, RAW);
        assert!(g.portrait && close(g.crop, Rect::UNIT), "{:?}", g.crop);
        // Twin: the ratio left lying cuts the upright photo.
        let mut lying = Geometry { portrait: false, ..g };
        lying.apply_ratio(RAW, None, Driving::Width);
        assert!(lying.crop.height < 0.5);
    }

    #[test]
    fn four_quarter_turns_return_the_frame_and_one_swaps_its_sides() {
        let start = Rect { x: 0.1, y: 0.2, width: 0.3, height: 0.4 };
        let mut g = Geometry { crop: start, ..Geometry::default() };
        g.rotate(1, RAW);
        assert_eq!(g.quarter_turns, 1);
        assert!(close(g.crop, Rect { x: 0.4, y: 0.1, width: 0.4, height: 0.3 }));
        assert_eq!(g.oriented_size(RAW), (4000.0, 6000.0));
        g.rotate(3, RAW);
        assert!(g.quarter_turns == 0 && close(g.crop, start));
        // Twin: a negative turn goes the other way round.
        let mut back = Geometry { crop: start, ..Geometry::default() };
        back.rotate(-1, RAW);
        assert_eq!(back.quarter_turns, 3);
        assert!(!close(back.crop, Rect { x: 0.4, y: 0.1, width: 0.4, height: 0.3 }));
    }

    #[test]
    fn a_ratio_cuts_the_frame_about_its_anchor_and_holds_the_floor() {
        let mut g = Geometry { ratio: Some(AspectRatio::Square), ..Geometry::default() };
        g.apply_ratio(RAW, None, Driving::Width);
        // Square on a 3:2 frame: the width shrinks to two thirds about the centre.
        assert!(close(g.crop, Rect { x: 1.0 / 6.0, y: 0.0, width: 2.0 / 3.0, height: 1.0 }), "{:?}", g.crop);
        let px = g.cropped_pixel_size(RAW);
        assert!((px.0 - px.1).abs() < 1e-6, "square in pixels: {px:?}");
        // Portrait flips the ratio.
        let mut p = Geometry { ratio: Some(AspectRatio::ThreeTwo), portrait: true, ..Geometry::default() };
        p.apply_ratio(RAW, None, Driving::Width);
        let px = p.cropped_pixel_size(RAW);
        assert!((px.1 / px.0 - 1.5).abs() < 1e-6, "{px:?}");
        // Anchored at the bottom-left corner, that corner stays.
        let mut a = Geometry { crop: Rect { x: 0.2, y: 0.1, width: 0.6, height: 0.6 }, ratio: Some(AspectRatio::Square), ..Geometry::default() };
        a.apply_ratio(RAW, Some((0.2, 0.1)), Driving::Width);
        assert!((a.crop.x - 0.2).abs() < 1e-9 && (a.crop.y - 0.1).abs() < 1e-9);
        // Twin: no ratio leaves the frame as it was.
        let mut free = Geometry { crop: Rect { x: 0.2, y: 0.1, width: 0.6, height: 0.6 }, ..Geometry::default() };
        free.apply_ratio(RAW, None, Driving::Width);
        assert!(close(free.crop, Rect { x: 0.2, y: 0.1, width: 0.6, height: 0.6 }));
    }

    #[test]
    fn straightening_refits_the_frame_inside_the_turned_photo() {
        let g = Geometry::default();
        let s = g.straightened(5.0, RAW);
        // The full frame shrinks by the inscribed factor, about the centre.
        let (c, s5) = (5f64.to_radians().cos(), 5f64.to_radians().sin());
        let k = (RAW.0 / (RAW.0 * c + RAW.1 * s5)).min(RAW.1 / (RAW.0 * s5 + RAW.1 * c));
        assert!((s.crop.width - k).abs() < 1e-6 && (s.crop.height - k).abs() < 1e-6, "{:?} for {k}", s.crop);
        assert!((s.crop.x + s.crop.width / 2.0 - 0.5).abs() < 1e-9);
        // Every corner of the kept frame lies inside the turned photo.
        let t = 5f64.to_radians();
        for (fx, fy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            let px = ((s.crop.x + fx * s.crop.width - 0.5) * RAW.0, (s.crop.y + fy * s.crop.height - 0.5) * RAW.1);
            let (u, v) = (px.0 * t.cos() + px.1 * t.sin(), -px.0 * t.sin() + px.1 * t.cos());
            assert!(u.abs() <= RAW.0 / 2.0 + 1e-6 && v.abs() <= RAW.1 / 2.0 + 1e-6, "corner ({fx}, {fy}) outside: {u} {v}");
        }
        // Twin: from the gesture's starting frame, going back to zero restores it; refitting live would ratchet.
        assert!(close(s.straightened(0.0, RAW).crop, s.crop));
        assert!(close(g.straightened(0.0, RAW).crop, Rect::UNIT));
    }

    #[test]
    fn the_measuring_window_reads_inside_the_crop() {
        let mut g = Geometry { crop: Rect { x: 0.2, y: 0.2, width: 0.6, height: 0.6 }, ..Geometry::default() };
        let followed = g.read_in_crop().unwrap();
        assert!(close(followed, Rect { x: 0.08, y: 0.08, width: 0.84, height: 0.84 }), "{followed:?}");
        g.propose_measure_window();
        assert_eq!(g.measure_window, Some(g.crop), "laid on the crop it followed");
        assert!(close(g.read_in_crop().unwrap(), followed), "and reads what it read");
        assert!(close(read_as(absolute(followed, g.crop)), g.crop), "a reading and its window are each other's inverse");
        // Twin: read to its edge, the window would hold what stands round the picture.
        assert!(!close(g.crop, clear_of_margin(g.crop)));
        // Twin: a placed window is never replaced by a new proposal.
        g.measure_window = Some(Rect { x: 0.3, y: 0.3, width: 0.1, height: 0.1 });
        g.propose_measure_window();
        assert!(close(g.measure_window.unwrap(), Rect { x: 0.3, y: 0.3, width: 0.1, height: 0.1 }));
        assert_eq!(pixel_label((4000.4, 2666.6)), "4000 × 2667 px");
    }
}
