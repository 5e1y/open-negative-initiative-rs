//! The presets' editor as the app's sheet: the shelf's presets listed on the left, the one picked edited on the right
//! (name, colour, description, white balance and the rows it carries), Delete and the keys that keep it along the foot.

use crate::shelf::tinted;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px};
use oni_core::preset_parameters::{self as carries, WhiteBalance};
use oni_core::presets::{Preset, Tint};
use oni_i18n::tr;

/// A key of the foot, lit when it commits.
fn key(id: &'static str, label: String, lit: bool) -> gpui::Stateful<gpui::Div> {
    let ink = if lit { theme::CANVAS } else { theme::TEXT };
    let face = if lit { theme::SELECTED } else { theme::KEYCAP };
    div()
        .id(id)
        .h(px(28.0))
        .px(px(theme::SPACE_MD))
        .flex()
        .items_center()
        .rounded(theme::radius_badge())
        .bg(c(face))
        .text_color(c(ink))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .child(label)
        .relative()
        .child(crate::geom::probe(id))
}

fn caption(text: &str, tone: u32) -> gpui::Div {
    div().text_size(px(theme::CAPTION_SIZE)).text_color(c(tone)).child(text.to_string())
}

impl Studio {
    pub fn presets_editor_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.shelf.editor.as_ref()?;
        self.lay_presets_fields(window, cx);
        let editor = self.shelf.editor.as_ref()?;
        let rows = self.shelf.held.iter().enumerate().map(|(i, p)| {
            let (face, ink) = tinted(p.tint);
            let badge = div().size(px(28.0)).flex_none().flex().items_center().justify_center().rounded(theme::radius_badge()).bg(face).text_color(c(ink));
            let badge = badge.text_size(px(theme::LABEL_SIZE)).font_weight(FontWeight::BOLD).child(p.abbreviation());
            let words = div().flex().flex_col().min_w_0().child(div().truncate().child(p.name.clone())).child(caption(&carries::label(&p.parameters), theme::TEXT_TERTIARY).truncate());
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
                .child(crate::geom::probe(&format!("preset-row-{i}")))
                .on_click(cx.listener(move |this, _e, _w, cx| this.pick_shelf_preset(i, cx)))
        });
        let list = div().id("presets-list").w(px(260.0)).flex_none().h_full().overflow_y_scroll().p(px(theme::SPACE_SM)).flex().flex_col().gap(px(2.0)).children(rows);
        let form = match (self.picked_preset(), editor.fields.clone()) {
            (Some(p), Some((name, note))) => self.preset_form(p, name, note, cx),
            _ => div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(theme::SPACE_XS))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(tr("No preset selected").to_string()))
                .child(caption(tr("Save a photo's settings to create your first preset."), theme::TEXT_SECONDARY))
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
                .child(div().flex_1().flex().flex_col().child(div().font_weight(FontWeight::SEMIBOLD).child(question)).child(caption(said, theme::TEXT_SECONDARY)))
                .child(key("preset-cancel", tr("Cancel").to_string(), false).on_click(cx.listener(|this, _e, _w, cx| this.ask_delete_preset(false, cx))))
                .child(key("preset-delete-now", tr("Delete").to_string(), true).on_click(cx.listener(|this, _e, _w, cx| this.delete_preset(cx))))
        } else {
            let act = |id: &'static str, label: &'static str, f: fn(&mut Studio, &mut Context<Studio>)| {
                key(id, tr(label).to_string(), false).when(!shown, |k| k.opacity(0.4)).when(shown, |k| k.on_click(cx.listener(move |this, _e, _w, cx| f(this, cx))))
            };
            div()
                .flex()
                .items_center()
                .gap(px(theme::SPACE_SM))
                .child(act("preset-delete", "Delete", |s, cx| s.ask_delete_preset(true, cx)))
                .child(div().flex_1())
                .child(act("preset-duplicate", "Duplicate", Studio::duplicate_preset))
                .child(act("preset-share", "Share…", Studio::share_preset))
                .child(act("preset-code", "Copy Preset Code", Studio::copy_preset_code))
                .child(key("preset-done", tr("Done").to_string(), true).on_click(cx.listener(|this, _e, _w, cx| this.close_presets_editor(cx))))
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
        let veil = div().id("presets-veil").absolute().inset_0().flex().items_center().justify_center().p(px(theme::SPACE_MD)).bg(c(theme::VEIL));
        let veil = veil.on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _e, _w, cx| this.close_presets_editor(cx))).child(card);
        Some(veil.into_any_element())
    }

    /// The picked preset's form: its name and colour side by side, its description, then what it carries.
    fn preset_form(&self, p: &Preset, name: gpui::Entity<crate::field::Field>, note: gpui::Entity<crate::field::Field>, cx: &Context<Self>) -> AnyElement {
        let label = |t: &'static str| caption(tr(t), theme::TEXT_SECONDARY);
        let swatches = Tint::ALL.iter().enumerate().map(|(i, &t)| {
            let (face, _) = tinted(t);
            div()
                .id(SharedString::from(format!("tint-{i}")))
                .size(px(22.0))
                .rounded_full()
                .bg(face)
                .border_2()
                .border_color(c(if p.tint == t { theme::SELECTED } else { 0x00000000 }))
                .cursor_pointer()
                .relative()
                .child(crate::geom::probe(&format!("tint-{i}")))
                .on_click(cx.listener(move |this, _e, _w, cx| this.pick_tint(t, cx)))
        });
        let named = div().flex_1().min_w_0().flex().flex_col().gap(px(theme::SPACE_XS)).child(label("Name")).child(name);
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
                .child(crate::geom::probe(&id))
                .on_click(cx.listener(move |this, _e, _w, cx| this.pick_preset_balance(i, cx)))
        });
        let column = |first: bool| {
            let blocks = carries::BLOCKS.iter().filter(move |b| (b.id == "Colour") == first).map(|b| {
                let boxes = b.entries.iter().map(|entry| {
                    let on = carries::is_on(entry, &p.parameters);
                    let tick = div().size(px(14.0)).rounded(px(3.0)).border_1().border_color(c(theme::TEXT_SECONDARY)).when(on, |d| d.bg(c(theme::ACCENT)).border_color(c(theme::ACCENT)));
                    div()
                        .id(SharedString::from(format!("carry-{}", entry.id)))
                        .flex()
                        .items_center()
                        .gap(px(theme::SPACE_XS))
                        .cursor_pointer()
                        .child(tick)
                        .child(div().text_size(px(theme::LABEL_SIZE)).child(tr(entry.label).to_string()))
                        .relative()
                        .child(crate::geom::probe(&format!("carry-{}", entry.id)))
                        .on_click(cx.listener(move |this, _e, _w, cx| this.flip_carried(entry, cx)))
                });
                div().flex().flex_col().gap(px(4.0)).child(div().pt(px(theme::SPACE_XS)).font_weight(FontWeight::SEMIBOLD).child(tr(b.title).to_string())).children(boxes)
            });
            div().flex_1().flex().flex_col().gap(px(theme::SPACE_XS)).children(blocks)
        };
        let carried = crate::settings::section(
            tr("Carries"),
            div()
                .flex()
                .flex_col()
                .gap(px(theme::SPACE_SM))
                .child(label("White balance"))
                .child(div().flex().flex_col().gap(px(4.0)).children(balances))
                .child(caption(tr(carries::WHITE_BALANCE_HELP), theme::TEXT_TERTIARY))
                .child(div().flex().gap(px(theme::SPACE_MD)).child(column(true)).child(column(false)))
                .into_any_element(),
            tr(carries::CARRIES_HELP),
        );
        div()
            .id("preset-form")
            .flex_1()
            .min_w_0()
            .overflow_x_hidden()
            .h_full()
            .overflow_y_scroll()
            .p(px(theme::SPACE_MD))
            .flex()
            .flex_col()
            .gap(px(theme::SPACE_MD))
            .child(div().flex().gap(px(theme::SPACE_MD)).child(named).child(tints))
            .child(div().flex().flex_col().gap(px(theme::SPACE_XS)).child(label("Description")).child(note))
            .child(carried)
            .into_any_element()
    }
}
