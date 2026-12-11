//! The panel, laid from the parameters' registry: the tabs, each tab's blocks, and in each block one control per
//! parameter shown on this photo, drawn from what its module says of it.

pub mod sliding;
pub mod track;
pub mod value_face;
pub mod channel_tabs;
pub mod curves;
pub mod levels;
pub mod mixer;
pub mod plots;
pub mod flat_field;
pub mod roll;
pub mod prepared_roll;
pub mod stock_search;
pub mod stock_sheet;
pub mod details_band;
mod beside;
mod folding;
mod proof;
mod state;

use crate::ds::{self, Told};
use crate::ds::icons::icon;
use crate::ds::rail;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use crate::ds::{geom, motion};
use gpui::{AnyElement, Context, CursorStyle, DispatchPhase, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, SharedString, canvas, div, prelude::*};
use crate::ds::theme::px;
use oni_core::auto::Modes;
use oni_i18n::tr;
use oni_params::{Control, Param, Slider, Tab};

pub use beside::Beside;
pub use state::Panel;

fn text(s: &'static str) -> SharedString {
    SharedString::from(tr(s).to_string())
}

/// A block a pane or a tool lays itself: its head, folding it while `fold` holds its state and its press, its help on
/// `page` of the manual, what `end` holds at its right, and its body while open.
pub fn block_frame(
    name: &'static str,
    page: &'static str,
    fold: Option<(bool, impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static)>,
    end: Option<AnyElement>,
    body: impl IntoElement,
) -> AnyElement {
    let folding = folding::Fold::of(name, fold.as_ref().is_none_or(|(open, _)| *open));
    let help = crate::help::notes::mark(format!("help-{name}"), name, Some(page));
    let head = ds::section_head(format!("block-{name}"), tr(name), fold.as_ref().map(|(open, _)| *open)).children(help).child(div().flex_1()).children(end);
    let head = match fold {
        Some((_, press)) => head.on_click(press),
        None => head,
    };
    let block = div().flex().flex_col().p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR)).child(head);
    block.when(folding.laid(), |d| d.child(folding.body(div().pt(px(theme::SPACE_SM)).child(body)))).into_any_element()
}

impl Studio {
    /// What the panel reads before it lays: whether the picture is proofed on a paper, and the tab it shows.
    pub fn lay_panel(&mut self) {
        self.lay_proofing();
        let tab = self.editing.then_some(self.editor.tab);
        self.editor.panel.follow(tab, motion::now());
    }

    pub fn panel(&self, cx: &Context<Self>) -> impl IntoElement {
        let list = div().flex().flex_col();
        let list = match self.editor.tab {
            Tab::Crop => list.child(self.crop_pane(cx)),
            Tab::Dedust => list.child(self.dedust_pane(cx)),
            tab => {
                let list = if tab == Tab::Roll { list.children(self.prepared_block(cx)).children(self.roll_blocks(cx)) } else { list };
                let list = list.children((tab == Tab::Colour).then(|| self.base_block(cx)).flatten());
                list.children(oni_params::blocks(tab).into_iter().filter_map(|block| self.block(tab, block, cx)))
            }
        };
        let (now, pane) = (motion::now(), &self.editor.panel.pane);
        let list = div().relative().left(px(pane.at(now).round())).child(list).children(pane.moving(now).then(motion::next_frame));
        let mut root = div()
            .id("panel")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(c(theme::PANEL))
            .when(self.editor.panel.hidden, |d| d.rounded(theme::radius_card()))
            .child(match self.editor.tab {
                Tab::Details => self.details_band(cx),
                _ => self.editor.histogram.clone().into_any_element(),
            })
            .child(self.tabs(cx))
            .child(ds::scrolled("blocks", list).flex_1().min_h_0());
        // While a knob is held, the moves and the release reach the panel wherever the pointer goes, heard from the
        // press on; a move with no button down is a release the panel missed.
        let entity = cx.entity().downgrade();
        root = root.child(
            canvas(
                |_, _, _| (),
                move |_, (), window, _| {
                    let e = entity.clone();
                    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, _w, cx| {
                        if phase == DispatchPhase::Bubble {
                            let _ = e.update(cx, |this, cx| match ev.pressed_button {
                                _ if this.editor.panel.drag.is_none() => {}
                                Some(MouseButton::Left) if this.editor_drag(ev.position, cx) => {}
                                Some(MouseButton::Left) => this.drag_to(ev.position.x, cx),
                                _ => this.release(cx),
                            });
                        }
                    });
                    let e = entity.clone();
                    window.on_mouse_event(move |_ev: &MouseUpEvent, phase, _w, cx| {
                        if phase == DispatchPhase::Bubble {
                            let _ = e.update(cx, |this, cx| if this.editor.panel.drag.is_some() { this.release(cx) });
                        }
                    });
                },
            )
            .absolute()
            .size_0(),
        );
        root
    }

    /// Roll, Colour and Details with the History's key beside them; a canvas tool's title and DONE in their place.
    fn tabs(&self, cx: &Context<Self>) -> impl IntoElement {
        let row = div().flex().items_center().gap(px(theme::SPACE_SM)).px(px(theme::SPACE_MD)).py(px(theme::SPACE_SM)).border_b_1().border_color(c(theme::SEPARATOR));
        let glyph = if self.editor.history.shown { "archive-open" } else { "archive" };
        let history = div().id("history").size(px(32.0)).flex_none().flex().items_center().justify_center().rounded(theme::radius_badge()).cursor_pointer();
        let history = history.hover(|s| s.bg(c(theme::HAND))).child(icon(glyph, theme::ICON, theme::TEXT_SECONDARY)).child(geom::probe("history"));
        let history = history.on_click(cx.listener(|this, _e, _w, cx| this.toggle_history(cx)));
        if self.editor.tab.is_tool() {
            let id = if self.editor.tab == Tab::Crop { "crop" } else { "dedust" };
            let done = ds::cap(format!("{id}-done"), None, tr("Done"), theme::ACCENT, true).on_click(cx.listener(|this, _e, _w, cx| this.leave_tool(false, cx)));
            let cancel = ds::cap(format!("{id}-cancel"), None, tr("Cancel"), theme::KEYCAP, true).on_click(cx.listener(|this, _e, _w, cx| this.leave_tool(true, cx)));
            let title = div().flex_1().flex().items_center().gap(px(theme::SPACE_SM)).child(ds::title(tr(self.editor.tab.name())));
            let note = (self.editor.tab == Tab::Crop).then(|| crate::help::notes::mark("crop-help", "Crop", Some("crop"))).flatten();
            return row.child(title.children(note)).child(cancel).child(done).child(history);
        }
        let tabs = [Tab::Roll, Tab::Colour, Tab::Details].into_iter().map(|tab| {
            let item = ds::segment(format!("tab-{}", tab.name()), tr(tab.name()), self.editor.tab == tab);
            item.on_click(cx.listener(move |this, _e, _w, cx| this.tab_to(tab, cx)))
        });
        row.child(ds::segmented().flex_1().children(tabs)).child(history)
    }

    /// A block of the parameters' registry, none where the photo shows none of its parameters.
    pub fn block(&self, tab: Tab, name: &'static str, cx: &Context<Self>) -> Option<AnyElement> {
        let s = self.settings();
        let prefs = self.prefs;
        let shown: Vec<&'static Param> = oni_params::in_block(tab, name).filter(|p| (p.shown)(s, prefs)).collect();
        if shown.is_empty() {
            return None;
        }
        // While the photo waits on its film base, the Colour tab's blocks wait on it, out of reach.
        let locked = tab == Tab::Colour && crate::editor::film_base::awaited(s);
        let open = !self.block_folded(name);
        let folding = folding::Fold::of(name, open);
        let moved = self.block_off(tab, name);
        let reset = ds::mini(format!("reset-{name}"), None, Some(text("Reset")), true).on_click(cx.listener(move |this, _e, _w, cx| {
            cx.stop_propagation();
            this.reset_block(tab, name, cx);
        }));
        let autos = shown.iter().filter(|p| p.slider().is_some()).flat_map(|p| p.automations.iter()).map(|a| self.auto_key(&**a, true, cx));
        let page = match tab {
            Tab::Roll => "roll",
            Tab::Crop => "crop",
            Tab::Colour => "color",
            Tab::Details => "details",
            Tab::Dedust => "de-dust",
        };
        let help = crate::help::notes::mark(format!("help-{name}"), name, Some(page));
        let head = ds::section_head(format!("block-{name}"), text(name), Some(open)).children(help).child(div().flex_1()).children(autos);
        let head = head.when(moved, |d| d.child(reset)).on_click(cx.listener(move |this, _e, _w, cx| this.fold(name, cx)));
        let mut body = div().flex().flex_col().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM));
        let laid = folding.laid();
        if laid {
            body = body.children(self.proof_key(name, cx)).children(self.block_rows(tab, name, cx));
            let (tabs, laid) = self.channel_split(&shown, cx);
            body = body.children(tabs);
            for p in laid {
                body = body.child(self.param(p, cx));
            }
        }
        let block = div().relative().flex().flex_col().p(px(theme::SPACE_MD)).border_b_1().border_color(c(theme::SEPARATOR)).child(head);
        let block = block.when(laid, |d| d.child(folding.body(body)));
        let veil = div().id(SharedString::from(format!("locked-{name}"))).absolute().inset_0().occlude().cursor(CursorStyle::OperationNotAllowed);
        Some(block.when(locked, |d| d.opacity(theme::LOCKED).child(veil)).into_any_element())
    }

    fn param(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        match &p.control {
            Control::Slider(k) => self.slider(p, k, cx),
            Control::Choice(_) => self.choice(p, cx),
            Control::Keys => self.keys(p, cx),
            Control::Drawn(d) => self.drawn(d.drawing, cx),
            Control::Switch(w) => {
                let on = (w.on)(self.settings());
                let set = w.set;
                let row = ds::switch(p.id, tr(p.label), on).text_size(px(theme::LABEL_SIZE));
                row.on_click(cx.listener(move |this, _e, _w, cx| {
                    let next = set(this.settings(), !on);
                    this.command(oni_core::Command::Write(Box::new(next)), cx);
                }))
                .into_any_element()
            }
        }
    }

    /// The parameter's slider: its rest and levels ticked, a double click on the rail laying the rest.
    fn slider(&self, p: &'static Param, k: &'static Slider, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let id = p.id;
        let v = k.knob.get(s);
        let readout = match self.editor.sheet.spans.get(id) {
            Some(&(lo, hi)) => k.span_readout(v + lo, v + hi, None),
            None => k.level_name(s, v).map(|n| tr(n).to_string()).unwrap_or_else(|| k.readout(v, None)),
        };
        let rest = p.rest(s, Modes::current()).into_iter().chain(Self::paper_mark(k, s)).map(|r| k.position(s, r)).collect();
        let r = rail::Rail { at: k.position(s, v), rest, levels: Vec::new(), ground: None };
        let levels = k.levels(s).unwrap_or_default().into_iter().map(|l| k.position(s, l)).collect();
        let area = match id == crate::editor::tools::crop::dial::ANGLE {
            true => {
                let (low, high) = oni_settings::frame::Geometry::ANGLE_RANGE;
                let ring = crate::editor::tools::crop::dial::dial(id, v, (low.round() as i32, high.round() as i32), self.editor.panel.drag == Some(id));
                ring.on_mouse_down(MouseButton::Left, cx.listener(|this, e: &MouseDownEvent, _w, cx| this.grab_dial(e, cx)))
            }
            false => rail::lit(id, rail::Rail { levels, ..r }, rail::look(k, self.editor.panel.drag == Some(id)))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.press_track(id, e, cx)))
                .on_scroll(cx.listener(move |this, e: &gpui::ScrollEvent, _w, cx| this.scroll_track(id, e, cx))),
        };
        let (name, notched) = (tr(p.label_on(s)), k.levels(s).is_some());
        let key = |up: bool| {
            let words = match (notched, up) {
                (true, false) => oni_i18n::marked("{} −: one level lower"),
                (true, true) => oni_i18n::marked("{} +: one level higher"),
                (false, false) => oni_i18n::marked("{} −: lower"),
                (false, true) => oni_i18n::marked("{} +: higher"),
            };
            let key = rail::nudge(id, up).told(tr(words).replacen("{}", name, 1));
            key.on_click(cx.listener(move |this, _e, _w, cx| this.nudge(id, up, cx)))
        };
        let label = div().id(SharedString::from(format!("label-{id}"))).child(text(p.label_on(s))).told(tr("Double-click to bring it back to rest"));
        let label = label.on_mouse_down(MouseButton::Left, cx.listener(move |this, e: &MouseDownEvent, _w, cx| {
            this.rest_on_double(id, e, cx);
        }));
        rail::row(id, label, self.value_zone(id, readout, cx), key(false), area, key(true)).into_any_element()
    }

    /// One automation's key: lit while the photo stands on what it laid, busy while it reads; a block head's mini key,
    /// or one tab of a row of them.
    fn auto_key(&self, a: &'static dyn oni_params::Automation, small: bool, cx: &Context<Self>) -> AnyElement {
        let s = self.settings();
        let busy = self.editor.reading == Some(a.id());
        let on = a.shown(s);
        let label = if busy { "…" } else { tr(a.label()) };
        let id = format!("auto-{}", a.id());
        let key = match small {
            true => ds::mini(id, None, Some(label.into()), a.serves(s) || on).when(on, |d| d.bg(c(theme::ON_FACE))),
            false => ds::segment(id, label, on),
        };
        let key = key.when(!a.tip().is_empty(), |k| k.told(tr(a.tip()))).on_click(cx.listener(move |this, _e, window, cx| {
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
            let key = ds::mini("default-balance", None, Some(tr("Change default balance").into()), true)
                .told(tr("Choose in Settings the balance a photo opens on before any choice of its own"));
            key.on_click(cx.listener(|this, _e, _w, cx| {
                this.settings_sheet.page = crate::app::settings::AUTOMATIC_MODES;
                this.toggle_settings(cx);
            }))
        });
        let head = div().flex().items_center().child(label).children(default);
        // A scan read whole takes its holder and border into the balance.
        let g = self.settings().geometry;
        let crop_first = p.id == "colour.auto-balance" && !self.settings().mode.is_digital() && g.crop == oni_settings::cg::Rect::UNIT && g.measure_window.is_none();
        let caution = crop_first.then(|| ds::note(tr("Crop before using the automatic balance"), true));
        div().flex().flex_col().gap(px(theme::SPACE_XS)).children(caution).child(head).child(row).into_any_element()
    }

    /// The chosen entry on a key; pressed, the list of every entry, by group.
    fn choice(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        if let Some(stocks) = self.stock_choice(p, cx) {
            return stocks;
        }
        let Some(choice) = p.choice() else { return div().into_any_element() };
        let s = self.settings();
        let (chosen, entries) = ((choice.chosen)(s), (choice.options)(s, self.prefs));
        let id = p.id;
        // A few options of no group lie side by side, each a segment.
        if entries.len() <= 3 && entries.iter().all(|e| e.group.is_empty()) {
            let keys = entries.iter().map(|e| {
                let key = e.key;
                let segment = ds::segment(format!("choice-{id}-{}", key.unwrap_or("none")), oni_i18n::tr(e.name).to_string(), e.key == chosen);
                segment.flex_1().on_click(cx.listener(move |this, _e, _w, cx| this.choose(id, key, cx)))
            });
            let label = div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).child(text(p.label));
            return div().flex().flex_col().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_XS)).child(label).child(ds::segmented().children(keys)).into_any_element();
        }
        let name = chosen_name(choice, s, self.prefs);
        let open = self.listing == Some(id);
        let button = ds::menu::picker(format!("choice-{id}"), ds::menu::Face::Field, name, true, open, true)
            .on_click(cx.listener(move |this, _e, _w, cx| {
                this.listing = if this.listing == Some(id) { None } else { Some(id) };
                cx.notify();
            }));
        let mut col = div().flex().flex_col().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_XS));
        col = col.child(div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).child(text(p.label))).child(button);
        if open {
            let mut list = div().flex().flex_col();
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
            col = col.child(ds::scroller::scrolled_on(SharedString::from(format!("list-{id}")), list).max_h(px(320.0)));
        }
        col.into_any_element()
    }
}

/// Whether a parameter stands off its rest on the photo.
pub fn moved(p: &Param, s: &oni_settings::PipelineSettings) -> bool {
    p.moved(s, Modes::current())
}

/// `choice`'s entry on `s` as its key names it, a key no file defines named missing.
pub fn chosen_name(choice: &oni_params::Choice, s: &oni_settings::PipelineSettings, prefs: oni_params::Prefs) -> String {
    let chosen = (choice.chosen)(s);
    let name = (choice.options)(s, prefs).into_iter().find(|e| e.key == chosen).map(|e| e.name.to_string());
    name.unwrap_or_else(|| chosen.map_or_else(|| "—".to_string(), oni_engine::stocks::missing))
}
