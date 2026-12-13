//! The selection open: the photos picked open together, one or several, those already open kept as they stand, read
//! from no file again, those left written as they go.

use super::*;

/// A read of frames to open together, landed.
#[derive(Debug, PartialEq, Eq)]
pub enum Joined {
    Joined,
    /// A gesture's or a roll's writes ran or waited as the frames were read, which may hold what they replace: asked again
    /// once they land.
    Waits,
    /// The store moved since the read, which may have read a frame before a write: read again.
    Moved,
    /// A later read was asked: this one is let go.
    Stale,
}

/// The last read asked of frames to open: its ticket, the store's revision it was asked at, and whether frames were
/// written at the ask or since, a write that read may have missed.
#[derive(Default)]
pub(super) struct Joins {
    asked: (u64, u64, bool),
}

impl Joins {
    /// Frames just written, which a read asked before may have missed.
    pub(super) fn written(&mut self) {
        self.asked.2 = true;
    }
}

impl EditorStore {
    /// `paths` open together in the order given, read here, each new one handed to `adjust` before its steps start;
    /// refused while a gesture's writes run and a frame would join.
    pub fn open_frames(&mut self, paths: &[String], adjust: impl FnMut(&str, &mut PipelineSettings)) -> Joined {
        let (ticket, mosaic) = self.frames_asked();
        let reads = paths.iter().filter(|p| !self.is_open(p)).map(|p| (p.clone(), Read::of(p, mosaic(Path::new(p))))).collect();
        self.open_frames_read(ticket, paths, reads, adjust)
    }

    /// A read of frames to open asked, off the host's thread: the step under way recorded first, so the frames read hold
    /// what it wrote, a hand still down holding on; its ticket and the rule for a mosaic.
    pub(crate) fn frames_asked(&mut self) -> (u64, Mosaic) {
        self.settle_under_way();
        let ticket = self.joins.asked.0 + 1;
        self.joins.asked = (ticket, self.revision, self.deferring());
        (ticket, self.mosaic_rule())
    }

    /// `paths` open, those not yet open from `reads` made under `ticket`: laid unless a later read was asked, the store
    /// moved meanwhile, or frames would join while frames were written since the ask or are now. A frame left is written
    /// as it goes, a refused write keeping its edits for the hand.
    pub(crate) fn open_frames_read(
        &mut self,
        ticket: u64,
        paths: &[String],
        mut reads: Vec<(String, Read)>,
        mut adjust: impl FnMut(&str, &mut PipelineSettings),
    ) -> Joined {
        if ticket != self.joins.asked.0 {
            return Joined::Stale;
        }
        if self.revision != self.joins.asked.1 {
            return Joined::Moved;
        }
        if (self.joins.asked.2 || self.deferring()) && paths.iter().any(|p| !self.is_open(p)) {
            return Joined::Waits;
        }
        self.settle_under_way();
        let (staying, leaving): (Vec<Frame>, Vec<Frame>) = std::mem::take(&mut self.frames).into_iter().partition(|f| paths.contains(&f.path));
        self.frames = leaving;
        self.written_out();
        self.frames.clear();
        let mut staying: Vec<Option<Frame>> = staying.into_iter().map(Some).collect();
        for path in paths {
            if let Some(kept) = staying.iter_mut().find(|f| f.as_ref().is_some_and(|f| f.path == *path)) {
                self.frames.extend(kept.take());
            } else if let Some(at) = reads.iter().position(|(p, _)| p == path) {
                let (_, read) = reads.swap_remove(at);
                let (frame, _) = self.frame_of(path, read, |s| adjust(path, s));
                self.frames.push(frame);
            }
        }
        self.pending = FieldSet::all();
        self.revision += 1;
        Joined::Joined
    }
}
