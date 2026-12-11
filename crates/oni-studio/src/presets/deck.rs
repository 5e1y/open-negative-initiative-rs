//! The presets' deck on the canvas's foot: its tab opens it, the cards rise out of the tab's top edge, the one under the
//! hand lifts and previews on the photo, a press lays it; "+" saves the open photo's look, a right press a card's menu.

use crate::app::popup::{Act, Entry, Popup, Spot};
use crate::ds::geom::probe;
use crate::ds::theme::{self, c, px};
use crate::ds::{self, Told, motion};
use crate::presets::shelf::tinted;
use crate::studio::Studio;
use gpui::{AnyElement, Context, Div, MouseButton, MouseDownEvent, Pixels, Point, SharedString, Stateful, div, prelude::*};
use oni_core::presets::Preset;
use oni_i18n::tr;
use oni_settings::Id;

/// The cards' band over the tab: the lift a card rises by, the card, the gap to the tab.
const BAND: f32 = theme::PRESET_LIFT + theme::PRESET_CARD.1 + theme::SPACE_SM;
/// The open deck's zone, its band over the tab's row: the hand leaving it closes the deck.
const ZONE: f32 = BAND + theme::PRESET_PEEK;
/// A card's cell, the lift over the card, the hand's target as the face rises off it.
const CELL: f32 = theme::PRESET_LIFT + theme::PRESET_CARD.1;

/// What a card's menu does, on the preset pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardAct {
    Edit,
    Update,
    Duplicate,
    Share,
    CopyCode,
    Delete,
}

/// A card's help: its name, then its description when it has one.
fn help(p: &Preset) -> String {
    if p.note.is_empty() { p.name.clone() } else { format!("{} \u{2014} {}", p.name, p.note) }
}

/// What the hint over the open deck says: how to save a first preset, else how a card previews and applies.
pub fn hint(presets: usize, targets: usize) -> String {
    if presets == 0 {
        return tr("No presets yet \u{b7} + saves this photo\u{2019}s settings as one").into();
    }
    if targets > 1 { oni_i18n::tr!("Hover to preview \u{b7} click applies to {count} photos", count = targets) } else { tr("Hover to preview \u{b7} click applies").into() }
}

/// A card's face at its place in its cell: raised by the lift while `lifted`, the rise eased.
fn lifted(key: &str, up: bool, face: Div) -> (Div, Option<impl IntoElement + use<>>) {
    let shown = motion::eased(key, if up { 1.0 } else { 0.0 }, motion::QUICK, motion::LINEAR);
    (div().absolute().left_0().top(px((theme::PRESET_LIFT * (1.0 - shown.at)).round())).child(face), shown.frames())
}

impl Studio {
    /// The deck's tab on the card's foot and, while it stands open or sinks back, the deck over it.
    pub fn presets_tab(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let open = self.shelf.deck;
        let rise = motion::eased("preset-deck", if open { 1.0 } else { 0.0 }, motion::QUICK, motion::LINEAR);
        let deck = (open || rise.at > 0.0).then(|| self.preset_deck(open, rise.at, cx).children(rise.frames()).into_any_element());
        let ink = if open { theme::TEXT } else { theme::TEXT_SECONDARY };
        let tab = div().id("presets-tab").absolute().bottom_0().left(px(theme::SPACE_LG)).w(px(theme::PRESET_CARD.0)).h(px(theme::PRESET_PEEK));
        let tab = tab.flex().items_center().justify_center().px(px(theme::SPACE_XS)).rounded_t(theme::radius_card()).border_t_1().border_l_1().border_r_1();
        let tab = tab.border_color(c(ink)).text_size(px(theme::CAPTION_SIZE)).text_color(c(ink)).cursor_pointer();
        let tab = tab.hover(|s| s.border_color(c(theme::TEXT)).text_color(c(theme::TEXT))).child(div().truncate().child(tr("Presets")));
        let tab = tab.child(probe("presets-tab")).on_click(cx.listener(|this, _e, _w, cx| this.toggle_deck(cx)));
        deck.into_iter().chain([tab.into_any_element()]).collect()
    }

    pub fn toggle_deck(&mut self, cx: &mut Context<Self>) {
        self.shelf.deck = !self.shelf.deck;
        if !self.shelf.deck {
            self.hover_preset(None, cx);
        }
        cx.notify();
    }

    /// The deck: the hint over it, then its band of cards risen `rise` of the way out of the tab's top edge; deaf while
    /// it sinks closed, so the canvas's edge stays the photo's.
    fn preset_deck(&self, open: bool, rise: f32, cx: &Context<Self>) -> Stateful<Div> {
        let (can_apply, can_update) = (!self.preset_targets().is_empty(), self.editing);
        let mut row = div().absolute().left_0().right_0().top(px((BAND * (1.0 - rise)).round())).h(px(BAND)).flex().px(px(theme::SPACE_LG)).gap(px(theme::SPACE_SM));
        row = row.child(self.new_preset_card(can_update, open, cx));
        let mut roll = div().id("preset-roll").flex_1().min_w_0().h(px(BAND)).flex().gap(px(theme::SPACE_SM)).overflow_x_scroll();
        for (i, p) in self.shelf.held.iter().enumerate() {
            roll = roll.child(self.preset_card(i, p, can_apply, open, cx));
        }
        let band = div().absolute().top_0().left_0().right_0().h(px(BAND)).overflow_hidden().child(row.child(roll));
        let zone = div().id("presets-deck").absolute().left_0().right_0().bottom_0().h(px(ZONE)).child(band).child(probe("presets-deck"));
        if !open {
            return zone;
        }
        let words = hint(self.shelf.held.len(), self.preset_targets().len());
        let badge = div().px(px(theme::PRESET_HINT_PAD)).py(px(theme::SPACE_XS)).rounded(theme::radius_badge()).bg(c(theme::PRESET_HINT));
        let badge = badge.text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::SELECTED)).whitespace_nowrap().child(words);
        let hinted = div().absolute().left_0().right_0().bottom(px(ZONE)).flex().justify_center().child(badge);
        // The wheel is the deck's while it stands open, or the canvas under it would take it.
        let zone = zone.occlude().on_scroll(|_e, _w, cx| cx.stop_propagation());
        let zone = zone.on_hover(cx.listener(|this, over: &bool, _w, cx| {
            if !*over && this.popup.is_none() {
                this.shelf.deck = false;
                this.hover_preset(None, cx);
                cx.notify();
            }
        }));
        div().id("presets-deck-room").absolute().left_0().right_0().bottom_0().h(px(ZONE + theme::SPACE_LG + theme::SPACE_MD)).child(hinted).child(zone)
    }

    /// The "+" card: an outline that saves the open photo's look as a preset, lit and lifted under the hand; it takes the
    /// hand only while the deck stands open.
    fn new_preset_card(&self, enabled: bool, open: bool, cx: &Context<Self>) -> Stateful<Div> {
        let live = enabled && open;
        let lit = live && self.shelf.new_lit;
        let ink = if lit { theme::TEXT } else { theme::TEXT_SECONDARY };
        let face = div().w(px(theme::PRESET_CARD.0)).h(px(theme::PRESET_CARD.1)).flex().items_center().justify_center().rounded(theme::radius_card());
        let face = face.border_1().border_color(c(ink)).text_size(px(theme::PRESET_MARK)).text_color(c(ink)).child("+");
        let (face, frames) = lifted("preset-new", lit, face.when(!enabled, |f| f.opacity(theme::DISABLED)));
        let cell = div().id("preset-save").relative().flex_none().w(px(theme::PRESET_CARD.0)).h(px(CELL)).child(face).children(frames).child(probe("preset-save"));
        let cell = cell.told(tr("Save this photo\u{2019}s settings as a preset\u{2026}"));
        if !live {
            return cell;
        }
        let cell = cell.cursor_pointer().on_hover(cx.listener(|this, over: &bool, _w, cx| {
            this.shelf.new_lit = *over;
            cx.notify();
        }));
        cell.on_click(cx.listener(|this, _e, _w, cx| this.save_preset(cx)))
    }

    /// A preset's card: its name at the foot of its tint, lifted and previewed under the hand, laid by a press, its menu
    /// on a right press; faded while nothing is there to lay it on, and deaf while the deck sinks closed.
    fn preset_card(&self, i: usize, p: &Preset, enabled: bool, open: bool, cx: &Context<Self>) -> Stateful<Div> {
        let ((fill, ink), live) = (tinted(p.tint), enabled && open);
        let up = live && self.shelf.hovered == Some(i);
        let name = div().w_full().truncate().text_size(px(theme::LABEL_SIZE)).text_color(c(ink)).child(p.name.clone());
        let face = ds::outward(fill, theme::radius_card(), if up { 1.0 } else { 0.0 }).w(px(theme::PRESET_CARD.0)).h(px(theme::PRESET_CARD.1));
        let face = face.flex().flex_col().justify_end().p(px(theme::SPACE_SM)).child(name);
        let (face, frames) = lifted(&format!("preset-lift-{i}"), up, face);
        let id = format!("preset-{i}");
        let cell = div().id(SharedString::from(id.clone())).relative().flex_none().w(px(theme::PRESET_CARD.0)).h(px(CELL)).child(face).children(frames);
        let cell = cell.child(probe(id)).told(help(p)).when(!enabled, |c| c.opacity(theme::DISABLED));
        let id = p.id;
        let cell = cell.on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
            cx.stop_propagation();
            this.card_menu(id, e.position, cx);
        }));
        if !live {
            return cell;
        }
        let cell = cell.cursor_pointer().on_hover(cx.listener(move |this, over: &bool, _w, cx| match *over {
            true => this.hover_preset(Some(i), cx),
            false if this.shelf.hovered == Some(i) => this.hover_preset(None, cx),
            false => {}
        }));
        cell.on_click(cx.listener(move |this, _e, _w, cx| this.apply_preset(i, cx)))
    }

    /// A card's menu where the hand pressed: Edit, Update with Current Settings while a photo is open, Duplicate,
    /// Share, Copy Preset Code, then Delete apart.
    pub fn card_menu(&mut self, id: Id, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(p) = self.shelf.held.iter().find(|p| p.id == id) else { return };
        let line = |words: SharedString, act: CardAct, glyph: &'static str| Entry::new(words, Act::PresetCard(id, act)).glyph(glyph);
        let entries = vec![
            line(tr("Edit\u{2026}").into(), CardAct::Edit, "pencil"),
            line(tr("Update with Current Settings").into(), CardAct::Update, "download").enabled(self.editing),
            line(tr("Duplicate").into(), CardAct::Duplicate, "copy"),
            line(tr("Share Preset\u{2026}").into(), CardAct::Share, "share-ios"),
            line(tr("Copy Preset Code").into(), CardAct::CopyCode, "sticky-note"),
            line(oni_i18n::tr!("Delete \u{201c}{name}\u{201d}", name = p.name).into(), CardAct::Delete, "trash").ruled(true),
        ];
        self.popup = Some(Popup::new(Spot::At(at), entries, cx));
        cx.notify();
    }

    /// A line of a card's menu chosen, on the preset it was opened on.
    pub fn card_menu_chosen(&mut self, id: Id, act: CardAct, cx: &mut Context<Self>) {
        self.shelf.deck = false;
        self.hover_preset(None, cx);
        match act {
            CardAct::Edit => self.open_presets_editor_on(Some(id), cx),
            CardAct::Update => self.ask_update_preset(id, cx),
            CardAct::Duplicate => drop(self.duplicate_preset_of(id, cx)),
            CardAct::Share => self.share_preset_of(id, cx),
            CardAct::CopyCode => self.copy_preset_code_of(id, cx),
            CardAct::Delete => self.ask_delete_preset_of(id, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hint_says_how_to_save_a_first_preset_then_how_many_photos_a_press_lays_it_on() {
        assert!(hint(0, 3).contains('+'), "no preset yet: how to save one");
        assert!(hint(2, 3).contains('3'), "a press lays it on the three photos targeted");
        // Twin: one photo is not counted, as a press on it needs no number.
        assert!(!hint(2, 1).contains('1'));
    }

    #[test]
    fn the_deck_s_band_holds_a_lifted_card_above_the_tab() {
        assert_eq!(BAND, 78.0, "the lift, the card and the gap to the tab");
        assert_eq!(ZONE, 102.0, "and the tab's row under it");
        // Twin: a zone that forgot the lift would end under a card raised by the hand.
        assert_ne!(theme::PRESET_CARD.1 + theme::SPACE_SM + theme::PRESET_PEEK, ZONE);
    }
}
