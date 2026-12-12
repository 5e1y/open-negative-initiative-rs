//! Tab's step shown: the scroll surface holding the control Tab reached scrolls by the least that lays it whole in view,
//! its ring included, as a focus reached off screen is revealed.

use crate::ds::theme::{self, px};
use gpui::{App, Bounds, FocusHandle, IntoElement, Pixels, ScrollHandle, Styled, Window, canvas, point};
use std::cell::{Cell, RefCell};

thread_local! {
    /// The control Tab reached, until the next frame has laid it.
    static ASKED: RefCell<Option<FocusHandle>> = const { RefCell::new(None) };
    /// Where that frame laid it, its ring's reach included, and the clip it lies in.
    static SEEN: Cell<Option<(Bounds<Pixels>, Bounds<Pixels>)>> = const { Cell::new(None) };
}

/// The control Tab just reached, to be shown as the next frame lays it.
pub(super) fn ask(handle: FocusHandle) {
    ASKED.with(|a| *a.borrow_mut() = Some(handle));
}

/// Control `handle` laid at `bounds`: noted with the clip it lies in where Tab just reached it.
pub(super) fn seen(handle: &FocusHandle, bounds: Bounds<Pixels>, window: &Window) {
    if ASKED.with(|a| a.borrow().as_ref() == Some(handle)) {
        SEEN.with(|s| s.set(Some((bounds.dilate(px(theme::FOCUS_REACH)), window.content_mask().bounds))));
    }
}

/// The frame laid whole: the control Tab reached was shown by the surface holding it, or lies in none.
pub(super) fn forget() {
    ASKED.with(|a| a.borrow_mut().take());
    SEEN.with(|s| s.set(None));
}

/// Laid after scroll surface `scroll`'s content: the control Tab reached, clipped inside it, scrolled into its view.
pub fn reveal_in(scroll: ScrollHandle) -> impl IntoElement {
    let prepaint = move |_: Bounds<Pixels>, window: &mut Window, _: &mut App| {
        let view = scroll.bounds();
        let Some((at, _)) = SEEN.with(Cell::get).filter(|(_, clip)| inside(*clip, view)) else { return };
        SEEN.with(|s| s.set(None));
        let offset = scroll.offset();
        let (above, below) = (f32::from(at.top() - view.top()), f32::from(at.bottom() - view.bottom()));
        let y = shifted(f32::from(offset.y), above, below, f32::from(scroll.max_offset().y));
        if y != f32::from(offset.y) {
            scroll.set_offset(point(offset.x, px(y)));
            window.refresh();
        }
    };
    canvas(prepaint, |_, (), _, _| {}).absolute().size_0()
}

/// Whether `clip` lies within `view`: what a surface lays is clipped to it, so a control clipped so lies inside it.
fn inside(clip: Bounds<Pixels>, view: Bounds<Pixels>) -> bool {
    clip.left() >= view.left() && clip.top() >= view.top() && clip.right() <= view.right() && clip.bottom() <= view.bottom()
}

/// The offset, 0 at the top and down to `-max`, that shows a control standing `above` points under the view's top
/// (less than 0 over it) and `below` points past its foot: moved the least, its top first where it is taller than the view.
fn shifted(offset: f32, above: f32, below: f32, max: f32) -> f32 {
    let by = if above < 0.0 { -above } else if below > 0.0 { -below.min(above) } else { 0.0 };
    (offset + by).round().clamp(-max, 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_control_past_the_foot_scrolls_up_the_least_that_shows_it() {
        assert_eq!(shifted(0.0, 600.0, 40.0, 900.0), -40.0, "40 points past the foot: the content rises 40");
        assert_eq!(shifted(-300.0, -25.0, -500.0, 900.0), -275.0, "25 over the top: it comes down 25");
        assert_eq!(shifted(-300.0, 10.0, -10.0, 900.0), -300.0, "in view, it stays");
        assert_eq!(shifted(0.0, 30.0, 200.0, 900.0), -30.0, "taller than the view: its top laid at the view's top");
        assert_eq!(shifted(-880.0, 900.0, 60.0, 900.0), -900.0, "never past the content's end");
        // Twin: a jump laying the control's top at the view's top overshoots one just past the foot.
        assert_ne!(shifted(0.0, 600.0, 40.0, 900.0), -600.0);
    }

    #[test]
    fn a_control_belongs_to_the_surface_its_clip_lies_in() {
        let b = |x: f32, y: f32, w: f32, h: f32| Bounds::new(point(px(x), px(y)), gpui::size(px(w), px(h)));
        let panel = b(1200.0, 100.0, 400.0, 800.0);
        assert!(inside(b(1200.0, 100.0, 400.0, 800.0), panel), "the panel's own clip");
        assert!(inside(b(1210.0, 300.0, 100.0, 40.0), panel), "a block clipped inside it");
        // Twin: the window's clip, a bar key's above the panel, is not the panel's.
        assert!(!inside(b(0.0, 0.0, 1600.0, 1000.0), panel));
    }
}
