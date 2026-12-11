//! Straighten's dial: a ring of degrees turning under a fixed index, a mark each half degree and a figure
//! every two; the hand turns it from where it holds it, so a press never jumps the angle.

use crate::ds::geom;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{Context, CursorStyle, Div, MouseDownEvent, Pixels, SharedString, Stateful, div, linear_color_stop, linear_gradient, prelude::*, relative};
use crate::ds::theme::px;

/// The parameter the dial turns.
pub const ANGLE: &str = "crop.angle";
/// The ring turns this far for each degree, so a degree stands about 24 pt apart at the index and the ends stay in sight.
const TURN: f32 = 9.0;
/// A figure shows within this turn of the index, so none is cut at the ring's ends.
const FIGURES: f32 = 66.0;
/// A half degree's mark, a whole one's, their foot off the ring's edge, the index's width and a figure's room.
const MARK: f32 = 4.0;
const WHOLE_MARK: f32 = 8.0;
const FOOT: f32 = 3.0;
const INDEX: f32 = 2.0;
const FIGURE: f32 = 32.0;

/// The ring at `value` between whole degrees `lowest` and `highest`, its inks brighter while the hand holds it.
pub fn dial(id: &str, value: f32, (lowest, highest): (i32, i32), lit: bool) -> Stateful<Div> {
    let turned = |unit: f32| (unit - value) * TURN;
    let at = |unit: f32| relative((1.0 + turned(unit).to_radians().sin()) / 2.0);
    let ink = c(if lit { theme::DIAL_PRIMARY } else { theme::DIAL_INK });
    let (edge, face) = (c(theme::DIAL_EDGE), c(theme::DIAL_FACE));
    let band = |l: f32, w: f32| div().absolute().top_0().bottom_0().left(relative(l)).w(relative(w));
    let ground = [
        band(0.0, 0.35).bg(linear_gradient(90., linear_color_stop(edge, 0.), linear_color_stop(face, 1.))),
        band(0.35, 0.30).bg(face),
        band(0.65, 0.35).bg(linear_gradient(90., linear_color_stop(face, 0.), linear_color_stop(edge, 1.))),
    ];
    let units = (0..=(highest - lowest) * 2).map(|i| lowest as f32 + i as f32 / 2.0).filter(|u| turned(*u).abs() < 90.0);
    let marks = units.map(|u| {
        let tall = if u.fract() == 0.0 { WHOLE_MARK } else { MARK };
        let mark = div().absolute().bottom(px(FOOT)).left(at(u)).w(px(1.0)).h(px(tall)).bg(ink);
        mark.opacity(turned(u).to_radians().cos())
    });
    let figures = (lowest..=highest).filter(|u| u % 2 == 0 && turned(*u as f32).abs() < FIGURES).map(|u| {
        let words = format!("{}{}°", if u < 0 { "−" } else { "" }, u.abs());
        let figure = div().absolute().top(px(FOOT)).left(at(u as f32)).ml(px(-FIGURE / 2.0)).w(px(FIGURE)).flex().justify_center();
        figure.text_size(px(theme::CAPTION_SIZE)).line_height(px(theme::CAPTION_LINE)).text_color(ink).child(words)
    });
    let index = div().absolute().bottom_0().left(relative(0.5)).ml(px(-INDEX / 2.0)).w(px(INDEX)).h(px(WHOLE_MARK + 2.0 * FOOT));
    let ring = div().id(SharedString::from(format!("track-{id}"))).relative().flex_1().h(px(theme::SLIDER_HEIGHT)).overflow_hidden();
    let ring = ring.rounded(theme::radius_track()).cursor(CursorStyle::ResizeLeftRight).children(ground).children(marks).children(figures);
    ring.child(index.bg(c(theme::DIAL_PRIMARY))).child(div().absolute().inset_0().child(geom::probe(format!("track:{id}"))))
}

impl Studio {
    /// A press on the dial holds the angle where it stands, the drag turning it from there.
    pub fn grab_dial(&mut self, e: &MouseDownEvent, cx: &mut Context<Self>) {
        if self.rest_on_double(ANGLE, e, cx) {
            return;
        }
        let Some(k) = Self::slider_of(ANGLE) else { return };
        self.store.hold();
        self.editor.crop.dial = Some((e.position.x, k.knob.get(self.settings())));
        self.editor.panel.drag = Some(ANGLE);
        cx.notify();
    }

    /// The ring turned by the hand's travel since its press, a degree for each degree's span at the index.
    pub fn turn_dial(&mut self, x: Pixels, cx: &mut Context<Self>) -> bool {
        let Some((from, angle)) = self.editor.crop.dial else { return false };
        let Some(b) = geom::get(&format!("track:{ANGLE}")) else { return true };
        let span = f32::from(b.size.width) / 2.0 * TURN.to_radians();
        let (low, high) = oni_settings::frame::Geometry::ANGLE_RANGE;
        self.set(ANGLE, (angle - f32::from(x - from) / span).clamp(low, high), cx);
        true
    }
}
