//! Auto White Balance over the selection the editor opened from: Each or Average asked in the app's words, every photo
//! read off the interface thread, then laid as one step, the photos other than the open one rewritten off it too.

use crate::studio::Studio;
use gpui::{Context, PromptLevel, Window};
use oni_core::balance::{Auto, Outcome, Strategy};
use oni_i18n::tr;
use oni_measure::choice;
use std::collections::HashMap;
use std::path::Path;

/// The choice a balance segment lays, from its automation's id.
fn auto_of(id: &str) -> Option<Auto> {
    Some(match id {
        "balance.original" => Auto::Original,
        "balance.neutral" => Auto::Neutral,
        "balance.soft" => Auto::Soft,
        "balance.warm" => Auto::Warm,
        "balance.cold" => Auto::Cold,
        _ => return None,
    })
}

impl Studio {
    /// The photos a balance press reaches: the selection the open photo belongs to, else the open photo.
    fn balance_targets(&self) -> Vec<String> {
        match self.editing && self.selected.len() > 1 && self.selected.contains(&self.index) {
            true => self.selected.iter().map(|&i| self.paths[i].clone()).collect(),
            false => vec![self.path().to_string()],
        }
    }

    /// A balance segment pressed with several photos selected, Each or Average asked; false leaves the press to the
    /// open photo alone. Original reads nothing and lays at once.
    pub fn balance_several(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (Some(auto), targets) = (auto_of(id), self.balance_targets()) else { return false };
        if !choice::asks_choice(targets.len()) {
            return false;
        }
        if auto == Auto::Original {
            self.run_balance(targets, Strategy::Each, auto, cx);
            return true;
        }
        let count = targets.len();
        let title = tr!("Auto White Balance on {count} photos", count = count);
        let detail = tr!(
            "Balance Each corrects the colour of all {count} photos, each for itself: right when the light changed between frames.\n\n\
             Average balances all {count}, then gives every one the mean of their corrections: right on a series shot in one light, \
             which should match.\n\n\u{2318}Z only takes back the photo that is open; the others keep their new balance. The crop is never touched.",
            count = count
        );
        let (each, average) = (tr!("Balance Each of the {count}", count = count), tr!("Average the {count} Balances", count = count));
        let answer = window.prompt(PromptLevel::Info, &title, Some(&detail), &[each.as_str(), average.as_str(), tr("Cancel")], cx);
        cx.spawn(async move |this, cx| {
            let Some(&strategy) = answer.await.ok().and_then(|i| choice::STRATEGIES.get(i)) else { return };
            let _ = this.update(cx, |this, cx| this.run_balance(targets, strategy, auto, cx));
        })
        .detach();
        true
    }

    /// Every target's balance, the reading kept for it or one made here, the open photo on its live settings, the
    /// others on their sidecars; laid as one step once all are read.
    pub fn run_balance(&mut self, targets: Vec<String>, strategy: Strategy, auto: Auto, cx: &mut Context<Self>) {
        if self.editor.reading.is_some() || self.store.deferring() {
            return;
        }
        self.editor.reading = Some("balance");
        self.journal_note(oni_library::journal::Kind::Balanced, None, 0, 0);
        cx.notify();
        let open = (self.path().to_string(), self.settings().clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        let read = targets.clone();
        let _ = std::thread::Builder::new().name("balance".into()).spawn(move || drop(tx.send(found(&read, &open, auto))));
        cx.spawn(async move |this, cx| {
            let Ok(found) = rx.await else { return };
            let _ = this.update(cx, |this, cx| this.lay_balance(&targets, strategy, auto, &found, cx));
        })
        .detach();
    }

    fn lay_balance(&mut self, targets: &[String], strategy: Strategy, auto: Auto, found: &HashMap<String, Outcome>, cx: &mut Context<Self>) {
        self.editor.reading = None;
        self.store.defer_rewrites(true);
        let laid = self.store.lay_balance(targets, strategy, auto, found);
        self.store.defer_rewrites(false);
        if let Ok(Some(failure)) = &laid {
            self.notice = Some(crate::editor::reader::said(failure));
        }
        self.parked_off(cx);
    }

    /// The rewrites a gesture on several photos parked, run off the interface thread and landed as a paste's.
    pub fn parked_off(&mut self, cx: &mut Context<Self>) {
        let Some(deferred) = self.store.parked() else { return self.pasted(cx) };
        let (tx, rx) = futures::channel::oneshot::channel();
        let _ = std::thread::Builder::new().name("balance writes".into()).spawn(move || drop(tx.send(deferred.run())));
        cx.spawn(async move |this, cx| {
            let Ok(done) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.store.land_rewrite(done);
                this.pasted(cx);
            });
        })
        .detach();
    }
}

/// Each path's balance as `auto` reads it; Original reads none, its filters at rest.
fn found(targets: &[String], (open, live): &(String, oni_settings::PipelineSettings), auto: Auto) -> HashMap<String, Outcome> {
    let rest = Outcome { reference: None, filters: [0.0; 3] };
    let read = |path: &String| {
        if auto == Auto::Original {
            return Some(rest.clone());
        }
        let s = match path == open {
            true => live.clone(),
            false => {
                let mosaic = oni_decode::decodes_via_mosaic(Path::new(path));
                oni_settings::sidecar::read(Path::new(path), mosaic).map(|l| l.settings).unwrap_or_default()
            }
        };
        oni_engine::measuring::kept(path, &s).or_else(|| oni_engine::measuring::measured(path, &s))
    };
    targets.iter().filter_map(|p| read(p).map(|o| (p.clone(), o))).collect()
}

impl Studio {
    /// The press on `auto` over the selection, the strategy at `strategy` in Each, Average, unasked, for the scripts.
    pub fn balance_unasked(&mut self, auto: &str, strategy: usize, cx: &mut Context<Self>) {
        let (Some(auto), Some(&strategy)) = (auto_of(&format!("balance.{auto}")), choice::STRATEGIES.get(strategy)) else { return };
        let targets = self.balance_targets();
        self.run_balance(targets, strategy, auto, cx);
    }
}
