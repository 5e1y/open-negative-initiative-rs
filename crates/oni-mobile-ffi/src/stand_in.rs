//! What stands on the stage while a photo opens: its picture as it was last developed, sharp enough for a phone's stage,
//! kept on disk beside its tile and drawn ahead of the hand.

use oni_engine::prepare::window_found::Scanned;
use crate::roll::{kept, tile_key};
use crate::{Core, Picture};
use oni_engine::display::Screen;
use oni_engine::render::{Previews, Shared};
use oni_engine::thumbnails;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// A stand-in's long side, in pixels: the decode a tile is drawn on holds as many, so it costs one render more.
const SIDE: usize = 960;

/// The engine that draws the stand-ins, apart from the screen's, and where they are kept.
#[derive(Clone)]
pub(crate) struct StandIns {
    pub engine: Shared,
    pub previews: Arc<Mutex<Previews>>,
    pub support: PathBuf,
}

/// The name a photo's stand-in is kept under, beside its tile's `key`.
fn named(key: &str) -> String {
    format!("{key}-stage")
}

impl StandIns {
    /// The stand-in of the prepared photo at `path` drawn, unless the one kept already shows it as it reads.
    pub fn draw(&self, path: &str, key: &str, scanned: &Scanned) {
        // On its own reading, so it stands once that is written, not on the picture shown until then.
        let (s, key) = (crate::roll::own::settled(path, kept(path), scanned), named(key));
        if !oni_engine::prepare::prepared(path) || thumbnails::stands((&self.support, &key), &s) {
            return;
        }
        let drawn = thumbnails::drawn_on(&self.engine, &self.previews, path, (&s, SIDE), Screen::Srgb, 0, (&self.support, &key));
        if let Ok((Some(jpeg), _)) = drawn
            && let Err(e) = thumbnails::persist(&self.support, &key, &jpeg)
        {
            oni_engine::timing::line(&format!("stage: a stand-in is not kept: {e}"));
        }
    }

    /// The stand-in kept under `key` while it shows the photo at `path` as it reads now.
    fn read(&self, path: &str, key: &str) -> Option<Picture> {
        let key = named(key);
        if !thumbnails::stands((&self.support, &key), &kept(path)) {
            return None;
        }
        thumbnails::load(&self.support, &key, Screen::Srgb).map(Picture::of)
    }
}

#[uniffi::export]
impl Core {
    /// Photo `index` as last developed, sharp enough to stand on the stage until its first frame lands: read from the disk
    /// alone, no decode and no GPU; none until it was drawn ahead, or once an edit left it behind.
    pub fn stand_in(&self, index: u32) -> Option<Picture> {
        let path = self.path_of(index)?;
        self.stand_ins.read(&path, &tile_key(&path, self.apart_folder().as_deref()))
    }
}

#[cfg(test)]
mod tests {
    use crate::roll::tests::prepared;

    #[test]
    fn a_stand_in_is_the_photo_as_it_reads_and_an_edit_leaves_it_behind() {
        let Some((root, core)) = prepared("stand-in") else { return crate::skipped("SKIPPED the stand-in: no device") };
        core.lock().store.flush();
        let path = core.path_of(1).expect("a photo");
        let key = crate::roll::tile_key(&path, None);
        core.stand_ins.draw(&path, &key, &core.scanned());
        let first = core.stand_in(1).expect("drawn ahead");
        assert!(first.width.max(first.height) <= super::SIDE as u32);
        let brighter = |s: &oni_settings::PipelineSettings| {
            let mut out = s.clone();
            out.print.exposure += 1.0;
            out
        };
        oni_settings::sidecar::update(std::path::Path::new(&path), false, brighter).expect("an edit");
        assert!(core.stand_in(1).is_none(), "one older than its photo's settings never stands");
        core.stand_ins.draw(&path, &key, &core.scanned());
        // Twin: drawn again on the edit, it stands, another picture.
        assert_ne!(core.stand_in(1).expect("drawn again").rgba, first.rgba);
        let _ = std::fs::remove_dir_all(&root);
    }
}
