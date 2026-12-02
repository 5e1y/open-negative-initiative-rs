//! Film scanned: the strip looked over before any scan, only the frames chosen scanned where they were moved,
//! each landing in a roll its next strips join at the first one's exposure; a scan stopped leaves no folder.

use i_slint_backend_testing::AccessibleRole;
use oni_app::{Act, ScanStage, Scanning};
use oni_coolscan::{Area, Choice, Dust, Error, Event, Exposure, Film, Job, Metered, Place, Preview, Review, Scanners, Strip, file};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::common;

/// The sheet's warnings, one a line, read as one text.
trait Warned {
    fn get_warning(&self) -> String;
}

impl Warned for oni_app::Scanning<'_> {
    fn get_warning(&self) -> String {
        use slint::Model;
        self.get_warnings().iter().map(|w| w.to_string()).collect::<Vec<_>>().join(" ")
    }
}

const EXPOSURE: Exposure = Exposure { red: Some(900), green: Some(800), blue: Some(700), infrared: Some(70) };
const SCANNER: &str = "Nikon LS-5000 ED";
const COLUMNS: usize = 300;
/// The smallest window the app takes.
pub(crate) const SMALLEST: (u32, u32) = (1100, 680);
/// A sheet's padding under its keys and the window's room under it: a key lower than both is on a sheet that scrolls.
pub(crate) const FOOT: f32 = 52.0;

/// A scan asked: its job, the exposure its roll was begun at, and the frames chosen.
type Asked = (Job, Option<Exposure>, Option<Vec<Choice>>);

/// Three frames a strip, the first out of focus; what each scan was asked is kept.
#[derive(Default)]
pub(crate) struct Simulated {
    asked: Mutex<Vec<Asked>>,
    /// Held by a check: each frame then waits for its turn.
    pub(crate) turns: Mutex<Option<std::sync::mpsc::Receiver<()>>>,
    ejected: std::sync::atomic::AtomicUsize,
}

impl Scanners for Simulated {
    fn list(&self) -> Vec<String> {
        vec![SCANNER.into()]
    }

    fn scan(&self, job: &Job, stop: &AtomicBool, review: Review, on: &mut dyn FnMut(Event)) -> Result<(), Error> {
        // As the driver does, before any pass: the roll's own exposure, else its own metering.
        let earlier = file::earlier(job, SCANNER)?;
        on(Event::FindingFrames { fraction: 0.5 });
        on(Event::Depth(12));
        let places = (0..3).map(|i| Place { first: 10 + i * 95, last: 95 + i * 95, across: (0, 39) }).collect();
        let pixels = (0..COLUMNS * 40).map(|i| if (i % COLUMNS + 5) % 95 < 8 { [235, 170, 120] } else { [120, 70, 45] }).collect();
        let choices = review(Strip { preview: Some(Preview { width: COLUMNS, height: 40, pixels }), places, frames: 3 });
        self.asked.lock().unwrap().push((job.clone(), earlier, choices.clone()));
        let choices = choices.ok_or(Error::Cancelled)?;
        on(if earlier.is_some() { Event::Kept } else { Event::Metered(EXPOSURE) });
        let shot = file::Shot { scanner: SCANNER.into(), film: job.film, metered: job.metered, exposure: earlier.unwrap_or(EXPOSURE) };
        let mut number = file::next(&job.folder, &job.name);
        for i in 0..choices.len() {
            on(Event::Scanning { frame: i + 1, fraction: 0.25 });
            if let Some(turns) = self.turns.lock().unwrap().as_ref() {
                let _ = turns.recv();
            }
            if stop.load(Ordering::Relaxed) {
                return Err(Error::Cancelled);
            }
            on(Event::Scanning { frame: i + 1, fraction: 0.5 });
            let plane: Vec<u16> = (0..96 * 64).map(|p| 8000 + (p % 96) as u16 * 400).collect();
            let frame = file::Frame { planes: [&plane, &plane, &plane], width: 96, height: 64, stride: 96, dpi: 4000 };
            let (path, taken) = file::add(&job.folder, &job.name, number, &frame, &shot).map_err(Error::Disk)?;
            number = taken + 1;
            on(Event::Saved { frame: i + 1, path, dust: if i == 0 { Dust::Removed } else { Dust::Failed }, whole: true, focused: i > 0 });
        }
        Ok(())
    }

    fn eject(&self, _: usize) -> Result<bool, Error> {
        self.ejected.fetch_add(1, Ordering::Relaxed);
        Ok(true)
    }
}

pub(crate) fn a_strip_is_looked_over_then_scanned_into_a_roll_its_next_strips_join() {
    let root = common::Root::new("scanning");
    let home = root.join("Scans");
    common::graded_tiff(&home.join("Old.tif"), 96, 64, 0.7);
    let scanner = Arc::new(Simulated::default());
    let simulated = scanner.clone();
    let Some(app) = common::launch(root).with(move |o| o.scanners = simulated).size(SMALLEST.0, SMALLEST.1).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let s = w.global::<Scanning>();
    let limit = Duration::from_secs(60);
    shell.open_folder(&home);
    rig.until("the folder read", limit, || ctl.state.borrow().read_done());

    // From the bar's own key, shown whole in the smallest window: no menu to know of.
    let key = common::placed(w, AccessibleRole::Button, "SCAN FILM…").into_iter().chain(common::keys_named(w, "Scan film on")).next().expect("the bar's scan key");
    assert!(key.x >= 0.0 && key.x + key.width <= SMALLEST.0 as f32, "{key:?}");
    common::click(rig, w, key.middle());
    rig.until("the scanner found", limit, || s.get_scanners().row_count() == 1 && !s.get_looking());
    assert!(s.get_shown() && s.get_stage() == ScanStage::Setup);
    assert!(s.get_remove_dust() && s.get_cleans(), "infrared cleans colour film at rest");
    s.invoke_film_picked(1);
    assert!(!s.get_cleans(), "silver stops infrared");
    s.invoke_film_picked(0);
    assert!(s.get_cleans() && s.get_remove_dust(), "colour film takes its infrared back");
    s.invoke_named("a/b".into());
    assert!(!s.get_ready(), "a name no folder takes scans nothing");
    s.invoke_named("Roll".into());
    assert!(s.get_ready());
    rig.settle();
    rig.shot("scan-setup");
    // Film an earlier session left in comes out from the first screen, where no scan starts meanwhile; twin: the
    // scans below start once it is out.
    s.set_ejecting(true);
    s.invoke_started();
    assert!(s.get_stage() == ScanStage::Setup && scanner.asked.lock().unwrap().is_empty());
    s.set_ejecting(false);
    common::click(rig, w, common::the(w, AccessibleRole::Button, "Eject Film").middle());
    rig.until("the film out", limit, || !s.get_ejecting() && s.get_message() == "The film is out.");
    assert!(scanner.ejected.load(Ordering::Relaxed) == 1 && s.get_stage() == ScanStage::Setup);
    rig.settle();
    rig.shot("scan-ejected");
    // Its answer goes with the scanner it was about; the menu's last line looks for them again, no scan meanwhile.
    s.invoke_scanner_picked(0);
    assert!(s.get_message().is_empty());
    let entries: Vec<_> = s.get_scanner_entries().iter().collect();
    assert_eq!(entries, [SCANNER, "Look Again"]);
    s.invoke_refreshed();
    s.invoke_started();
    assert!(s.get_looking() && s.get_stage() == ScanStage::Setup && scanner.asked.lock().unwrap().is_empty());
    rig.until("the scanner found once more", limit, || !s.get_looking());
    // The sheet shows whole in the smallest window; twin: keys at the foot of the sheet's room, its padding cut.
    let shown = |key: &common::Placed| key.y >= 0.0 && key.y + key.height <= SMALLEST.1 as f32 - FOOT;
    let find = common::the(w, AccessibleRole::Button, "Find Frames");
    assert!(shown(&find), "{find:?}");
    assert!(!shown(&common::Placed { y: 651.0 - find.height, ..find }));
    // With no scanner, its longest word, Windows' own, shown too.
    let (missing, found) = (s.get_missing(), s.get_scanners());
    s.set_scanners(slint::ModelRc::default());
    s.set_missing("Connect a scanner and switch it on, quit any other scanning software, then look again. A USB scanner needs the WinUSB driver, which Zadig installs.".into());
    rig.settle();
    rig.shot("scan-missing");
    let find = common::the(w, AccessibleRole::Button, "Find Frames");
    assert!(shown(&find), "{find:?}");
    assert!(!common::placed(w, AccessibleRole::Button, "Look Again").is_empty());
    s.set_missing(missing);
    s.set_scanners(found);

    // Stopped over its frames: nothing scanned, no folder made.
    let roll = home.join("Roll");
    s.invoke_started();
    rig.until("the first look", limit, || s.get_stage() == ScanStage::Review);
    s.invoke_stopped();
    rig.until("the stop", limit, || s.get_stage() == ScanStage::Failed);
    assert!(scanner.asked.lock().unwrap()[0].2.is_none() && !roll.exists());

    // Tried again, the scanner is looked for anew, and nothing starts before it is found; twin: then it does.
    s.invoke_again();
    s.invoke_started();
    assert!(s.get_looking() && s.get_stage() == ScanStage::Setup);
    rig.until("the scanner found anew", limit, || s.get_ready() && !s.get_looking());
    s.invoke_started();
    rig.until("the frames", limit, || s.get_stage() == ScanStage::Review);
    assert_eq!((s.get_frames().row_count(), s.get_taken()), (3, 3));
    assert!(!roll.exists(), "no folder before its frames are chosen");
    rig.settle();
    // Every key lies within the sheet, whose right edge the commit stands on; twin: one past it does not.
    let commit = common::keys_named(w, "Scan 3 ")[0];
    let within = |at: &common::Placed| shown(at) && at.x + at.width <= commit.x + commit.width + 0.5;
    // The whole strip first, where a drag moves no frame; a press goes to its frame, the sheet holding still.
    let small = common::the(w, AccessibleRole::Button, "Frame 2");
    assert!(["Frame 1", "Frame 3"].iter().all(|f| common::placed(w, AccessibleRole::Button, f).len() == 1) && small.width < 400.0, "{small:?}");
    assert!(common::placed(w, AccessibleRole::Button, "Move Left").is_empty());
    let middle = LogicalPosition::new(small.middle().0, small.middle().1);
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: middle });
    rig.window.dispatch_event(WindowEvent::PointerPressed { position: middle, button: PointerEventButton::Left });
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(middle.x + 30.0, middle.y) });
    rig.pump();
    let pressed = common::the(w, AccessibleRole::Button, "Frame 2");
    assert!((pressed.x - small.x).abs() < 1.0, "the whole strip's frame moved: {small:?} {pressed:?}");
    rig.window.dispatch_event(WindowEvent::PointerReleased { position: middle, button: PointerEventButton::Left });
    rig.settle();
    rig.shot("scan-zoomed");
    let still = common::keys_named(w, "Scan 3 ")[0];
    assert!((still.y - commit.y).abs() < 1.0, "the sheet moved as the frame came: {commit:?} {still:?}");
    for key in ["Previous", "Next", "Show All Frames", "Move Left", "Move Right"] {
        let at = common::the(w, AccessibleRole::Button, key);
        assert!(within(&at), "{key}: {at:?}, {commit:?}");
    }
    assert!(within(&commit) && !within(&common::Placed { x: commit.x + 2.0, ..commit }));
    // A frame is large enough to place by eye, the one pressed in the middle of the film.
    assert_eq!(s.get_selected(), 1);
    let (film, second) = (common::the(w, AccessibleRole::List, "Frames"), common::the(w, AccessibleRole::Button, "Frame 2"));
    assert!(second.width >= 400.0 && second.height >= 60.0, "{second:?}");
    assert!((second.middle().0 - film.middle().0).abs() < 2.0, "{second:?} {film:?}");
    // The third frame pressed at its edge and dragged four columns back, told from where it was pressed however
    // many moves it takes; the film never slides under the hand, and lays the frame in its middle once let go.
    let third = common::the(w, AccessibleRole::Button, "Frame 3");
    let column = third.width / 85.0;
    let (x, y) = (third.x + 40.0, third.middle().1);
    assert!(x < film.x + film.width, "the third frame's edge shows: {third:?} {film:?}");
    let at = |columns: f32| LogicalPosition::new(x + columns * column, y);
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: at(0.0) });
    rig.window.dispatch_event(WindowEvent::PointerPressed { position: at(0.0), button: PointerEventButton::Left });
    rig.settle();
    let held = common::the(w, AccessibleRole::Button, "Frame 3");
    assert!((held.x - third.x).abs() < 1.0, "the film slid under the hand: {third:?} {held:?}");
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: at(-2.0) });
    rig.pump();
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: at(-4.0) });
    rig.pump();
    rig.window.dispatch_event(WindowEvent::PointerReleased { position: at(-4.0), button: PointerEventButton::Left });
    rig.pump();
    assert_eq!(s.get_selected(), 2, "a press selects its frame");
    rig.settle();
    let after = common::the(w, AccessibleRole::Button, "Frame 3");
    assert!(after.x < held.x - 100.0 && after.x + after.width <= film.x + film.width + 1.0, "let go, the film shows it whole: {after:?}");
    // The keyboard on the strip: Shift and an arrow move the frame, an arrow alone selects, Space leaves out.
    let tab: slint::SharedString = Key::Tab.into();
    for _ in 0..20 {
        if common::focused_label(w) == "Frames" {
            break;
        }
        rig.key(&tab);
        rig.pump();
    }
    assert_eq!(common::focused_label(w), "Frames", "Tab reaches the strip");
    let left: slint::SharedString = Key::LeftArrow.into();
    rig.chord(Key::Shift, &left);
    rig.key(&left);
    rig.pump();
    assert_eq!(s.get_selected(), 1);
    rig.key(" ");
    rig.pump();
    assert_eq!(s.get_taken(), 2);
    rig.settle();
    rig.shot("scan-review");
    s.invoke_reviewed();
    rig.until("the strip scanned", limit, || s.get_stage() == ScanStage::Finished);
    {
        let asked = scanner.asked.lock().unwrap();
        let (job, earlier, choices) = &asked[1];
        assert_eq!(choices.as_deref(), Some(&[Choice { frame: 0, moved: 0 }, Choice { frame: 2, moved: -5 }][..]));
        assert_eq!((job.film, job.metered, job.area, *earlier), (Film::ColourNegative, Metered::Together, Area::Whole, None));
        assert!(job.infrared());
    }
    assert!(roll.join("Roll 01.tif").exists() && roll.join("Roll 02.tif").exists() && !roll.join("Roll 03.tif").exists());
    assert!(oni_library::folders::roll(&common::spelt(&roll)).is_some(), "the scans' folder is a roll");
    assert!(s.get_warning().contains('3'), "the frame left dusty is said");
    // Twin: counted among the frames scanned, it would be told as the second, which was left out.
    assert!(!s.get_warning().contains('2'));
    // Out of focus, the first alone is told; twin: the other, in focus, is not.
    assert!(s.get_warning().ends_with("could not focus. Frames: 1."), "{}", s.get_warning());
    // One warning a line: the dust and the focus apart.
    assert_eq!(slint::Model::row_count(&s.get_warnings()), 2);
    rig.until("the scans listed", limit, || ctl.state.borrow().read_done() && ctl.state.borrow().order().len() == 2);
    // Its first scan saved, the sheet left: the key brings it back on the strip's end.
    assert!(!s.get_shown());
    ctl.act(Act::ScanFilm);
    assert!(s.get_shown() && s.get_stage() == ScanStage::Finished);
    rig.settle();
    rig.shot("scan-finished");

    // The next strip joins the roll at its exposure, numbered on.
    s.invoke_again();
    assert!(s.get_continuing());
    s.invoke_started();
    rig.until("the next strip's frames", limit, || s.get_stage() == ScanStage::Review);
    assert!(s.get_warning().is_empty(), "the strip before is told no more");
    s.invoke_reviewed();
    rig.until("the next strip scanned", limit, || s.get_stage() == ScanStage::Finished);
    assert!(s.get_warning().ends_with("could not focus. Frames: 1."), "its own frame alone: {}", s.get_warning());
    {
        let asked = scanner.asked.lock().unwrap();
        assert_eq!((asked[2].1, &asked[2].0.folder), (Some(EXPOSURE), &asked[1].0.folder));
    }
    rig.until("every scan listed", limit, || ctl.state.borrow().read_done() && ctl.state.borrow().order().len() == 5);
    assert!(roll.join("Roll 05.tif").exists());
    ctl.act(Act::ScanFilm);
    s.invoke_closed();
    assert!(!s.get_shown());

    // Twin: a new roll is metered afresh, beside the one just scanned and never inside it.
    ctl.act(Act::ScanFilm);
    rig.until("the scanner found again", limit, || s.get_scanners().row_count() == 1 && !s.get_looking());
    assert!(!s.get_continuing());
    s.invoke_named("Next".into());
    s.invoke_started();
    rig.until("the new roll's frames", limit, || s.get_stage() == ScanStage::Review);
    s.invoke_stopped();
    rig.until("its stop", limit, || s.get_stage() == ScanStage::Failed);
    assert_eq!(scanner.asked.lock().unwrap()[3].1, None);
    assert_eq!(common::spelt(std::path::Path::new(s.get_folder_path().as_str())), common::spelt(&home));

    // The first roll's name again, as after a restart: its scans are joined and numbered on, at its exposure and on
    // its film, whatever the sheet last held. Twin: the new roll's name above joined nothing.
    s.invoke_closed();
    ctl.act(Act::ScanFilm);
    rig.until("the scanner found for the first roll", limit, || s.get_scanners().row_count() == 1 && !s.get_looking());
    s.invoke_named("Elsewhere".into());
    rig.settle();
    assert!(!s.get_joins());
    s.invoke_film_picked(1);
    s.invoke_named("Roll".into());
    rig.until("the roll known", limit, || s.get_joins());
    assert_eq!(s.get_film(), 0, "the film its scans were scanned as");
    rig.settle();
    rig.shot("scan-joins");
    s.invoke_started();
    rig.until("the joined strip's frames", limit, || s.get_stage() == ScanStage::Review);
    s.invoke_reviewed();
    rig.until("the joined strip scanned", limit, || s.get_stage() == ScanStage::Finished);
    assert!(roll.join("Roll 06.tif").exists() && roll.join("Roll 08.tif").exists() && !home.join("Roll 2").exists());
    assert_eq!(scanner.asked.lock().unwrap()[4].1, Some(EXPOSURE), "the roll's exposure, off its scans");

    // A scan stopped before any was saved leaves a folder that was there, empty or not.
    let empty = home.join("Empty");
    std::fs::create_dir(&empty).unwrap();
    let (turn, turns) = std::sync::mpsc::channel();
    *scanner.turns.lock().unwrap() = Some(turns);
    ctl.act(Act::ScanFilm);
    s.invoke_closed();
    ctl.act(Act::ScanFilm);
    rig.until("the scanner found for the empty folder", limit, || s.get_scanners().row_count() == 1 && !s.get_looking());
    s.invoke_named("Empty".into());
    rig.until("the empty folder known", limit, || s.get_joins());
    s.invoke_started();
    rig.until("its frames", limit, || s.get_stage() == ScanStage::Review);
    s.invoke_reviewed();
    rig.until("its first scan", limit, || s.get_message().contains("frame 1"));
    let marked = || oni_library::folders::roll(&common::spelt(&empty)).is_some();
    assert!(marked(), "twin: a roll while its first frame is scanned");
    s.invoke_stopped();
    turn.send(()).unwrap();
    rig.until("its stop", limit, || s.get_stage() == ScanStage::Failed);
    assert!(empty.is_dir() && !marked(), "the folder stays, the mark laid on it goes");
    // A mark it already had is its own, whatever the scan saves.
    let film = oni_settings::Film::new("Empty");
    oni_library::folders::set_roll(Some(&film), &common::spelt(&empty)).unwrap();
    s.invoke_again();
    rig.until("the scanner found for the marked folder", limit, || s.get_ready() && !s.get_looking() && s.get_joins());
    assert!(!s.get_continuing());
    s.invoke_started();
    rig.until("its frames again", limit, || s.get_stage() == ScanStage::Review);
    s.invoke_reviewed();
    rig.until("its first scan again", limit, || s.get_message().contains("frame 1"));
    s.invoke_stopped();
    turn.send(()).unwrap();
    rig.until("its second stop", limit, || s.get_stage() == ScanStage::Failed);
    assert_eq!(oni_library::folders::roll(&common::spelt(&empty)).map(|f| f.id), Some(film.id));
}
