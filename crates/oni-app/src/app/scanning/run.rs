//! A scan under way: one thread holds the scanner from its frames found to the last one saved, and
//! waits on the frames chosen between the two.

use super::desk::{Looked, Run, desk, failure, guarded, running};
use crate::app::{Ctl, image, with_shell};
use crate::{ScanFrame, ScanStage, Scanning};
use oni_coolscan::{Choice, Error, Event, Strip};
use oni_i18n::{tr, trn};
use oni_library::{folders, paths, roll_folder};
use oni_settings::Film;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How often a pass's progress reaches the sheet.
const TICK: Duration = Duration::from_millis(100);

/// What a scan laid on the disk for its roll: the mark alone on a folder already there, or the folder and its mark.
#[derive(Clone, Copy)]
enum Laid {
    Mark,
    Folder,
}

/// Where a scan leaves the folder of its roll.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Left {
    Kept,
    TakenBack,
    /// Gone before its next strip, which it was to join.
    Gone,
}

/// `laid` taken back while the roll there is still `film`, one anyone else marked left alone; whether none is there now.
fn taken_back(laid: Laid, folder: &str, film: &Film) -> bool {
    if folders::roll(folder).is_some_and(|f| f.id == film.id) {
        let taken = match laid {
            Laid::Folder => Ok(roll_folder::remove_if_left(folder, Some(film))),
            Laid::Mark => folders::set_roll(None, folder).map(|()| true),
        };
        crate::timing::line(&format!("scan: no frame saved, its empty roll taken back: {:?}", taken.map_err(|e| e.kind())));
    }
    folders::roll(folder).is_none()
}

impl Ctl {
    /// The strip's frames found on a thread of its own, which then waits on `scan_reviewed`, the scanner
    /// and its film held, and scans them. The roll's folder is made once its frames are chosen.
    pub(super) fn scan_started(self: &Rc<Self>) {
        // One session holds the scanner at a time: an eject or a look for scanners under way keeps it.
        let held = self.window().is_some_and(|w| w.global::<Scanning>().get_ejecting() || w.global::<Scanning>().get_looking());
        if held || !desk(|d| d.ready() && d.run.is_none()) {
            return;
        }
        let made = desk(|d| d.roll.clone());
        let (folder, parent, name) = desk(|d| {
            let parent = d.parent.clone().unwrap_or_default().to_string_lossy().into_owned();
            let name = d.name.trim().to_string();
            (made.clone().or_else(|| d.target()).unwrap_or_default(), parent, name)
        });
        let job = desk(|d| {
            (d.frames, d.columns, d.rows, d.saved) = (Vec::new(), 0, 0, 0);
            (d.dusty, d.short, d.soft) = (Vec::new(), Vec::new(), Vec::new());
            d.job(folder.clone())
        });
        crate::timing::line(&format!("scan: {:?} film, colours exposed {:?}, area {:?}, infrared {}", job.film, job.metered, job.area, job.infrared()));
        let (stop, scanners) = (Arc::new(AtomicBool::new(false)), self.scanners());
        let (answer, answered) = std::sync::mpsc::channel::<Vec<Choice>>();
        if let Some(w) = self.window() {
            w.global::<Scanning>().set_warnings(ModelRc::default());
            w.global::<Scanning>().set_saved(0);
            w.global::<Scanning>().set_stopping(false);
        }
        self.scan_frames();
        self.scan_stage(ScanStage::Working, tr("Finding the frames…"), -1.0);
        let held = stop.clone();
        let thread = std::thread::spawn(move || {
            // A folder the disk refuses stops the scan before its first pass, its reason kept for the end.
            let refused = Mutex::new(None);
            let (film, at) = (Film::new(&name), job.folder.to_string_lossy().into_owned());
            let (laid, saved) = (Cell::new(None), Cell::new(false));
            let mut review = |strip: Strip| {
                let stop = held.clone();
                with_shell(move |c| c.scan_review(&stop, strip));
                let choices = answered.recv().ok()?;
                let joined = made.is_none() && job.folder.is_dir();
                let opened = match (made.is_some(), joined) {
                    // The roll moved or deleted between two strips is told before any pass.
                    (true, _) => std::fs::read_dir(&job.folder).map(drop),
                    // A folder there already is the roll named, marked one if it was not: its own mark is kept.
                    (_, true) if folders::marker(&at).is_file() => Ok(()),
                    (_, true) => folders::set_roll(Some(&film), &at).map(|()| laid.set(Some(Laid::Mark))),
                    _ => roll_folder::make(&name, &parent, &film).map(|_| laid.set(Some(Laid::Folder))),
                };
                if let Err(e) = opened {
                    *refused.lock().unwrap_or_else(PoisonError::into_inner) = Some(e);
                    return None;
                }
                let (stop, folder) = (held.clone(), job.folder.clone());
                with_shell(move |c| c.scan_roll(&stop, folder));
                Some(choices)
            };
            let mut told = Instant::now() - TICK;
            let mut on = |event: Event| {
                if matches!(event, Event::Saved { .. }) {
                    saved.set(true);
                }
                let passing = matches!(event, Event::FindingFrames { .. } | Event::Metering { .. } | Event::Scanning { .. });
                if passing && told.elapsed() < TICK {
                    return;
                }
                told = if passing { Instant::now() } else { Instant::now() - TICK };
                let stop = held.clone();
                with_shell(move |c| c.scan_event(&stop, event));
            };
            let scanned = guarded(|| scanners.scan(&job, &held, &mut review, &mut on));
            // Here rather than on the interface's thread, which a quit no longer runs: it waits for this one.
            let unlaid = !saved.get() && laid.get().is_some_and(|laid| taken_back(laid, &at, &film));
            let refused = refused.into_inner().unwrap_or_else(PoisonError::into_inner);
            let gone = made.is_some() && refused.as_ref().is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound);
            let left = if gone { Left::Gone } else if unlaid { Left::TakenBack } else { Left::Kept };
            let scanned = match refused {
                Some(e) => Err(Error::Disk(e)),
                None => scanned,
            };
            with_shell(move |c| c.scan_ended(&held, scanned, left));
        });
        desk(|d| d.run = Some(Run { stop, answer: Some(answer), thread: Some(thread) }));
    }

    pub(super) fn scan_review(&self, stop: &Arc<AtomicBool>, strip: Strip) {
        let Some(w) = self.window().filter(|_| running(stop)) else { return };
        let s = w.global::<Scanning>();
        let (preview, columns, rows) = match &strip.preview {
            Some(p) => {
                let rgba: Vec<u8> = p.pixels.iter().flat_map(|&[r, g, b]| [r, g, b, 255]).collect();
                (image(&rgba, p.width, p.height), p.width, p.height)
            }
            None => (slint::Image::default(), 0, 0),
        };
        desk(|d| {
            (d.columns, d.rows) = (columns, rows);
            d.frames = (0..strip.frames)
                .map(|i| {
                    let (first, last, across) = strip.places.get(i).map_or((0, 0, (0, rows.saturating_sub(1))), |p| (p.first, p.last, p.across));
                    Looked { first, last, across, moved: 0, pressed: 0, taken: true }
                })
                .collect();
        });
        s.set_preview(preview);
        s.set_selected(0);
        self.scan_frames();
        self.scan_stage(ScanStage::Review, "", -1.0);
    }

    /// Written row by row, so a frame under a drag keeps the touch area that holds it.
    pub(super) fn scan_frames(&self) {
        let Some(w) = self.window() else { return };
        let s = w.global::<Scanning>();
        let (frames, along): (Vec<ScanFrame>, usize) = desk(|d| d.shown());
        s.set_along(along as i32);
        s.set_taken(frames.iter().filter(|f| f.taken).count() as i32);
        let rows = s.get_frames();
        if rows.row_count() != frames.len() {
            return s.set_frames(ModelRc::new(VecModel::from(frames)));
        }
        for (i, frame) in frames.into_iter().enumerate() {
            rows.set_row_data(i, frame);
        }
    }

    pub(super) fn scan_frame(&self, i: i32, change: impl FnOnce(&mut Looked, usize)) {
        desk(|d| {
            let columns = d.columns;
            if let Some(frame) = usize::try_from(i).ok().and_then(|i| d.frames.get_mut(i)) {
                change(frame, columns);
            }
        });
        self.scan_frames();
    }

    pub(super) fn scan_reviewed(&self) {
        let (choices, answer) = desk(|d| {
            let chosen = d.frames.iter().enumerate().filter(|(_, f)| f.taken);
            let choices: Vec<Choice> = chosen.map(|(frame, f)| Choice { frame, moved: f.moved }).collect();
            let answer = if choices.is_empty() { None } else { d.run.as_mut().and_then(|run| run.answer.take()) };
            (choices, answer)
        });
        if let Some(answer) = answer {
            self.scan_stage(ScanStage::Working, tr("Getting ready to scan…"), -1.0);
            let _ = answer.send(choices);
        }
    }

    /// The roll opened as its first strip starts, so each scan shows as it lands.
    pub(super) fn scan_roll(self: &Rc<Self>, stop: &Arc<AtomicBool>, folder: PathBuf) {
        if !running(stop) {
            return;
        }
        let first = desk(|d| {
            let first = d.roll.is_none();
            d.roll.get_or_insert(folder.clone());
            first
        });
        if first {
            self.open_folder(Path::new(&folder));
        }
    }

    pub(super) fn scan_event(&self, stop: &Arc<AtomicBool>, event: Event) {
        if !running(stop) || (stop.load(Ordering::Relaxed) && !matches!(event, Event::Saved { .. })) {
            return;
        }
        let total = desk(|d| d.frames.iter().filter(|f| f.taken).count());
        match event {
            Event::FindingFrames { fraction } => self.scan_stage(ScanStage::Working, tr("Finding the frames…"), fraction),
            Event::Metering { frame, fraction } => self.scan_stage(ScanStage::Working, &tr!("Metering frame {frame} of {total}", frame = frame, total = total), fraction),
            Event::Scanning { frame, fraction } => self.scan_stage(ScanStage::Working, &tr!("Scanning frame {frame} of {total}", frame = frame, total = total), fraction),
            Event::Kept => crate::timing::line("scan: the roll's own exposure is kept, nothing metered"),
            Event::Room { frame, metered, level, read, kept, strip, columns, of } => {
                crate::timing::line(&format!("scan: frame {frame}, the driver's {metered:?}, columns {} to {} of {of} read", columns.start, columns.end));
                crate::timing::line(&format!("scan: frame {frame} reads {level:.3} of full scale at {read:.3} of the strip's exposure so far, lowered to {kept:.3} of it"));
                crate::timing::line(&format!("scan: the strip's exposure after frame {frame}: {strip:?}"));
            }
            Event::Depth(bits) => crate::timing::line(&format!("scan: {bits} bits a channel")),
            Event::Metered(exposure) => crate::timing::line(&format!("scan: {exposure:?}")),
            Event::Saved { frame, dust, whole, focused, .. } => {
                let (warning, saved) = desk(|d| {
                    d.landed(frame, dust, whole, focused);
                    (d.warned(), d.saved)
                });
                if let Some(w) = self.window() {
                    let warning: Vec<slint::SharedString> = warning.into_iter().map(Into::into).collect();
                    w.global::<Scanning>().set_warnings(ModelRc::new(VecModel::from(warning)));
                    w.global::<Scanning>().set_saved(saved as i32);
                }
                // The first scan is there to edit: the others come behind it.
                if saved == 1 && total > 1 && !stop.load(Ordering::Relaxed) {
                    self.scan_hidden();
                }
            }
        }
    }

    /// The scan's end; a roll no longer there is let go, so the next scan opens it anew.
    pub(super) fn scan_ended(self: &Rc<Self>, stop: &Arc<AtomicBool>, scanned: Result<(), Error>, left: Left) {
        if !running(stop) {
            return;
        }
        let (saved, let_go) = desk(|d| {
            d.run = None;
            (d.saved, if left == Left::Kept { None } else { d.let_go() })
        });
        let opened = self.state.borrow().opened().map(str::to_string);
        if let_go.zip(opened).is_some_and(|(roll, opened)| paths::same(&roll.to_string_lossy(), &opened)) {
            self.read_again();
        }
        let kept = trn("One scan was saved.", "{n} scans were saved.", saved as u64);
        match scanned {
            Ok(()) => {
                self.scan_stage(ScanStage::Finished, &kept, 1.0);
                self.scan_end_told(tr("The Strip Is Scanned"), &kept);
            }
            Err(e) => {
                // The scanner's own words and a kind of disk error name no one, so the log keeps them.
                let cause = match &e {
                    Error::Scanner(why) => why.clone(),
                    Error::Disk(e) => format!("disk, {:?}", e.kind()),
                    e => format!("{e:?}"),
                };
                let why = match e {
                    _ if left == Left::Gone => tr("The roll’s folder is no longer there. Put it back or reconnect its disk before you try again, or a new one is made.").into(),
                    Error::Empty { frame } => failure(&Error::Empty { frame: desk(|d| d.on_strip(frame)) }),
                    e => failure(&e),
                };
                let message = if saved > 0 { format!("{kept} {why}") } else { why };
                crate::timing::line(&format!("scan: ended after {saved} frames: {cause}"));
                self.scan_stage(ScanStage::Failed, &message, -1.0);
                self.scan_end_told(tr("The Scan Stopped"), &message);
            }
        }
    }

    /// The end of a scan that went on behind the app, told without covering what the hand is on.
    fn scan_end_told(&self, title: &str, message: &str) {
        let Some(warning) = desk(|d| d.away.then(|| d.warned())) else { return };
        let said: Vec<&str> = std::iter::once(message).chain(warning.iter().map(String::as_str)).filter(|s| !s.is_empty()).collect();
        self.told_scan(title, &said.join(" "));
    }

    /// The scan ends at its next chunk, its scanner closed by its own thread, which then says so.
    pub(super) fn scan_stopped(&self) {
        let stopping = desk(|d| {
            let run = d.run.as_mut()?;
            run.stop.store(true, Ordering::Relaxed);
            run.answer = None;
            Some(())
        });
        if stopping.is_some() {
            if let Some(w) = self.window() {
                w.global::<Scanning>().set_stopping(true);
            }
            self.scan_stage(ScanStage::Working, tr("Stopping…"), -1.0);
        }
    }

    /// The scan under way ended and its scanner closed before the process goes: one left open in a pass
    /// may answer nothing until it is switched off and on.
    pub(in crate::app) fn scan_ended_whole(&self) {
        let thread = desk(|d| {
            let run = d.run.as_mut()?;
            run.stop.store(true, Ordering::Relaxed);
            run.answer = None;
            run.thread.take()
        });
        if let Some(thread) = thread {
            let _ = thread.join();
        }
    }
}
