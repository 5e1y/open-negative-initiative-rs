//! The crop tool: the open photo whole and clear of its film's edge, how it is framed now, and the frame, the angle, the
//! turns and the mirror the hand leaves it on, one step.

use crate::roll::{Photo, Window};
use crate::{Core, Done, Picture, failed};
use oni_core::command::Command;
use oni_settings::PipelineSettings;
use oni_settings::blocks::FilmEdge;
use oni_settings::cg::Rect;
use oni_settings::frame::{AspectRatio, Geometry};

/// A format the frame can be held to: its key and its two sides, the long one first.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct CropFormat {
    pub key: String,
    pub long: u32,
    pub short: u32,
}

/// How a photo is framed, as the screen shows it.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Framed {
    /// Turned over left to right from where the photo stands, before its turns.
    pub mirrored: bool,
    /// Quarter turns clockwise, laid after it.
    pub quarters: i32,
    /// Degrees counter-clockwise, laid after the turns.
    pub angle: f32,
    /// The part kept, in fractions of the whole photo as turned, before its angle.
    pub frame: Window,
    /// The key of the format it is held to, none for a free one.
    pub format: Option<String>,
    /// Whether that format stands upright.
    pub upright: bool,
}

/// What the crop tool opens on.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct Cropping {
    /// The whole photo as it stands, turned and before any crop, in full-resolution pixels.
    pub width: f64,
    pub height: f64,
    pub framed: Framed,
    pub formats: Vec<CropFormat>,
    /// The widest angle either way, in degrees.
    pub widest: f32,
}

/// The photo's own shape.
const ORIGINAL: &str = "original";

/// The formats offered, squarest first, each with the ratio the settings keep; the others are kept as the frame they cut.
const FORMATS: [(&str, u32, u32, Option<AspectRatio>); 6] = [
    ("1:1", 1, 1, Some(AspectRatio::Square)),
    ("7:6", 7, 6, Some(AspectRatio::SixSeven)),
    ("5:4", 5, 4, Some(AspectRatio::FiveFour)),
    ("4:3", 4, 3, Some(AspectRatio::FourThree)),
    ("3:2", 3, 2, Some(AspectRatio::ThreeTwo)),
    ("16:9", 16, 9, None),
];

fn formats(size: (f64, f64)) -> Vec<CropFormat> {
    let own = CropFormat { key: ORIGINAL.to_string(), long: size.0.max(size.1) as u32, short: size.0.min(size.1) as u32 };
    std::iter::once(own).chain(FORMATS.iter().map(|&(key, long, short, _)| CropFormat { key: key.to_string(), long, short })).collect()
}

/// Whether `g` keeps all of a photo of `image` pixels its angle leaves room for: a frame no hand has drawn.
pub(crate) fn whole(g: &Geometry, image: (f64, f64)) -> bool {
    let fitted = Geometry { crop: Rect::UNIT, ..*g }.straightened(g.angle, image).crop;
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    near(g.crop.x, fitted.x) && near(g.crop.y, fitted.y) && near(g.crop.width, fitted.width) && near(g.crop.height, fitted.height)
}

/// The format `g` is held to on a photo of `image` pixels, and whether it stands upright: the ratio kept with it, else the
/// one the frame drawn has.
fn format(g: &Geometry, image: (f64, f64)) -> (Option<String>, bool) {
    let (w, h) = g.cropped_pixel_size(image);
    // 6:7 is kept as the upright one.
    let upright = g.portrait != (g.ratio == Some(AspectRatio::SixSeven));
    if let Some(ratio) = g.ratio {
        return (FORMATS.iter().find(|f| f.3 == Some(ratio)).map(|f| f.0.to_string()), upright);
    }
    let shape = w.max(h) / w.min(h);
    let drawn = (!whole(g, image)).then(|| formats(image).into_iter().find(|f| (shape / (f64::from(f.long) / f64::from(f.short)) - 1.0).abs() < SAME_SHAPE));
    (drawn.flatten().map(|f| f.key), h > w)
}

/// How the screen shows `g` framing a photo of `image` pixels.
fn shown(g: &Geometry, image: (f64, f64)) -> Framed {
    let (format, upright) = format(g, image);
    Framed { mirrored: false, quarters: 0, angle: g.angle, frame: crate::window::of(g.crop), format, upright }
}

/// How near two shapes are one: a frame of a small file is laid on whole pixels.
const SAME_SHAPE: f64 = 0.002;

/// `g` as `to` frames a photo of `image` pixels, its measuring window turned with it; the frame is held inside the photo.
fn framed(g: &Geometry, to: &Framed, image: (f64, f64)) -> Done<Geometry> {
    let ratio = match to.format.as_deref() {
        None | Some(ORIGINAL) => None,
        Some(key) => FORMATS.iter().find(|f| f.0 == key).ok_or_else(|| failed(format!("No format {key}.")))?.3,
    };
    let mut out = *g;
    if to.mirrored {
        out.mirror();
    }
    let clockwise = if out.turns_back() { 1 } else { -1 };
    out.rotate(i64::from(to.quarters) * clockwise, image);
    let (lo, hi) = Geometry::ANGLE_RANGE;
    out.angle = to.angle.clamp(lo, hi);
    out.crop = crate::window::area(&to.frame);
    out.ratio = ratio;
    out.portrait = ratio.map_or(g.portrait, |r| to.upright != (r == AspectRatio::SixSeven));
    out.fit_crop_inside_image(image);
    Ok(out)
}

#[uniffi::export]
impl Core {
    /// The open photo as the crop tool opens on it.
    pub fn cropping(&self) -> Done<Cropping> {
        let mut st = self.lock();
        let image = st.negative()?.full();
        let g = st.settings().geometry;
        let (width, height) = g.oriented_size(image);
        Ok(Cropping { width, height, framed: shown(&g, image), formats: formats(image), widest: Geometry::ANGLE_RANGE.1 })
    }

    /// Photo `index` whole as it stands turned, before its angle and its crop and clear of its film's edge, `side` on its
    /// long side: what the crop tool moves under the hand. None once another photo is open.
    pub fn whole_picture(&self, index: u32, side: u32) -> Done<Option<Picture>> {
        let mut st = self.lock();
        if st.open != Some(index as usize) {
            return Ok(None);
        }
        let s = st.settings();
        let geometry = Geometry { angle: 0.0, crop: Rect::UNIT, ..s.geometry };
        let on = PipelineSettings { geometry, film_edge: FilmEdge::NONE, ..s.clone() };
        st.developed(&on, side).map(Some)
    }

    /// The open photo framed as `to`, one step; the same framing records none.
    pub fn crop(&self, to: Framed) -> Done<Photo> {
        let mut st = self.lock();
        let image = st.negative()?.full();
        let mut s = st.settings().clone();
        if to == shown(&s.geometry, image) {
            return st.photo();
        }
        s.geometry = framed(&s.geometry, &to, image)?;
        st.store.apply(Command::Write(Box::new(s)));
        let photo = st.photo();
        drop(st);
        self.draw();
        photo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roll::tests::{opened, roll};

    const RAW: (f64, f64) = (6000.0, 4000.0);

    fn close(a: Rect, b: Rect) -> bool {
        [a.x - b.x, a.y - b.y, a.width - b.width, a.height - b.height].iter().all(|d| d.abs() < 1e-9)
    }

    #[test]
    fn a_frame_drawn_on_the_photo_as_the_screen_turned_it_is_laid_whichever_way_the_scan_lies() {
        let to = Framed { mirrored: false, quarters: 1, angle: 0.0, frame: Window { x: 0.1, y: 0.2, width: 0.5, height: 0.4 }, format: None, upright: true };
        let plain = framed(&Geometry::default(), &to, RAW).unwrap();
        assert_eq!(plain.quarter_turns, 3, "clockwise on the screen");
        assert!(close(plain.crop, Rect { x: 0.1, y: 0.4, width: 0.5, height: 0.4 }));
        let flipped = framed(&Geometry { mirrored: true, ..Geometry::default() }, &to, RAW).unwrap();
        // Twin: mirrored, the same turn on the screen is the other one on the scan.
        assert!(flipped.quarter_turns == 1 && close(flipped.crop, plain.crop));
        // Turned over by the tool itself, it lies as one that was: a whole photo's turns read the same.
        let over = framed(&Geometry::default(), &Framed { mirrored: true, ..to.clone() }, RAW).unwrap();
        assert!(over.mirrored && over.quarter_turns == 1 && close(over.crop, plain.crop));
        // A measuring window goes with the picture, never with the frame.
        let window = Some(Rect { x: 0.0, y: 0.0, width: 0.5, height: 1.0 });
        let read = framed(&Geometry { measure_window: window, ..Geometry::default() }, &to, RAW).unwrap().measure_window.unwrap();
        assert!(close(read, Rect { x: 0.0, y: 0.5, width: 1.0, height: 0.5 }), "{read:?}");
    }

    #[test]
    fn a_format_is_read_back_as_it_was_laid_either_way_up() {
        for f in formats(RAW).iter().filter(|f| f.key != ORIGINAL) {
            for upright in [false, true] {
                let long = f64::from(f.long) / f64::from(f.short);
                let (w, h) = if upright { (0.3 / long / 1.5, 0.3) } else { (0.3, 0.3 / long * 1.5) };
                let to = Framed { mirrored: false, quarters: 0, angle: 2.0, frame: Window { x: 0.3, y: 0.3, width: w, height: h }, format: Some(f.key.clone()), upright };
                let g = framed(&Geometry::default(), &to, RAW).unwrap();
                let back = shown(&g, RAW);
                assert_eq!(back.format, to.format);
                assert!(f.long == f.short || back.upright == upright, "{} {upright}", f.key);
                let ratio = g.cropped_pixel_size(RAW);
                g.ratio.inspect(|_| {
                    let mut again = g;
                    again.apply_ratio(RAW, None, oni_settings::geometry::Driving::Width);
                    assert!((again.crop.height - g.crop.height).abs() < 1e-6, "{} is kept as another ratio than {ratio:?}", f.key);
                });
            }
        }
        // Twin: a photo no hand has cut is held to nothing, though it has its own shape.
        assert_eq!(shown(&Geometry::default().straightened(3.0, RAW), RAW).format, None);
        let half = Framed { mirrored: false, quarters: 0, angle: 0.0, frame: Window { x: 0.1, y: 0.1, width: 0.5, height: 0.5 }, format: None, upright: false };
        assert_eq!(shown(&framed(&Geometry::default(), &half, RAW).unwrap(), RAW).format.as_deref(), Some(ORIGINAL));
        assert!(framed(&Geometry::default(), &Framed { format: Some("2:9".into()), ..half }, RAW).is_err());
    }

    #[test]
    fn a_crop_is_one_step_that_moves_no_colour_and_the_tool_sees_the_photo_whole() {
        let Some((root, core)) = roll("crop", 1, None) else { return crate::skipped("SKIPPED the crop: no device") };
        opened(&core, &root);
        let before = core.lock().settings().clone();
        let at = core.cropping().expect("the tool");
        assert_eq!((at.framed.quarters, at.framed.format.clone()), (0, None));
        // Twin: laid as it stands, nothing is recorded.
        assert!(!core.crop(at.framed.clone()).unwrap().can_undo);
        let to = Framed { mirrored: true, quarters: 1, angle: 3.0, frame: Window { x: 0.2, y: 0.2, width: 0.4, height: 0.4 }, ..at.framed };
        assert!(core.crop(to).expect("a crop").can_undo);
        let after = core.lock().settings().clone();
        assert_eq!(PipelineSettings { geometry: before.geometry, ..after.clone() }, before);
        assert!(after.geometry.mirrored && after.geometry.angle == 3.0, "turned over in the same step, its angle as the hand left it");
        let cut = core.extent().unwrap();
        let whole = core.whole_picture(0, 64).unwrap().expect("the photo");
        assert!(cut.width < at.height * 0.5 && whole.height == 64 && whole.width < 64, "turned and uncut: {}x{}", whole.width, whole.height);
        assert!(core.whole_picture(7, 64).unwrap().is_none());
        let undone = core.undo();
        assert_eq!(undone.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(), ["Crop"]);
        assert_eq!(*core.lock().settings(), before, "one step took it all back");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The film's edge stands round the photo the tool never shows it on, and comes back round the frame laid.
    #[test]
    fn a_digital_photo_is_cropped_clear_of_its_film_s_edge() {
        let Some((root, core)) = roll("crop-edge", 1, None) else { return crate::skipped("SKIPPED the crop's edge: no device") };
        opened(&core, &root);
        {
            let mut st = core.lock();
            let mut s = st.settings().clone();
            s.mode = oni_settings::ConversionMode::Digital;
            s.film_edge = FilmEdge { film: true, white: true };
            st.store.apply(Command::Write(Box::new(s)));
        }
        let shape = |p: &Picture| f64::from(p.width) / f64::from(p.height);
        let at = core.cropping().unwrap();
        let whole = core.whole_picture(0, 200).unwrap().unwrap();
        assert!((shape(&whole) - at.width / at.height).abs() < 0.02, "the photo alone");
        let edged = core.extent().unwrap();
        assert!(edged.width > at.width * 1.05 && edged.height > at.height * 1.05, "twin: its render holds the edge");
        let half = Framed { frame: Window { x: 0.25, y: 0.25, width: 0.5, height: 0.5 }, ..at.framed };
        core.crop(half).unwrap();
        let cut = core.extent().unwrap();
        assert!(cut.width > at.width * 0.525 && cut.width < at.width * 0.7, "the edge stands round the new frame: {}", cut.width);
        assert!(core.lock().settings().film_edge != FilmEdge::NONE);
        let _ = std::fs::remove_dir_all(&root);
    }
}
