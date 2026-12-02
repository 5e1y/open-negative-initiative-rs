//! Writing: the batch off this thread, its clashes, its progress and its journal.

use super::*;
use oni_i18n::tr;

impl Ctl {
    /// `runExport`: one file or a contact sheet asks for its name, a batch for a folder; then any clash
    /// asks, Replace offered for ONI's earlier exports alone, Rename for anything else.
    pub fn run_export(self: &Rc<Self>) {
        self.rows_now();
        let (targets, rows, format, support) = {
            let c = self.export.borrow();
            (c.targets.clone(), c.rows.clone(), c.settings.format(), c.support.clone())
        };
        if targets.is_empty() || self.export.borrow().exporting {
            return;
        }
        let sheet = self.export.borrow().on_sheet();
        let single = targets.len() == 1 || sheet;
        let destinations = if single {
            let typed = if sheet { tr("Contact Sheet") } else { rows[0].as_ref().map_or("", |r| r.row.name.as_str()) };
            let name = oni_export::name(&targets[0].path, typed, format);
            let Some(destination) = self.ask_paths(&Ask::Save { name, extension: format.file_extension().into() }).into_iter().next() else { return };
            vec![destination]
        } else {
            let Some(folder) = self.ask_paths(&Ask::Folder { count: targets.len() }).into_iter().next() else { return };
            export::clash::destinations(&folder, &targets, &rows, format)
        };
        let sources: Vec<PathBuf> = targets.iter().map(|t| t.path.clone()).collect();
        let plan = oni_export::landing::plan(&destinations, &sources, &oni_export::file::Ledger::in_support(&support));
        match export::clash::notice(&plan) {
            // The save panel has asked already before an earlier export is replaced.
            Some(notice) if single && notice.replaces => self.write_export(notice.destinations, true),
            Some(notice) => {
                {
                    let mut c = self.export.borrow_mut();
                    c.confirm = Some((notice.destinations, notice.replaces));
                    c.notice = None;
                }
                if let Some(w) = self.window() {
                    let e = w.global::<Exporting>();
                    e.set_confirm_title(notice.title.into());
                    e.set_confirm_message(notice.message.into());
                    e.set_confirm_replaces(notice.replaces);
                }
                self.publish_export()
            }
            None => self.write_export(destinations, false),
        }
    }

    pub(super) fn confirmed(self: &Rc<Self>, go: bool) {
        let chosen = self.export.borrow_mut().confirm.take();
        self.publish_export();
        if go && let Some((destinations, replacing)) = chosen {
            self.write_export(destinations, replacing);
        }
    }

    /// The camera and the lens a hand named on a line join the person's collection as the export writes.
    fn learn_gear(&self) {
        let named: Vec<(oni_library::collection::Gear, String)> = {
            let c = self.export.borrow();
            c.typed_gear
                .iter()
                .filter_map(|&(at, gear)| {
                    let m = &c.rows.get(at)?.as_ref()?.row.metadata;
                    Some((gear, if gear == oni_library::collection::Gear::Body { m.camera.clone() } else { m.lens.clone() }))
                })
                .collect()
        };
        for (gear, name) in named {
            self.note_gear(gear, &name);
        }
    }

    /// `writeExport`: in order off this thread on an engine apart, the stop honoured between files, an
    /// earlier export replaced only when `replacing`; the first line's artist and copyright are remembered.
    pub(super) fn write_export(self: &Rc<Self>, destinations: Vec<PathBuf>, replacing: bool) {
        // The folder named is made, as a save makes it, so one typed in the panel or gone since is
        // written into; one that cannot be made says why, the surface open for another.
        if let Some(Err(e)) = destinations.first().and_then(|d| d.parent()).map(std::fs::create_dir_all) {
            self.export.borrow_mut().notice = Some((tr("Export Failed").into(), oni_export::Failure::Write(e.kind()).to_string()));
            return self.publish_export();
        }
        self.learn_gear();
        if self.export.borrow().on_sheet() {
            return self.write_sheet(destinations, replacing);
        }
        let started = destinations.clone();
        // The rolls with no body take the default body their lines show as the hand exports them, so the
        // frames left alone name it too; a frame whose roll did not keeps it itself.
        let (_, rolls, _, _) = self.row_sources();
        let defaulted = defaulted_rolls(&self.export.borrow(), &rolls);
        let taken = self.roll_default_bodies(defaulted);
        let (jobs, export, stop) = {
            let mut c = self.export.borrow_mut();
            c.start_writing();
            // What a hand set is told from what derived at each line's opening and what derives under the
            // artist and copyright just remembered.
            let jobs: Vec<export::batch::Job> = c
                .targets
                .iter()
                .zip(destinations)
                .zip(&c.rows)
                .zip(&rolls)
                .map(|(((t, d), l), roll)| {
                    let rolled = roll.as_ref().is_some_and(|f| taken.contains(&f.id));
                    let (mut metadata, typed) = l.as_ref().map(|l| (l.row.metadata.clone(), l.typed(&c.artist, &c.copyright, rolled))).unwrap_or_default();
                    self.kit_facts(&mut metadata);
                    export::batch::Job { target: t.clone(), destination: d, metadata, typed }
                })
                .collect();
            (jobs, c.settings.clone(), c.writer.flag())
        };
        self.job_started(&started);
        let engine = self.export_engine();
        let support = self.export.borrow().support.clone();
        let journal = crate::app::year::journal_in(&support);
        let index_path = self.state.borrow().index_path.clone();
        self.export.borrow_mut().writer.spawn("export", move || {
            let engine = engine();
            let mut ledger = oni_export::file::Ledger::in_support(&support);
            // A connection of this thread's own: each frame's row is read again here, never on the interface's.
            let index = oni_library::index::LibraryIndex::open(&index_path);
            let (end, _) = export::batch::write_batch(&engine, &jobs, &export, &mut ledger, replacing, &stop, |i| {
                let subject = oni_library::paths::canonical(&jobs[i].target.path);
                journal.note(Gesture::Exported, Some(&subject), 0, 0, None, oni_settings::Date::now());
                // The line just kept in its sidecar reaches the index, so the Kit counts the frame's gear.
                if let Some(index) = &index {
                    crate::library::refresh(index, &[subject]);
                }
                with_shell(|c| {
                    c.export.borrow_mut().progress += 1;
                    c.publish_export();
                });
            });
            match end {
                export::batch::End::Done => {}
                export::batch::End::Stopped => return with_shell(|c| c.export_ended(job::End::Stopped)),
                export::batch::End::Failed(i, e) => {
                    let name = jobs[i].target.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    let message = format!("{}: {e}", oni_i18n::named(&name));
                    return with_shell(move |c| c.export_ended(job::End::Failed(message)));
                }
            }
            with_shell(|c| c.export_ended(job::End::Written));
        });
    }
}

/// The rolls with no body of their own whose lines are written with the default body: a path of each, its
/// roll and the body.
fn defaulted_rolls(c: &Card, rolls: &[Option<oni_settings::Film>]) -> Vec<(String, oni_settings::Film, String)> {
    c.targets
        .iter()
        .zip(&c.rows)
        .zip(rolls)
        .filter_map(|((t, l), roll)| {
            let l = l.as_ref()?;
            let body = l.default_body.clone().filter(|b| *b == l.row.metadata.camera)?;
            Some((t.path.to_string_lossy().into_owned(), roll.clone()?, body))
        })
        .collect()
}

impl Card {
    /// An export begins: the key is busy and the first line's artist and copyright are remembered.
    pub(super) fn start_writing(&mut self) {
        self.exporting = true;
        self.progress = 0;
        self.stopped = None;
        self.writer.begin();
        if let Some(Some(first)) = self.rows.first().cloned() {
            self.artist = first.row.metadata.artist.clone();
            self.copyright = first.row.metadata.copyright.clone();
            self.save(ARTIST, Value::from(first.row.metadata.artist));
            self.save(COPYRIGHT, Value::from(first.row.metadata.copyright));
        }
    }
}
