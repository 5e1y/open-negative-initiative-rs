//! The RGB passes' grouping as the Pass Order says it.

use oni_i18n::{tr, trn};
use oni_library::rgb_passes::Grouping;

/// The count under the Pass Order.
pub fn grouping_note(g: &Grouping) -> String {
    tr!("{frames} frames from {files} files", frames = g.frames.len(), files = g.frames.len() * 3 + g.left_over.len())
}

/// `groupingRemark`: the files left out and the stretched frames, empty when there are none.
pub fn grouping_remark(g: &Grouping) -> String {
    let mut parts = Vec::new();
    if !g.left_over.is_empty() {
        let n = g.left_over.len();
        parts.push(trn("{n} file is left out, the files not falling into threes.", "{n} files are left out, the files not falling into threes.", n as u64));
    }
    if !g.stretched.is_empty() {
        let n = g.stretched.len();
        parts.push(trn(
            "{n} frame's passes lie further apart than the frames do, which a missing or extra pass causes.",
            "{n} frames' passes lie further apart than the frames do, which a missing or extra pass causes.",
            n as u64,
        ));
    }
    if parts.is_empty() {
        return String::new();
    }
    parts.push(tr("Shift the grouping by one file, or leave a stray file out of the selection before preparing the roll.").to_string());
    parts.join(" ")
}
