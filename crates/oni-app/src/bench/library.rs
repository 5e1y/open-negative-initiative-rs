//! `ONI_BENCH=library`: the gallery's gestures on the folder named, each timed from the hand to the gallery showing it and
//! to its row in the library index: a pick, a medal, the ONI Trash, its undo and redo, Restore, the editor and back, the
//! folder renamed and named back, the medal laid back as it was. Run it on a scratch `ONI_SUPPORT` and `ONI_CACHES`.

use super::*;
use crate::{Act, App, Library, Navigator};
use oni_library::Entry;
use oni_library::index::LibraryIndex;
use oni_library::paths;
use oni_settings::Medal;
use std::sync::mpsc::{self, Receiver};

/// How long a step may take, from the hand to its rows, before the bench gives up.
const PATIENCE: Duration = Duration::from_secs(60);
/// The folder's name while renamed.
const RENAMED: &str = "ONI bench renamed";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Pick,
    Medal,
    Trash,
    Undo,
    Redo,
    TrashShown,
    TrashPicked,
    Restore,
    Back,
    Open,
    Close,
    Rename,
    RenameBack,
    MedalBack,
}

const STEPS: [Step; 14] = [
    Step::Pick,
    Step::Medal,
    Step::Trash,
    Step::Undo,
    Step::Redo,
    Step::TrashShown,
    Step::TrashPicked,
    Step::Restore,
    Step::Back,
    Step::Open,
    Step::Close,
    Step::Rename,
    Step::RenameBack,
    Step::MedalBack,
];

/// The photo the gestures act on, its folder, its medal as found and the one laid.
struct Photo {
    path: String,
    folder: String,
    prior: Medal,
    medal: Medal,
}

impl Photo {
    fn renamed(&self) -> String {
        paths::join(&paths::parent(&self.folder), RENAMED)
    }

    fn moved(&self) -> String {
        paths::join(&self.renamed(), &paths::name(&self.path))
    }
}

fn medal_act(medal: Medal) -> Act {
    match medal {
        Medal::None => Act::MedalNone,
        Medal::Bronze => Act::MedalBronze,
        Medal::Silver => Act::MedalSilver,
        Medal::Gold => Act::MedalGold,
    }
}

/// The tile showing `path` in the gallery, as its position in the order.
fn tile(ctl: &Ctl, path: &str) -> Option<i32> {
    ctl.state.borrow().order().iter().position(|p| p == path).and_then(|i| i32::try_from(i).ok())
}

/// The tile's medal and selection as the gallery draws them.
fn drawn(w: &crate::MainWindow, at: i32) -> Option<(i32, bool)> {
    w.global::<Library>().get_tiles().iter().find(|t| t.index == at).map(|t| (t.medal, t.selected))
}

/// `item` of the navigator's menu on the row named `title`, then the row's index.
fn menu(w: &crate::MainWindow, title: &str, item: &str) -> Option<i32> {
    let n = w.global::<Navigator>();
    let at = n.get_rows().iter().position(|r| r.title == title).and_then(|i| i32::try_from(i).ok())?;
    if !n.invoke_row_menu(at) {
        return None;
    }
    let lines = n.get_menu_lines();
    let chosen = lines.iter().position(|l| l.text == item).and_then(|i| i32::try_from(i).ok())?;
    n.invoke_menu_chosen(chosen);
    Some(at)
}

fn rename(w: &crate::MainWindow, from: &str, to: &str) {
    if let Some(at) = menu(w, from, "Rename…") {
        w.global::<Navigator>().invoke_rename_committed(at, to.into());
    }
}

impl Step {
    fn gesture(self, ctl: &Rc<Ctl>, w: &crate::MainWindow, p: &Photo) {
        let lib = w.global::<Library>();
        let pick = || {
            if let Some(at) = tile(ctl, &p.path) {
                lib.invoke_tile_clicked(at, false, false);
            }
        };
        match self {
            Step::Pick | Step::TrashPicked => pick(),
            Step::Medal => ctl.act(medal_act(p.medal)),
            Step::Trash => ctl.act(Act::Remove),
            Step::Undo => ctl.act(Act::Undo),
            Step::Redo => ctl.act(Act::Redo),
            Step::TrashShown => lib.invoke_trash_row_clicked(0),
            Step::Restore => lib.invoke_trash_restore(),
            Step::Back => {
                let name = paths::name(&p.folder);
                if let Some(row) = lib.get_rows().iter().find(|r| r.title.as_str() == name) {
                    lib.invoke_row_clicked(row.index, false, false);
                }
            }
            Step::Open => {
                if !ctl.state.borrow().picked().contains(&p.path) {
                    pick();
                }
                ctl.act(Act::ToggleMode);
            }
            Step::Close => ctl.act(Act::ToggleMode),
            Step::Rename => rename(w, &paths::name(&p.folder), RENAMED),
            Step::RenameBack => rename(w, RENAMED, &paths::name(&p.folder)),
            Step::MedalBack => {
                pick();
                ctl.act(medal_act(p.prior));
            }
        }
    }

    /// Whether the window shows the gesture.
    fn shown(self, ctl: &Ctl, w: &crate::MainWindow, p: &Photo) -> bool {
        let at = tile(ctl, &p.path);
        let gallery = w.global::<App>().get_gallery();
        let s = ctl.state.borrow();
        match self {
            Step::Pick => s.picked().contains(&p.path),
            Step::Medal => at.and_then(|at| drawn(w, at)).is_some_and(|(m, _)| m == crate::library::medal_index(p.medal)),
            Step::MedalBack => at.and_then(|at| drawn(w, at)).is_some_and(|(m, _)| m == crate::library::medal_index(p.prior)),
            Step::Trash | Step::Redo | Step::Restore => at.is_none(),
            Step::Undo | Step::TrashShown => at.is_some(),
            Step::TrashPicked => at.and_then(|at| drawn(w, at)).is_some_and(|(_, picked)| picked),
            Step::Back => at.is_some() && s.shown() == Some(p.folder.as_str()),
            Step::Open => !gallery && s.open_path() == Some(p.path.as_str()),
            Step::Close => gallery,
            Step::Rename => s.read_done() && s.shown() == Some(p.renamed().as_str()),
            Step::RenameBack => s.read_done() && s.shown() == Some(p.folder.as_str()),
        }
    }

    /// The rows the step lays, read off the window.
    fn rows(self, p: &Photo) -> Vec<String> {
        match self {
            Step::TrashShown | Step::TrashPicked | Step::Back | Step::Open | Step::Close => Vec::new(),
            Step::Rename | Step::RenameBack => vec![p.path.clone(), p.moved()],
            _ => vec![p.path.clone()],
        }
    }

    /// Whether the rows read say what the step laid.
    fn landed(self, rows: &[Option<Entry>], p: &Photo) -> bool {
        let row = rows.first().and_then(Option::as_ref);
        match self {
            Step::Pick => row.is_some(),
            Step::Medal => row.is_some_and(|r| r.label == p.medal),
            Step::MedalBack => row.is_some_and(|r| r.label == p.prior),
            Step::Trash | Step::Redo => row.is_some_and(|r| r.trashed_at.is_some()),
            Step::Undo | Step::Restore => row.is_some_and(|r| r.trashed_at.is_none()),
            Step::Rename => row.is_none() && rows.get(1).is_some_and(|r| r.as_ref().is_some_and(|r| r.label == p.medal)),
            Step::RenameBack => row.is_some_and(|r| r.label == p.medal) && rows.get(1).is_some_and(Option::is_none),
            _ => true,
        }
    }
}

/// `paths`' rows read on a thread of their own, so the bench's reads are not the window's.
fn read(paths: Vec<String>) -> Receiver<Vec<Option<Entry>>> {
    let at = LibraryIndex::default_path(&crate::system::caches());
    let (answer, answered) = mpsc::channel();
    std::thread::spawn(move || {
        let rows = LibraryIndex::open(&at).map(|i| paths.iter().map(|p| i.row(p)).collect()).unwrap_or_default();
        let _ = answer.send(rows);
    });
    answered
}

/// Where the step under way stands: when the hand acted, how long the call held the window, when the window showed it,
/// and the rows asked.
struct Under {
    at: usize,
    asked: Instant,
    held: Duration,
    shown: Option<Duration>,
    reading: Option<Receiver<Vec<Option<Entry>>>>,
}

pub(super) fn library(ctl: &Rc<Ctl>, done: impl FnOnce(String) + 'static) {
    let timer = Rc::new(Timer::default());
    let done = RefCell::new(Some(done));
    let started = Instant::now();
    let drawn_frames = frame_clock(ctl);
    let photo = RefCell::new(None::<Photo>);
    let under = RefCell::new(None::<Under>);
    let told: RefCell<Vec<String>> = RefCell::default();
    let me = Rc::downgrade(ctl);
    let held = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(20), move || {
        let Some(ctl) = me.upgrade() else { return held.stop() };
        let Some(w) = ctl.window() else { return };
        let finish = |last: String| {
            held.stop();
            let mut lines = told.borrow().clone();
            lines.push(last);
            lines.push(frames_since(&drawn_frames.borrow(), started));
            lines.extend(oni_settings::waits::said());
            if let Some(done) = done.borrow_mut().take() {
                done(lines.join("\n"));
            }
        };
        if started.elapsed() > LOADING {
            return finish("library: the folder never read".into());
        }
        // The gallery on the folder's first photo, once read.
        if photo.borrow().is_none() {
            if w.global::<crate::Preparing>().get_shown() {
                return ctl.act(Act::LeaveRoll);
            }
            if !w.global::<App>().get_gallery() {
                return ctl.act(Act::ToggleMode);
            }
            let s = ctl.state.borrow();
            let (Some(first), Some(folder)) = (s.order().first(), s.shown()) else { return };
            if !s.read_done() {
                return;
            }
            *photo.borrow_mut() = Some(Photo { path: first.clone(), folder: folder.to_owned(), prior: Medal::None, medal: Medal::Gold });
            return;
        }
        let mut standing = under.borrow_mut();
        let Some(step) = standing.as_mut() else {
            let asked = Instant::now();
            STEPS[0].gesture(&ctl, &w, photo.borrow().as_ref().unwrap_or_else(|| unreachable!()));
            *standing = Some(Under { at: 0, asked, held: asked.elapsed(), shown: None, reading: None });
            return;
        };
        let name = STEPS[step.at];
        if step.asked.elapsed() > PATIENCE {
            drop(standing);
            return finish(format!("library: {name:?} stuck"));
        }
        let mut p = photo.borrow_mut();
        let Some(p) = p.as_mut() else { return };
        if step.shown.is_none() && name.shown(&ctl, &w, p) {
            step.shown = Some(step.asked.elapsed());
        }
        let Some(shown) = step.shown else { return };
        let rows = name.rows(p);
        let landed = if rows.is_empty() {
            true
        } else {
            match step.reading.as_ref().map(Receiver::try_recv) {
                None => {
                    step.reading = Some(read(rows));
                    false
                }
                Some(Ok(read)) => {
                    step.reading = None;
                    if name == Step::Pick {
                        p.prior = read.first().and_then(Option::as_ref).map_or(Medal::None, |r| r.label);
                        p.medal = if p.prior == Medal::Gold { Medal::Silver } else { Medal::Gold };
                    }
                    name.landed(&read, p)
                }
                Some(Err(_)) => false,
            }
        };
        if !landed {
            return;
        }
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let row = if name.rows(p).is_empty() { String::new() } else { format!(", its rows in {:.0} ms", ms(step.asked.elapsed())) };
        told.borrow_mut().push(format!("library {name:?}: the call held the window {:.1} ms, shown in {:.0} ms{row}", ms(step.held), ms(shown)));
        let next = step.at + 1;
        if next == STEPS.len() {
            drop(standing);
            return finish("library: every gesture landed".into());
        }
        let asked = Instant::now();
        STEPS[next].gesture(&ctl, &w, p);
        *step = Under { at: next, asked, held: asked.elapsed(), shown: None, reading: None };
    });
}
