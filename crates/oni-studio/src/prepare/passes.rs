//! Prepare's RGB Passes: the roll's files grouped by threes in their pass order from
//! an offset, each triplet's lead the frame measured, its passes joined to it as the roll lands and kept off the gallery.

pub(crate) mod reorder;

use crate::ds;
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{AnyElement, Context, IntoElement, SharedString, div, prelude::*};
use oni_engine::prepare::Capture;
use oni_engine::prepare::passes::{grouping_note, grouping_remark};
use oni_i18n::{tr, trn};
use oni_library::rgb_passes::{self, Grouping};
use oni_settings::ConversionMode;
use oni_settings::frame::PassOrder;
use std::path::Path;

/// The order a roll's passes are first grouped in.
const FIRST_ORDER: PassOrder = PassOrder::Bgr;

/// Whether `path` is a pass its lead stands for, kept off the gallery.
pub fn is_pass(path: &str) -> bool {
    let p = Path::new(path);
    oni_settings::sidecar::read(p, oni_decode::decodes_via_mosaic(p)).is_ok_and(|l| l.settings.pass_of.is_some())
}

impl Studio {
    /// The files the roll is prepared from: every photo of its roll but one taken as its mask and those of other rolls.
    pub(super) fn roll_files(&self) -> Vec<String> {
        let (mask, others) = (self.prepare.digitised.mask_frame.as_ref(), self.others());
        self.paths.iter().filter(|p| Some(*p) != mask && self.in_roll(p) && !others.contains(*p)).cloned().collect()
    }

    fn pass_order(&self) -> PassOrder {
        self.prepare.digitised.order.unwrap_or(FIRST_ORDER)
    }

    fn on_passes(&self) -> bool {
        self.capture() == Capture::RgbPasses && self.prepare.film != ConversionMode::Digital
    }

    /// Whether the roll is on RGB Passes while the files leading passes a Prepare gave them are still being read.
    pub(super) fn leads_unread(&self) -> bool {
        self.on_passes() && self.prepare.digitised.leads.is_none()
    }

    /// The roll's files grouped by threes, on RGB Passes alone, unless each already leads the passes a Prepare gave it;
    /// none while those leads are read.
    fn grouping(&self) -> Option<Grouping> {
        let files = self.roll_files();
        let leads = self.prepare.digitised.leads.as_ref()?;
        (self.on_passes() && !led(&files, leads)).then(|| {
            let captured = |p: &String| self.prepare.digitised.captured.get(p).cloned().flatten();
            let files: Vec<_> = files.into_iter().map(|p| (captured(&p), p)).map(|(at, p)| (p, at)).collect();
            rgb_passes::grouped(&files, self.pass_order(), self.prepare.digitised.offset)
        })
    }

    /// The frames a measure reads, which the window step walks: each triplet's lead, else every file.
    pub fn measured_frames(&self) -> Vec<String> {
        self.grouping().map_or_else(|| self.roll_files(), |g| g.frames.into_iter().map(|f| f.lead).collect())
    }

    /// The frames a measure reads, each triplet's lead held with its passes until the roll lands; a roll not grouped
    /// holds none.
    pub fn roll_frames(&self) -> Vec<String> {
        let Some(g) = self.grouping() else {
            rgb_passes::release();
            return self.roll_files();
        };
        rgb_passes::hold(g.frames.iter().map(|f| (f.lead.clone(), f.passes.clone())).collect());
        g.frames.into_iter().map(|f| f.lead).collect()
    }

    /// The roll landed: the triplets now named by their sidecars, their passes leave the gallery.
    pub fn passes_landed(&mut self) {
        rgb_passes::release();
        if self.paths.iter().any(|p| is_pass(p)) {
            self.paths.retain(|p| !is_pass(p));
            self.store.set_archive_paths(self.paths.clone());
        }
    }

    /// The first triplet's files read alone off this thread; the order their light fits is laid while the hand moved none.
    pub fn read_pass_order(&mut self, cx: &mut Context<Self>) {
        let asked = self.pass_order();
        let files = match self.grouping() {
            Some(g) if !g.frames.is_empty() => first_files(&g, asked),
            _ => return,
        };
        let (tx, rx) = futures::channel::oneshot::channel();
        let read = move || files.iter().map(|f| oni_engine::passes::shares(f)).collect::<Option<Vec<_>>>();
        let _ = std::thread::Builder::new().name("passes".into()).spawn(move || drop(tx.send(read())));
        cx.spawn(async move |this, cx| {
            let Ok(Some(shares)) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                if let Some(order) = PassOrder::fitting(&shares).filter(|_| this.pass_order() == asked) {
                    this.prepare.digitised.order = Some(order);
                    this.save_draft(cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The roll's files read off this thread: which lead the passes a Prepare gave them, and each one's capture time once;
    /// laid while the roll is the same, then the pass order read and a Prepare waiting on them gone on with.
    pub(crate) fn read_captures(&mut self, cx: &mut Context<Self>) {
        let (roll, files) = (self.prepare.on.clone(), self.roll_files());
        let unread: Vec<bool> = files.iter().map(|f| !self.prepare.digitised.captured.contains_key(f)).collect();
        let (tx, rx) = futures::channel::oneshot::channel();
        let at = |f: &str| oni_library::relink::stamp(Path::new(f)).and_then(|s| s.captured_at);
        let leads = |f: &str| oni_settings::sidecar::read(Path::new(f), oni_decode::decodes_via_mosaic(Path::new(f))).is_ok_and(|l| l.settings.rgb_passes.is_some());
        let read = move || files.into_iter().zip(unread).map(move |(f, unread)| (unread.then(|| at(&f)), leads(&f), f));
        let _ = std::thread::Builder::new().name("captures".into()).spawn(move || drop(tx.send(read().collect::<Vec<_>>())));
        cx.spawn(async move |this, cx| {
            let Ok(read) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.prepare.on != roll {
                    return;
                }
                let d = &mut this.prepare.digitised;
                let mut leads = std::collections::HashSet::new();
                for (at, led, f) in read {
                    if led {
                        leads.insert(f.clone());
                    }
                    if let Some(at) = at {
                        d.captured.insert(f, at);
                    }
                }
                d.leads = Some(leads);
                this.read_pass_order(cx);
                if std::mem::take(&mut this.prepare.goes_on) {
                    this.prepare_roll(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// RGB Passes' pass order under its help, the grouping said beside Shift by One File, and a caution where the
    /// grouping looks wrong.
    pub fn passes_section(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(g) = self.grouping() else {
            let n = self.roll_files().len() as u64;
            let said = trn("{n} frame, grouped when the roll was last prepared.", "{n} frames, grouped when the roll was last prepared.", n);
            return self.on_passes().then(|| ds::note(said, false).into_any_element()).into_iter().collect();
        };
        let held = self.pass_order();
        let help = crate::help::notes::mark("help-pass-order", "Pass order", None);
        let title = div().flex().items_center().gap(px(theme::SPACE_SM)).font_weight(gpui::FontWeight::SEMIBOLD).child(tr("Pass order")).children(help);
        let order = div().flex().flex_col().gap(px(theme::SPACE_XS)).child(title).child(self.pass_reorder(&first_files(&g, held), held, cx));
        let free = !self.prepare.busy();
        let shift = ds::flat("pass-shift", None, tr("Shift by One File"), false, free).when(free, |k| {
            k.on_click(cx.listener(|this, _e, _w, cx| {
                this.prepare.digitised.offset = (this.prepare.digitised.offset + 1) % 3;
                this.read_pass_order(cx);
                this.save_draft(cx);
                cx.notify();
            }))
        });
        let grouping = div().flex().items_center().gap(px(theme::SPACE_SM)).child(ds::note(grouping_note(&g), false).flex_1()).child(shift);
        let remark = grouping_remark(&g);
        let caution = (!remark.is_empty()).then(|| caution(tr("Check the grouping"), remark).into_any_element());
        [order.into_any_element(), grouping.into_any_element()].into_iter().chain(caution).collect()
    }
}

/// Whether every file of `files` leads its passes, as a roll prepared on RGB Passes left them: none to group again.
fn led(files: &[String], leads: &std::collections::HashSet<String>) -> bool {
    !files.is_empty() && files.iter().all(|f| leads.contains(f))
}

/// The first triplet's files in capture order, each the band `order` reads it as.
fn first_files(g: &Grouping, order: PassOrder) -> Vec<String> {
    let Some(first) = g.frames.first() else { return Vec::new() };
    let folder = oni_library::paths::parent(&first.lead);
    order.channels().iter().map(|c| oni_library::paths::join(&folder, first.passes.name(*c))).collect()
}

/// What a step asks to check: the warning's triangle beside its title, the reason under it.
pub fn caution(title: &str, words: impl Into<SharedString>) -> gpui::Div {
    let head = div().flex().items_center().gap(px(theme::SPACE_XS)).text_color(c(theme::TEXT));
    let head = head.text_size(px(theme::LABEL_SIZE)).child(crate::ds::icons::icon("warning", theme::ICON, theme::WARNING)).child(title.to_string());
    div().flex().flex_col().gap(px(theme::SPACE_XS)).child(head).child(ds::note(words, false))
}

#[cfg(test)]
mod tests {
    use super::led;
    use std::collections::HashSet;

    /// A roll whose every file leads its passes is not grouped again; twin: one file left to group, the roll is.
    #[test]
    fn a_roll_already_grouped_is_not_grouped_again() {
        let files: Vec<String> = ["a", "b"].map(String::from).to_vec();
        let leads: HashSet<String> = files.iter().cloned().collect();
        assert!(led(&files, &leads));
        assert!(!led(&files, &HashSet::from(["a".to_string()])), "twin: a file not leading passes groups the roll");
        assert!(!led(&[], &leads), "an empty roll groups nothing, so it is never said grouped");
    }
}
