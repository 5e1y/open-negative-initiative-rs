//! The images a frame's settings name but do not hold, read from their files onto a graph of its
//! own: the custom mask the settings name, kept while asked again, and the dust patches.

use crate::corrections::PatchKey;
use crate::flat_field::Mask;
use crate::{CustomFlatField, Inputs};
use oni_graph::{Graph, Source};
use oni_settings::frame::FlatFieldMask;
use oni_settings::PipelineSettings;
use std::collections::HashMap;
use std::sync::Arc;

/// A correction's patch as its file holds it, rows top first, cut on the scan reduced to `at`: 1 at full resolution.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[f32; 4]>,
    pub at: f64,
}

/// Where the named images are read: the support folder's masks and the caches' patches.
pub trait Files: Send + Sync {
    /// A custom mask by its content id; `None` once its file is gone.
    fn mask(&self, id: &str) -> Option<Mask>;
    /// A correction's patch under its key; `None` while not generated.
    fn patch(&self, key: PatchKey) -> Option<Patch>;
}

/// What one graph holds of the named images; without files it holds nothing, so no input is laid.
#[derive(Default)]
pub struct Resident {
    files: Option<Arc<dyn Files>>,
    mask: Option<CustomFlatField>,
    patches: HashMap<PatchKey, (Source, f64)>,
}

impl Resident {
    pub fn new(files: Arc<dyn Files>) -> Resident {
        Resident { files: Some(files), mask: None, patches: HashMap::new() }
    }

    /// Every upload dropped, the files kept to read them again.
    pub fn emptied(self) -> Resident {
        Resident { files: self.files, mask: None, patches: HashMap::new() }
    }

    /// The patches dropped, so the next read takes them from their files: a patch is written again
    /// under its key once its file is purged.
    pub fn fresh(&mut self) {
        self.patches.clear();
    }

    /// The mask and the patches `s` names uploaded, those missing read; a file that does not read is
    /// asked again next time, so a mask loaded later reaches the frames naming it.
    pub fn read(&mut self, graph: &mut Graph, s: &PipelineSettings) {
        let Some(files) = self.files.clone() else { return };
        let key = PatchKey::under(s);
        for c in &s.corrections {
            let key = key(c);
            if self.patches.contains_key(&key) {
                continue;
            }
            if let Some(patch) = files.patch(key)
                && let Ok(source) = graph.upload(patch.width, patch.height, &patch.pixels)
            {
                self.patches.insert(key, (source, patch.at));
            }
        }
        let f = &s.flat_field;
        let Some(id) = f.custom.as_ref().filter(|_| f.mask == FlatFieldMask::Custom) else { return };
        if self.mask.as_ref().is_some_and(|m| &m.id == id) {
            return;
        }
        // One mask at a time: a roll names one, and each weighs 40 MB at the preview's side.
        self.mask = files.mask(id).and_then(|m| {
            let mask = graph.upload(m.width, m.height, &m.pixels).ok()?;
            Some(CustomFlatField { id: id.clone(), mask, peaks: m.peaks, per_channel: m.per_channel })
        });
    }

    /// The inputs `s` names among those read; the pipeline lays a mask only when its id is the frame's.
    pub fn inputs(&self, s: &PipelineSettings) -> Inputs<'_> {
        let key = PatchKey::under(s);
        let held = || s.corrections.iter().filter_map(|c| Some((c.id, self.patches.get(&key(c))?)));
        Inputs {
            patches: held().map(|(id, (patch, _))| (id, patch)).collect(),
            reduced: held().filter(|(_, (_, at))| *at < 1.0).map(|(id, (_, at))| (id, *at)).collect(),
            custom_flat_field: self.mask.as_ref(),
            ..Inputs::default()
        }
    }
}
