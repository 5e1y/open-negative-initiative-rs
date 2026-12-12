//! The crop's choices: a ratio and its other way up, which cut the frame about its centre inside the photo; the quarter
//! turn and the mirrors; and the Reset that puts the framing at rest, the measuring window kept.

use crate::ds::{self, Told};
use crate::ds::theme::{self, px};
use crate::studio::Studio;
use gpui::{AnyElement, Context, div, prelude::*};
use oni_core::Command;
use oni_i18n::tr;
use oni_settings::frame::{AspectRatio, Geometry};
use oni_settings::geometry::{Driving, Framing};

const RATIOS: [(&str, Option<AspectRatio>); 6] = [
    (oni_i18n::marked("Free"), None),
    ("3:2", Some(AspectRatio::ThreeTwo)),
    ("4:3", Some(AspectRatio::FourThree)),
    ("1:1", Some(AspectRatio::Square)),
    ("6:7", Some(AspectRatio::SixSeven)),
    ("5:4", Some(AspectRatio::FiveFour)),
];

/// A choice, which lays its change on the open photo's framing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Ratio(Option<AspectRatio>),
    /// The ratio stood the other way up.
    Vertical,
    /// A quarter turn clockwise.
    Rotate,
    Mirror,
    MirrorVertically,
    Reset,
}

impl Choice {
    /// Its label, English, which a script names it by.
    pub fn label(self) -> &'static str {
        match self {
            Choice::Ratio(r) => RATIOS.iter().find(|(_, of)| *of == r).map_or("", |(l, _)| l),
            Choice::Vertical => oni_i18n::marked("Vertical"),
            Choice::Rotate => oni_i18n::marked("Rotate"),
            Choice::Mirror => "Mirror Horizontally",
            Choice::MirrorVertically => oni_i18n::marked("Mirror Vertically"),
            Choice::Reset => "Reset",
        }
    }

    pub fn of(label: &str) -> Option<Choice> {
        let fixed = [Choice::Vertical, Choice::Rotate, Choice::Mirror, Choice::MirrorVertically, Choice::Reset];
        RATIOS.iter().map(|(_, r)| Choice::Ratio(*r)).chain(fixed).find(|c| c.label() == label)
    }

    /// The framing `g` with it laid, on a scan of `scan` pixels.
    pub fn laid(self, mut g: Geometry, scan: (f64, f64)) -> Geometry {
        match self {
            // Three quarters counter-clockwise is one clockwise, as the key says: the render turns the other way.
            Choice::Rotate => g.rotate(3, scan),
            Choice::Mirror => g.mirror(),
            Choice::MirrorVertically => g.mirror_vertically(),
            Choice::Reset => g = Geometry::reset_keeping(&g),
            Choice::Vertical => cut(&mut g, scan, |g| g.portrait = !g.portrait),
            Choice::Ratio(ratio) => cut(&mut g, scan, |g| g.ratio = ratio),
        }
        g
    }
}

/// The framing the hand chose on another photo than `open`, which Crop hands a frame not already cut to it.
fn handed(remembered: Option<&(Framing, String)>, open: &str, g: &Geometry) -> Option<Framing> {
    let other = remembered.filter(|(_, on)| on != open).map(|(f, _)| *f);
    other.filter(|f| (g.ratio, g.portrait) != (Some(f.ratio), f.portrait))
}

/// A ratio or an orientation chosen: the frame cut to it about its centre and fitted inside the photo.
fn cut(g: &mut Geometry, scan: (f64, f64), change: impl FnOnce(&mut Geometry)) {
    change(g);
    g.apply_ratio(scan, None, Driving::Width);
    g.fit_crop_inside_image(scan);
}

impl Studio {
    /// A choice laid on the open photo's framing, one step.
    pub fn choose_crop(&mut self, choice: Choice, cx: &mut Context<Self>) {
        let Some(scan) = self.scan(cx) else { return };
        let mut next = self.settings().clone();
        next.geometry = choice.laid(next.geometry, scan);
        if matches!(choice, Choice::Ratio(_) | Choice::Vertical) {
            self.editor.crop.remembered = Framing::new(next.geometry.ratio, next.geometry.portrait).map(|f| (f, self.path().to_string()));
        }
        if next != *self.settings() {
            self.command(Command::Write(Box::new(next)), cx);
        }
    }

    /// Crop opened: the ratio the hand last chose on another photo cut on this one, one step its Cancel takes back.
    pub fn adopt_framing(&mut self, cx: &mut Context<Self>) {
        // Cut on this photo's own scan alone, never on the photo left on the canvas while its render comes.
        let Some(scan) = self.canvas.read(cx).shown.as_ref().filter(|l| l.path == self.path()).map(|l| l.scan) else { return };
        let Some(framing) = handed(self.editor.crop.remembered.as_ref(), self.path(), &self.settings().geometry) else { return };
        let mut next = self.settings().clone();
        next.geometry.adopt(framing, scan);
        self.command(Command::Write(Box::new(next)), cx);
    }

    /// Aspect Ratio: the ratios as tabs, and Vertical's switch where the ratio stands either way, as a square does not.
    pub fn ratio_block(&self, cx: &Context<Self>) -> AnyElement {
        let g = self.settings().geometry;
        let press = |c: Choice| cx.listener(move |this, _e, _w, cx| this.choose_crop(c, cx));
        let ratios = RATIOS.iter().map(|&(label, r)| ds::segment(format!("crop-ratio-{label}"), tr(label), g.ratio == r).on_click(press(Choice::Ratio(r))));
        let orientable = g.ratio.is_some_and(|r| r != AspectRatio::Square);
        let vertical = orientable.then(|| ds::switch("crop-vertical", tr("Vertical"), g.portrait).on_click(press(Choice::Vertical)));
        let (live, taken) = (vec![true; RATIOS.len()], RATIOS.iter().position(|&(_, r)| g.ratio == r));
        let ratios = self.keyed(ds::segmented().children(ratios), "crop-ratio-tabs", live, taken, |this, i, _w, cx| this.choose_crop(Choice::Ratio(RATIOS[i].1), cx), cx);
        let body = div().flex().flex_col().gap(px(theme::SPACE_SM)).child(ratios).children(vertical);
        self.own_block(oni_i18n::marked("Aspect Ratio"), "crop", None, body, cx)
    }

    /// Rotate & Mirror: each move a key the row's width, as their names run long in French and Spanish; none lights, the
    /// photo showing what a mirror laid and the tip what a press does.
    pub fn turns_block(&self, cx: &Context<Self>) -> AnyElement {
        let g = self.settings().geometry;
        let (mirror, flip) = (g.mirrored, g.mirrored_vertically);
        let keys = [
            (Choice::Rotate, "crop-rotate", "rotate-90", tr("Rotate 90° Clockwise")),
            (Choice::Mirror, "crop-mirror", "mirror", if mirror { tr("Unmirror left for right") } else { tr("Mirror left for right") }),
            (Choice::MirrorVertically, "crop-mirror-vertically", "mirror-vertical", if flip { tr("Unmirror top for bottom") } else { tr("Mirror top for bottom") }),
        ];
        let keys = keys.map(|(c, id, glyph, tip)| ds::flat(id, Some(glyph), tr(c.label()), false, true).told(tip).on_click(cx.listener(move |this, _e, _w, cx| this.choose_crop(c, cx))));
        let body = div().flex().flex_col().gap(px(theme::SPACE_SM)).children(keys);
        self.own_block(oni_i18n::marked("Rotate & Mirror"), "crop", None, body, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCAN: (f64, f64) = (6000.0, 4000.0);

    #[test]
    fn a_ratio_chosen_cuts_the_frame_and_its_other_way_up_stands_it_upright() {
        let g = Geometry::default();
        let four = Choice::Ratio(Some(AspectRatio::FourThree)).laid(g, SCAN);
        let px = four.cropped_pixel_size(SCAN);
        assert!((px.0 / px.1 - 4.0 / 3.0).abs() < 1e-6, "{px:?}");
        let upright = Choice::Vertical.laid(four, SCAN);
        let px = upright.cropped_pixel_size(SCAN);
        assert!((px.1 / px.0 - 4.0 / 3.0).abs() < 1e-6, "{px:?}");
        // Twin: Free lays no ratio, and a label no choice holds names none.
        assert_eq!(Choice::Ratio(None).laid(four, SCAN).ratio, None);
        assert_eq!(Choice::of("2:1"), None);
    }

    #[test]
    fn a_ratio_chosen_is_handed_to_another_photo_not_already_cut_to_it() {
        let three = (Framing { ratio: AspectRatio::ThreeTwo, portrait: true }, "A.NEF".to_string());
        let g = Geometry::default();
        assert_eq!(handed(Some(&three), "B.NEF", &g), Some(three.0));
        // Twins: the photo it was chosen on, and a frame already cut to it, take nothing.
        assert_eq!(handed(Some(&three), "A.NEF", &g), None);
        let cut = Geometry { ratio: Some(AspectRatio::ThreeTwo), portrait: true, ..g };
        assert_eq!(handed(Some(&three), "B.NEF", &cut), None);
    }

    #[test]
    fn every_choice_is_named_by_its_own_label() {
        for label in ["Free", "3:2", "4:3", "1:1", "6:7", "5:4", "Vertical", "Rotate", "Mirror Horizontally", "Mirror Vertically", "Reset"] {
            assert_eq!(Choice::of(label).map(Choice::label), Some(label));
        }
    }
}
