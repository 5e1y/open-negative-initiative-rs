//! A batch written as one contact sheet: its frames laid as Edit Together lays them, numbered by
//! their place on their rolls, in one file.

use super::*;
pub use oni_engine::contact::{ContactSheet, Inks, Lettering, write_contact_sheet};

impl Ctl {
    /// The sheet off this thread on an engine apart, the stop honoured between frames; it carries the
    /// first line's artist, copyright and date, each frame's paper correction laid on its own tile.
    pub(super) fn write_sheet(self: &Rc<Self>, destinations: Vec<PathBuf>, replacing: bool) {
        let Some(destination) = destinations.into_iter().next() else { return };
        let Some(inks) = self.inks() else { return };
        let (targets, sizes, export, stop, metadata) = {
            let mut c = self.export.borrow_mut();
            c.start_writing();
            let first = c.rows.first().cloned().flatten().map(|r| r.row.metadata).unwrap_or_default();
            // The sizes the panel laid its sheet on, so the file is the size it said.
            let sizes = c.sizes.iter().copied().collect::<Option<Vec<_>>>();
            (c.targets.clone(), sizes, c.settings.clone(), c.writer.flag(), first)
        };
        let paths: Vec<String> = targets.iter().map(|t| oni_library::paths::normal(&t.path.to_string_lossy()).into_owned()).collect();
        let sheet = ContactSheet { folders: self.roll_folders(&paths), targets, sizes, metadata, destination };
        self.job_started(std::slice::from_ref(&sheet.destination));
        let engine = self.export_engine();
        let support = self.export.borrow().support.clone();
        let journal = crate::app::year::journal_in(&support);
        self.export.borrow_mut().writer.spawn("export sheet", move || {
            let engine = engine();
            let mut ledger = oni_export::file::Ledger::in_support(&support);
            match write_contact_sheet(&engine, &sheet, inks, &export, (&mut ledger, replacing), &stop) {
                Ok(true) => {
                    journal.note(Gesture::Exported, None, 0, 0, None, oni_settings::Date::now());
                    with_shell(|c| {
                        c.export.borrow_mut().progress = 1;
                        c.export_ended(job::End::Written);
                    });
                }
                Ok(false) => with_shell(|c| c.export_ended(job::End::Stopped)),
                Err(e) => {
                    let name = sheet.destination.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let message = format!("{}: {e}", oni_i18n::named(&name));
                    with_shell(move |c| c.export_ended(job::End::Failed(message)));
                }
            }
        });
    }
}
