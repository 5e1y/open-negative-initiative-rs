//! The presets' shelf: the presets of the support folder, a hover previewing one on the photo shown, a press laying it
//! on the open photo or the selection as one step, an automatic one measuring each photo's balance after.

use crate::studio::Studio;
use crate::ds::theme;
use gpui::Context;
use oni_core::balance::{self, Auto, Outcome, Strategy};
use oni_core::presets::{self, Preset, Tint};
use oni_library::journal::Kind;
use oni_settings::PipelineSettings;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::Ordering;

/// The presets of the support folder, the card under the pointer, which only a render previews, and the deck's state.
#[derive(Default)]
pub struct Shelf {
    pub held: Vec<Preset>,
    pub hovered: Option<usize>,
    /// Edit Presets… while it is open.
    pub editor: Option<crate::presets::editor::Editor>,
    /// Save a Preset while it is open.
    pub saving: Option<crate::presets::save::Saving>,
    /// The deck over the card's foot, opened by its Presets tab, and its "+" card under the hand.
    pub deck: bool,
    pub new_lit: bool,
    /// What an automatic card previews: the open photo's balance, measured on the settings it had, which no card changes.
    hover_balance: Option<(String, PipelineSettings, Outcome)>,
    measuring: bool,
}

impl Shelf {
    pub fn load(support: &Path) -> Shelf {
        Shelf { held: presets::load_shelf(support), ..Shelf::default() }
    }
}

/// A card's face and ink: its tint, and the ink its tint reads in.
pub fn tinted(tint: Tint) -> (theme::Colour, theme::Colour) {
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    let [r, g, b] = tint.components().map(byte);
    (theme::Colour::fixed((r << 24) | (g << 16) | (b << 8) | 0xff), if tint.wants_dark_ink() { theme::MEDAL_INK } else { theme::WHITE })
}

impl Studio {
    /// The preset a hover previews, laid over the open photo's settings by the render alone, an automatic one with the
    /// balance measured on those very settings.
    pub fn previewed(&self) -> PipelineSettings {
        // A menu's line lit stands where no preset is hovered: the hand is on one or the other.
        let Some(preset) = self.shelf.hovered.and_then(|i| self.shelf.held.get(i)) else { return self.lit_over(self.settings().clone()) };
        let laid = presets::previewed(Some(preset), self.settings());
        match &self.shelf.hover_balance {
            Some((on, through, outcome)) if on == self.path() && through == self.settings() && oni_core::parameters::auto_balances(&preset.parameters) => {
                balance::pressed(outcome, &laid, Auto::Neutral)
            }
            _ => laid,
        }
    }

    /// What a press lays a preset on: the open photo, else the gallery's selection.
    pub fn preset_targets(&self) -> Vec<String> {
        if self.editing { vec![self.path().to_string()] } else { self.selected.iter().map(|&i| self.paths[i].clone()).collect() }
    }

    pub fn hover_preset(&mut self, card: Option<usize>, cx: &mut Context<Self>) {
        if self.shelf.hovered != card {
            self.shelf.hovered = card;
            self.measure_hover_balance(cx);
            self.offer();
            cx.notify();
        }
    }

    /// The open photo measured once on its settings for an automatic card, checked again as it lands, so the newest
    /// hover always wins; dropped if a slider or the photo moved meanwhile.
    fn measure_hover_balance(&mut self, cx: &mut Context<Self>) {
        let automatic = self.shelf.hovered.and_then(|i| self.shelf.held.get(i)).is_some_and(|p| oni_core::parameters::auto_balances(&p.parameters));
        if !automatic || !self.editing || self.shelf.measuring {
            return;
        }
        let (path, settings) = (self.path().to_string(), self.settings().clone());
        if self.shelf.hover_balance.as_ref().is_some_and(|(on, through, _)| *on == path && *through == settings) {
            return;
        }
        self.shelf.measuring = true;
        let (tx, rx) = futures::channel::oneshot::channel();
        let asked = (path.clone(), settings.clone());
        let _ = std::thread::Builder::new().name("hover balance".into()).spawn(move || drop(tx.send(oni_engine::measuring::balance_outcomes(&[asked]))));
        cx.spawn(async move |this, cx| {
            let outcome = rx.await.ok().and_then(|mut o| o.remove(&path));
            let _ = this.update(cx, |this, cx| {
                this.shelf.measuring = false;
                let moved = !this.editing || this.path() != path || *this.settings() != settings;
                match (outcome, moved) {
                    (Some(o), false) => {
                        this.shelf.hover_balance = Some((path, settings, o));
                        this.offer();
                    }
                    (_, true) => this.measure_hover_balance(cx),
                    // A frame that cannot be measured is not asked again until the hover moves.
                    (None, false) => {}
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The preset on every target as one step; one naming the balance key measures each target after.
    pub fn apply_preset(&mut self, card: usize, cx: &mut Context<Self>) {
        let (Some(preset), targets) = (self.shelf.held.get(card).cloned(), self.preset_targets()) else { return };
        if targets.is_empty() || self.moving_said(oni_i18n::tr("Something Went Wrong")) {
            return cx.notify();
        }
        for path in &targets {
            self.journal_named(Kind::Preset, path, &preset.name);
        }
        self.shelf.hovered = None;
        self.store.apply_preset(&preset, &targets, None);
        self.failure_told(oni_i18n::tr("Something Went Wrong"));
        if oni_core::parameters::auto_balances(&preset.parameters) {
            self.balance_each(targets.clone(), cx);
        }
        self.laid_on(&targets, cx);
    }

    /// The targets a gesture wrote: the open photo rendered and kept at rest, each tile drawn again.
    fn laid_on(&mut self, targets: &[String], cx: &mut Context<Self>) {
        if self.editing {
            self.offer();
            self.write_at_rest(cx);
        } else {
            targets.iter().for_each(|t| self.gallery.drawer.ask_first(t));
        }
        cx.notify();
    }

    /// Each target's Auto White Balance read off this thread on the settings the preset left, counted in the status bar,
    /// then laid as Neutral; none starts over a reading or a rewrite under way, as its landing would take their place.
    fn balance_each(&mut self, targets: Vec<String>, cx: &mut Context<Self>) {
        if self.editor.reading.is_some() || self.store.deferring() {
            return;
        }
        let open = self.editing.then(|| (self.path().to_string(), self.settings().clone()));
        let read = |p: &String| oni_settings::sidecar::read(Path::new(p), oni_decode::decodes_via_mosaic(Path::new(p))).map(|l| l.settings).unwrap_or_default();
        let frames: Vec<(String, PipelineSettings)> = targets.iter().map(|p| (p.clone(), open.clone().filter(|o| o.0 == *p).map_or_else(|| read(p), |o| o.1))).collect();
        let (tx, rx) = futures::channel::oneshot::channel::<HashMap<String, Outcome>>();
        self.editor.reading = Some("balance");
        let run = crate::app::load_bar::Run::new(frames.len());
        let counted = run.read.clone();
        self.loading.balance = Some(run);
        let measure = move || {
            let each = |f: &(String, PipelineSettings)| {
                let outcome = oni_engine::measuring::balance_outcomes(std::slice::from_ref(f));
                counted.fetch_add(1, Ordering::Relaxed);
                outcome
            };
            frames.iter().flat_map(each).collect()
        };
        let _ = std::thread::Builder::new().name("preset balance".into()).spawn(move || drop(tx.send(measure())));
        cx.spawn(async move |this, cx| {
            let outcomes = rx.await;
            let _ = this.update(cx, |this, cx| match outcomes {
                Ok(outcomes) => this.preset_balanced(targets, outcomes, cx),
                // A reading that died lays nothing, and frees the key and the bar.
                Err(_) => {
                    (this.editor.reading, this.loading.balance) = (None, None);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The readings laid once the disk is free, the run held until then: the store refuses a step under another
    /// gesture's writes.
    fn preset_balanced(&mut self, targets: Vec<String>, outcomes: HashMap<String, Outcome>, cx: &mut Context<Self>) {
        if self.disk_busy.is_some() {
            return self.after_disk(move |this, cx| this.preset_balanced(targets, outcomes, cx), cx);
        }
        (self.editor.reading, self.loading.balance) = (None, None);
        let measure = |path: &str, _: &PipelineSettings| outcomes.get(path).cloned();
        if let Some(refused) = self.store.auto_balance(&targets, Strategy::Each, Auto::Neutral, &measure) {
            self.say_in_status(refused, cx);
        }
        self.laid_on(&targets, cx);
    }

    /// The shelf read back from its folder after a write: the screen is what is on disk; a hover on a card gone left.
    pub fn reload_presets(&mut self) {
        self.shelf.held = presets::load_shelf(&self.support);
        if self.shelf.hovered.is_some_and(|i| i >= self.shelf.held.len()) {
            self.shelf.hovered = None;
            self.offer();
        }
    }
}
