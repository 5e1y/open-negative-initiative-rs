//! The presets' shelf: each preset a card at the foot of the canvas or the gallery, a hover
//! previewing it on the photo shown, a press laying it on the open photo or the selection as one step, and in the
//! editor Save as Preset keeping the open photo's look as a new one.

use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, Rgba, SharedString, StatefulInteractiveElement, Styled, div};
use crate::ds::theme::px;
use oni_core::balance::{Auto, Strategy};
use oni_core::presets::{self, Preset, Tint};
use oni_i18n::tr;
use oni_library::journal::Kind;
use oni_settings::PipelineSettings;
use std::collections::HashMap;
use std::path::Path;

/// The presets of the support folder, and the card under the pointer, which only a render previews.
#[derive(Default)]
pub struct Shelf {
    pub held: Vec<Preset>,
    pub hovered: Option<usize>,
    /// Edit Presets… while it is open.
    pub editor: Option<crate::presets::editor::Editor>,
    /// The deck over the card's foot, opened by its Presets tab.
    pub deck: bool,
}

impl Shelf {
    pub fn load(support: &Path) -> Shelf {
        Shelf { held: presets::load_shelf(support), hovered: None, editor: None, deck: false }
    }
}

/// A card's face and ink: its tint, and the ink its tint reads in.
pub fn tinted(tint: Tint) -> (Rgba, u32) {
    let [r, g, b] = tint.components().map(|v| v as f32);
    (Rgba { r, g, b, a: 1.0 }, if tint.wants_dark_ink() { theme::MEDAL_INK } else { theme::SELECTED })
}

impl Studio {
    /// The preset a hover previews, laid over the open photo's settings by the render alone.
    pub fn previewed(&self) -> PipelineSettings {
        presets::previewed(self.shelf.hovered.and_then(|i| self.shelf.held.get(i)), self.settings())
    }

    /// What a press lays a preset on: the open photo, else the gallery's selection.
    fn preset_targets(&self) -> Vec<String> {
        if self.editing { vec![self.path().to_string()] } else { self.selected.iter().map(|&i| self.paths[i].clone()).collect() }
    }

    pub fn hover_preset(&mut self, card: Option<usize>, cx: &mut Context<Self>) {
        if self.shelf.hovered != card {
            self.shelf.hovered = card;
            self.offer();
            cx.notify();
        }
    }

    /// The preset on every target as one step; one naming the balance key measures each target after.
    pub fn apply_preset(&mut self, card: usize, cx: &mut Context<Self>) {
        let (Some(preset), targets) = (self.shelf.held.get(card).cloned(), self.preset_targets()) else { return };
        if targets.is_empty() {
            return;
        }
        for path in &targets {
            self.journal_named(Kind::Preset, path, &preset.name);
        }
        self.shelf.hovered = None;
        self.store.apply_preset(&preset, &targets, None);
        if let Some(failure) = self.store.failure.take() {
            self.notice.set(Some(failure));
        }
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

    /// Each target's Auto White Balance read off this thread on the settings the preset left, then laid as Neutral.
    fn balance_each(&mut self, targets: Vec<String>, cx: &mut Context<Self>) {
        let open = self.editing.then(|| (self.path().to_string(), self.settings().clone()));
        let read = |p: &String| oni_settings::sidecar::read(Path::new(p), oni_decode::decodes_via_mosaic(Path::new(p))).map(|l| l.settings).unwrap_or_default();
        let frames: Vec<(String, PipelineSettings)> = targets.iter().map(|p| (p.clone(), open.clone().filter(|o| o.0 == *p).map_or_else(|| read(p), |o| o.1))).collect();
        let (tx, rx) = futures::channel::oneshot::channel::<HashMap<String, oni_core::balance::Outcome>>();
        self.editor.reading = Some("balance");
        let _ = std::thread::Builder::new().name("preset balance".into()).spawn(move || drop(tx.send(oni_engine::measuring::balance_outcomes(&frames))));
        cx.spawn(async move |this, cx| {
            let Ok(outcomes) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.editor.reading = None;
                let measure = |path: &str, _: &PipelineSettings| outcomes.get(path).cloned();
                if let Some(refused) = this.store.auto_balance(&targets, Strategy::Each, Auto::Neutral, &measure) {
                    this.notice.set(Some(refused));
                }
                this.laid_on(&targets, cx);
            });
        })
        .detach();
    }

    /// Save as Preset: the open photo's look kept under the next free name, carrying the rows its settings propose.
    pub fn save_preset(&mut self, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        let names: Vec<&str> = self.shelf.held.iter().map(|p| p.name.as_str()).collect();
        let settings = self.settings().clone();
        let preset = Preset::new(&presets::default_name(&names), oni_core::preset_parameters::proposed(&settings), Tint::default(), settings);
        if let Err(e) = presets::save(&preset, &presets::directory(&self.support)) {
            self.notice.set(Some(e.to_string()));
        }
        self.shelf = Shelf::load(&self.support);
        cx.notify();
    }

    /// The shelf: a card per preset, then Save as Preset in the editor; nothing in a gallery with no preset.
    pub fn shelf_strip(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        if self.shelf.held.is_empty() && !self.editing {
            return None;
        }
        let mut row = div().id("shelf").flex().gap(px(theme::SPACE_XS)).p(px(theme::SPACE_SM)).overflow_x_scroll().border_t_1().border_color(c(theme::SEPARATOR));
        for (i, preset) in self.shelf.held.iter().enumerate() {
            let (face, ink) = tinted(preset.tint);
            let card = div()
                .id(SharedString::from(format!("preset-{i}")))
                .flex_none()
                .px(px(theme::SPACE_SM))
                .py(px(theme::SPACE_XS))
                .rounded(theme::radius_badge())
                .bg(face)
                .text_color(c(ink))
                .text_size(px(theme::LABEL_SIZE))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .cursor_pointer()
                .child(preset.name.clone())
                .on_hover(cx.listener(move |this, over: &bool, _w, cx| this.hover_preset(over.then_some(i), cx)))
                .on_click(cx.listener(move |this, _e, _w, cx| this.apply_preset(i, cx)));
            row = row.child(card);
        }
        if self.editing {
            let save = div()
                .id("preset-save")
                .flex_none()
                .px(px(theme::SPACE_SM))
                .py(px(theme::SPACE_XS))
                .rounded(theme::radius_badge())
                .bg(c(theme::KEYCAP))
                .text_size(px(theme::LABEL_SIZE))
                .cursor_pointer()
                .child(tr("Save as Preset…"))
                .on_click(cx.listener(|this, _e, _w, cx| this.save_preset(cx)));
            row = row.child(save);
        }
        Some(row)
    }
}
