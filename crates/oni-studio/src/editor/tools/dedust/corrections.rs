//! The corrections laid on the photo, listed in De-dust's pane: each numbered, a key taking it away as one step, and
//! the patch of a correction gone forgotten with it.

use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use gpui::{Context, SharedString, div, prelude::*};
use oni_core::Command;
use oni_pipeline::corrections::PatchKey;
use oni_settings::frame::Correction;

impl Studio {
    /// One line a correction with its Remove key; none when the photo holds none.
    pub fn laid_list(&self, cx: &Context<Self>) -> Option<gpui::Div> {
        let count = self.settings().corrections.len();
        if count == 0 {
            return None;
        }
        let label = oni_i18n::tr("Correction {n}");
        let rows = (0..count).map(|i| {
            let remove = div()
                .id(SharedString::from(format!("unlay-{i}")))
                .px(px(theme::SPACE_SM))
                .rounded(theme::radius_badge())
                .bg(c(theme::KEYCAP))
                .text_color(c(theme::TEXT_SECONDARY))
                .cursor_pointer()
                .hover(|s| s.text_color(c(theme::TEXT)))
                .child(oni_i18n::tr("Remove").to_string())
                .on_click(cx.listener(move |this, _e, _w, cx| this.unlay(i, cx)));
            div().flex().items_center().justify_between().child(label.replace("{n}", &(i + 1).to_string())).child(remove)
        });
        Some(div().flex().flex_col().gap(px(2.0)).text_size(px(theme::LABEL_SIZE)).children(rows))
    }

    /// Correction `i` taken away as one step.
    pub fn unlay(&mut self, i: usize, cx: &mut Context<Self>) {
        let mut kept = self.settings().corrections.clone();
        if i < kept.len() {
            kept.remove(i);
            self.lay_corrections(kept, cx);
        }
    }

    /// The photo on `kept` corrections as one step, the patch of each one gone leaving the cache and the engine.
    pub fn lay_corrections(&mut self, kept: Vec<Correction>, cx: &mut Context<Self>) {
        let before = self.settings().clone();
        let next = oni_settings::PipelineSettings { corrections: kept, ..before.clone() };
        if next == before {
            return;
        }
        let gone: Vec<PatchKey> =
            before.corrections.iter().filter(|c| !next.corrections.iter().any(|n| n.id == c.id)).map(|c| PatchKey::of(&next, c)).collect();
        for key in &gone {
            let _ = std::fs::remove_file(oni_engine::patches::file(&oni_engine::patches::caches(), *key));
        }
        if let Some(engine) = self.renderer.engine.get().cloned().filter(|_| !gone.is_empty()) {
            // A render may hold the engine a while: it forgets off this thread.
            let _ = std::thread::Builder::new().name("forget patch".into()).spawn(move || {
                if let Ok(mut e) = engine.lock() {
                    gone.into_iter().for_each(|k| e.forget_patch(k));
                }
            });
        }
        self.command(Command::Write(Box::new(next)), cx);
    }
}
