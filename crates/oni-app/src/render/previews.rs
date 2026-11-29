//! The previews kept, a few frames' decodes the walk and the export reuse.

use super::*;

/// The last previews decoded, so reopening a frame or opening one the thumbnails just read skips
/// the decode; four previews are about 170 MB of GPU memory.
pub struct Previews {
    /// Each by its path and the reading it was decoded under, which an edit of the sidecar turns over.
    kept: VecDeque<(String, Reading, Arc<Negative>)>,
    /// RAWs' own JPEGs framed as their photos are, each by its path, laid at an opening's first frame.
    stand_ins: VecDeque<(String, Arc<StandIn>)>,
}

pub(crate) const KEPT_PREVIEWS: usize = 4;
/// The JPEGs kept: the open photo's, two either side and the one picked; about 18 MB each at 2560 px.
pub(crate) const KEPT_STAND_INS: usize = 6;

/// A RAW's own JPEG framed under `geometry`, as RGBA on the screen's primaries.
pub struct StandIn {
    pub geometry: oni_settings::frame::Geometry,
    pub pixels: slint::SharedPixelBuffer<slint::Rgba8Pixel>,
}

impl Default for Previews {
    fn default() -> Self {
        Previews { kept: VecDeque::with_capacity(KEPT_PREVIEWS), stand_ins: VecDeque::with_capacity(KEPT_STAND_INS) }
    }
}

impl Previews {
    /// Forgets a frame's preview, which a new reading of its file makes stale.
    pub fn remove(&mut self, path: &str) {
        self.kept.retain(|(p, ..)| p != path);
    }

    /// Forgets every preview, which another way of reading the files makes stale.
    pub fn clear(&mut self) {
        self.kept.clear();
    }

    /// Whether a preview of the frame is kept, under any reading.
    pub fn holds(&self, path: &str) -> bool {
        self.kept.iter().any(|(p, ..)| p == path)
    }

    pub fn get(&mut self, path: &str, reading: &Reading) -> Option<Arc<Negative>> {
        let i = self.kept.iter().position(|(p, r, _)| p == path && r == reading)?;
        let entry = self.kept.remove(i).expect("found above");
        let negative = entry.2.clone();
        self.kept.push_back(entry);
        Some(negative)
    }

    /// Whether `path` read under `reading` is kept, its place among the kept left as it is.
    pub fn holds_read(&self, path: &str, reading: &Reading) -> bool {
        self.kept.iter().any(|(p, r, _)| p == path && r == reading)
    }

    /// `path`'s JPEG framed under `geometry`, when one is kept.
    pub fn stand_in(&self, path: &str, geometry: &oni_settings::frame::Geometry) -> Option<Arc<StandIn>> {
        self.stand_ins.iter().find(|(p, s)| p == path && s.geometry == *geometry).map(|(_, s)| s.clone())
    }

    pub fn keep_stand_in(&mut self, path: String, stand_in: StandIn) {
        self.stand_ins.retain(|(p, _)| *p != path);
        if self.stand_ins.len() >= KEPT_STAND_INS {
            self.stand_ins.pop_front();
        }
        self.stand_ins.push_back((path, Arc::new(stand_in)));
    }

    pub fn insert(&mut self, path: String, reading: Reading, negative: Arc<Negative>) {
        self.kept.retain(|(p, ..)| *p != path);
        if self.kept.len() >= KEPT_PREVIEWS {
            self.kept.pop_front();
        }
        self.kept.push_back((path, reading, negative));
    }
}
