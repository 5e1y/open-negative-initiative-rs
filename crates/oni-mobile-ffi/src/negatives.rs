//! The photos kept decoded, which the editor and the screen share.

use oni_engine::render::{self, Negative, Reading, Shared};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

/// The photos decoded and laid on the GPU, the last used first, which the editor and the screen share: walking back to
/// a photo left decodes nothing, and no photo is decoded twice.
#[derive(Clone, Default)]
pub(crate) struct Negatives(pub(crate) Arc<Mutex<Vec<(String, Reading, Decoding)>>>);

/// A photo's decode, made once by its first caller: the others asking for it wait on it, never on the list.
type Decoding = Arc<OnceLock<Result<Arc<Negative>, String>>>;

/// The open photo, the four around it laid ahead and the one just left: about 21 MB each at the editor's size.
const KEPT: usize = 6;

impl Negatives {
    /// `path` as `reading` reads it, decoded once; a caller asking while another decodes it waits for that decode.
    pub fn of(&self, engine: &Shared, path: &str, reading: Reading) -> Result<Arc<Negative>, String> {
        // The list is held only to find or lay the photo's slot, so a clear or another photo never waits on a decode.
        let mut mine = false;
        let slot = {
            let mut open = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let at = open.iter().position(|(p, r, _)| p == path && *r == reading);
            let kept = match at {
                Some(i) => open.remove(i),
                None => (path.to_string(), reading.clone(), Decoding::default()),
            };
            let slot = kept.2.clone();
            open.insert(0, kept);
            open.truncate(KEPT);
            slot
        };
        let made = slot
            .get_or_init(|| {
                mine = true;
                let decoded = render::decode(Path::new(path), reading.clone()).map_err(|e| e.to_string())?;
                render::copies::keep_of(Path::new(path), &reading, &decoded);
                engine.prepare(decoded).map(Arc::new).map_err(|e| e.to_string())
            })
            .clone();
        // A refused decode is not kept: the next ask reads the file again.
        if made.is_err() {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).retain(|(.., s)| !Arc::ptr_eq(s, &slot));
            // Another thread's, called off with the work it was for, is not this caller's answer.
            if !mine {
                return self.of(engine, path, reading);
            }
        }
        made
    }

    /// The photo at `path` alone kept.
    pub fn only(&self, path: Option<&str>) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).retain(|(p, ..)| Some(p.as_str()) == path);
    }

    pub fn clear(&self) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}
