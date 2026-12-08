//! The sidecar writes handed to a writer off the host's thread: what the store shows is the truth meanwhile, and the
//! writer's answers, read on the host's thread, say what reached the disk.

use super::opening::{ANOTHER, UNSEEN};
use super::*;
use oni_settings::sidecar::pending;
use oni_settings::sidecar::writer::{Answer, Outcome, Snapshot, Writer};
use std::path::PathBuf;

/// What the writer's answers said, gathered until the host takes it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Heard {
    /// The open frame's newest write landed: its sidecar holds what it showed then.
    pub saved: bool,
    /// The open frame's newest write refused, in the disk's words; `None` once a later one lands.
    pub refused: Option<String>,
    /// Frames left whose edits a write refused since, now among the unsaved.
    pub stranded: usize,
    /// Every write a retry of the unsaved frames posted has answered: `Some(true)` when the hand asked it.
    pub retried: Option<bool>,
}

impl Heard {
    pub fn is_empty(&self) -> bool {
        *self == Heard::default()
    }
}

/// An answer's refusal in the hand's words; `None` for a write that landed.
pub(super) fn said(outcome: &Outcome) -> Option<String> {
    match outcome {
        Outcome::Saved | Outcome::Untouched => None,
        Outcome::Away => Some(tr(UNSEEN).to_string()),
        Outcome::Another => Some(tr(ANOTHER).to_string()),
        Outcome::Refused(why) => Some(why.clone()),
    }
}

impl EditorStore {
    /// Every sidecar write goes to `writer` from now on, the store answering for what it posted.
    pub fn attach_writer(&mut self, writer: Writer) {
        self.writer = Some(writer);
    }

    /// The writer the sidecars go to, for the host to tell a disk that does not answer.
    pub fn writer(&self) -> Option<&Writer> {
        self.writer.as_ref()
    }

    /// The open frame's settings posted where they differ from those its sidecar holds or will, as a write not yet on disk
    /// lays them, made over the original it opened on; a photo at rest that had no sidecar seeds none. Edits of its own a
    /// refused write kept go again as it is.
    pub(super) fn post_open(&mut self, writer: &Writer) {
        let Some(open) = self.open.as_ref().filter(|o| o.writable && !o.absent) else { return };
        let original = PathBuf::from(&open.path);
        let last = pending::served_as(&original, open.stamp).or_else(|| open.persisted.clone());
        let at_rest = self.settings == PipelineSettings::rest(ConversionMode::Negative, self.settings.decoded_from_mosaic);
        if last.as_ref() == Some(&self.settings) {
            writer.retry(&original, open.stamp);
            return;
        }
        if last.is_none() && open.fresh && at_rest {
            return;
        }
        writer.post(Snapshot::new(original, self.settings.clone()).made_over(open.stamp));
    }

    /// The open frame's `versions` kept and posted whole with its settings, its sidecar's date kept where they are those
    /// it holds; laid on the spot without a writer, a refusal told as a flush tells it.
    pub(super) fn post_versions(&mut self, versions: Vec<oni_settings::Version>) {
        let Some(open) = self.open.as_mut() else { return };
        open.versions = versions.clone();
        let snapshot = Snapshot::new(PathBuf::from(&open.path), self.settings.clone())
            .made_over(open.stamp)
            .preserving(open.persisted.as_ref() == Some(&self.settings))
            .keeping(versions);
        match &self.writer {
            Some(writer) => writer.post(snapshot),
            None => {
                let outcome = oni_settings::sidecar::writer::land(&snapshot);
                if outcome == Outcome::Saved {
                    (open.persisted, open.fresh) = (Some(snapshot.settings), false);
                }
                if let Some(message) = said(&outcome) {
                    self.failure = Some(message);
                }
            }
        }
    }

    /// Whether a write of an unsaved frame's edits is still on its way.
    pub fn retrying(&self) -> bool {
        self.writer.as_ref().is_some_and(|w| w.kept().iter().any(|k| k.waits))
    }

    /// What the writer's answers said since the last call, laid on the store first.
    pub fn take_heard(&mut self) -> Heard {
        self.hear();
        std::mem::take(&mut self.heard)
    }

    pub(super) fn hear(&mut self) {
        let Some(writer) = self.writer.clone() else { return };
        for answer in writer.answers() {
            self.lay_answer(answer);
        }
        if let Some(asked) = self.retried.filter(|_| !self.retrying()) {
            (self.retried, self.heard.retried) = (None, Some(asked));
        }
    }

    /// One answer laid: a newer write of the same sidecar on its way answers for it; a landing tells the open frame its
    /// sidecar holds it; a refusal is the open frame's to say, or a frame left stranded, whose edits the writer keeps.
    fn lay_answer(&mut self, Answer { snapshot, outcome, kept }: Answer) {
        if pending::waits_as(&snapshot.original, snapshot.stamp) {
            return;
        }
        let path = snapshot.original.to_string_lossy();
        // Another file's at the open frame's path, a disk of the same name, answers for that file alone.
        let Some(open) = self.open.as_mut().filter(|o| o.path == path && o.stamp == snapshot.stamp) else {
            // Told when the frame had none kept before.
            self.heard.stranded += usize::from(said(&outcome).is_some() && !kept);
            return;
        };
        let Some(message) = said(&outcome) else {
            if outcome == Outcome::Saved {
                (open.persisted, open.fresh) = (Some(snapshot.settings.clone()), false);
            }
            // Edits it showed for the hand, now on disk, are its own again.
            if open.kept && snapshot.settings == self.settings {
                (open.kept, open.writable) = (false, true);
            }
            (self.heard.saved, self.heard.refused, open.refused) = (true, None, None);
            return;
        };
        open.refused = Some(message.clone());
        self.failure = Some(message.clone());
        self.heard.refused = Some(message);
    }
}
