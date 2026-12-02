//! The sheet's choices, the strip as the hand leaves it and the scan under way, and the words for them.

use crate::ScanFrame;
use oni_coolscan::{Area, Choice, Dust, Error, Film, FilmFormat, Job, Metered};
use oni_i18n::tr;
use oni_library::{names, paths};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread::JoinHandle;

pub(super) const FILMS: [Film; 2] = [Film::ColourNegative, Film::BlackAndWhite];

/// The formats the sheet offers, after the one the holder reports.
pub(super) const FORMATS: [(FilmFormat, &str); 9] = [
    (FilmFormat::F135, "35 mm"),
    (FilmFormat::F135Half, "35 mm, half frame"),
    (FilmFormat::IX240, "APS"),
    (FilmFormat::F16, "16 mm"),
    (FilmFormat::F645, "6 × 4.5"),
    (FilmFormat::F66, "6 × 6"),
    (FilmFormat::F67, "6 × 7"),
    (FilmFormat::F68, "6 × 8"),
    (FilmFormat::F69, "6 × 9"),
];

/// A frame as the hand leaves it, in columns of the preview.
#[derive(Clone, Copy)]
pub(super) struct Looked {
    pub(super) first: usize,
    pub(super) last: usize,
    /// The preview's rows it lies on: a wide holder lays strips side by side.
    pub(super) across: (usize, usize),
    pub(super) moved: i32,
    /// Where it was as a drag began.
    pub(super) pressed: i32,
    pub(super) taken: bool,
}

/// A scan under way. Dropping `answer` ends one waiting on its frames, as its Stop does.
pub(super) struct Run {
    pub(super) stop: Arc<AtomicBool>,
    pub(super) answer: Option<Sender<Vec<Choice>>>,
    pub(super) thread: Option<JoinHandle<()>>,
}

#[derive(Default)]
pub(super) struct Desk {
    pub(super) name: String,
    pub(super) parent: Option<PathBuf>,
    pub(super) film: Film,
    pub(super) metered: Metered,
    pub(super) area: Area,
    pub(super) keeps_dust: bool,
    pub(super) scanner: usize,
    pub(super) scanners: usize,
    /// None takes the format the holder reports.
    pub(super) format: Option<usize>,
    /// The folder of the roll the sheet's strips go into.
    pub(super) roll: Option<PathBuf>,
    pub(super) run: Option<Run>,
    /// The sheet left its scan to go on behind the app, and its end is not seen on it yet.
    pub(super) away: bool,
    pub(super) frames: Vec<Looked>,
    pub(super) columns: usize,
    pub(super) rows: usize,
    pub(super) saved: usize,
    pub(super) dusty: Vec<usize>,
    pub(super) short: Vec<usize>,
    pub(super) soft: Vec<usize>,
}

impl Desk {
    pub(super) fn job(&self, folder: PathBuf) -> Job {
        Job {
            scanner: self.scanner,
            film: self.film,
            // The choice shows for colour film alone, and one hidden never acts.
            metered: if self.film == Film::ColourNegative { self.metered } else { Metered::Together },
            area: self.area,
            remove_dust: !self.keeps_dust,
            dpi: None,
            readings: 1,
            format: self.format.map(|i| FORMATS[i].0),
            folder,
            name: self.name.trim().to_string(),
        }
    }

    /// The scans saved and those asked, while a scan its frames were chosen for goes on.
    pub(super) fn scanning(&self) -> Option<(usize, usize)> {
        let run = self.run.as_ref().filter(|run| run.answer.is_none() && !run.stop.load(Ordering::Relaxed));
        run.map(|_| (self.saved, self.frames.iter().filter(|f| f.taken).count()))
    }

    /// Whether the scan under way saves into `folder` or under it.
    pub(super) fn saves_under(&self, folder: &str) -> bool {
        self.run.is_some() && self.roll.as_ref().is_some_and(|r| paths::holds(folder, &r.to_string_lossy()))
    }

    /// The next strip's folder once `old` is at `new`.
    pub(super) fn follow(&mut self, old: &str, new: &str) {
        for at in self.roll.iter_mut().chain(self.parent.iter_mut()) {
            let path = at.to_string_lossy().into_owned();
            if paths::holds(old, &path) {
                *at = PathBuf::from(paths::moved(&path, old, new));
            }
        }
    }

    /// The roll let go, its name and place kept: the next scan finds it there again, or makes it.
    pub(super) fn let_go(&mut self) -> Option<PathBuf> {
        let roll = self.roll.take()?;
        let path = roll.to_string_lossy();
        (self.name, self.parent) = (paths::name(&path), Some(PathBuf::from(paths::parent(&path))));
        Some(roll)
    }

    /// The folder a new roll's name gives: one already there is that roll, which the scans join.
    pub(super) fn target(&self) -> Option<PathBuf> {
        let name = self.name.trim();
        let named = !name.is_empty() && names::refused(name, names::Platform::THIS).is_none();
        self.parent.as_ref().filter(|_| named).map(|p| PathBuf::from(paths::join(&p.to_string_lossy(), name)))
    }

    pub(super) fn ready(&self) -> bool {
        self.scanners > 0 && self.target().is_some()
    }
}

thread_local! {
    static DESK: RefCell<Desk> = RefCell::default();
}

pub(super) fn desk<T>(f: impl FnOnce(&mut Desk) -> T) -> T {
    DESK.with(|d| f(&mut d.borrow_mut()))
}

/// The scan this message comes from is still the one under way.
pub(super) fn running(stop: &Arc<AtomicBool>) -> bool {
    desk(|d| d.run.as_ref().is_some_and(|run| Arc::ptr_eq(&run.stop, stop)))
}

pub(super) fn failure(error: &Error) -> String {
    match error {
        Error::Gone => tr("The scanner is no longer connected.").into(),
        Error::NoFilm => tr("No film is loaded. Put the film in the scanner, then scan again.").into(),
        Error::NoFrames => tr("No frame was found on the film. Check its format, then scan again.").into(),
        Error::Empty { frame } => tr!("The scanner sent nothing for frame {frame}.", frame = frame),
        Error::Cancelled => tr("The scan was stopped.").into(),
        Error::Away => tr("This roll’s exposure cannot be read: some of its scans are only in the cloud. Download the roll’s scans, then scan again.").into(),
        Error::Scanner(why) => tr!("The scanner could not go on: “{why}”.", why = why),
        Error::Disk(e) => tr!("A scan could not be saved: {why}", why = oni_library::refusal::cause(e)),
    }
}

/// What a scan or an eject answered; one that panicked, in the scanner's driver or in its own code, fails as a scan
/// that stopped, or the sheet would wait on its answer for good.
pub(super) fn guarded<T>(call: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(call)).unwrap_or_else(|_| Err(Error::Scanner(tr("the scan stopped unexpectedly").into())))
}

pub(super) fn listed(frames: &[usize]) -> String {
    frames.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")
}

impl Looked {
    /// Moved to `by` columns from where it was found, kept whole on the preview.
    pub(super) fn move_to(&mut self, by: i32, columns: usize) {
        let (first, last) = (self.first as i32, self.last as i32);
        self.moved = by.clamp(-first, (columns as i32 - 1 - last).max(-first));
    }

}

impl Desk {
    /// How many frames each strip across the preview holds: one begun past the middle of another's rows lies beside it.
    fn strips(&self) -> Vec<usize> {
        let mut across: Vec<(usize, usize)> = self.frames.iter().map(|f| f.across).collect();
        across.sort_unstable();
        let beside = |a: &(usize, usize), b: &(usize, usize)| b.0 <= (a.0 + a.1) / 2;
        across.chunk_by(beside).map(<[_]>::len).collect()
    }

    /// Each frame's place on the preview, over its whole height where one strip lies on it, and the most frames a strip
    /// holds; with no preview, an even share of the strip each.
    pub(super) fn shown(&self) -> (Vec<ScanFrame>, usize) {
        let frames = self.frames.len();
        let strips = if self.columns == 0 { vec![frames] } else { self.strips() };
        let share = |at: usize, of: usize| at as f32 / of.max(1) as f32;
        let place = |(i, f): (usize, &Looked)| {
            let along = |at: usize| (at as i32 + f.moved) as f32 / self.columns as f32;
            let (first, last) = if self.columns == 0 { (share(i, frames), share(i + 1, frames)) } else { (along(f.first), along(f.last)) };
            let (top, bottom) = if strips.len() > 1 { (share(f.across.0, self.rows), share(f.across.1 + 1, self.rows)) } else { (0.0, 1.0) };
            ScanFrame { first, last, top, bottom, taken: f.taken }
        };
        (self.frames.iter().enumerate().map(place).collect(), strips.into_iter().max().unwrap_or(0))
    }

    /// A scan saved, and what to look at again on it, by its number on the strip.
    pub(super) fn landed(&mut self, frame: usize, dust: Dust, whole: bool, focused: bool) {
        self.saved += 1;
        let frame = self.on_strip(frame);
        for (odd, list) in [(dust == Dust::Failed, &mut self.dusty), (!whole, &mut self.short), (!focused, &mut self.soft)] {
            if odd {
                list.push(frame);
            }
        }
    }

    /// The number a frame chosen wears on the strip, where those left out count too.
    pub(super) fn on_strip(&self, chosen: usize) -> usize {
        let taken = self.frames.iter().enumerate().filter(|(_, f)| f.taken);
        taken.map(|(i, _)| i + 1).nth(chosen.saturating_sub(1)).unwrap_or(chosen)
    }

    /// The frames to look at again, one warning a kind, said for as long as the sheet shows the strip.
    pub(super) fn warned(&self) -> Vec<String> {
        let dusty = (!self.dusty.is_empty()).then(|| tr!("Dust not removed, too little clear film to measure. Frames: {frames}.", frames = listed(&self.dusty)));
        let short = (!self.short.is_empty()).then(|| tr!("Scan incomplete, the scanner sent only part of the frame. Frames: {frames}.", frames = listed(&self.short)));
        let soft = (!self.soft.is_empty()).then(|| tr!("Scan may be blurred, the scanner could not focus. Frames: {frames}.", frames = listed(&self.soft)));
        dusty.into_iter().chain(short).chain(soft).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looked(first: usize, across: (usize, usize)) -> Looked {
        Looked { first, last: first + 60, across, moved: 0, pressed: 0, taken: true }
    }

    #[test]
    fn strips_side_by_side_share_no_rows_and_one_alone_takes_the_preview_whole() {
        // Two strips that touch, and frames of one strip found a row apart.
        let frames = vec![looked(0, (4, 50)), looked(70, (5, 50)), looked(140, (4, 49)), looked(0, (51, 96)), looked(70, (52, 96))];
        let mut d = Desk { frames, columns: 200, rows: 100, ..Desk::default() };
        let (shown, along) = d.shown();
        assert_eq!((along, shown[3].first), (3, shown[0].first));
        assert!(shown[..3].iter().all(|f| f.top < f.bottom && shown[3..].iter().all(|g| f.bottom <= g.top)), "{shown:?}");
        // Twin: one strip, its frames found on a part of the rows, keeps the preview's whole height.
        d.frames.truncate(3);
        let (shown, along) = d.shown();
        assert!(along == 3 && shown.iter().all(|f| (f.top, f.bottom) == (0.0, 1.0)));
        // With no preview each takes its even share, one after the other.
        d.frames = vec![looked(0, (0, 0)), looked(0, (0, 0))];
        (d.columns, d.rows) = (0, 0);
        let (shown, along) = d.shown();
        assert_eq!((along, shown[0].last, shown[1].first, shown[1].last, shown[1].bottom), (2, 0.5, 0.5, 1.0, 1.0));
    }

    #[test]
    fn a_scan_or_an_eject_that_panics_still_answers() {
        let panicked = guarded(|| -> Result<bool, Error> { panic!("a driver that panics, as this check asks") });
        assert!(matches!(panicked, Err(Error::Scanner(_))));
        // Twin: one that answers is heard as it answered.
        assert!(matches!(guarded(|| Ok::<bool, Error>(true)), Ok(true)));
    }

    #[test]
    fn a_frame_out_of_focus_is_told_by_its_number_on_the_strip() {
        let mut left_out = looked(70, (0, 99));
        left_out.taken = false;
        let mut d = Desk { frames: vec![looked(0, (0, 99)), left_out, looked(140, (0, 99))], ..Desk::default() };
        d.landed(1, Dust::Removed, true, true);
        // Twin: in focus, nothing is told.
        assert_eq!((d.saved, d.warned()), (1, Vec::<String>::new()));
        d.landed(2, Dust::Removed, true, false);
        assert_eq!((d.saved, &d.soft[..]), (2, &[3][..]));
        assert!(d.dusty.is_empty() && d.short.is_empty() && d.warned().len() == 1 && d.warned()[0].contains('3'));
        // Twin: counted among the frames scanned, it would be told as the one left out.
        assert!(!d.warned()[0].contains('2'));
    }

    #[test]
    fn a_roll_let_go_is_looked_for_where_it_last_was() {
        let roll = Some(PathBuf::from("/scans/Summer"));
        let mut d = Desk { name: "Roll".into(), parent: Some(PathBuf::from("/elsewhere")), roll: roll.clone(), ..Desk::default() };
        // Twin: the name and place it was first given lead elsewhere.
        assert_ne!(d.target(), roll);
        assert_eq!(d.let_go(), roll);
        assert_eq!((&d.roll, d.target()), (&None, roll));
    }

    #[test]
    fn a_frame_moved_stays_on_the_preview() {
        let mut frame = looked(20, (0, 99));
        frame.move_to(-50, 200);
        assert_eq!(frame.moved, -20);
        frame.move_to(500, 200);
        assert_eq!(frame.moved, 119);
        // Twin: unbounded, its end would pass the film's.
        assert!(80 + 500 > 199);
    }

    #[test]
    fn colours_exposed_apart_are_colour_films_alone() {
        let mut d = Desk { metered: Metered::Separately, ..Desk::default() };
        assert!(!d.job(PathBuf::new()).holds());
        d.film = Film::BlackAndWhite;
        assert!(d.job(PathBuf::new()).holds(), "the choice hidden leaves the clear film its room");
        // Twin: the choice itself is kept for a colour film.
        d.film = Film::ColourNegative;
        assert!(d.metered == Metered::Separately && !d.job(PathBuf::new()).holds());
    }

    #[test]
    fn a_scans_folder_is_held_while_it_runs_and_followed_once_it_ended() {
        let roll = PathBuf::from("/scans/Roll");
        let run = Run { stop: Arc::default(), answer: None, thread: None };
        let mut d = Desk { roll: Some(roll), parent: Some(PathBuf::from("/scans")), run: Some(run), ..Desk::default() };
        assert!(d.saves_under("/scans/Roll") && d.saves_under("/scans"));
        assert_eq!(d.scanning(), Some((0, 0)));
        // Twins: a folder whose name only begins alike, a scan told to stop, and one ended.
        assert!(!d.saves_under("/scans/Rol") && !d.saves_under("/scans/Roll 2"));
        d.run.as_ref().unwrap().stop.store(true, Ordering::Relaxed);
        assert_eq!(d.scanning(), None);
        d.run = None;
        assert!(!d.saves_under("/scans/Roll"));
        d.follow("/scans/Rol", "/elsewhere");
        assert_eq!(d.roll, Some(PathBuf::from("/scans/Roll")));
        d.follow("/scans/Roll", "/scans/Summer");
        assert_eq!((d.roll, d.parent), (Some(PathBuf::from("/scans/Summer")), Some(PathBuf::from("/scans"))));
    }
}
