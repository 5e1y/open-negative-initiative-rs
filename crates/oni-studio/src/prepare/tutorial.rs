//! The window step's demo under its frames: played once as the step opens and resting on its last frame, Hide putting
//! it away until the step opens again, Show How playing it from its start.

use crate::ds::theme::{self, px};
use crate::ds;
use crate::studio::Studio;
use futures::StreamExt;
use gpui::{Context, Div, RenderImage, div, img, prelude::*};
use oni_i18n::tr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// The clip, a GIF at its own pace, decoded a frame at a time off this thread as it plays.
const CLIP: &[u8] = include_bytes!("../../resources/tutorials/roll-window.gif");

/// Each play's number: a frame of an older play is never laid.
static PLAYS: AtomicU64 = AtomicU64::new(0);

/// The frame the clip laid last, and whether Hide put it away.
#[derive(Default)]
pub struct Tutorial {
    pub shown: Option<Arc<RenderImage>>,
    pub hidden: bool,
}

impl Studio {
    /// The clip from its first frame, each frame laid as its delay comes; it stops once the window step closes.
    pub fn play_tutorial(&mut self, cx: &mut Context<Self>) {
        self.prepare.tutorial.hidden = false;
        let play = PLAYS.fetch_add(1, Ordering::Relaxed) + 1;
        let (tx, mut frames) = futures::channel::mpsc::unbounded::<(Vec<u8>, usize, usize)>();
        let _ = std::thread::Builder::new().name("tutorial".into()).spawn(move || decode(&tx));
        cx.spawn(async move |this, cx| {
            while let Some((rgba, w, h)) = frames.next().await {
                let laid = this.update(cx, |this, cx| this.lay_tutorial(play, crate::gallery::picture(rgba, w, h), cx));
                if !matches!(laid, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// `frame` of play `play` laid in place of the last, whether the play goes on: not once the step closed, its frame
    /// then taken away, nor once another play began, whose frames it leaves.
    fn lay_tutorial(&mut self, play: u64, frame: Option<Arc<RenderImage>>, cx: &mut Context<Self>) -> bool {
        if play != PLAYS.load(Ordering::Relaxed) {
            return false;
        }
        let live = self.prepare.placing.is_some() && !self.prepare.tutorial.hidden;
        let laid = if live { frame } else { None };
        if let Some(old) = std::mem::replace(&mut self.prepare.tutorial.shown, laid) {
            cx.drop_image(old, None);
        }
        cx.notify();
        live
    }

    /// Hide and Show How.
    fn toggle_tutorial(&mut self, cx: &mut Context<Self>) {
        match self.prepare.tutorial.hidden {
            true => self.play_tutorial(cx),
            false => {
                self.prepare.tutorial.hidden = true;
                if let Some(old) = self.prepare.tutorial.shown.take() {
                    cx.drop_image(old, None);
                }
                cx.notify();
            }
        }
    }

    /// The demo's section: Hide or Show How, and the clip across the column at its own proportion, rounded.
    pub fn tutorial_section(&self, cx: &Context<Self>) -> Option<Div> {
        if self.prepare.progress.is_some() {
            return None;
        }
        let t = &self.prepare.tutorial;
        let words = if t.hidden { tr("Show How") } else { tr("Hide") };
        let key = ds::flat("tutorial-toggle", None, words, false, true);
        let key = div().flex().child(key.on_click(cx.listener(|this, _e, _w, cx| this.toggle_tutorial(cx))));
        let clip = t.shown.clone().filter(|_| !t.hidden).map(|frame| {
            let size = frame.size(0);
            let width = theme::PANEL_WIDTH - 2.0 * theme::SPACE_MD;
            let height = (width * size.height.0 as f32 / size.width.0.max(1) as f32).round();
            img(frame).w(px(width)).h(px(height)).rounded(theme::radius_card())
        });
        let section = div().flex().flex_col().gap(px(theme::SPACE_MD)).p(px(theme::SPACE_MD)).border_b_1().border_color(theme::c(theme::SEPARATOR));
        Some(section.child(key).children(clip))
    }
}

/// The clip's frames sent as they come due, each after the delay of the one before, until none is wanted.
fn decode(tx: &futures::channel::mpsc::UnboundedSender<(Vec<u8>, usize, usize)>) {
    let Ok(decoder) = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(CLIP)) else { return };
    for frame in image::AnimationDecoder::into_frames(decoder) {
        let Ok(frame) = frame else { return };
        let (numerator, denominator) = frame.delay().numer_denom_ms();
        let buffer = frame.into_buffer();
        let (w, h) = (buffer.width() as usize, buffer.height() as usize);
        if tx.unbounded_send((buffer.into_raw(), w, h)).is_err() {
            return;
        }
        std::thread::sleep(Duration::from_millis(u64::from(numerator / denominator.max(1))));
    }
}

#[cfg(test)]
mod tests {
    use super::CLIP;

    /// The clip decodes whole at its own pace; twin: a clip cut short decodes fewer frames than it holds.
    #[test]
    fn the_window_step_s_clip_decodes_every_frame() {
        let count = |bytes: &[u8]| {
            let decoder = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes.to_vec()));
            decoder.map(|d| image::AnimationDecoder::into_frames(d).take_while(Result::is_ok).count()).unwrap_or(0)
        };
        let whole = count(CLIP);
        assert!(whole > 100, "{whole} frames");
        assert!(count(&CLIP[..CLIP.len() / 2]) < whole, "twin: half the clip holds fewer frames");
    }
}
