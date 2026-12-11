//! The canvas's rests: a drag, a wheel or a pinch renders lighter until the hand rests, and a resize moves the picture
//! shown by arithmetic alone, a zoomed one covering the canvas as a background does; each asks one sharp render at rest.

use crate::studio::Studio;
use gpui::{Context, Task};
use oni_engine::viewport::{self, SETTLE, Viewport};

/// What the hand does to the view, each with the rest that ends it.
#[derive(Default)]
pub struct Gesture {
    /// A drag, a wheel or a pinch under way: its renders lighter, the sharp one asked as this runs out.
    pub hand: Option<Task<()>>,
    /// A resize under way: the view and the canvas's size it began from, every step scaled from them, and its rest.
    began: Option<(Viewport, (f64, f64))>,
    settle: Option<Task<()>>,
    /// Space held: a press pans whatever is armed.
    pub space: bool,
    /// A press on the canvas gave its arrows to the frame shown, so their hint shows.
    pub keys: bool,
    /// The frame's handle under the hand while no button is down.
    pub over: Option<oni_settings::geometry::handles::Handle>,
}

impl Gesture {
    /// A hand moves the view: its renders are lighter.
    pub fn coarse(&self) -> bool {
        self.hand.is_some()
    }

    /// A resize under way: nothing renders until it rests.
    pub fn resizing(&self) -> bool {
        self.began.is_some()
    }
}

impl Studio {
    /// A move of the hand's: the view moved at once, rendered lighter while the moves last and sharp once the hand has
    /// rested `SETTLE`.
    pub(crate) fn by_hand(&mut self, by: impl FnOnce(&mut Viewport, viewport::Size, viewport::Size), cx: &mut Context<Self>) {
        self.editor.gesture.hand = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let _ = this.update(cx, |s, _| {
                s.editor.gesture.hand = None;
                s.offer();
            });
        }));
        self.navigate(by, cx);
    }

    /// The canvas took a new size: the picture shown is laid again where the view now puts it, a zoomed view scaled to
    /// cover the canvas, and one render at the new size asked once the resize rests; the view laid, which paints now.
    pub fn canvas_resized(&mut self, size: (u32, u32), cx: &mut Context<Self>) -> Option<Viewport> {
        let to = (f64::from(size.0), f64::from(size.1));
        let shown = self.canvas.read(cx).shown.as_ref().map(|l| (l.full, l.view.1));
        // Nothing shown yet: the first render is asked at once, nothing to carry.
        let Some((full, laid_in)) = shown else {
            self.offer();
            return None;
        };
        let (start, from) = *self.editor.gesture.began.get_or_insert((self.editor.viewport, laid_in));
        let mut now = viewport::covering(start, from, to);
        now.clamp(full, to);
        self.editor.viewport = now;
        self.canvas.update(cx, |c, _| c.follow(now, size));
        self.editor.gesture.settle = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let _ = this.update(cx, |s, cx| {
                s.editor.gesture.began = None;
                s.offer();
                cx.notify();
            });
        }));
        cx.notify();
        Some(now)
    }
}
