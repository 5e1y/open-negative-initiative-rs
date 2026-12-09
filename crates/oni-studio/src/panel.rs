//! The panel, laid from the parameters' registry: the tabs, each tab's blocks, and in each block one control per
//! parameter shown on this photo, drawn from what its module says of it.

use crate::ds::{self, Height, Tone};
use crate::icons::icon;
use crate::studio::Studio;
use crate::theme::{self, c};
use crate::geom;
use gpui::{
    AnyElement, Context, DispatchPhase, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, SharedString,
    canvas, div, linear_color_stop, linear_gradient, prelude::*, px, relative,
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
            list = list.children(self.prepared_block(cx)).children(self.roll_blocks(cx));
        }
        if self.tab == Tab::Crop {
            list = list.child(self.crop_board(cx));
        }
        if self.tab == Tab::Dedust {
            list = list.child(self.dedust_pane(cx));
        }
        for block in oni_params::blocks(self.tab).into_iter().filter(|_| self.tab != Tab::Dedust) {
            if let Some(b) = self.block(self.tab, block, cx) {
                list = list.child(b);
            }
            if block == "Flat-Field" {
                list = list.children(self.camera_matrix_block(cx));
            }
        }
        let mut root = div()
            .id("panel")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(c(theme::PANEL))
            .child(self.histogram.clone())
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

    /// Roll, Colour and Details with the History's key beside them; a canvas tool's title and DONE in their place.
    fn tabs(&self, cx: &Context<Self>) -> impl IntoElement {
        let row = div().flex().items_center().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).border_b_1().border_color(c(theme::SEPARATOR));
        let glyph = if self.history_shown { "archive-open" } else { "archive" };
        let history = div().id("history").size(px(32.0)).flex_none().flex().items_center().justify_center().rounded(theme::radius_badge()).cursor_pointer();
        let history = history.hover(|s| s.bg(c(theme::HAND))).child(icon(glyph, theme::ICON, theme::TEXT_SECONDARY)).child(geom::probe("history"));
        let history = history.on_click(cx.listener(|this, _e, _w, cx| this.toggle_history(cx)));
        if self.tab.is_tool() {
            let id = if self.tab == Tab::Crop { "crop" } else { "dedust" };
            let done = ds::cap(format!("{id}-done"), None, tr("Done"), true, true).on_click(cx.listener(|this, _e, _w, cx| this.leave_tool(false, cx)));
            let cancel = ds::cap(format!("{id}-cancel"), None, tr("Cancel"), false, true).on_click(cx.listener(|this, _e, _w, cx| this.leave_tool(true, cx)));
            let title = div().flex_1().child(ds::title(tr(self.tab.name())));
            return row.child(title).child(cancel).child(done).child(history);
        }
        let tabs = [Tab::Roll, Tab::Colour, Tab::Details].into_iter().map(|tab| {
            let item = ds::segment(format!("tab-{}", tab.name()), tr(tab.name()), self.tab == tab);
            item.on_click(cx.listener(move |this, _e, _w, cx| this.tab_to(tab, cx)))
        });
        row.child(ds::segmented().flex_1().children(tabs)).child(history)
    }

    fn block(&self, tab: Tab, name: &'static str, cx: &Context<Self>) -> Option<AnyElement> {
        let s = self.settings();
        let prefs = self.prefs;
        let shown: Vec<&'static Param> = oni_params::in_block(tab, name).filter(|p| (p.shown)(s, prefs)).collect();
        let modes: Vec<&'static dyn Mode> = oni_params::mode::in_block(tab, name).filter(|m| m.offered(s)).collect();
        let sectioned = oni_params::mode::all().iter().copied().filter(|m| m.tab() == tab && m.sections().contains(&name) && m.offered(s));
        let sectioned: Vec<&'static dyn Mode> = sectioned.collect();
        if shown.is_empty() && modes.is_empty() && sectioned.is_empty() {
            return None;
        }
        let open = !self.block_folded(name);
        let moved = shown.iter().any(|p| moved(p, s)) || modes.iter().chain(&sectioned).any(|m| m.rest(s, name).is_some());
        let reset = ds::mini(format!("reset-{name}"), None, Some(text("Reset")), true).on_click(cx.listener(move |this, _e, _w, cx| {
            cx.stop_propagation();
            this.reset_block(tab, name, cx);
        }));
        let autos = shown.iter().filter(|p| p.slider().is_some()).flat_map(|p| p.automations.iter()).map(|a| self.auto_key(&**a, true, cx));
        let help = crate::helps::note(name).map(|n| ds::help_mark(format!("help-{name}"), n.into()));
        let head = ds::section_head(format!("block-{name}"), text(name), open).children(help).child(div().flex_1()).children(autos);
        let head = head.when(moved, |d| d.child(reset)).on_click(cx.listener(move |this, _e, _w, cx| this.fold(name, cx)));
        let mut body = div().flex().flex_col().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM));
        if open {
            body = body.children(self.block_rows(tab, name, cx));
            for m in modes {
                body = body.child(self.mode_keys(m, None, cx));
            }
            for m in sectioned {
                body = body.child(self.mode_keys(m, Some(name), cx));
            }
            if name == oni_params::mode::WINDOW {
                body = body.child(self.window_board(cx));
            }
            let (tabs, laid) = self.channel_split(&shown, cx);
            body = body.children(tabs);
            for p in laid {
                body = body.child(self.param(p, cx));
            }
        }
        let block = div().flex().flex_col().p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR)).child(head);
        Some(block.when(open, |d| d.child(body)).into_any_element())
    }

    fn param(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        match &p.control {
            Control::Slider(k) => self.slider(p, k, cx),
            Control::Choice(_) => self.choice(p, cx),
            Control::Keys => self.keys(p, cx),
        }
    }

    /// Label and readout over the rail between `−` and `+`: the rail lit from its left end to the knob, a tick at the
    /// rest and one at each level, the knob a keycap with its grip.
    fn slider(&self, p: &'static Param, k: &'static Slider, cx: &Context<Self>) -> AnyElement {
        const TRAVEL: f32 = 10.0;
        let s = self.settings();
        let id = p.id;
        let v = k.knob.get(s);
        let at = k.position(s, v);
        let rest = p.rest(s, Modes::current()).map(|r| k.position(s, r));
        let readout = k.level_name(s, v).map(|n| tr(n).to_string()).unwrap_or_else(|| k.readout(v, None));
        let (height, rail) = (theme::SLIDER_HEIGHT, theme::TRACK_HEIGHT);
        let top = (height - rail) / 2.0;
        let ground = div().absolute().left_0().right_0().top(px(top)).h(px(rail)).rounded(px(rail / 2.0));
        let ground = match k.axis {
            Some(axis) => {
                let (a, b) = ends(axis);
                ground.bg(linear_gradient(90., linear_color_stop(a, 0.), linear_color_stop(b, 1.)))
            }
            None => ground.bg(c(theme::RAIL)),
        };
        let mut travel = div().absolute().top_0().bottom_0().left(px(TRAVEL)).right(px(TRAVEL)).child(geom::probe(format!("track:{id}")));
        if k.axis.is_none() {
            let lit = |d: gpui::Div| d.absolute().top(px(top)).h(px(rail)).bg(c(theme::RAIL_LIT));
            travel = travel.child(lit(div()).left(px(-TRAVEL)).w(px(TRAVEL)).rounded_l(px(rail / 2.0))).child(lit(div()).left_0().w(relative(at)));
        }
        if let Some(r) = rest {
            travel = travel.child(div().absolute().top(px((height - 13.0) / 2.0)).h(px(13.0)).w(px(1.0)).left(relative(r)).bg(c(theme::TEXT_SECONDARY)));
        }
        for level in k.levels(s).unwrap_or_default() {
            let x = k.position(s, level);
            travel = travel.child(div().absolute().top(px((height - 6.5) / 2.0)).h(px(6.5)).w(px(1.0)).left(relative(x)).bg(c(theme::TEXT_TERTIARY)));
        }
        let grip = || div().w(px(1.0)).h(px(12.0)).bg(c(theme::SELECTED));
        let knob = div().ml(px(-TRAVEL)).w(px(20.0)).h(px(26.0)).rounded(px(5.0)).bg(c(theme::KEYCAP)).border_1().border_color(c(theme::SOCKET));
        travel = travel.child(div().absolute().top_0().left(relative(at)).child(knob.flex().items_center().justify_center().gap(px(theme::SPACE_XS)).child(grip()).child(grip())));
        let area = div().id(SharedString::from(format!("track-{id}"))).relative().flex_1().h(px(height)).cursor_pointer().child(ground).child(travel);
        let area = area.on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.press_track(id, e, cx)));
        let head = div().flex().items_center().gap(px(theme::SPACE_SM)).text_size(px(theme::LABEL_SIZE)).line_height(px(theme::LABEL_LINE));
        let head = head.child(div().flex_1().text_color(c(theme::TEXT)).child(text(p.label)));
        let head = head.child(div().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(readout));
        let line = div().flex().items_center().gap(px(theme::SPACE_SM)).mt(px(theme::SPACE_XS));
        let line = line.child(self.nudge_key("−", id, false, cx)).child(area).child(self.nudge_key("+", id, true, cx));
        div().flex().flex_col().child(head).child(line).into_any_element()
    }

    fn nudge_key(&self, glyph: &'static str, id: &'static str, up: bool, cx: &Context<Self>) -> impl IntoElement {
        let key = div().id(SharedString::from(format!("key-{id}-{glyph}"))).relative().size(px(theme::SLIDER_HEIGHT)).flex_none().flex().items_center().justify_center();
        let key = key.rounded(px(6.0)).bg(c(theme::KEYCAP)).border_1().border_color(c(theme::SOCKET)).cursor_pointer().active(|s| s.opacity(0.85));
        let key = key.child(icon(if up { "plus" } else { "minus" }, 12.0, theme::SELECTED)).child(geom::probe(format!("key-{id}-{glyph}")));
        key.on_click(cx.listener(move |this, _e, _w, cx| this.nudge(id, up, cx)))
    }

    /// One automation's key: lit while the photo stands on what it laid, busy while it reads; a block head's mini key,
    /// or one tab of a row of them.
    fn auto_key(&self, a: &'static dyn oni_params::Automation, small: bool, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let busy = self.reading == Some(a.id());
        let on = a.shown(s);
        let label = if busy { "…" } else { tr(a.label()) };
        let id = format!("auto-{}", a.id());
        let key = match small {
            true => ds::mini(id, None, Some(label.into()), a.serves(s) || on).when(on, |d| d.bg(c(theme::ON_FACE))),
            false => ds::segment(id, label, on),
        };
        let key = key.on_click(cx.listener(move |this, _e, window, cx| {
            cx.stop_propagation();
            if !this.balance_several(a.id(), window, cx) {
                this.automate(a, cx);
            }
        }));
        key.into_any_element()
    }

    /// A row of keys, one per automation the parameter carries, as tabs under its label.
    fn keys(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        let row = ds::segmented().children(p.automations.iter().map(|a| self.auto_key(&**a, false, cx)));
        let label = div().flex_1().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT_SECONDARY)).child(text(p.label));
        let default = (p.id == "colour.auto-balance").then(|| {
            let key = ds::mini("default-balance", None, Some(tr("Change default balance").into()), true);
            key.on_click(cx.listener(|this, _e, _w, cx| this.toggle_settings(cx)))
        });
        let head = div().flex().items_center().child(label).children(default);
        div().flex().flex_col().gap(px(theme::SPACE_XS)).child(head).child(row).into_any_element()
    }

    /// A mode's key, lit while armed, its pass key beside it while the photo waits on it, and what to do while armed.
    fn mode_keys(&self, m: &'static dyn Mode, section: Option<&'static str>, cx: &Context<Self>) -> AnyElement {
        let armed = self.armed == Some(m.id());
        let busy = self.reading == Some(m.id());
        let key = |id: String, label: &'static str, on: bool| {
            ds::key_as(id, label, if on { Tone::On } else { Tone::Keycap }, Height::Regular).px(px(theme::SPACE_SM))
        };
        if m.hand() == Hand::Frame {
            // A row of several choices is tabs; a choice alone is a flat button the row's width.
            let rows = m.choices(self.settings()).into_iter().filter(|row| row.first().is_some_and(|c| c.section == section)).map(|row| {
                let id = |c: &oni_params::mode::Choice| format!("choice-{}-{}", m.id(), c.label);
                let press = |label: &'static str| cx.listener(move |this, _e, _w, cx| this.choose_on_frame(m, label, cx));
                if let [one] = row[..] {
                    if let Some(armed_label) = one.arms {
                        let armed = self.armed == Some(m.id());
                        let key = ds::flat(id(&one), None, tr(if armed { armed_label } else { one.label }), armed, true);
                        return key.on_click(cx.listener(move |this, _e, _w, cx| this.arm(m, cx))).into_any_element();
                    }
                    let glyph = match one.label {
                        "Rotate" => Some("rotate-90"),
                        "Mirror Horizontally" => Some("mirror"),
                        "Mirror Vertically" => Some("mirror-vertical"),
                        _ => None,
                    };
                    return ds::flat(id(&one), glyph, tr(one.label), one.on, true).on_click(press(one.label)).into_any_element();
                }
                let tabs = row.iter().map(|c| ds::segment(id(c), tr(c.label), c.on).on_click(press(c.label)));
                ds::segmented().children(tabs).into_any_element()
            });
            let rows: Vec<AnyElement> = rows.collect();
            let hint = (!m.hint().is_empty() && !rows.is_empty()).then(|| ds::caption(tr(m.hint())));
            return div().flex().flex_col().gap(px(theme::SPACE_SM)).children(hint).children(rows).into_any_element();
        }
        let label = if busy { "…" } else { tr(m.label()) };
        let arm = key(format!("mode-{}", m.id()), label, armed).flex_1();
        let mut row = ds::segmented().child(arm.on_click(cx.listener(move |this, _e, _w, cx| this.arm(m, cx))));
        if m.awaited(self.settings()) {
            let pass = key(format!("pass-{}", m.id()), tr(m.pass_label()), false).flex_none();
            row = row.child(pass.on_click(cx.listener(move |this, _e, _w, cx| this.pass(m, cx))));
        }
        let hint = ds::caption(tr(m.hint()));
        let col = div().flex().flex_col().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_XS)).child(row).children(self.brush_row(m, cx));
        let col = col.children(self.finder_block(m, cx)).children(self.laid_list(m, cx));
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

/// The two ends of an axis's rail, blue to yellow, green to magenta, softened so the rail stays calm beside the photo.
fn ends(axis: Axis) -> (Hsla, Hsla) {
    let soft = |v: u32| Hsla { a: 0.55, ..theme::hex(v).into() };
    match axis {
        Axis::Warmth => (soft(0x0a84ffff), soft(0xffd60aff)),
        Axis::Tint => (soft(0x30d158ff), soft(0xff00ffff)),
    }
}

/// Whether a slider stands off its rest on the photo.
pub fn moved(p: &Param, s: &oni_settings::PipelineSettings) -> bool {
    p.slider().is_some_and(|k| p.rest(s, Modes::current()).is_some_and(|r| (k.knob.get(s) - r).abs() > 1e-6))
}
