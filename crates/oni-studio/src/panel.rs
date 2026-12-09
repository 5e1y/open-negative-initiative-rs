//! The panel, laid from the parameters' registry: the tabs, each tab's blocks, and in each block one control per
//! parameter shown on this photo, drawn from what its module says of it.

use crate::studio::Studio;
use crate::theme::{self, c};
use crate::geom;
use gpui::{
    AnyElement, Context, DispatchPhase, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, SharedString,
    canvas, div, hsla, linear_color_stop, linear_gradient, prelude::*, px, relative,
};
use oni_core::auto::Modes;
use oni_i18n::tr;
use oni_params::{Axis, Control, Hand, Mode, Param, Slider, Tab};

fn text(s: &'static str) -> SharedString {
    SharedString::from(tr(s).to_string())
}

impl Studio {
    pub fn panel(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut list = div().flex().flex_col();
        if self.tab == Tab::Roll {
            list = list.children(self.prepared_block(cx));
        }
        if self.tab == Tab::Crop {
            list = list.child(self.crop_board(cx));
        }
        for block in oni_params::blocks(self.tab) {
            if let Some(b) = self.block(self.tab, block, cx) {
                list = list.child(b);
            }
        }
        let mut root = div()
            .id("panel")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(c(theme::PANEL))
            .border_l_1()
            .border_color(c(theme::SEPARATOR))
            .child(div().pt(px(theme::SPACE_SM)).child(self.histogram.clone()))
            .child(self.tabs(cx))
            .child(div().id("blocks").flex_1().min_h_0().overflow_y_scroll().child(list));
        if self.drag.is_some() {
            // While a knob is held, the moves and the release reach the panel wherever the pointer goes.
            let entity = cx.entity().downgrade();
            root = root.child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        let e = entity.clone();
                        window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _w, cx| {
                            if phase == DispatchPhase::Bubble {
                                let _ = e.update(cx, |this, cx| this.drag_to(ev.position.x, cx));
                            }
                        });
                        let e = entity.clone();
                        window.on_mouse_event(move |_ev: &MouseUpEvent, phase, _w, cx| {
                            if phase == DispatchPhase::Bubble {
                                let _ = e.update(cx, |this, cx| this.release(cx));
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            );
        }
        root
    }

    fn tabs(&self, cx: &Context<Self>) -> impl IntoElement {
        let mut row = div().flex().gap(px(2.0)).p(px(2.0)).m(px(theme::SPACE_SM)).rounded(theme::radius_card()).bg(c(theme::CANVAS));
        for tab in Tab::ALL {
            let on = self.tab == tab;
            let item = div()
                .id(SharedString::from(format!("tab-{}", tab.name())))
                .flex_1()
                .h(px(28.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::radius_badge())
                .text_size(px(theme::LABEL_SIZE))
                .cursor_pointer()
                .child(text(tab.name()))
                .on_click(cx.listener(move |this, _e, _w, cx| this.tab_to(tab, cx)));
            row = row.child(if on {
                item.bg(c(theme::KEYCAP)).text_color(c(theme::TEXT)).font_weight(gpui::FontWeight::SEMIBOLD)
            } else {
                item.text_color(c(theme::TEXT_SECONDARY)).hover(|s| s.text_color(c(theme::TEXT)))
            });
        }
        row
    }

    fn block(&self, tab: Tab, name: &'static str, cx: &Context<Self>) -> Option<AnyElement> {
        let s = self.settings();
        let prefs = self.prefs;
        let shown: Vec<&'static Param> = oni_params::in_block(tab, name).filter(|p| (p.shown)(s, prefs)).collect();
        let modes: Vec<&'static dyn Mode> = oni_params::mode::in_block(tab, name).filter(|m| m.offered(s)).collect();
        if shown.is_empty() && modes.is_empty() {
            return None;
        }
        let open = !self.block_folded(name);
        let resets = shown.iter().any(|p| p.slider().is_some() || !p.automations.is_empty());
        let reset = div()
            .id(SharedString::from(format!("reset-{name}")))
            .px(px(theme::SPACE_SM))
            .text_color(c(theme::TEXT_TERTIARY))
            .hover(|s| s.text_color(c(theme::TEXT)))
            .child("↺")
            .on_click(cx.listener(move |this, _e, _w, cx| {
                cx.stop_propagation();
                this.reset_block(tab, name, cx);
            }));
        let title = div()
            .id(SharedString::from(format!("block-{name}")))
            .flex()
            .items_center()
            .justify_between()
            .h(px(40.0))
            .cursor_pointer()
            .text_size(px(theme::TITLE_SIZE))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(c(theme::TEXT))
            .child(text(name))
            .child(div().flex().items_center().when(resets, |d| d.child(reset)).child(div().text_color(c(theme::TEXT_TERTIARY)).child(if open { "−" } else { "+" })))
            .on_click(cx.listener(move |this, _e, _w, cx| this.fold(name, cx)));
        let mut body = div().flex().flex_col().gap(px(2.0)).pb(px(theme::SPACE_MD));
        if open {
            body = body.children(self.block_rows(tab, name, cx));
            for m in modes {
                body = body.child(self.mode_keys(m, cx));
            }
            for p in shown {
                body = body.child(self.param(p, cx));
            }
        }
        Some(div().flex().flex_col().px(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR)).child(title).when(open, |d| d.child(body)).into_any_element())
    }

    fn param(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        match &p.control {
            Control::Slider(k) => self.slider(p, k, cx),
            Control::Choice(_) => self.choice(p, cx),
            Control::Keys => self.keys(p, cx),
        }
    }

    /// Label and readout, the track with its fill from the rest, its notches and its knob, then `−` and `+`.
    fn slider(&self, p: &'static Param, k: &'static Slider, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let id = p.id;
        let v = k.knob.get(s);
        let at = k.position(s, v);
        let rest = p.rest(s, Modes::current()).map(|r| k.position(s, r));
        let readout = k.level_name(s, v).map(|n| tr(n).to_string()).unwrap_or_else(|| k.readout(v, None));
        let (height, track, knob) = (theme::SLIDER_HEIGHT, theme::TRACK_HEIGHT, theme::KNOB);
        let top = (height - track) / 2.0;
        let bar = div().absolute().left_0().right_0().top(px(top)).h(px(track)).rounded(theme::radius_track());
        let bar = match k.axis {
            Some(axis) => {
                let (a, b) = ends(axis);
                bar.bg(linear_gradient(90., linear_color_stop(a, 0.), linear_color_stop(b, 1.)))
            }
            None => bar.bg(c(theme::TRACK)),
        };
        let mut area = div()
            .id(SharedString::from(format!("track-{id}")))
            .relative()
            .flex_1()
            .h(px(height))
            .cursor_pointer()
            .child(bar)
            .child(geom::probe(format!("track:{id}")));
        if let (None, Some(r)) = (k.axis, rest)
            && (at - r).abs() > 1e-4
        {
            let fill = div().absolute().top(px(top)).h(px(track)).left(relative(at.min(r))).w(relative((at - r).abs()));
            area = area.child(fill.rounded(theme::radius_track()).bg(c(theme::SELECTED)));
        }
        for level in k.levels(s).unwrap_or_default() {
            let x = k.position(s, level);
            area = area.child(div().absolute().top(px(top + track + 3.0)).h(px(4.0)).w(px(1.0)).left(relative(x)).bg(c(theme::TEXT_TERTIARY)));
        }
        let ring = if k.axis.is_some() { theme::PANEL } else { theme::CANVAS };
        area = area.child(div().absolute().top(px((height - knob) / 2.0)).left(relative(at)).child(
            div().ml(px(-knob / 2.0)).size(px(knob)).rounded_full().bg(c(theme::SELECTED)).border_2().border_color(c(ring)),
        ));
        let area = area.on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.press_track(id, e, cx)));
        let keys = div().flex().gap(px(theme::SPACE_XS)).child(self.nudge_key("−", id, false, cx)).child(self.nudge_key("+", id, true, cx));
        let mut head = div().flex().items_center().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE));
        head = head.child(div().flex_1().text_color(c(theme::TEXT)).child(text(p.label)));
        for a in p.automations.iter() {
            head = head.child(self.auto_key(&**a, true, cx));
        }
        head = head.child(div().text_color(c(theme::TEXT_SECONDARY)).child(readout));
        div().flex().flex_col().py(px(theme::SPACE_XS)).child(head).child(div().flex().items_center().gap(px(theme::SPACE_SM)).child(area).child(keys)).into_any_element()
    }

    fn nudge_key(&self, glyph: &'static str, id: &'static str, up: bool, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id(SharedString::from(format!("key-{id}-{glyph}")))
            .size(px(22.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme::radius_badge())
            .bg(c(theme::KEYCAP))
            .text_color(c(theme::TEXT_SECONDARY))
            .text_size(px(theme::BODY_SIZE))
            .cursor_pointer()
            .hover(|s| s.text_color(c(theme::TEXT)))
            .on_click(cx.listener(move |this, _e, _w, cx| this.nudge(id, up, cx)))
            .child(glyph)
    }

    /// One automation's key: pressed while the photo stands on what it laid, busy while it reads.
    fn auto_key(&self, a: &'static dyn oni_params::Automation, small: bool, cx: &Context<Self>) -> impl IntoElement {
        let s = self.settings();
        let busy = self.reading == Some(a.id());
        let on = a.shown(s);
        let enabled = a.serves(s);
        let label = if busy { "…".to_string() } else { tr(a.label()).to_string() };
        let key = div()
            .id(SharedString::from(format!("auto-{}", a.id())))
            .h(px(if small { 20.0 } else { 28.0 }))
            .px(px(if small { 6.0 } else { 4.0 }))
            .when(!small, |d| d.flex_1())
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme::radius_badge())
            .text_size(px(if small { theme::CAPTION_SIZE } else { theme::LABEL_SIZE }))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .child(label);
        let key = if on {
            key.bg(c(theme::KEYCAP)).text_color(c(theme::ACCENT))
        } else if enabled {
            key.bg(c(theme::KEYCAP)).text_color(c(theme::TEXT_SECONDARY)).cursor_pointer().hover(|s| s.text_color(c(theme::TEXT)))
        } else {
            key.text_color(c(theme::TEXT_TERTIARY))
        };
        key.on_click(cx.listener(move |this, _e, window, cx| {
            if !this.balance_several(a.id(), window, cx) {
                this.automate(a, cx);
            }
        }))
    }

    /// A row of keys, one per automation the parameter carries.
    fn keys(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        let mut row = div().flex().gap(px(2.0)).p(px(2.0)).rounded(theme::radius_card()).bg(c(theme::CANVAS));
        for a in p.automations.iter() {
            row = row.child(self.auto_key(&**a, false, cx));
        }
        div().flex().flex_col().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_XS)).child(
            div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).child(text(p.label)),
        ).child(row).into_any_element()
    }

    /// A mode's key, lit while armed, its pass key beside it while the photo waits on it, and what to do while armed.
    fn mode_keys(&self, m: &'static dyn Mode, cx: &Context<Self>) -> AnyElement {
        let armed = self.armed == Some(m.id());
        let busy = self.reading == Some(m.id());
        let key = |id: String, label: String| {
            div()
                .id(SharedString::from(id))
                .h(px(28.0))
                .px(px(theme::SPACE_SM))
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::radius_badge())
                .bg(c(theme::KEYCAP))
                .text_size(px(theme::LABEL_SIZE))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|s| s.text_color(c(theme::TEXT)))
                .child(label)
        };
        if m.hand() == Hand::Frame {
            let rows = m.choices(self.settings()).into_iter().map(|row| {
                let keys = row.into_iter().map(|choice| {
                    let k = key(format!("choice-{}-{}", m.id(), choice.label), tr(choice.label).to_string());
                    k.flex_1().text_color(c(if choice.on { theme::ACCENT } else { theme::TEXT_SECONDARY })).on_click(cx.listener(move |this, _e, _w, cx| this.choose_on_frame(m, choice.label, cx)))
                });
                div().flex().gap(px(2.0)).p(px(2.0)).rounded(theme::radius_card()).bg(c(theme::CANVAS)).children(keys)
            });
            return div().flex().flex_col().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_XS)).children(rows).into_any_element();
        }
        let label = if busy { "…".to_string() } else { tr(m.label()).to_string() };
        let arm = key(format!("mode-{}", m.id()), label).flex_1().text_color(c(if armed { theme::ACCENT } else { theme::TEXT_SECONDARY }));
        let mut row = div().flex().gap(px(2.0)).p(px(2.0)).rounded(theme::radius_card()).bg(c(theme::CANVAS));
        row = row.child(arm.on_click(cx.listener(move |this, _e, _w, cx| this.arm(m, cx))));
        if m.awaited(self.settings()) {
            let pass = key(format!("pass-{}", m.id()), tr(m.pass_label()).to_string()).flex_none().text_color(c(theme::TEXT_SECONDARY));
            row = row.child(pass.on_click(cx.listener(move |this, _e, _w, cx| this.pass(m, cx))));
        }
        let hint = div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(text(m.hint()));
        let brush = m.brush_sizes().map(|_| {
            let size = |glyph: &'static str, by: f64| {
                key(format!("brush-{glyph}"), glyph.to_string()).w(px(22.0)).h(px(22.0)).on_click(cx.listener(move |this, _e, _w, cx| this.resize_brush(by, cx)))
            };
            let readout = div().text_color(c(theme::TEXT_SECONDARY)).child(format!("{:.0} px", self.prefs.brush));
            div().flex().items_center().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE))
                .child(div().flex_1().text_color(c(theme::TEXT)).child(text("Brush size")))
                .child(readout)
                .child(size("−", -crate::studio::BRUSH_STEP))
                .child(size("+", crate::studio::BRUSH_STEP))
        });
        let col = div().flex().flex_col().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_XS)).child(row).children(brush).children(self.finder_block(m, cx)).children(self.laid_list(m, cx));
        col.when(armed, |d| d.child(hint)).into_any_element()
    }

    /// The chosen entry on a key; pressed, the list of every entry, by group.
    fn choice(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        let Some(choice) = p.choice() else { return div().into_any_element() };
        let s = self.settings();
        let chosen = (choice.chosen)(s);
        let entries = (choice.options)(s);
        let name = entries.iter().find(|e| e.key == chosen).map_or_else(|| chosen.unwrap_or("—").to_string(), |e| e.name.to_string());
        let id = p.id;
        let open = self.listing == Some(id);
        let button = div()
            .id(SharedString::from(format!("choice-{id}")))
            .flex()
            .items_center()
            .justify_between()
            .h(px(30.0))
            .px(px(theme::SPACE_SM))
            .rounded(theme::radius_badge())
            .bg(c(theme::KEYCAP))
            .text_size(px(theme::LABEL_SIZE))
            .text_color(c(theme::TEXT))
            .cursor_pointer()
            .child(name)
            .child(div().text_color(c(theme::TEXT_TERTIARY)).child(if open { "▴" } else { "▾" }))
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.listing = if this.listing == Some(id) { None } else { Some(id) };
                cx.notify();
            }));
        let mut col = div().flex().flex_col().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_XS));
        col = col.child(div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).child(text(p.label))).child(button);
        if open {
            let mut list = div().id(SharedString::from(format!("list-{id}"))).max_h(px(320.0)).overflow_y_scroll().flex().flex_col();
            let mut group = "";
            for e in entries {
                if e.group != group {
                    group = e.group;
                    let head = div().pt(px(theme::SPACE_SM)).text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY));
                    list = list.child(head.child(group.to_string()));
                }
                let on = e.key == chosen;
                let key = e.key;
                let row = div()
                    .id(SharedString::from(format!("entry-{id}-{}", e.key.unwrap_or("none"))))
                    .h(px(26.0))
                    .px(px(theme::SPACE_SM))
                    .flex()
                    .items_center()
                    .rounded(theme::radius_badge())
                    .text_size(px(theme::LABEL_SIZE))
                    .cursor_pointer()
                    .text_color(c(if on { theme::ACCENT } else { theme::TEXT }))
                    .hover(|s| s.bg(c(theme::KEYCAP)))
                    .child(e.name.to_string())
                    .on_click(cx.listener(move |this, _e, _w, cx| this.choose(id, key, cx)));
                list = list.child(row);
            }
            col = col.child(list);
        }
        col.into_any_element()
    }
}

/// The two ends of an axis's track: cool to warm, green to magenta.
fn ends(axis: Axis) -> (Hsla, Hsla) {
    match axis {
        Axis::Warmth => (hsla(215. / 360., 0.75, 0.55, 1.), hsla(42. / 360., 0.85, 0.55, 1.)),
        Axis::Tint => (hsla(130. / 360., 0.6, 0.5, 1.), hsla(315. / 360., 0.65, 0.55, 1.)),
    }
}
