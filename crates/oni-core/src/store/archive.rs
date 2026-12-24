//! The library as the store asks it: its frames, their rolls, and how each decodes.

use oni_library::roll_membership::{self, RollKey};
use std::path::Path;

/// The host's view of the library: every frame's path, and which decode through the RAW mosaic,
/// which the host reads off the bytes.
pub struct Archive {
    pub paths: Vec<String>,
    /// Shared, so a mark run off the host's thread reads the same rule.
    pub mosaic: std::sync::Arc<dyn Fn(&Path) -> bool + Send + Sync>,
}

impl Archive {
    pub fn new(paths: Vec<String>, mosaic: impl Fn(&Path) -> bool + Send + Sync + 'static) -> Archive {
        Archive { paths, mosaic: std::sync::Arc::new(mosaic) }
    }

    /// The frames among the paths standing on roll `key`.
    pub fn members(&self, key: &RollKey) -> std::collections::HashSet<String> {
        roll_membership::members(key, &self.paths)
    }

    /// The reference `path` stands on, off its sidecar.
    pub fn reference(&self, path: &str) -> Option<oni_settings::Id> {
        roll_membership::reference(path)
    }
}
