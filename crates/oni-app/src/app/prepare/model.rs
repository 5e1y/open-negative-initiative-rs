//! The surface's model, pure: its steps, its frames and their picking, the card's shape and the loupe's cut.

use super::*;
use oni_library::paths;

pub use oni_engine::prepare::model::*;

/// A folder's part of the roll: its frames by file name, taken out of any other roll's draft there,
/// and its own draft, `None` keeping none, so a folder no longer holding a frame keeps no other grouping's.
pub(super) struct Part {
    pub folder: String,
    pub frames: Vec<String>,
    pub draft: Option<oni_settings::prepare::Draft>,
}

pub(super) type Drafts = Vec<Part>;

impl Roll {
    /// The drafts a step writes now, and the frames whose sidecar still keeps one, kept until a discard
    /// whatever the write; a step taken while a frame is still read waits for the last one.
    pub(super) fn step_drafts(&mut self) -> Option<Drafts> {
        self.draft_waiting = self.loaded() && self.read.len() < self.sources.len();
        self.drafts()
    }

    /// Whether the frame just read was the last a step's draft waited for, which is then written once.
    pub(super) fn draft_landed(&mut self) -> bool {
        let landed = self.draft_waiting && self.read.len() >= self.sources.len();
        self.draft_waiting &= !landed;
        landed
    }

    /// The draft the roll's folders share, each listing its own frames' places, so any folder's resumes the
    /// grouping. `None` until it may be written, and on a
    /// digital roll, which holds no choice to resume: a draft already there is kept for its film.
    pub(super) fn drafts(&mut self) -> Option<Drafts> {
        use oni_settings::prepare::{Draft, Mark};
        let unwritten = self.film == ConversionMode::Digital || (self.step == Step::Film && self.draft_id.is_none());
        if !self.loaded() || self.progress.is_some() || unwritten || self.sources.is_empty() || self.read.len() < self.sources.len() {
            return None;
        }
        let id = *self.draft_id.get_or_insert_with(Id::new);
        let places = self.places();
        let parts = self.dropped().into_iter().map(|part| {
            let here = self.sources.iter().filter(|f| paths::parent(&f.path) == part.folder);
            let frames: std::collections::BTreeMap<String, Mark> =
                here.filter_map(|f| places.get(f.path.as_str()).map(|&ticked| (paths::name(&f.path), Mark { ticked }))).collect();
            let draft = (!frames.is_empty()).then(|| Draft {
                id,
                step: self.step.name().into(),
                film: self.film,
                stock: self.stock.clone(),
                capture: self.capture.raw().into(),
                pass_order: Some(self.pass_order),
                pass_offset: Some(self.pass_offset),
                flat_field: Some(self.flat.clone()),
                window: Some(self.window),
                frames,
            });
            Part { draft, ..part }
        });
        Some(parts.collect())
    }

    /// Each folder of the roll's files with its frames, keeping no draft.
    pub(super) fn dropped(&self) -> Drafts {
        let mut parts: Drafts = Vec::new();
        for f in &self.sources {
            let (folder, name) = (paths::parent(&f.path), paths::name(&f.path));
            match parts.iter_mut().find(|p| p.folder == folder) {
                Some(part) => part.frames.push(name),
                None => parts.push(Part { folder, frames: vec![name], draft: None }),
            }
        }
        parts
    }

    /// Each frame's tick, by its path.
    pub(super) fn places(&self) -> HashMap<&str, bool> {
        self.frames.iter().map(|f| (f.path.as_str(), f.ticked)).collect()
    }
}

#[cfg(test)]
mod tests;
