//! The roll's contact sheet: its photos on one picture, laid, numbered and signed as the desktop writes it, one JPEG in
//! the roll's `exports`.

use crate::export::{ExportFailure, Exported, YIELD, closed, export_settings, refused, target};
use crate::exports::{Record, Source};
use crate::roll::name_of;
use crate::{Core, Done};
use oni_engine::contact::{ContactSheet, Inks, Lettering, Refused, Told, write_contact_sheet};
use oni_engine::export::batch::Stage;
use oni_export::Failure;
use oni_export::file::{Ledger, Standing, standing};
use oni_export::landing::plan;
use oni_i18n::tr;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

/// The desktop's sheet: a film's edge print, amber numbers on black, and the signature in white.
const INKS: Inks = Inks { ground: [0.0; 3], numbers: Lettering { ink: [203.0 / 255.0, 163.0 / 255.0, 114.0 / 255.0], weight: 700.0 }, logo: [1.0; 3] };

/// The sheet's frames counted as an export's photos are.
struct Hears<'a>(&'a Core);

impl Told for Hears<'_> {
    fn reached(&self, frame: usize, stage: Stage) {
        self.0.counter.reached(frame, stage.into());
        self.0.screens.viewing.yielded(YIELD);
    }

    fn landed(&self, frame: usize) {
        self.0.counter.landed(frame);
    }
}

#[uniffi::export]
impl Core {
    /// The photos at `indices` written as one contact sheet, a JPEG named after the roll, to folder `to`, else to the
    /// roll's `exports`; each photo keeps its number in the roll. `files` holds the sheet alone, `photos` all it shows.
    pub fn export_sheet(&self, indices: Vec<u32>, to: Option<String>) -> Done<Exported> {
        let _exporting = self.exporting()?;
        self.lay_shared();
        let (folder, photos, held) = self.asked(&indices)?;
        let to = to.map_or_else(|| folder.join("exports"), PathBuf::from);
        let began = std::time::Instant::now();
        let ended = |file: Option<PathBuf>, stopped, failure| Exported {
            folder: to.to_string_lossy().into_owned(),
            photos: if file.is_some() { photos.iter().map(|(i, _)| *i).collect() } else { Vec::new() },
            files: file.iter().map(|f| f.to_string_lossy().into_owned()).collect(),
            stopped,
            failure,
            seconds: self.counter.spent(),
            total: began.elapsed().as_secs_f64(),
        };
        self.counter.begin_on(photos.len(), photos.iter().map(|(i, _)| *i).collect());
        if let Some(failure) = closed(&to) {
            self.counter.running.store(false, Ordering::Relaxed);
            return Ok(ended(None, false, Some(failure)));
        }
        // The open photo's whole decode, readied for its own export, serves no sheet: its memory is given back.
        if let Ok(mut held) = self.laid.try_lock() {
            *held = None;
        }
        let settings = export_settings(true);
        let mut ledger = Ledger::in_support(&self.support);
        let name = format!("{} - {}", name_of(&folder.to_string_lossy()), tr("Contact Sheet"));
        let named = oni_export::destination(&to, &folder, &name, settings.format());
        // The roll's last sheet is written over; any other file of that name, a namesake roll's sheet too, is named around.
        let roll = self.lock().photos.first().and_then(|p| Source::sheet(p));
        let last = roll.as_ref().and_then(|s| Record::load(&self.support, &folder).file_of(s, None, &to, settings.format().file_extension()));
        let last = last.filter(|f| standing(f, &ledger) == Standing::Export);
        let destination = last.unwrap_or_else(|| plan(&[named], &[], &ledger).renamed().remove(0));
        let scanned = self.scanned();
        let sheet = ContactSheet {
            targets: photos.iter().map(|(_, p)| target(p, &held, &scanned)).collect(),
            folders: HashMap::from([(oni_library::paths::normal(&folder.to_string_lossy()).into_owned(), self.lock().photos.iter().map(|p| oni_library::paths::normal(p).into_owned()).collect())]),
            sizes: None,
            metadata: oni_export::ExifMetadata::default(),
            destination,
        };
        let written = write_contact_sheet(&self.apart, &sheet, INKS, &settings, (&mut ledger, true), &self.counter.stop, &Hears(self));
        self.counter.running.store(false, Ordering::Relaxed);
        let out = match written {
            Ok(true) => {
                if let Some(roll) = roll {
                    Record::update(&self.support, &folder, |record| {
                        record.named(roll, &sheet.destination);
                        true
                    });
                }
                ended(Some(sheet.destination), false, None)
            }
            Ok(false) => ended(None, true, None),
            Err(Refused { frame, why }) => {
                let photo = frame.and_then(|k| photos.get(k));
                let reason = refused(photo.map_or("", |(_, p)| p), &to, why);
                ended(None, false, Some(ExportFailure { photo: photo.map(|(i, _)| *i), writing: matches!(why, Failure::Write(_)), reason }))
            }
        };
        oni_engine::timing::line(&format!(
            "contact sheet: {} frames in {:.1} s, stages {:.1?}, written {}, stopped {}",
            photos.len(),
            out.total,
            out.seconds,
            !out.files.is_empty(),
            out.stopped
        ));
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_roll_is_written_as_one_sheet_and_written_over_the_next_time() {
        let Some((root, core)) = crate::roll::tests::prepared("sheet") else { return crate::skipped("SKIPPED the contact sheet: no device or nothing read") };
        let e = core.export_sheet(vec![0, 1, 2], None).expect("a sheet");
        assert!(e.failure.is_none() && !e.stopped, "{:?}", e.failure);
        assert_eq!((e.files.len(), e.photos.as_slice()), (1, &[0, 1, 2][..]), "one file for three photos");
        assert_eq!(core.exported(0).len(), 3, "each frame told as it is laid");
        let (w, h) = image::image_dimensions(&e.files[0]).expect("a picture");
        assert!(w > 3 * 1024 && h > 600, "three tiles across: {w} x {h}");
        // No photo reads as exported by a sheet it lies on.
        assert!(core.export_record().is_none());
        let again = core.export_sheet(vec![0, 1, 2], None).expect("a sheet");
        assert_eq!(again.files, e.files, "the last sheet written over");
        // Twin: a file of that name ONI did not write is left as it is.
        std::fs::write(&e.files[0], b"another").unwrap();
        let beside = core.export_sheet(vec![0, 1], None).expect("a sheet");
        assert_ne!(beside.files, e.files);
        assert_eq!(std::fs::read(&e.files[0]).unwrap(), b"another");
        let _ = std::fs::remove_dir_all(&root);
    }
}
