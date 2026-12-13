//! RAWs decoded ahead of their opening into the disk cache, so an opening reads LibRaw's work back: the photo a press in
//! the gallery leaves selected, its preview read too, an open photo's neighbours, the next first; a newer list replaces
//! one under way.

use crate::studio::Studio;
use oni_engine::latest::{Latest, Taken};
use oni_engine::render::Reading;
use std::path::Path;
use std::sync::Once;

static ASKED: Latest<Vec<String>> = Latest::new();
static THREAD: Once = Once::new();

impl Studio {
    /// The open photo's neighbours in `around`, two either side, decoded ahead of the hand's walk.
    pub fn decode_neighbours(&self, around: &[String]) {
        decode_ahead(around.iter().skip(1).cloned().collect());
    }

    /// The photo a press in the gallery leaves selected, decoded ahead of its opening and its preview read.
    pub fn decode_selected(&self) {
        decode_ahead(vec![self.path().to_string()]);
        self.preview_selected();
    }
}

/// `paths` decoded into the disk cache in order, off the interface thread, behind any decode the hand waits on, each on
/// the light its sidecar reads it under.
fn decode_ahead(paths: Vec<String>) {
    THREAD.call_once(|| {
        let _ = std::thread::Builder::new().name("decode ahead".into()).spawn(|| {
            oni_engine::decode_gate::in_background();
            // A decode still waiting for its place gives it up once a newer list is asked.
            oni_engine::decode_gate::only_while(|| !ASKED.waiting());
            while let Taken::Value(paths) = ASKED.take(None) {
                for path in paths {
                    if ASKED.waiting() {
                        break;
                    }
                    let path = Path::new(&path);
                    // A camera RAW alone is decoded ahead: another file's sidecar is never read.
                    if !oni_decode::decodes_via_mosaic(path) {
                        continue;
                    }
                    let Ok(stored) = oni_settings::sidecar::read(path, true) else { continue };
                    oni_engine::render::keep(path, &Reading::of(&stored.settings));
                }
            }
        });
    });
    ASKED.put(paths);
}
