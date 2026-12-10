//! The crop: its frame drawn over the photo shown whole while the Crop tab shows, a handle dragged moving it, held to
//! its ratio about the point opposite the hand and fitted inside the turned photo; beside it the ratios, turns and mirrors.

use super::{Choice, Gesture, Hand, Laying, Mode, Picked};
use crate::{Eyes, Prefs, Tab};
use oni_settings::PipelineSettings;
use oni_settings::cg::Rect;
use oni_settings::frame::{AspectRatio, Geometry};
use oni_settings::geometry::Driving;
use oni_settings::geometry::handles::{self, Handle};

const RATIOS: [(&str, Option<AspectRatio>); 6] = [
    (oni_i18n::marked("Free"), None),
    ("3:2", Some(AspectRatio::ThreeTwo)),
    ("4:3", Some(AspectRatio::FourThree)),
    ("1:1", Some(AspectRatio::Square)),
    ("6:7", Some(AspectRatio::SixSeven)),
    ("5:4", Some(AspectRatio::FiveFour)),
];
const VERTICAL: &str = oni_i18n::marked("Vertical");
const ROTATE: &str = oni_i18n::marked("Rotate");
const MIRROR: &str = "Mirror Horizontally";
const MIRROR_VERTICALLY: &str = oni_i18n::marked("Mirror Vertically");
/// Laid by the Reset beside the kept size, shown while the frame is off its rest.
const RESET: &str = "Reset";
/// The block the turns and mirrors stand in, after Straighten.
const TURNS: &str = oni_i18n::marked("Rotate & Mirror");

pub struct Crop;

impl Mode for Crop {
    fn id(&self) -> &'static str {
        "crop.frame"
    }

    fn label(&self) -> &'static str {
        oni_i18n::marked("Crop")
    }

    fn hint(&self) -> &'static str {
        ""
    }

    fn step(&self) -> &'static str {
        oni_i18n::marked("Crop")
    }

    fn missed(&self) -> &'static str {
        ""
    }

    fn tab(&self) -> Tab {
        Tab::Crop
    }

    fn block(&self) -> &'static str {
        oni_i18n::marked("Aspect Ratio")
    }

    fn offered(&self, _s: &PipelineSettings) -> bool {
        true
    }

    fn hand(&self) -> Hand {
        Hand::Frame
    }

    fn stays(&self) -> bool {
        true
    }

    fn read(&self, _eyes: &dyn Eyes, _path: &str, _s: &PipelineSettings, _gesture: &Gesture, _prefs: Prefs) -> Option<Picked> {
        None
    }

    fn lay(&self, _picked: &Picked, _s: &PipelineSettings) -> Option<Laying> {
        None
    }

    fn frame(&self, s: &PipelineSettings) -> Option<Rect> {
        Some(s.geometry.crop)
    }

    fn framed(&self, s: &PipelineSettings, handle: Handle, proposed: Rect, scan: (f64, f64)) -> Option<PipelineSettings> {
        with(s, handles::constrained_crop(&s.geometry, handle, proposed, scan))
    }

    fn choices(&self, s: &PipelineSettings) -> Vec<Vec<Choice>> {
        let g = &s.geometry;
        let ratios = RATIOS.iter().map(|(label, r)| Choice { label, on: g.ratio == *r, section: None, arms: None, tip: "" }).collect();
        // A square stands no other way up.
        let orientable = g.ratio.is_some_and(|r| r != AspectRatio::Square);
        let vertical = orientable.then(|| vec![Choice { label: VERTICAL, on: g.portrait, section: None, arms: None, tip: "" }]);
        let turning = |label, on, tip| vec![Choice { label, on, section: Some(TURNS), arms: None, tip }];
        let (mirror, flip) = (g.mirrored, g.mirrored_vertically);
        let mirror_tip = if mirror { oni_i18n::marked("Unmirror left for right") } else { oni_i18n::marked("Mirror left for right") };
        let flip_tip = if flip { oni_i18n::marked("Unmirror top for bottom") } else { oni_i18n::marked("Mirror top for bottom") };
        // Each turn on a row of its own: their names run long in French and Spanish.
        let turns = [turning(ROTATE, false, oni_i18n::marked("Rotate 90° Clockwise")), turning(MIRROR, mirror, mirror_tip), turning(MIRROR_VERTICALLY, flip, flip_tip)];
        [ratios].into_iter().chain(vertical).chain(turns).collect()
    }

    fn sections(&self) -> &'static [&'static str] {
        &[TURNS]
    }

    fn choose(&self, s: &PipelineSettings, label: &str, scan: (f64, f64)) -> Option<PipelineSettings> {
        let mut g = s.geometry;
        match label {
            // Three quarters counter-clockwise is one clockwise, as the key says: the render turns the other way.
            ROTATE => g.rotate(3, scan),
            MIRROR => g.mirror(),
            MIRROR_VERTICALLY => g.mirror_vertically(),
            RESET => g = Geometry::reset_keeping(&g),
            VERTICAL => framing(&mut g, scan, |g| g.portrait = !g.portrait),
            _ => {
                let ratio = RATIOS.iter().find(|(l, _)| *l == label)?.1;
                framing(&mut g, scan, |g| g.ratio = ratio);
            }
        }
        with(s, g)
    }
}

/// A ratio or an orientation chosen: the frame cut to it about its centre and fitted inside the photo.
fn framing(g: &mut Geometry, scan: (f64, f64), change: impl FnOnce(&mut Geometry)) {
    change(g);
    g.apply_ratio(scan, None, Driving::Width);
    g.fit_crop_inside_image(scan);
}

fn with(s: &PipelineSettings, g: Geometry) -> Option<PipelineSettings> {
    (g != s.geometry).then(|| PipelineSettings { geometry: g, ..s.clone() })
}
