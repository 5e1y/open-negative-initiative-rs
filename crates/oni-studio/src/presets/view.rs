//! The presets' editor: the shelf's presets listed on the left, the one picked edited on the right
//! (name, colour, description, white balance and the rows it carries), Delete and the keys that keep it along the foot.

use crate::ds::text_field::Field;
use crate::ds::{self, Height, Tone, key_as};
use crate::presets::shelf::tinted;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div};
use crate::ds::theme::px;
use oni_core::preset_parameters::{self as carries, WhiteBalance};
use oni_core::presets::{Preset, Tint};
use oni_i18n::tr;

impl Studio {
    /// Save a Preset while it stands, else Edit Presets… while it is open.
    pub fn presets_editor_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.shelf.saving.is_some() {
            return self.save_view(window, cx);
        }
        self.shelf.editor.as_ref()?;
        self.lay_presets_fields(window, cx);
        let editor = self.shelf.editor.as_ref()?;
        let rows = self.shelf.held.iter().enumerate().map(|(i, p)| {
            let (face, ink) = tinted(p.tint);
            let badge = div().size(px(28.0)).flex_none().flex().items_center().justify_center().rounded(theme::radius_badge()).bg(c(face)).text_color(c(ink));
            let badge = badge.text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::BOLD).child(p.abbreviation());
            let carried = ds::caption(carries::label(&p.parameters)).text_color(c(theme::TEXT_TERTIARY)).truncate();
            let words = div().flex().flex_col().min_w_0().child(div().truncate().child(p.name.clone())).child(carried);
            div()
                .id(SharedString::from(format!("preset-row-{i}")))
                .flex()
                .items_center()
                .gap(px(theme::SPACE_SM))
                .p(px(theme::SPACE_XS))
                .rounded(theme::radius_badge())
                .when(editor.selected == Some(i), |d| d.bg(c(theme::KEYCAP)))
                .cursor_pointer()
                .child(badge)
                .child(words)
                .relative()
                .child(crate::ds::geom::probe(&format!("preset-row-{i}")))
                .on_click(cx.listener(move |this, _e, _w, cx| this.pick_shelf_preset(i, cx)))
        });
        let list = div().p(px(theme::SPACE_SM)).flex().flex_col().gap(px(2.0)).children(rows);
        let list = ds::scroller::scrolled_on("presets-list", list).w(px(260.0)).flex_none().h_full();
        let form = match (self.picked_preset(), editor.fields.clone()) {
            (Some(p), Some((name, note))) => ds::scrolled("preset-fields", self.preset_form(p, name, Some(note), cx).p(px(theme::SPACE_MD))).flex_1().h_full().into_any_element(),
            _ => div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(theme::SPACE_XS))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("No preset selected").to_string()))
                .child(ds::caption(tr("Save a photo's settings to create your first preset.")))
                .into_any_element(),
        };
        let shown = self.picked_preset().is_some();
        let foot = if editor.asking {
            let name = self.picked_preset().map(|p| p.name.clone()).unwrap_or_default();
            let question = oni_i18n::tr!("Delete the Preset \u{201c}{name}\u{201d}?", name = name);
            let said = tr("Its file goes to the Trash, where it can be put back. Photos it was applied to keep their settings.");
            div()
                .flex()
                .items_center()
                .gap(px(theme::SPACE_SM))
                .child(div().flex_1().flex().flex_col().child(div().font_weight(FontWeight::SEMIBOLD).child(question)).child(ds::caption(said.to_string())))
                .child(key_as("preset-cancel", tr("Cancel"), Tone::Keycap, Height::Regular).on_click(cx.listener(|this, _e, _w, cx| this.ask_delete_preset(false, cx))))
                .child(key_as("preset-delete-now", tr("Delete"), Tone::Lit, Height::Regular).on_click(cx.listener(|this, _e, _w, cx| this.delete_preset(cx))))
        } else {
            let act = |id: &'static str, label: &'static str, f: fn(&mut Studio, &mut Context<Studio>)| {
                key_as(id, tr(label), Tone::Keycap, Height::Regular).when(!shown, |k| k.opacity(0.4)).when(shown, |k| k.on_click(cx.listener(move |this, _e, _w, cx| f(this, cx))))
            };
            div()
                .flex()
                .items_center()
                .gap(px(theme::SPACE_SM))
                .child(act("preset-delete", "Delete", |s, cx| s.ask_delete_preset(true, cx)))
                .child(div().flex_1())
                .child(act("preset-duplicate", oni_i18n::marked("Duplicate"), Studio::duplicate_preset))
                .child(act("preset-share", oni_i18n::marked("Share…"), Studio::share_preset))
                .child(act("preset-code", oni_i18n::marked("Copy Preset Code"), Studio::copy_preset_code))
                .child(key_as("preset-done", tr("Done"), Tone::Lit, Height::Regular).on_click(cx.listener(|this, _e, _w, cx| this.close_presets_editor(cx))))
        };
        let body = div().flex().flex_1().min_h_0().child(list).child(div().w(px(1.0)).h_full().bg(c(theme::SEPARATOR))).child(form);
        let card = div()
            .id("presets-card")
            .w(px(880.0))
            .h(px(620.0))
            .max_h_full()
            .flex()
            .flex_col()
            .rounded(theme::radius_card())
            .bg(c(theme::PANEL))
            .border_1()
            .border_color(c(theme::SEPARATOR))
            .on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation())
            .child(body)
            .child(div().h(px(1.0)).bg(c(theme::SEPARATOR)))
            .child(foot.p(px(theme::SPACE_MD)));
        let veil = crate::ds::veil("presets-veil", card);
        let veil = veil.on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _e, _w, cx| this.close_presets_editor(cx)));
        Some(veil.into_any_element())
    }

    /// A preset's form, the one picked or a draft: its name and colour side by side, its description where it has a
    /// field, then what it carries.
    pub(crate) fn preset_form(&self, p: &Preset, name: Entity<Field>, note: Option<Entity<Field>>, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        let label = |t: &'static str| ds::caption(tr(t));
        let swatches = Tint::ALL.iter().enumerate().map(|(i, &t)| {
            let (face, _) = tinted(t);
            let face = c(face);
            div()
                .id(SharedString::from(format!("tint-{i}")))
                .size(px(theme::PRESET_SWATCH))
                .rounded_full()
                .bg(face)
                .border_2()
                .border_color(c(if p.tint == t { theme::SELECTED } else { 0x00000000 }))
                .cursor_pointer()
                .relative()
                .child(crate::ds::geom::probe(&format!("tint-{i}")))
                .on_click(cx.listener(move |this, _e, _w, cx| this.pick_tint(t, cx)))
        });
        let named = div().flex_1().min_w_0().flex().flex_col().gap(px(theme::SPACE_XS)).child(label(oni_i18n::marked("Name"))).child(name);
        let tints = div().flex_none().flex().flex_col().gap(px(theme::SPACE_XS)).child(label("Colour")).child(div().flex().gap(px(theme::SPACE_XS)).children(swatches));
        let held = carries::white_balance(&p.parameters);
        let balances = WhiteBalance::ALL.iter().enumerate().map(|(i, &b)| {
            let dot = div().size(px(14.0)).flex_none().rounded_full().border_1().border_color(c(theme::TEXT_SECONDARY));
            let dot = dot.when(b == held, |d| d.border_4().border_color(c(theme::ACCENT)));
            let id = format!("preset-balance-{i}");
            div()
                .id(SharedString::from(id.clone()))
                .flex()
                .items_center()
                .gap(px(theme::SPACE_XS))
                .cursor_pointer()
                .child(dot)
                .child(div().text_size(px(theme::LABEL_SIZE)).child(tr(b.label()).to_string()))
                .relative()
                .child(crate::ds::geom::probe(&id))
                .on_click(cx.listener(move |this, _e, _w, cx| this.pick_preset_balance(i, cx)))
        });
        let carried = ds::field(tr("Carries"), div()
                .flex()
                .flex_col()
                .gap(px(theme::SPACE_SM))
                .child(label(oni_i18n::marked("White balance")))
                .child(div().flex().flex_col().gap(px(4.0)).children(balances))
                .child(ds::caption(tr(carries::WHITE_BALANCE_HELP)).text_color(c(theme::TEXT_TERTIARY)))
                .child(carries_columns(&p.parameters, false, "carry", Studio::flip_carried, cx))
                .into_any_element(), tr(carries::CARRIES_HELP)).into_any_element();
        div()
            .id("preset-form")
            .min_w_0()
            .overflow_x_hidden()
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_MD))
            .child(div().flex().gap(px(theme::SPACE_MD)).child(named).child(tints))
            .children(note.map(|note| div().flex().flex_col().gap(px(theme::SPACE_XS)).child(label(oni_i18n::marked("Description"))).child(note)))
            .child(carried)
    }
}

/// What a look carries as boxes, Colour's blocks in the first column and the others in the second; a copy offers the
/// look's alone. Each box is probed `{prefix}-{entry}` and a press flips it through `flip`.
pub fn carries_columns(
    parameters: &std::collections::BTreeSet<String>,
    copying: bool,
    prefix: &'static str,
    flip: fn(&mut Studio, &'static carries::Entry, &mut Context<Studio>),
    cx: &Context<Studio>,
) -> gpui::Div {
    let column = |first: bool| {
        let blocks = carries::BLOCKS.iter().filter(move |b| (b.id == "Colour") == first).filter_map(|b| {
            let entries: Vec<&'static carries::Entry> = b.entries.iter().filter(|e| !copying || carries::pasted(e)).collect();
            let boxes = entries.iter().map(|&entry| {
                let on = carries::is_on(entry, parameters);
                let tick = div().size(px(14.0)).rounded(px(3.0)).border_1().border_color(c(theme::TEXT_SECONDARY)).when(on, |d| d.bg(c(theme::ACCENT)).border_color(c(theme::ACCENT)));
                let id = format!("{prefix}-{}", entry.id);
                div()
                    .id(SharedString::from(id.clone()))
                    .flex()
                    .items_center()
                    .gap(px(theme::SPACE_XS))
                    .cursor_pointer()
                    .child(tick)
                    .child(div().text_size(px(theme::LABEL_SIZE)).child(tr(entry.label).to_string()))
                    .relative()
                    .child(crate::ds::geom::probe(&id))
                    .on_click(cx.listener(move |this, _e, _w, cx| flip(this, entry, cx)))
            });
            let title = div().pt(px(theme::SPACE_XS)).font_weight(FontWeight::SEMIBOLD).child(tr(b.title).to_string());
            (!entries.is_empty()).then(|| div().flex().flex_col().gap(px(4.0)).child(title).children(boxes))
        });
        div().flex_1().flex().flex_col().gap(px(theme::SPACE_XS)).children(blocks)
    };
    div().flex().gap(px(theme::SPACE_MD)).child(column(true)).child(column(false))
}
