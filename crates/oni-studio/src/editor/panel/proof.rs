//! ICC Profile Correction: offered while the picture is proofed on a paper, where alone its gains act, with its key
//! reading the three gains off the paper's profile.

use crate::ds::{self, Told};
use crate::ds::theme;
use crate::studio::Studio;
use gpui::{AnyElement, Context, IntoElement, prelude::*};
use oni_i18n::tr;

/// The block's name in the parameters' registry.
const BLOCK: &str = "ICC Profile Correction";

impl Studio {
    /// The parameters told whether the canvas and the export, which share one space, proof the picture on a paper.
    pub(super) fn lay_proofing(&mut self) {
        self.prefs.proofing_paper = self.proof_paper().is_some();
    }

    fn proof_paper(&self) -> Option<oni_colour::OutputProfile> {
        self.renderer.proof.lock().ok().and_then(|p| p.space.paper().cloned())
    }

    /// AUTO ICC CORRECTION over the block's gains.
    pub fn proof_key(&self, name: &str, cx: &Context<Self>) -> Option<AnyElement> {
        (name == BLOCK).then(|| {
            let key = ds::cap("auto-icc", None, tr("AUTO ICC CORRECTION"), theme::KEYCAP, true).flex_1();
            let key = key.told(tr("Sets the three gains from the paper profile alone")).on_click(cx.listener(|this, _e, _w, cx| this.auto_proof(cx)));
            ds::plate([key]).into_any_element()
        })
    }

    /// The gains under which a grey proofs grey on the paper, read off its profile alone, written in one step on every
    /// photo shown.
    fn auto_proof(&mut self, cx: &mut Context<Self>) {
        let Some(found) = self.proof_paper().and_then(|p| oni_colour::paper::automatic(&p)) else { return };
        let each = oni_core::Each::new(move |_, s| oni_settings::PipelineSettings { paper_correction: found, ..s.clone() });
        self.command(oni_core::Command::Each(each), cx);
    }
}
