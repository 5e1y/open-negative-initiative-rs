//! A row read again off its photo's sidecar, which is what a gesture on the sidecar moves.

use oni_library::index::LibraryIndex;
use oni_library::{Entry, library};
use oni_settings::Medal;
use std::path::Path;

/// A row read again from its sidecar alone, its file's stamp kept: what a gesture on the sidecar
/// moves, without the file read a fingerprint costs. A row whose sidecar cannot be seen stays as it was.
pub fn refreshed(row: &Entry) -> Entry {
    Said::of(&row.path).over(row)
}

/// What a photo's sidecar says, read on the thread its disk may hold: its envelope, the rest a photo with no sidecar
/// keeps, or nothing where the sidecar cannot be seen.
pub enum Said {
    Envelope(Box<oni_settings::document::Envelope>),
    Rest,
    Unseen,
}

impl Said {
    /// `path`'s sidecar read.
    pub fn of(path: &str) -> Said {
        let original = Path::new(path);
        let side = oni_settings::sidecar::url_for(original);
        let envelope = match std::fs::read(&side) {
            Ok(data) => oni_settings::sidecar::identity::envelope(&data, original),
            // A write not yet on disk, waiting or kept, is read as the sidecar it lays.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && oni_settings::sidecar::pending::served(original).is_some() => {
                Some(oni_settings::sidecar::identity::served(oni_settings::sidecar::identity::blank(), original))
            }
            // No sidecar beside a present original is a photo at rest; beside a missing one, a disk away.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound && original.exists() => return Said::Rest,
            Err(_) => None,
        };
        envelope.map_or(Said::Unseen, |e| Said::Envelope(Box::new(e)))
    }

    /// `row` as its sidecar says it, its file's stamp kept.
    pub fn over(self, row: &Entry) -> Entry {
        match self {
            Said::Unseen => row.clone(),
            Said::Rest => Entry {
                label: Medal::None,
                film: None,
                manual_order: None,
                pass_of: None,
                leads_passes: false,
                trashed_at: None,
                sheet: false,
                kept_camera: None,
                kept_lens: None,
                sidecar_format: None,
                roll_reference: None,
                ..row.clone()
            },
            Said::Envelope(envelope) => Entry {
                label: envelope.label,
                film: envelope.film,
                manual_order: envelope.manual_order,
                mode: Some(envelope.mode),
                pass_of: envelope.pass_of,
                leads_passes: envelope.leads_passes,
                trashed_at: envelope.trashed_at,
                sheet: envelope.sheet,
                kept_camera: envelope.exif.camera,
                kept_lens: envelope.exif.lens,
                sidecar_format: envelope.format,
                roll_reference: envelope.roll_reference,
                ..row.clone()
            },
        }
    }
}

/// Re-reads `paths`' rows from their sidecars into the index, each row found by its key and all
/// written in one transaction; a path it does not hold is read whole.
pub fn refresh(index: &LibraryIndex, paths: &[String]) {
    let _wait = oni_settings::waits::wait("library::reread");
    let entries: Vec<Entry> = paths
        .iter()
        .filter_map(|path| match index.row(path) {
            Some(row) => Some(refreshed(&row)),
            None => library::indexed(path),
        })
        .collect();
    // The error's code alone, so no path reaches the log.
    if let Err(e) = index.upsert_all(&entries) {
        crate::timing::line(&format!("library: {} rows not written: {:?}", entries.len(), e.sqlite_error_code()));
    }
}

