//! Auto White Balance over the selection the editor opened from: Each or Average asked in the app's words, every photo
//! read off the interface thread, then laid as one step, the photos other than the open one rewritten off it too.

use crate::app::asking::Ask;
use crate::studio::Studio;
use gpui::{Context, Window};
use oni_core::balance::{Auto, Outcome, Strategy};
use oni_i18n::tr;
use oni_measure::choice;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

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
    /// The photos a balance press reaches: the frames of a contact sheet, else the selection the open photo belongs to,
    /// else the open photo.
    fn balance_targets(&self) -> Vec<String> {
        if self.together() {
            return std::iter::once(self.path().to_string()).chain(self.store.together().iter().cloned()).collect();
        }
        match self.balances_selection() {
            true => self.selected.iter().map(|&i| self.paths[i].clone()).collect(),
            false => vec![self.path().to_string()],
        }
    }

    fn balances_selection(&self) -> bool {
        self.editing && self.selected.len() > 1 && self.selected.contains(&self.index)
    }

    /// What a balance press reaches, told under its keys before the press; none while it reaches the open photo alone.
    pub fn balance_reach(&self) -> Option<String> {
        let count = self.balance_targets().len();
        choice::asks_choice(count).then(|| tr!("Acts on {count} photos.", count = count))
    }

    /// A balance segment pressed with several photos selected, Each or Average asked; false leaves the press to the
    /// open photo alone. Original reads nothing and lays at once.
    pub fn balance_several(&mut self, id: &str, _window: &mut Window, cx: &mut Context<Self>) -> bool {
        let (Some(auto), targets) = (auto_of(id), self.balance_targets()) else { return false };
        if !choice::asks_choice(targets.len()) {
            return false;
        }
        if auto == Auto::Original {
            self.run_balance(targets, Strategy::Each, auto, cx);
            return true;
        }
        // A contact sheet is one look across its frames: they take the mean of their balances, unasked.
        if self.together() {
            self.run_balance(targets, Strategy::Average, auto, cx);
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
        let asked = Ask::choice(title, detail, &[each.as_str(), average.as_str()]);
        self.ask(asked, move |this, at, cx| {
            if let Some(&strategy) = at.and_then(|i| choice::STRATEGIES.get(i)) {
                this.run_balance(targets, strategy, auto, cx);
            }
        }, cx);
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
        let run = crate::app::load_bar::Run::new(targets.len());
        let counted = run.read.clone();
        self.loading.balance = Some(run);
        cx.notify();
        let open = (self.path().to_string(), self.settings().clone());
        let (tx, rx) = futures::channel::oneshot::channel();
        let read = targets.clone();
        let _ = std::thread::Builder::new().name("balance".into()).spawn(move || drop(tx.send(found(&read, &open, auto, &counted))));
        cx.spawn(async move |this, cx| {
            let found = rx.await;
            let _ = this.update(cx, |this, cx| match found {
                Ok(found) => this.lay_balance(targets, strategy, auto, found, cx),
                // A reading that died lays nothing, and frees the key and the bar.
                Err(_) => {
                    (this.editor.reading, this.loading.balance) = (None, None);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The readings laid once the disk is free, the run and its keys held until then: the store refuses a step under
    /// another gesture's writes, and the press stays the person's last.
    fn lay_balance(&mut self, targets: Vec<String>, strategy: Strategy, auto: Auto, found: HashMap<String, Outcome>, cx: &mut Context<Self>) {
        if self.disk_busy.is_some() {
            return self.after_disk(move |this, cx| this.lay_balance(targets, strategy, auto, found, cx), cx);
        }
        (self.editor.reading, self.loading.balance) = (None, None);
        self.store.defer_rewrites(true);
        let laid = self.store.lay_balance(&targets, strategy, auto, &found);
        self.store.defer_rewrites(false);
        match laid {
            Ok(Some(failure)) => self.say_in_status(crate::editor::reader::said(&failure), cx),
            Ok(None) => {}
            Err(_) => {
                self.busy_said(tr("Auto White Balance"));
            }
        }
        self.parked_off(targets, cx);
    }

    /// The rewrites a gesture on `photos` parked, run as the gesture on the disk, which a quit waits for, and landed as
    /// a paste's.
    pub fn parked_off(&mut self, photos: Vec<String>, cx: &mut Context<Self>) {
        let Some(deferred) = self.store.parked() else { return self.pasted(cx) };
        let landed = |this: &mut Studio, done, cx: &mut Context<Studio>| {
            this.store.land_rewrite(done);
            this.pasted(cx);
        };
        self.on_disk((tr("Writing…").to_string(), photos), move || deferred.run(), landed, cx);
    }
}

/// Each path's balance as `auto` reads it, `read` counting the photos done; Original reads none, its filters at rest.
fn found(targets: &[String], (open, live): &(String, oni_settings::PipelineSettings), auto: Auto, read: &AtomicUsize) -> HashMap<String, Outcome> {
    let rest = Outcome { reference: None, filters: [0.0; 3] };
    let outcome = |path: &String| {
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
    let counted = |p: &String| {
        let o = outcome(p);
        read.fetch_add(1, Ordering::Relaxed);
        o.map(|o| (p.clone(), o))
    };
    targets.iter().filter_map(counted).collect()
}

impl Studio {
    /// The press on `auto` over the selection, the strategy at `strategy` in Each, Average, unasked, for the scripts.
    pub fn balance_unasked(&mut self, auto: &str, strategy: usize, cx: &mut Context<Self>) {
        let (Some(auto), Some(&strategy)) = (auto_of(&format!("balance.{auto}")), choice::STRATEGIES.get(strategy)) else { return };
        let targets = self.balance_targets();
        self.run_balance(targets, strategy, auto, cx);
    }
}
