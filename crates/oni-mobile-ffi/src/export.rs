//! An export: the photos chosen rendered to the roll's `exports` folder, while the screen goes on.

use crate::exports::{Record, now_ms};
use crate::roll::{kept, name_of, refusal, system};
use crate::{Core, Done, failed};
use oni_engine::export::batch::{End, Job, Stage};
use oni_engine::render;
use oni_export::Failure;
use oni_export::file::Ledger;
use oni_export::landing::{Clash, plan};
use oni_i18n::tr;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;

/// How an export ended: the folder written, each file in it and the roll index of its photo, in the same order,
/// `stopped` when the hand ended it first, `failure` when a photo or the folder refused, the files before it kept.
#[derive(uniffi::Record)]
pub struct Exported {
    pub folder: String,
    pub files: Vec<String>,
    pub photos: Vec<u32>,
    pub stopped: bool,
    pub failure: Option<ExportFailure>,
    /// Seconds spent decoding, the demosaic included, rendering, encoding and writing, summed over the frames, which overlap in a roll.
    pub seconds: Vec<f64>,
    /// Seconds from the press to the last file.
    pub total: f64,
}

/// What ended an export early: the photo it met, by its roll index, none when the folder refused before any photo;
/// whether writing refused (a file or the exports folder), else reading or rendering; the words the screen shows.
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct ExportFailure {
    pub photo: Option<u32>,
    pub writing: bool,
    pub reason: String,
}

#[uniffi::export]
impl Core {
    /// The open photo decoded whole and laid on the GPU while the export is chosen: its file then starts rendering at
    /// once. The slot is held throughout, so an export of it waits for this one rather than decode it again.
    pub fn ready_export(&self) {
        let Some(path) = ({
            let st = self.lock();
            st.open.and_then(|i| st.photos.get(i).cloned())
        }) else {
            return;
        };
        let (slot, apart, readied) = (self.laid.clone(), self.apart.clone(), self.readied.clone());
        *readied.lock().unwrap_or_else(|e| e.into_inner()) = Some(PathBuf::from(&path));
        let _ = std::thread::Builder::new()
            .name("export-ahead".into())
            .spawn(move || {
                let mut held = slot.lock().unwrap_or_else(|e| e.into_inner());
                let reading = render::Reading::of(&kept(&path));
                let path = PathBuf::from(path);
                if held
                    .as_ref()
                    .is_some_and(|l| l.path == path && l.reading == reading)
                {
                    return;
                }
                // The last photo's texture goes before this one's is made.
                *held = None;
                let laid = render::decode_full(&path, reading.clone())
                    .and_then(|d| Ok((apart.upload(&d.linear)?, d.seed)));
                // Held until the slot is let go, so a photo let go meanwhile finds it either empty or free to empty.
                let wanted = readied.lock().unwrap_or_else(|e| e.into_inner());
                match laid {
                    Ok((source, seed)) => {
                        if wanted.as_ref() == Some(&path) {
                            *held = Some(crate::Laid { path, reading, source, seed });
                        }
                    }
                    Err(e) => oni_engine::timing::line(&format!("export ahead: {e}")),
                }
                drop(held);
                drop(wanted);
            });
    }

    /// The photos at `indices` written as JPEG or 16-bit TIFF on the sRGB screen to folder `to`, made if missing, else
    /// to the roll's `exports`; each photo's settings read once before its first file, the roll free meanwhile.
    pub fn export(&self, indices: Vec<u32>, jpeg: bool, to: Option<String>) -> Done<Exported> {
        let (folder, photos) = self.asked(&indices)?;
        let _exporting = Exporting::on(&self.counter);
        let to = to.map_or_else(|| folder.join("exports"), PathBuf::from);
        let began = std::time::Instant::now();
        let ended = |files, landed, stopped, failure, seconds, total| Exported {
            folder: to.to_string_lossy().into_owned(),
            files,
            photos: landed,
            stopped,
            failure,
            seconds,
            total,
        };
        if let Some(failure) = closed(&to) {
            return Ok(ended(
                Vec::new(),
                Vec::new(),
                false,
                Some(failure),
                vec![0.0; 4],
                began.elapsed().as_secs_f64(),
            ));
        }
        let settings = export_settings(jpeg);
        // The ledger of the files ONI exported: one the last export wrote is replaced, never another file.
        let mut ledger = Ledger::in_support(&self.support);
        let destinations = destinations(&photos, &to, settings.format(), &ledger);
        let jobs: Vec<Job> = photos
            .iter()
            .zip(destinations)
            .map(|((_, p), destination)| Job {
                target: target(p),
                destination,
                metadata: oni_export::ExifMetadata::default(),
                typed: Default::default(),
            })
            .collect();
        self.counter
            .begin_on(jobs.len(), photos.iter().map(|(i, _)| *i).collect());
        let counter = &self.counter;
        let (mut written, mut landed) = (Vec::new(), Vec::new());
        // Each file is recorded as it lands, so a stop or a kill keeps the record of those already written.
        let mut record = Record::load(&self.support, &folder);
        let laid = |t: &oni_engine::export::Target| {
            let held = self.laid.lock().unwrap_or_else(|e| e.into_inner());
            held.as_ref()
                .filter(|l| l.path == t.path && l.reading == render::Reading::of(&t.settings))
                .map(|l| (l.source.clone(), l.seed))
        };
        let (end, _) = oni_engine::export::batch::write_batch_streamed(
            &self.apart,
            &jobs,
            &settings,
            &mut ledger,
            true,
            &counter.stop,
            &|i, stage| {
                counter.reached(i, stage.into());
                // The photo the hand looks at renders first: each stage waits on the viewer, never past its bound, but a
                // demosaic, which holds one of the places the viewer's own decode needs.
                if stage != Stage::Demosaicing {
                    self.screens.viewing.yielded(YIELD);
                }
            },
            &laid,
            |i| {
                counter.landed(i);
                let (job, (index, photo)) = (&jobs[i], &photos[i]);
                written.push(job.destination.to_string_lossy().into_owned());
                landed.push(*index);
                // The flat-field, never prepared, is never recorded.
                if oni_engine::prepare::prepared(photo) {
                    record.landed(
                        photo,
                        &job.destination,
                        &job.target.settings,
                        jpeg,
                        now_ms(),
                    );
                    if let Err(e) = record.save(&self.support, &folder) {
                        oni_engine::timing::line(&format!(
                            "export: the export record is not kept: {e}"
                        ));
                    }
                }
            },
        );
        counter.running.store(false, Ordering::Relaxed);
        self.let_go(None);
        let (seconds, total) = (counter.spent(), began.elapsed().as_secs_f64());
        let failure = match end {
            End::Failed(i, why) => Some(ExportFailure {
                photo: Some(photos[i].0),
                writing: matches!(why, Failure::Write(_)),
                reason: refused(&photos[i].1, &to, why),
            }),
            End::Stopped | End::Done => None,
        };
        let fault = failure.as_ref().map_or(String::new(), |f| {
            format!(", ended on photo {:?}, writing {}", f.photo, f.writing)
        });
        oni_engine::timing::line(&format!(
            "export: {} of {} frames in {total:.1} s, stages {seconds:.1?}{fault}",
            written.len(),
            jobs.len()
        ));
        Ok(ended(
            written,
            landed,
            matches!(end, End::Stopped),
            failure,
            seconds,
            total,
        ))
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
        // A slot held is a decode under way, which reads `readied` before it keeps its own.
        if let Ok(mut held) = self.laid.try_lock() {
            *held = None;
        }
    }

    /// The open roll's folder and its photos at `indices`, every edit on its way to them written first.
    pub(crate) fn asked(&self, indices: &[u32]) -> Done<(PathBuf, Vec<(u32, String)>)> {
        let mut st = self.lock();
        st.store.flush();
        let folder = st.folder.clone().ok_or_else(|| failed(tr("No roll is open.")))?;
        let photos = indices.iter().filter_map(|i| st.photos.get(*i as usize).map(|p| (*i, p.clone()))).collect();
        Ok((folder, photos))
    }
}

/// The photo at `path` as an export renders it.
pub(crate) fn target(path: &str) -> oni_engine::export::Target {
    oni_engine::export::Target { path: PathBuf::from(path), settings: crate::roll::own::settled(path, kept(path)) }
}

/// Folder `to` made, or what refused it: an export that wrote nothing, said as a write refused.
pub(crate) fn closed(to: &Path) -> Option<ExportFailure> {
    let e = std::fs::create_dir_all(to).err()?;
    oni_engine::timing::line(&format!("export: the exports folder is refused: {}", system(&e)));
    Some(ExportFailure { photo: None, writing: true, reason: format!("{}: {}", to.display(), system(&e)) })
}

/// The longest an export's stage waits on the viewer's work.
pub(crate) const YIELD: std::time::Duration = std::time::Duration::from_secs(2);

/// The phone's export: the sRGB screen, as JPEG or 16-bit TIFF, the desktop's defaults beside.
pub(crate) fn export_settings(jpeg: bool) -> oni_export::Settings {
    let mut settings = oni_export::Settings::default();
    settings.set_space(oni_colour::Space::Srgb);
    settings.set_format(if jpeg {
        oni_export::Format::Jpeg
    } else {
        oni_export::Format::Tiff16
    });
    settings
}

/// Each photo's file in `to`, named in the roll's order whatever order they are written in, so two photos sharing a stem
/// keep their names. One a file ONI did not export holds is named around, the Finder way; an earlier export keeps its own.
fn destinations(photos: &[(u32, String)], to: &Path, format: oni_export::Format, ledger: &Ledger) -> Vec<PathBuf> {
    let mut order: Vec<usize> = (0..photos.len()).collect();
    order.sort_by_key(|&k| photos[k].0);
    let named: Vec<PathBuf> = order.iter().map(|&k| oni_export::destination(to, Path::new(&photos[k].1), "", format)).collect();
    let sources: Vec<PathBuf> = order.iter().map(|&k| PathBuf::from(&photos[k].1)).collect();
    let found = plan(&named, &sources, ledger);
    let free = found.renamed();
    let mut out = vec![PathBuf::new(); photos.len()];
    for (at, ((own, clash), free)) in order.into_iter().zip(named.into_iter().zip(&found.clashes).zip(free)) {
        out[at] = if *clash == Clash::Export { own } else { free };
    }
    out
}

/// An export running, which a Prepare refuses to share the counter with, marked until it drops.
pub(crate) struct Exporting<'a>(&'a crate::Counter);

impl<'a> Exporting<'a> {
    pub(crate) fn on(counter: &'a crate::Counter) -> Exporting<'a> {
        counter.exporting.store(true, Ordering::Release);
        Exporting(counter)
    }
}

impl Drop for Exporting<'_> {
    fn drop(&mut self) {
        self.0.exporting.store(false, Ordering::Release);
    }
}

/// What stopped an export, in words the screen shows: the photo, the engine's reason, its kind, and for a write the
/// system's own refusal when the folder gives it again.
pub(crate) fn refused(photo: &str, to: &Path, why: Failure) -> String {
    let named = format!("{}: {why} [{why:?}]", name_of(photo));
    match (why, refusal(to)) {
        (Failure::Write(_), Some(words)) => format!("{named} {words}"),
        _ => named,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_keeps_its_name_whatever_order_the_roll_is_written_in() {
        let root = Path::new("/no-such-roll");
        // A RAW and its JPEG share a stem: the first in the roll takes it.
        let roll: Vec<(u32, String)> = ["P1.NEF", "P1.JPG", "P2.NEF"].iter().zip(0..).map(|(n, i)| (i, root.join(n).to_string_lossy().into_owned())).collect();
        let to = root.join("exports");
        let named = |photos: &[(u32, String)]| destinations(photos, &to, oni_export::Format::Jpeg, &Ledger::none());
        let straight = named(&roll);
        assert_eq!(straight, ["P1.jpg", "P1 2.jpg", "P2.jpg"].map(|n| to.join(n)));
        let turned: Vec<_> = roll.iter().rev().cloned().collect();
        let mut back = named(&turned);
        back.reverse();
        assert_eq!(back, straight);
        // Twin: named in the order they are written, the JPEG would take the RAW's name.
        let renumbered: Vec<_> = turned.iter().zip(0..).map(|((_, p), i)| (i, p.clone())).collect();
        assert_eq!(named(&renumbered)[1], to.join("P1.jpg"));
    }
}
