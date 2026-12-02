//! The scan sheet in each of its states: every one whole in the smallest window, its help cards beside it, and a
//! long roll's frame kept in view.

use i_slint_backend_testing::AccessibleRole;
use oni_app::{Act, ScanStage, Scanning};
use oni_coolscan::{Error, Event, Job, Review, Scanners};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, LogicalPosition, Model};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use crate::common;
use crate::scanning::{FOOT, SMALLEST};

/// The sheet's right edge: its commit's, then its padding.
fn sheet_right(w: &oni_app::MainWindow) -> f32 {
    let at = common::the(w, AccessibleRole::Button, "Find Frames");
    at.x + at.width + 24.0
}

/// Each state whole in the smallest window, and a roll of 36 frames sliding under the sheet's width.
pub(crate) fn every_state_of_the_scan_sheet_shows_whole_and_a_long_roll_keeps_its_frame_in_view() {
    let Some(app) = common::launch(common::Root::new("scan-states")).size(SMALLEST.0, SMALLEST.1).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let w = &shell.window;
    let s = w.global::<Scanning>();
    shell.ctl.act(Act::ScanFilm);
    rig.until("no scanner found", Duration::from_secs(60), || !s.get_looking() && !s.get_missing().is_empty());
    assert!(!s.get_ready(), "nothing to scan with");
    let there = |key: &str| !common::placed(w, AccessibleRole::Button, key).is_empty();
    assert!(there("Look Again") && !there("Eject Film"), "nothing to eject from");
    let whole = |key: &str| {
        let at = common::the(w, AccessibleRole::Button, key);
        assert!(at.y >= 0.0 && at.y + at.height <= SMALLEST.1 as f32 - FOOT, "{key}: {at:?}");
    };
    let strip = |frames: usize, pictured: bool| {
        let (width, height) = (frames * 75, 70);
        let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(width as u32, height);
        for (i, p) in pixels.make_mut_slice().iter_mut().enumerate() {
            let gap = i % width % 75 < 4;
            *p = if gap { slint::Rgba8Pixel::new(245, 190, 140, 255) } else { slint::Rgba8Pixel::new(150, 90, 60, 255) };
        }
        s.set_preview(if pictured { slint::Image::from_rgba8(pixels) } else { slint::Image::default() });
        let frame = |i: usize| oni_app::ScanFrame { first: i as f32 / frames as f32, last: (i + 1) as f32 / frames as f32, top: 0.0, bottom: 1.0, taken: i != 1 };
        s.set_along(frames as i32);
        s.set_selected(0);
        s.set_frames(slint::ModelRc::new(slint::VecModel::from_iter((0..frames).map(frame))));
        s.set_taken(frames as i32 - 1);
        s.set_message("".into());
        s.set_stage(ScanStage::Review);
        rig.settle();
    };
    for (frames, pictured, name) in [(6, true, "scan-six"), (12, false, "scan-unpictured"), (36, true, "scan-roll")] {
        strip(frames, pictured);
        rig.shot(name);
        let commit = common::keys_named(w, &format!("Scan {} ", frames - 1));
        assert!(commit.len() == 1 && commit[0].y + commit[0].height <= SMALLEST.1 as f32 - FOOT, "the commit counts the frames taken: {commit:?}");
        assert_eq!(common::placed(w, AccessibleRole::Button, "Adjust This Frame").len(), usize::from(pictured), "only a preview tells where to move");
    }
    // The roll's last frame selected comes into view, the first slid away; twin: the first selected brings it back.
    let sheet = common::the(w, AccessibleRole::List, "Frames");
    let inside = |label: &str| common::placed(w, AccessibleRole::Button, label).iter().any(|f| f.x >= sheet.x - 1.0 && f.x + f.width <= sheet.x + sheet.width + 1.0);
    assert!(inside("Frame 1") && !inside("Frame 36"));
    s.invoke_frame_selected(35);
    rig.settle();
    rig.shot("scan-roll-end");
    assert!(inside("Frame 36") && !inside("Frame 1"));
    s.invoke_frame_selected(0);
    rig.settle();
    assert!(inside("Frame 1") && !inside("Frame 36"));

    // Two strips side by side: a frame lies beside the other strip's, over none of it, small or large; a press goes
    // to the one under it. Twin: they stand at the same place along the film, so their rows alone part them.
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(300, 160);
    for (i, p) in pixels.make_mut_slice().iter_mut().enumerate() {
        let gap = i % 300 % 75 < 4 || (76..84).contains(&(i / 300));
        *p = if gap { slint::Rgba8Pixel::new(245, 190, 140, 255) } else { slint::Rgba8Pixel::new(150, 90, 60, 255) };
    }
    s.set_preview(slint::Image::from_rgba8(pixels));
    let frame = |i: usize| {
        let (at, top) = ((i % 4) as f32 / 4.0, if i < 4 { 0.0 } else { 0.525 });
        oni_app::ScanFrame { first: at, last: at + 0.25, top, bottom: top + 0.475, taken: true }
    };
    let strips = || {
        s.set_frames(slint::ModelRc::new(slint::VecModel::from_iter((0..8).map(frame))));
        s.set_along(4);
        s.set_taken(8);
        rig.settle();
    };
    strips();
    rig.shot("scan-strips");
    let apart = || {
        let (one, five) = (common::the(w, AccessibleRole::Button, "Frame 1"), common::the(w, AccessibleRole::Button, "Frame 5"));
        assert!((one.x - five.x).abs() < 1.0 && one.height > 40.0 && one.y + one.height <= five.y, "{one:?} {five:?}");
        five
    };
    common::click(rig, w, apart().middle());
    rig.settle();
    assert_eq!(s.get_selected(), 4);
    // A press publishes the frames of the scan under way, none in this check: they are laid again, then shown large.
    strips();
    common::click(rig, w, common::the(w, AccessibleRole::Button, "Adjust This Frame").middle());
    rig.settle();
    rig.shot("scan-strips-zoomed");
    assert!(there("Show All Frames"), "shown large");
    let large = apart();
    let commit = &common::keys_named(w, "Scan 8 ")[0];
    assert!(commit.y + commit.height <= SMALLEST.1 as f32 - FOOT && large.width <= sheet.width, "{commit:?} {large:?}");

    s.set_message("Scanning frame 3 of 6".into());
    s.set_fraction(0.4);
    s.set_saved(0);
    s.set_stage(ScanStage::Working);
    rig.settle();
    rig.shot("scan-working");
    whole("Stop");
    // Nothing to leave for before the first frame is saved, when the sheet goes by itself; twin: brought back after it.
    assert!(common::placed(w, AccessibleRole::Button, "Continue in Background").is_empty());
    s.set_saved(2);
    rig.settle();
    rig.shot("scan-working-saved");
    whole("Stop");
    whole("Continue in Background");
    s.set_message("2 scans were saved. The scanner could not go on: “The adapter is ejected”.".into());
    let warnings = [
        "Dust not removed, too little clear film to measure. Frames: 2, 4.",
        "Scan incomplete, the scanner sent only part of the frame. Frames: 5.",
        "Scan may be blurred, the scanner could not focus. Frames: 2, 5.",
    ];
    s.set_warnings(slint::ModelRc::new(slint::VecModel::from(warnings.map(slint::SharedString::from).to_vec())));
    s.set_stage(ScanStage::Failed);
    rig.settle();
    rig.shot("scan-failed");
    whole("Try Again");
    s.set_stage(ScanStage::Setup);
    s.invoke_film_picked(1);
    rig.settle();
    rig.shot("scan-bw");
    whole("Find Frames");
    // Colours exposed apart are a colour film's alone, the area beside that choice staying where it is.
    let exposure = || common::placed(w, AccessibleRole::Button, "Help on Colour exposure");
    let area = common::the(w, AccessibleRole::Button, "Help on Scanned area");
    assert!(exposure().is_empty());
    s.invoke_film_picked(0);
    rig.settle();
    let beside = common::the(w, AccessibleRole::Button, "Help on Scanned area");
    assert!(exposure().len() == 1 && (beside.x - area.x).abs() < 1.0, "{area:?} {beside:?}");
    // A mark's card stands beside the sheet and level with its mark, over the shade a sheet lays on the window, still
    // open once the hand has rested. Twin: what that shade covers there before the card is dim.
    for mark in ["Help on Colour exposure", "Help on Scanned area", "Help on Remove dust and scratches with infrared"] {
        rig.window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(4.0, 400.0) });
        rig.settle();
        let (width, before) = rig.drawn();
        let key = common::the(w, AccessibleRole::Button, mark);
        let (x, y) = key.middle();
        rig.window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
        rig.settle();
        rig.shot(&format!("scan-{}", mark.to_lowercase().replace(' ', "-")));
        let card = common::the(w, AccessibleRole::Groupbox, mark);
        assert!(card.x >= sheet_right(w) && card.x + card.width <= SMALLEST.0 as f32, "{mark}: {card:?}, the sheet ends at {}", sheet_right(w));
        assert!(card.y <= key.y + key.height && card.y + card.height > key.y, "{mark} level with its card: {card:?} {key:?}");
        let (_, after) = rig.drawn();
        let brightest = |drawn: &[slint::platform::software_renderer::Rgb565Pixel]| {
            let rows = card.y as usize..(card.y + card.height) as usize;
            rows.flat_map(|y| (card.x as usize..(card.x + card.width) as usize).map(move |x| y * width + x)).map(|i| (drawn[i].0 >> 5) & 63).max()
        };
        let (lit, dim) = (brightest(&after), brightest(&before));
        assert!(lit >= Some(50) && dim < Some(40), "{mark}: its words at full light, {lit:?} of 63, against {dim:?} under the shade");
    }
    // With a scanner there, on black and white film and with its film's answer, the tallest first screen.
    let none = s.get_scanners();
    let missing = s.get_missing();
    s.set_scanners(slint::ModelRc::new(slint::VecModel::from_iter(["LS-40 ED".into()])));
    s.set_missing("".into());
    s.set_message("This holder is taken out by hand.".into());
    s.invoke_film_picked(1);
    rig.settle();
    rig.shot("scan-eject");
    whole("Find Frames");
    whole("Eject Film");
    s.set_message("The scanner could not go on: “The adapter is ejected”.".into());
    s.set_refused(true);
    rig.settle();
    rig.shot("scan-eject-refused");
    whole("Find Frames");
    // The tallest the first screen gets: a roll that exists, whose folder is chosen, under that same refusal.
    s.set_folder("Scans".into());
    s.set_joins(true);
    rig.settle();
    rig.shot("scan-joins-tallest");
    whole("Find Frames");
    s.set_joins(false);
    s.set_folder("".into());
    s.set_refused(false);
    assert!(!there("Look Again"), "one key, so the longest words keep one row");
    s.set_message("".into());
    s.set_missing(missing);
    s.set_scanners(none);
    rig.settle();
    // Two fields side by side are as wide as each other whatever they say; twin: a longer word moves neither.
    let pickers = |value: &str| (common::the(w, AccessibleRole::Button, value), common::the(w, AccessibleRole::Button, "As the holder says"));
    let (scanner, format) = pickers("No scanner found");
    assert!((scanner.width - format.width).abs() < 1.0, "{scanner:?} {format:?}");
    let long = "Nikon LS-9000 ED (a name far longer than half of the sheet is wide)";
    s.set_scanners(slint::ModelRc::new(slint::VecModel::from_iter([long.into()])));
    rig.settle();
    let (named, beside) = pickers(long);
    assert!((named.width - scanner.width).abs() < 1.0 && (beside.x - format.x).abs() < 1.0, "{named:?} {beside:?}");
}

/// Each look is counted and waits for its turn, which says whether it answers or panics.
struct Looks {
    asked: AtomicUsize,
    turns: Mutex<Receiver<bool>>,
}

impl Scanners for Looks {
    fn list(&self) -> Vec<String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let answers = self.turns.lock().unwrap_or_else(PoisonError::into_inner).recv().unwrap_or(true);
        assert!(answers, "a driver that panics, as this check asks");
        vec!["LS-40 ED".into()]
    }

    fn scan(&self, _: &Job, _: &AtomicBool, _: Review, _: &mut dyn FnMut(Event)) -> Result<(), Error> {
        Err(Error::Gone)
    }

    fn eject(&self, _: usize) -> Result<bool, Error> {
        Err(Error::Gone)
    }
}

pub(crate) fn scanners_are_looked_for_once_at_a_time_and_a_look_that_panics_still_answers() {
    let (turn, turns) = std::sync::mpsc::channel();
    let looks = Arc::new(Looks { asked: AtomicUsize::new(0), turns: Mutex::new(turns) });
    let scanners = looks.clone();
    let Some(app) = common::launch(common::Root::new("scan-looks")).with(move |o| o.scanners = scanners).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let s = shell.window.global::<Scanning>();
    let (asked, limit) = (|| looks.asked.load(Ordering::SeqCst), Duration::from_secs(30));
    shell.ctl.act(Act::ScanFilm);
    rig.until("the first look", limit, || asked() == 1);
    // Asked again while it waits, the sheet drops what it said and starts no other look, opened anew included.
    s.set_message("before".into());
    s.set_missing("before".into());
    s.invoke_refreshed();
    assert!(s.get_message().is_empty() && s.get_missing().is_empty());
    s.invoke_closed();
    shell.ctl.act(Act::ScanFilm);
    rig.settle();
    assert!(asked() == 1 && s.get_looking(), "one look at a time");
    turn.send(true).unwrap();
    rig.until("its answer", limit, || !s.get_looking());
    assert!(s.get_scanners().row_count() == 1 && s.get_missing().is_empty());
    // Twin: once it answered, another starts; that one panics, and the sheet says none was found.
    s.invoke_refreshed();
    rig.until("the second look", limit, || asked() == 2);
    turn.send(false).unwrap();
    rig.until("an answer still", limit, || !s.get_looking());
    assert!(s.get_scanners().row_count() == 0 && !s.get_missing().is_empty());
    s.invoke_refreshed();
    turn.send(true).unwrap();
    rig.until("the scanner found again", limit, || !s.get_looking() && s.get_scanners().row_count() == 1);
    assert_eq!(asked(), 3);
}
