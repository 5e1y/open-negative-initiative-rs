//! What an armed mode laid on the photo, listed under its key as the app lists De-dust's corrections: each entry
//! numbered, a key taking it away as one step, and a correction's patch forgotten with it.

use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{Context, SharedString, div, prelude::*};
use crate::theme::px;
use oni_core::Command;
use oni_params::Mode;
use oni_pipeline::corrections::PatchKey;

impl Studio {
    /// The mode's entries, one line each with its Remove key; none when it laid nothing.
    pub fn laid_list(&self, m: &'static dyn Mode, cx: &Context<Self>) -> Option<gpui::Div> {
        let count = m.laid(self.settings());
        if count == 0 {
            return None;
        }
        let label = oni_i18n::tr(m.laid_label());
        let rows = (0..count).map(|i| {
            let remove = div()
                .id(SharedString::from(format!("unlay-{}-{i}", m.id())))
                .px(px(theme::SPACE_SM))
                .rounded(theme::radius_badge())
                .bg(c(theme::KEYCAP))
                .text_color(c(theme::TEXT_SECONDARY))
                .cursor_pointer()
                .hover(|s| s.text_color(c(theme::TEXT)))
                .child(oni_i18n::tr("Remove").to_string())
                .on_click(cx.listener(move |this, _e, _w, cx| this.unlay(m, i, cx)));
            div().flex().items_center().justify_between().child(label.replace("{n}", &(i + 1).to_string())).child(remove)
        });
        Some(div().flex().flex_col().gap(px(2.0)).text_size(px(theme::LABEL_SIZE)).children(rows))
    }

    /// Entry `i` taken away as one step; the patch of a correction gone leaves the cache and the engine.
    pub fn unlay(&mut self, m: &'static dyn Mode, i: usize, cx: &mut Context<Self>) {
        let before = self.settings().clone();
        let Some(next) = m.unlay(&before, i) else { return };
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
