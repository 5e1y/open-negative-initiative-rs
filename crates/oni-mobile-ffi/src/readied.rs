//! The memory an export takes: the open photo made ready whole while its export is chosen, the editor's own given back.

use crate::roll::kept;
use crate::screen::Hold;
use crate::{Core, Laid};
use oni_engine::render;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

#[uniffi::export]
impl Core {
    /// The open photo decoded whole and laid on the GPU while the export is chosen: its file then starts rendering at
    /// once. The slot is held throughout, so an export of it waits for this one rather than decode it again.
    pub fn ready_export(&self) {
        // One being written holds a photo whole already.
        if self.counter.exporting.load(Ordering::Acquire) {
            return;
        }
        let Some(path) = ({
            let st = self.lock();
            st.open.and_then(|i| st.photos.get(i).cloned())
        }) else {
            return;
        };
        self.screens.viewing.holds(Hold::Chosen, true);
        self.lightened();
        let (slot, apart, readied) = (self.laid.clone(), self.apart.clone(), self.readied.clone());
        *readied.lock().unwrap_or_else(|e| e.into_inner()) = Some(PathBuf::from(&path));
        let _ = std::thread::Builder::new()
            .name("export-ahead".into())
            .spawn(move || {
                let mut held = slot.lock().unwrap_or_else(|e| e.into_inner());
                let reading = render::Reading::of(&kept(&path));
                let path = PathBuf::from(path);
                let wanted = || readied.lock().unwrap_or_else(|e| e.into_inner()).as_ref() == Some(&path);
                if !wanted() || held.as_ref().is_some_and(|l| l.path == path && l.reading == reading) {
                    return;
                }
                // The last photo's texture goes before this one's is made.
                *held = None;
                let laid = render::held_full(&path, reading.clone(), &|| {})
                    .and_then(|d| Ok((apart.upload_held(&d.frame)?, d.seed)));
                // Held until the slot is let go, so a photo let go meanwhile finds it either empty or free to empty.
                let wanted = readied.lock().unwrap_or_else(|e| e.into_inner());
                match laid {
                    Ok((source, seed)) => {
                        if wanted.as_ref() == Some(&path) {
                            *held = Some(Laid { path: path.clone(), reading, source, seed });
                        }
                    }
                    Err(e) => oni_engine::timing::line(&format!("export ahead: {e}")),
                }
                drop(held);
                drop(wanted);
            });
    }

    /// The export's screen left: the photo it made ready goes, and the roll is read ahead again. One being written keeps
    /// it to its file.
    pub fn leave_export(&self) {
        if !self.counter.exporting.load(Ordering::Acquire) {
            self.let_go(None);
        }
    }
}

impl Core {
    /// The whole decode readied for an export given back, 8 bytes a pixel, unless it is `kept`'s.
    pub(crate) fn let_go(&self, kept: Option<&str>) {
        let mut readied = self.readied.lock().unwrap_or_else(|e| e.into_inner());
        if readied.is_none() || readied.as_deref() == kept.map(Path::new) {
            return;
        }
        *readied = None;
        self.screens.viewing.holds(Hold::Chosen, false);
        // A slot held is a decode under way, which reads `readied` before it keeps its own.
        if let Ok(mut held) = self.laid.try_lock() {
            *held = None;
        }
    }

    /// What the editor makes again at its next frame given back, as a photo about to be held whole takes its place: the
    /// photos around the open one, the zoom's own whole one, the pictures and the renders kept.
    pub(crate) fn lightened(&self) {
        let open = {
            let st = self.lock();
            st.open.and_then(|i| st.photos.get(i).cloned())
        };
        self.screens.release();
        self.negatives.only(open.as_deref());
        self.previews.lock().unwrap_or_else(|e| e.into_inner()).clear();
        for engine in [&self.engine, &self.apart] {
            if let Ok(mut e) = engine.lock() {
                e.trim();
            }
        }
        if let Some(m) = oni_engine::measuring::measurer() {
            m.trim();
        }
    }
}

/// The memory the app holds now, what the system swapped out of it, the most it held since its launch and the GPU's own, in
/// the log's words: a phone that ends the app says no more than its size then, and counts the GPU's apart.
pub(crate) fn taken() -> String {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let of = |name: &str| status.lines().find_map(|l| l.strip_prefix(name)?.split_whitespace().next()?.parse::<u64>().ok()).unwrap_or(0) / 1024;
    let gpu = oni_graph::reserved().unwrap_or(0) >> 20;
    format!("{} MB held, {} swapped, {} at most, {gpu} of the GPU's", of("VmRSS:"), of("VmSwap:"), of("VmHWM:"))
}
