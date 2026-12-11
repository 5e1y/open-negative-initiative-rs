//! The corrections laid on the photo taken away, each as one step, the patch of a correction gone forgotten with it.

use crate::studio::Studio;
use gpui::Context;
use oni_core::Command;
use oni_pipeline::corrections::PatchKey;
use oni_settings::frame::Correction;

impl Studio {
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
