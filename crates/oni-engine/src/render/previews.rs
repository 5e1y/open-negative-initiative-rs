//! The previews kept, a few frames' decodes the walk and the export reuse.

use super::*;

/// The last previews decoded, so reopening a frame or opening one the thumbnails just read skips
/// the decode; four previews are about 170 MB of GPU memory.
pub struct Previews {
    /// Each by its path and the reading it was decoded under, which an edit of the sidecar turns over.
    kept: VecDeque<(String, Reading, Arc<Negative>)>,
}

pub(crate) const KEPT_PREVIEWS: usize = 4;

impl Default for Previews {
    fn default() -> Self {
        Previews { kept: VecDeque::with_capacity(KEPT_PREVIEWS) }
    }
}

impl Previews {
    pub fn get(&mut self, path: &str, reading: &Reading) -> Option<Arc<Negative>> {
        let i = self.kept.iter().position(|(p, r, _)| p == path && r == reading)?;
        let entry = self.kept.remove(i).expect("found above");
        let negative = entry.2.clone();
        self.kept.push_back(entry);
        Some(negative)
    }

    /// Every preview let go, for a system short of memory: each is decoded again when next asked.
    pub fn clear(&mut self) {
        self.kept.clear();
    }

    pub fn insert(&mut self, path: String, reading: Reading, negative: Arc<Negative>) {
        self.kept.retain(|(p, ..)| *p != path);
        if self.kept.len() >= KEPT_PREVIEWS {
            self.kept.pop_front();
        }
        self.kept.push_back((path, reading, negative));
    }
}
