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
mod automations;
mod beside;
mod header;
mod keyed;
pub mod own;
mod slider;
mod proof;
mod state;

use crate::ds;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use crate::ds::motion;
use gpui::{AnyElement, Context, CursorStyle, DispatchPhase, IntoElement, MouseButton, MouseMoveEvent, MouseUpEvent, SharedString, canvas, div, prelude::*};
use crate::ds::theme::px;
use oni_i18n::tr;
use oni_params::{Control, Param, Shown, Tab};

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
    let folding = ds::fold::Fold::of(name, fold.as_ref().is_none_or(|(open, _)| *open));
    let help = crate::help::notes::mark(format!("help-{name}"), name, Some(page));
    let head = ds::section_head(format!("block-{name}"), tr(name), fold.as_ref().map(|(open, _)| *open)).children(help).child(div().flex_1()).children(end);
    let head = match fold {
        Some((_, press)) => head.on_click(press),
        None => head,
    };
    let block = div().flex().flex_col().p(px(theme::SPACE_MD)).child(head);
    block.when(folding.laid(), |d| d.child(folding.body(div().pt(px(theme::SPACE_SM)).child(body)))).into_any_element()
}

/// A pane's blocks a rule apart: none above the first, which the head's own rule tops, and none under the last.
pub fn ruled(blocks: impl IntoIterator<Item = AnyElement>) -> Vec<AnyElement> {
    let rule = |b: AnyElement| div().border_t_1().border_color(c(theme::SEPARATOR)).child(b).into_any_element();
    blocks.into_iter().enumerate().map(|(i, b)| if i == 0 { b } else { rule(b) }).collect()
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
                let mut blocks: Vec<AnyElement> = Vec::new();
                if tab == Tab::Roll {
                    blocks.extend(self.prepared_block(cx));
                    blocks.extend(self.roll_blocks(cx));
                }
                blocks.extend((tab == Tab::Colour).then(|| self.base_block(cx)).flatten());
                blocks.extend(oni_params::blocks(tab).into_iter().filter_map(|block| self.block(tab, block, cx)));
                list.children(ruled(blocks))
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
            // Each tab scrolls on its own, so a tab comes back where it was left.
            .child(ds::scrolled(format!("blocks-{}", self.editor.tab.name()), list).flex_1().min_h_0());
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

    /// A block of the parameters' registry, none where the photo shows none of its parameters.
    pub fn block(&self, tab: Tab, name: &'static str, cx: &Context<Self>) -> Option<AnyElement> {
        let (photos, prefs) = (self.store.lives(), self.prefs);
        let shown: Vec<&'static Param> = oni_params::in_block(tab, name).filter(|p| p.shown_over(&photos, prefs)).collect();
        if shown.is_empty() {
            return None;
        }
        // While the photos wait on their film base, the Colour tab's blocks wait on it, out of reach.
        let locked = tab == Tab::Colour && photos.iter().all(|s| crate::editor::film_base::awaited(s));
        let open = !self.block_folded(name);
        let folding = ds::fold::Fold::of(name, open);
        let moved = self.block_off(tab, name);
        let reset = ds::mini(format!("reset-{name}"), None, Some(text("Reset")), true).on_click(cx.listener(move |this, _e, _w, cx| {
            cx.stop_propagation();
            this.reset_block(tab, name, cx);
        }));
        let autos = shown.iter().filter(|p| p.slider().is_some()).flat_map(|p| p.automations.iter()).filter_map(|a| self.head_key(&**a, cx));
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
            let tucked = self.block_tucked(tab, name);
            let (tabs, laid) = self.channel_split(&shown, cx);
            body = body.children(tabs);
            for p in laid.into_iter().filter(|_| !tucked) {
                let told = p.told_over(&photos).map(|words| ds::note(words, false).relative().child(ds::geom::probe(format!("told:{}", p.id))));
                body = body.child(self.param(p, cx)).children(told);
            }
            body = body.children(self.block_foot(tab, name, cx)).children(self.filtration_line(name));
        }
        // The hand anywhere on the block brings its rails' hues out.
        let near = crate::ds::keycap::sense(format!("block:{name}").into(), false);
        let block = div().relative().flex().flex_col().p(px(theme::SPACE_MD)).child(near).child(head);
        let block = block.when(laid, |d| d.child(folding.body(body)));
        let veil = div().id(SharedString::from(format!("locked-{name}"))).absolute().inset_0().occlude().cursor(CursorStyle::OperationNotAllowed);
        Some(block.when(locked, |d| d.opacity(theme::LOCKED).child(veil)).into_any_element())
    }

    /// The enlarger's filtration a data sheet's paper prints through, in CC, told at the foot of the Tone block where
    /// every photo shown prints through the same.
    fn filtration_line(&self, block: &str) -> Option<gpui::Div> {
        let filtration = |s: &oni_settings::PipelineSettings| oni_pipeline::conversion::printing(s)?.filtration.map(|f| f.map(|v| format!("{:.0}", v.max(0.0))));
        let [c, m, y] = (block == "Tone").then(|| oni_params::shown::shared(self.store.lives().into_iter().map(filtration))).flatten()??;
        let words = oni_i18n::tr!("Enlarger filtration: C {c}, M {m}, Y {y}", c = c, m = m, y = y);
        Some(ds::note(words, false).relative().child(ds::geom::probe("enlarger-filtration")))
    }

    fn param(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        match &p.control {
            Control::Slider(k) => self.slider(p, k, cx),
            Control::Choice(_) => self.choice(p, cx),
            Control::Keys => self.keys(p, cx),
            Control::Drawn(d) => self.drawn(d.drawing, cx),
            // Photos standing apart show it neither on nor off, and a press turns every one on.
            Control::Switch(w) => {
                let on = p.on_over(&self.store.lives()).and_then(Shown::same);
                let row = ds::switch(p.id, tr(p.label), on).text_size(px(theme::LABEL_SIZE));
                row.on_click(cx.listener(move |this, _e, _w, cx| this.command(w.turned(on != Some(true)), cx))).into_any_element()
            }
        }
    }

    /// The chosen entry on a key; pressed, the list of every entry, by group.
    fn choice(&self, p: &'static Param, cx: &Context<Self>) -> AnyElement {
        if let Some(stocks) = self.stock_choice(p, cx) {
            return stocks;
        }
        let Some(choice) = p.choice() else { return div().into_any_element() };
        // Photos standing on options apart light none; the options listed are the first photo's.
        let photos = self.store.lives();
        let (s, chosen) = (photos[0], p.chosen_over(&photos).and_then(Shown::same));
        let entries = (choice.options)(s, self.prefs);
        let id = p.id;
        // A few options of no group lie side by side, each a segment.
        if entries.len() <= 3 && entries.iter().all(|e| e.group.is_empty()) {
            let keys = entries.iter().map(|e| {
                let key = e.key;
                let segment = ds::segment(format!("choice-{id}-{}", key.unwrap_or("none")), oni_i18n::tr(e.name).to_string(), Some(e.key) == chosen);
                segment.flex_1().on_click(cx.listener(move |this, _e, _w, cx| this.choose(id, key, cx)))
            });
            let label = div().text_size(px(theme::LABEL_SIZE)).text_color(c(theme::TEXT)).child(text(p.label));
            let taken = entries.iter().position(|e| Some(e.key) == chosen);
            let picks: Vec<Option<&'static str>> = entries.iter().map(|e| e.key).collect();
            let live = vec![true; picks.len()];
            let row = self.keyed(ds::segmented().children(keys), format!("choice-{id}-tabs"), live, taken, move |this, i, _w, cx| this.choose(id, picks[i], cx), cx);
            return div().flex().flex_col().gap(px(theme::SPACE_XS)).py(px(theme::SPACE_XS)).child(label).child(row).into_any_element();
        }
        let name = chosen.map_or_else(|| tr("Mixed").to_string(), |_| chosen_name(choice, s, self.prefs));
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
                let (on, key) = (Some(e.key) == chosen, e.key);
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

/// `choice`'s entry on `s` as its key names it, a key no file defines named missing.
pub fn chosen_name(choice: &oni_params::Choice, s: &oni_settings::PipelineSettings, prefs: oni_params::Prefs) -> String {
    let chosen = (choice.chosen)(s);
    let name = (choice.options)(s, prefs).into_iter().find(|e| e.key == chosen).map(|e| e.name.to_string());
    name.unwrap_or_else(|| chosen.map_or_else(|| "—".to_string(), oni_engine::stocks::missing))
}
