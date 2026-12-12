//! The Kit changed: the catalogue searched in a sheet as the hand rests or the kind changes, the latest
//! answer alone kept; the sheet's picks sent at its Done, a removal sent once confirmed, each in one call.

use crate::ds::{self, Height, Tone};
use crate::ds::text_field::{Edited, Field};
use crate::kit::{Mark, off};
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::prelude::FluentBuilder;
use gpui::{AnyElement, AppContext, Context, Focusable, FontWeight, InteractiveElement, IntoElement, ParentElement, SharedString};
use gpui::{StatefulInteractiveElement, Styled, Window, div, px};
use oni_engine::kit::words;
use oni_engine::system;
use oni_i18n::tr;
use oni_tldb::{Failure, Key, Kind, Piece};
use std::time::Duration;

/// The search waits for the hand to rest this long, so a word typed asks the service once.
const SETTLE: Duration = Duration::from_millis(400);
/// A search's answers asked: the service's most.
const FOUND: u32 = 50;
/// The sheet's kinds, in its segments' order.
const KINDS: [Option<Kind>; 3] = [None, Some(Kind::Camera), Some(Kind::Lens)];

impl Studio {
    /// The sheet opened bare on `kind` (0 both, 1 bodies, 2 lenses), its field focused; the token read as it opens.
    pub fn kit_open_search(&mut self, kind: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.kit.clear_search();
        (self.kit.kind_filter, self.kit.picking) = (KINDS[kind.min(2)], true);
        let field = cx.new(|cx| Field::new("", SharedString::from(tr("A brand, a body, a lens: Nikon FM2, Summicron 35…")), window, cx));
        cx.subscribe(&field, |this, _f, Edited(text), cx| this.kit_typed(text.clone(), cx)).detach();
        window.focus(&field.focus_handle(cx), cx);
        self.kit.field = Some(field);
        self.kit_with_client(|_, _, _| {}, cx);
        cx.notify();
    }

    /// The words typed, asked once the hand rests.
    pub fn kit_typed(&mut self, typed: String, cx: &mut Context<Self>) {
        self.kit.typed = typed;
        self.kit_ask_after(SETTLE, cx);
    }

    fn kit_ask_after(&mut self, wait: Duration, cx: &mut Context<Self>) {
        self.kit.settle = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |s, cx| s.kit_ask(cx));
        }));
    }

    fn kit_filter(&mut self, at: usize, cx: &mut Context<Self>) {
        self.kit.kind_filter = KINDS[at.min(2)];
        self.kit_ask(cx);
    }

    /// The latest words asked; while the service asks to wait, asked again once the wait is over.
    fn kit_ask(&mut self, cx: &mut Context<Self>) {
        if !self.kit.linked() {
            return;
        }
        if let Some(left) = self.kit.held() {
            self.kit_ask_after(left, cx);
            return cx.notify();
        }
        self.kit.asked += 1;
        let (query, kind, asked) = (words::query(&self.kit.typed), self.kit.kind_filter, self.kit.asked);
        self.kit.searching = query.chars().count() >= 2;
        cx.notify();
        if !self.kit.searching {
            self.kit.found.clear();
            return self.kit.searched.clear();
        }
        self.kit_with_client(
            move |_, client, cx| {
                let Some(client) = client else { return };
                let asked_for = query.clone();
                off(cx, move || client.search(&asked_for, kind, None, FOUND), move |s, answer, cx| s.kit_found(asked, query, answer, cx));
            },
            cx,
        );
    }

    fn kit_found(&mut self, asked: u64, query: String, answer: Result<Vec<Piece>, Failure>, cx: &mut Context<Self>) {
        if self.kit.asked != asked {
            return;
        }
        self.kit.searching = false;
        match answer {
            Ok(found) => {
                (self.kit.found, self.kit.searched) = (found, query);
                self.kit.note.clear();
            }
            Err(f) => {
                if let Failure::Wait(seconds) = f {
                    self.kit_ask_after(Duration::from_secs(seconds), cx);
                }
                self.kit_failed(f);
            }
        }
        cx.notify();
    }

    /// A search's answer picked for the Kit, or let go when taken again.
    pub fn kit_take(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(piece) = self.kit.found.get(at).cloned() else { return };
        match self.kit.mark(&piece) {
            Mark::Free => self.kit.picks.push(piece),
            Mark::Added => self.kit.picks.retain(|p| p.key() != piece.key()),
            Mark::Kept => return,
        }
        cx.notify();
    }

    /// The sheet closed, its search forgotten, the keys handed back to the known field that opened it.
    pub(super) fn kit_close_search(&mut self, cx: &mut Context<Self>) {
        self.kit.clear_search();
        (self.kit.picking, self.kit.field) = (false, None);
        if let Some(at) = self.kit.searched_from.take() {
            self.known_return(at, cx);
        }
        cx.notify();
    }

    /// The sheet's Done: the picks sent in one change, the sheet closed once the service holds them. With none, or
    /// signed out, it just closes; while the service asks to wait, it says so.
    pub fn kit_done(&mut self, cx: &mut Context<Self>) {
        if self.kit.sending {
            return;
        }
        let picks: Vec<Key> = self.kit.picks.iter().map(Piece::key).collect();
        if picks.is_empty() || !self.kit.linked() {
            return self.kit_close_search(cx);
        }
        if let Some(left) = self.kit.held() {
            self.kit.note = Self::failure_note(&Failure::Wait(left.as_secs().max(1)));
            return cx.notify();
        }
        self.kit_change(picks, Vec::new(), true, cx);
    }

    /// A removal erases what the person noted of the piece on The Lens DB: asked first, then sent at once. A pick,
    /// listed after the service's pieces, goes at once: nothing of it was sent.
    pub fn kit_remove(&mut self, kind: Kind, at: usize, _window: &mut Window, cx: &mut Context<Self>) {
        let held = self.kit.kept.of(kind).count();
        if at >= held {
            let Some(i) = self.kit.picks.iter().enumerate().filter(|(_, p)| p.kind == kind).nth(at - held).map(|(i, _)| i) else { return };
            self.kit.picks.remove(i);
            return cx.notify();
        }
        let Some(key) = self.kit.kept.of(kind).nth(at).map(Piece::key) else { return };
        let message = tr("The piece leaves your Kit on The Lens DB, with the condition, price, serial number and notes kept there for it.");
        let asked = crate::app::asking::Ask::confirm(tr("Remove From Your Kit?"), message, tr("Remove"), ds::ask::Role::Destructive);
        self.ask(asked, move |s, at, cx| if at == Some(0) { s.kit_change(Vec::new(), vec![key], false, cx) }, cx);
    }

    /// One change sent; `closing` the sheet's Done, which closes it once the service answers.
    fn kit_change(&mut self, add: Vec<Key>, remove: Vec<Key>, closing: bool, cx: &mut Context<Self>) {
        if self.kit.sending || !self.kit.linked() {
            return;
        }
        self.kit.sending = true;
        self.kit_with_client(
            move |_, client, cx| {
                let Some(client) = client else { return };
                off(cx, move || client.change(&add, &remove), move |s, answer, cx| s.kit_changed(answer, closing, cx));
            },
            cx,
        );
        cx.notify();
    }

    /// Kept, the copy is the service's answer. Signed out, the copy stays and the picks go with the sheet; unreached,
    /// waiting or refused, the sheet stays with its picks, so Done sends them again.
    fn kit_changed(&mut self, answer: Result<(oni_tldb::Kit, Option<String>), Failure>, closing: bool, cx: &mut Context<Self>) {
        self.kit.sending = false;
        let close = match answer {
            Ok((kit, etag)) => {
                self.kit_keep(kit, etag);
                closing
            }
            Err(f) => {
                let out = f == Failure::SignedOut;
                self.kit_failed(f);
                closing && out
            }
        };
        if close {
            return self.kit_close_search(cx);
        }
        cx.notify();
    }

    /// A page of the service, carrying `utm_source=oni`; none in a run that asks no service.
    pub fn kit_page(&self, page: impl FnOnce(&oni_tldb::Service) -> String) {
        if let Some(service) = self.kit.service() {
            system::open_url(&page(&service));
        }
    }

    /// The search's sheet while it is open.
    pub fn kit_sheet(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let kit = &self.kit;
        let field = kit.field.clone().filter(|_| kit.picking)?;
        let head = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).child(tr("Add to Your Kit"));
        let kinds = [tr("Bodies & Lenses"), tr("Bodies"), tr("Lenses")].map(str::to_string);
        let on = KINDS.iter().position(|k| *k == kit.kind_filter).unwrap_or(0);
        let kinds = crate::app::settings::segments("kit-kinds", &kinds, on, |s, i, cx| s.kit_filter(i, cx), cx);
        let mut card = ds::sheet().id("kit-card").child(head);
        if !kit.linked() {
            let connect = ds::key_as("kit-sheet-connect", tr("Connect The Lens DB"), Tone::Accent, Height::Regular).on_click(cx.listener(|s, _e, _w, cx| s.kit_connect(false, cx)));
            card = card.child(ds::caption(tr("Connect The Lens DB at the right to search its bodies and lenses and add them to your Kit."))).child(div().child(connect));
        } else {
            card = card.child(field).child(kinds);
            let typed = words::query(&kit.typed).chars().count();
            if typed < 2 {
                card = card.child(ds::caption(tr("Type two letters or more: each word is looked for in the brand and the name, as Leica 35 or Nikon FM2.")));
            } else if kit.searching && kit.found.is_empty() {
                card = card.child(ds::caption(tr("Searching…")));
            } else if kit.found.is_empty() && !kit.searched.is_empty() {
                let none = tr("Nothing on The Lens DB matches “{}”.").replace("{}", &kit.searched);
                let suggest = ds::key_as("kit-suggest", tr("Suggest Missing Gear"), Tone::Bare, Height::Small).on_click(cx.listener(|s, _e, _w, _cx| s.kit_page(oni_tldb::Service::submit_page)));
                card = card.child(ds::caption(none)).child(div().child(suggest));
            }
            let rows = kit.found.iter().enumerate().map(|(i, p)| found_row(i, p, kit.mark(p), cx));
            let found = div().flex().flex_col().gap(px(theme::SPACE_XS)).children(rows);
            card = card.child(ds::scroller::scrolled_on("kit-found", found).max_h(px(360.0)));
        }
        let note = (!kit.note.is_empty()).then(|| ds::note(kit.note.clone(), true));
        let cancel = ds::key("kit-cancel", tr("Cancel")).on_click(cx.listener(|s, _e, _w, cx| s.kit_close_search(cx)));
        let done = if kit.sending { tr("Saving to The Lens DB…") } else { tr("Done") };
        let done = ds::cap("kit-done", None, done, theme::ACCENT, true).on_click(cx.listener(|s, _e, _w, cx| s.kit_done(cx)));
        let foot = div().flex().justify_end().gap(px(theme::SPACE_SM)).child(cancel).child(done);
        let card = card.children(note).child(foot).on_mouse_down(gpui::MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        Some(crate::ds::veil("kit-veil", card).into_any_element())
    }
}

/// An answer of the search: its name and facts, and whether a press adds it, takes it out again, or it is kept.
fn found_row(at: usize, p: &Piece, mark: Mark, cx: &Context<Studio>) -> AnyElement {
    let words = div().flex_1().min_w_0().flex().flex_col().child(p.name.clone()).child(ds::caption(words::found(p)));
    let key = match mark {
        Mark::Kept => ds::caption(tr("In your Kit")).into_any_element(),
        Mark::Added => ds::key_as(format!("kit-found-{at}"), tr("Added"), Tone::On, Height::Small)
            .on_click(cx.listener(move |s, _e, _w, cx| s.kit_take(at, cx)))
            .into_any_element(),
        Mark::Free => ds::key_as(format!("kit-found-{at}"), tr("Add"), Tone::Keycap, Height::Small)
            .on_click(cx.listener(move |s, _e, _w, cx| s.kit_take(at, cx)))
            .into_any_element(),
    };
    div().flex().items_center().gap(px(theme::SPACE_SM)).py(px(theme::SPACE_XS)).child(words).child(key).when(mark == Mark::Kept, |d| d.text_color(c(theme::TEXT_SECONDARY))).into_any_element()
}
