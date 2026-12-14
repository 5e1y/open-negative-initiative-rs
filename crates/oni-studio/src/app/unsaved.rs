//! The edits a refused write kept as the hand left their photo: a sheet names them, Retry writes them again, Discard
//! lets them go, Keep for Now leaves them in memory; a disk mounted again has them written at once.

use crate::ds;
use crate::studio::Studio;
use crate::ds::theme::{self, c};
use gpui::{AnyElement, Context, FontWeight, MouseButton, div, prelude::*, px};
use oni_i18n::{tr, trn};
use std::time::Duration;

/// How often the mounted volumes are read, as no notice of a disk's return reaches the app.
const MOUNTS: Duration = Duration::from_secs(1);

impl Studio {
    /// The photos whose kept edits the sheet names, none while it is answered for them.
    pub(crate) fn unsaved_named(&self) -> Option<Vec<String>> {
        let named: Vec<String> = self.store.unsaved().into_iter().map(|u| u.path).collect();
        (!named.is_empty() && named != self.converting.kept_for_now).then_some(named)
    }

    /// The sheet over the window while kept edits wait that the hand has not answered.
    pub fn unsaved_sheet(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let named = self.unsaved_named()?;
        let reason = self.store.unsaved().first().map(|u| u.message.clone()).unwrap_or_default();
        let title = match named.as_slice() {
            [one] => oni_i18n::tr!("The edits of “{name}” could not be saved", name = oni_i18n::named(&oni_library::paths::name(one))),
            _ => trn("The edits of {n} photo could not be saved", "The edits of {n} photos could not be saved", named.len() as u64).to_string(),
        };
        let words = tr("ONI keeps them while it runs and writes them as soon as the disk is back. Retry once the problem is fixed, or discard them.");
        let head = div().text_size(px(theme::TITLE_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT)).child(oni_i18n::spoken(&title));
        let keep = ds::cap("unsaved-keep", None, tr("Keep for Now"), theme::KEYCAP, true).on_click(cx.listener(|s, _e, _w, cx| s.unsaved_answered(None, cx)));
        let discard = ds::cap("unsaved-discard", None, tr("Discard"), theme::DESTRUCTIVE, true).on_click(cx.listener(|s, _e, _w, cx| s.unsaved_answered(Some(false), cx)));
        let retry = ds::cap("unsaved-retry", None, tr("Retry"), theme::ACCENT, true).on_click(cx.listener(|s, _e, _w, cx| s.unsaved_answered(Some(true), cx)));
        let foot = div().flex().justify_end().gap(px(theme::SPACE_SM)).pt(px(theme::SPACE_SM)).child(keep).child(discard).child(retry);
        let card = ds::sheet().id("unsaved-card").w(px(theme::NOTICE_WIDTH)).on_mouse_down(MouseButton::Left, |_e, _w, cx| cx.stop_propagation());
        let card = card.child(head).child(ds::note(oni_i18n::spoken(&reason), true)).child(ds::note(words, false)).child(foot);
        Some(ds::veil("unsaved-veil", card).into_any_element())
    }

    /// Retry hands the edits the sheet names to the disk again, their end said as the writer answers; Discard lets them go
    /// and reopens the photo shown among them on its sidecar, Keep for Now (none) leaves them until another photo's are kept.
    pub fn unsaved_answered(&mut self, retry: Option<bool>, cx: &mut Context<Self>) {
        let Some(named) = self.unsaved_named() else { return };
        match retry {
            Some(true) => {
                if let Some(refused) = self.store.retry_unsaved(Some(&named)) {
                    self.say_in_status(refused, cx);
                }
                self.sidecars_answered(cx);
            }
            Some(false) => {
                if self.store.discard_unsaved(&named) && self.editing {
                    self.edit(cx);
                }
            }
            None => self.converting.kept_for_now = named,
        }
        cx.notify();
    }

    /// The mounted volumes read off this thread; at a change the kept edits are written again and a sweep the disk
    /// stopped is taken up.
    pub fn watch_volumes(&mut self, cx: &mut Context<Self>) {
        let computer = self.gallery.computer.clone();
        cx.spawn(async move |this, cx| {
            let mut seen: Option<Vec<String>> = None;
            loop {
                let c = computer.clone();
                let now = cx.background_executor().spawn(async move { c.computer() }).await;
                let moved = seen.as_ref().is_some_and(|s| *s != now);
                if seen.as_ref() != Some(&now) && this.update(cx, |s, cx| s.volumes_read(now.clone(), cx)).is_err() {
                    break;
                }
                if moved && this.update(cx, |s, cx| s.volumes_moved(cx)).is_err() {
                    break;
                }
                if this.update(cx, |s, cx| s.tell_unanswered(cx)).is_err() {
                    break;
                }
                seen = Some(now);
                cx.background_executor().timer(MOUNTS).await;
            }
        })
        .detach();
    }

    /// The disks mounted changed: the kept edits handed to the disk again, said saved once all land.
    fn volumes_moved(&mut self, cx: &mut Context<Self>) {
        if !self.store.unsaved().is_empty() {
            if let Some(refused) = self.store.retry_unsaved(None) {
                self.say_in_status(refused, cx);
            }
            self.sidecars_answered(cx);
        }
        self.migrate(false, cx);
        cx.notify();
    }

    /// What the window reads of the kept edits: the photos the sheet names, and those kept in memory.
    pub fn unsaved_state(&self) -> serde_json::Value {
        let kept: Vec<String> = self.store.unsaved().into_iter().map(|u| oni_library::paths::name(&u.path)).collect();
        serde_json::json!({ "sheet": self.unsaved_named().is_some(), "kept": kept })
    }
}
