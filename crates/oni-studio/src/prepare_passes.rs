//! Prepare's RGB Passes, as the app's film step lays them: the roll's files grouped by threes in their pass order from
//! an offset, each triplet's lead the frame measured, its passes joined to it as the roll lands and kept off the gallery.

use crate::ds::self;
use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{AnyElement, Context, IntoElement, SharedString, div, prelude::*};
use crate::theme::px;
use oni_engine::prepare::Capture;
use oni_engine::prepare::passes::{grouping_note, grouping_remark};
use oni_i18n::tr;
use oni_library::rgb_passes::{self, Grouping};
use oni_settings::ConversionMode;
use oni_settings::frame::PassOrder;
use std::path::Path;

/// The order a roll's passes are first grouped in, as the app's.
const FIRST_ORDER: PassOrder = PassOrder::Bgr;

/// Whether `path` is a pass its lead stands for, kept off the gallery.
pub fn is_pass(path: &str) -> bool {
    let p = Path::new(path);
    oni_settings::sidecar::read(p, oni_decode::decodes_via_mosaic(p)).is_ok_and(|l| l.settings.pass_of.is_some())
}

impl Studio {
    /// The files the roll is prepared from: every photo but one taken as its mask.
    fn roll_files(&self) -> Vec<String> {
        let mask = self.prepare.digitised.mask_frame.as_ref();
        self.paths.iter().filter(|p| Some(*p) != mask && self.in_roll(p)).cloned().collect()
    }

    fn pass_order(&self) -> PassOrder {
        self.prepare.digitised.order.unwrap_or(FIRST_ORDER)
    }

    /// The roll's files grouped by threes, on RGB Passes alone.
    fn grouping(&self) -> Option<Grouping> {
        let passes = self.capture() == Capture::RgbPasses && self.prepare.film != ConversionMode::Digital;
        passes.then(|| {
            let captured = |p: &String| self.prepare.digitised.captured.get(p).cloned().flatten();
            let files: Vec<_> = self.roll_files().into_iter().map(|p| (captured(&p), p)).map(|(at, p)| (p, at)).collect();
            rgb_passes::grouped(&files, self.pass_order(), self.prepare.digitised.offset)
        })
    }

    /// The frames a measure reads: each triplet's lead, held with its passes until the roll lands, else every file.
    pub fn roll_frames(&self) -> Vec<String> {
        let Some(g) = self.grouping() else { return self.roll_files() };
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
        self.read_captures(cx);
        let Some(first) = self.grouping().and_then(|g| g.frames.into_iter().next()) else { return };
        let folder = oni_library::paths::parent(&first.lead);
        let asked = self.pass_order();
        let files: Vec<String> = asked.channels().iter().map(|c| oni_library::paths::join(&folder, first.passes.name(*c))).collect();
        let (tx, rx) = futures::channel::oneshot::channel();
        let read = move || files.iter().map(|f| oni_engine::passes::read(f).map(|r| r.share)).collect::<Option<Vec<_>>>();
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

    /// The capture time of each roll file not read yet, read off this thread.
    fn read_captures(&mut self, cx: &mut Context<Self>) {
        let captured = &mut self.prepare.digitised.captured;
        let files: Vec<String> = self.paths.iter().filter(|p| !captured.contains_key(*p)).cloned().collect();
        if files.is_empty() {
            return;
        }
        captured.extend(files.iter().map(|f| (f.clone(), None)));
        let (tx, rx) = futures::channel::oneshot::channel();
        let at = |f: &str| oni_library::relink::stamp(std::path::Path::new(f)).and_then(|s| s.captured_at);
        let read = move || files.into_iter().map(move |f| (at(&f), f));
        let _ = std::thread::Builder::new().name("captures".into()).spawn(move || drop(tx.send(read().collect::<Vec<_>>())));
        cx.spawn(async move |this, cx| {
            let Ok(read) = rx.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.prepare.digitised.captured.extend(read.into_iter().map(|(d, f)| (f, d)));
                cx.notify();
            });
        })
        .detach();
    }

    /// RGB Passes' pass order and Shift by One File, the count of frames and what the grouping leaves out.
    pub fn passes_section(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let Some(g) = self.grouping() else { return Vec::new() };
        let held = self.pass_order();
        let orders = PassOrder::ALL.into_iter().map(|order| {
            let id = SharedString::from(format!("pass-order-{}", order.label()));
            ds::segment(id, order.label(), order == held).flex_1().on_click(cx.listener(move |this, _e, _w, cx| {
                this.prepare.digitised.order = Some(order);
                this.save_draft(cx);
                cx.notify();
            }))
        });
        let shift = ds::segment("pass-shift", tr("Shift by One File"), true).on_click(cx.listener(|this, _e, _w, cx| {
            this.prepare.digitised.offset = (this.prepare.digitised.offset + 1) % 3;
            this.read_pass_order(cx);
            this.save_draft(cx);
            cx.notify();
        }));
        let mut out = vec![
            ds::heading(tr("Pass order")).into_any_element(),
            div().flex().gap(px(2.0)).p(px(2.0)).rounded(theme::radius_card()).bg(c(theme::CANVAS)).children(orders).into_any_element(),
            shift.into_any_element(),
            ds::caption(grouping_note(&g)).into_any_element(),
        ];
        let remark = grouping_remark(&g);
        if !remark.is_empty() {
            out.push(ds::caption(remark).into_any_element());
        }
        out
    }
}
