//! A scan that saves nothing takes back the roll it made, on its own thread, so a quit that runs nothing else leaves
//! none; a roll someone else marked stays, one gone between two strips is made anew, and a launch on one gone opens.

use oni_app::preferences::{OPENED_FOLDER, Preferences};
use oni_app::{Act, ScanStage, Scanning};
use oni_library::folders;
use oni_settings::Film;
use slint::ComponentHandle;
use std::sync::Arc;
use std::time::Duration;

use crate::common;
use crate::scanning::Simulated;

const LIMIT: Duration = Duration::from_secs(60);

pub(crate) fn a_scan_that_saves_nothing_takes_its_own_roll_back_even_as_the_app_quits() {
    let root = common::Root::new("scan-undone");
    let home = root.scans();
    common::graded_tiff(&home.join("Old.tif"), 96, 64, 0.7);
    let scanner = Arc::new(Simulated::default());
    let (turn, turns) = std::sync::mpsc::channel();
    *scanner.turns.lock().unwrap() = Some(turns);
    let Some(app) = common::launch(root).with(move |o| o.scanners = scanner).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let s = shell.window.global::<Scanning>();
    app.read(&home);
    let ready = || rig.until("the scanner found", LIMIT, || s.get_ready() && !s.get_looking());
    let sheet = |name: &str| {
        ctl.act(Act::ScanFilm);
        s.invoke_named(name.into());
        ready();
    };
    let begun = || {
        s.invoke_started();
        rig.until("the frames", LIMIT, || s.get_stage() == ScanStage::Review);
        s.invoke_reviewed();
    };
    let first = || rig.until("the first frame's scan", LIMIT, || s.get_message().contains("frame 1"));

    // Marked by someone else meanwhile, the roll is no longer this scan's to take back.
    let (kept, other) = (home.join("Kept"), Film::new("Another"));
    sheet("Kept");
    begun();
    first();
    folders::set_roll(Some(&other), &common::spelt(&kept)).unwrap();
    s.invoke_stopped();
    turn.send(()).unwrap();
    rig.until("the stop", LIMIT, || s.get_stage() == ScanStage::Failed);
    assert_eq!(folders::roll(&common::spelt(&kept)).map(|f| f.id), Some(other.id));
    s.invoke_closed();

    // A roll gone between two strips is told before a pass; tried again, it is made anew under its name.
    let roll = home.join("Roll");
    sheet("Roll");
    begun();
    (0..3).for_each(|_| turn.send(()).unwrap());
    rig.until("the strip scanned", LIMIT, || s.get_stage() == ScanStage::Finished);
    rig.until("its scans listed", LIMIT, || ctl.state.borrow().read_done() && ctl.state.borrow().order().len() == 3);
    rig.quiet(&ctl);
    ctl.act(Act::ScanFilm);
    s.invoke_again();
    assert!(s.get_continuing(), "twin: a roll there is gone on into");
    std::fs::remove_dir_all(&roll).unwrap();
    begun();
    rig.until("its folder missed", LIMIT, || s.get_stage() == ScanStage::Failed);
    assert!(s.get_message().contains("no longer there") && !roll.exists(), "{}", s.get_message());
    rig.settle();
    rig.shot("scan-gone");
    s.invoke_again();
    ready();
    assert!(!s.get_continuing() && s.get_name() == "Roll" && !s.get_joins());
    begun();
    first();
    assert!(folders::roll(&common::spelt(&roll)).is_some(), "made anew");

    // Quitting ends the scan on its own thread, and the empty roll goes with it: the sheet, never pumped, knows nothing
    // of it yet. Twin: the roll marked by someone else, above, stays.
    s.invoke_stopped();
    turn.send(()).unwrap();
    let _ = shell.last_writes();
    assert!(!roll.exists() && kept.is_dir() && s.get_stage() == ScanStage::Working);
}

pub(crate) fn a_launch_on_a_roll_taken_back_opens_and_scans_where_it_lay() {
    let root = common::Root::new("scan-relaunched");
    let (home, support) = (root.scans(), root.support());
    common::graded_tiff(&home.join("Old.tif"), 96, 64, 0.7);
    let gone = home.join("Gone");
    std::fs::create_dir_all(&support).unwrap();
    Preferences::load(&support).set(OPENED_FOLDER, serde_json::Value::String(common::spelt(&gone))).unwrap();
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let s = shell.window.global::<Scanning>();
    assert!(shell.open_remembered());
    rig.until("the folder gone read", LIMIT, || ctl.state.borrow().read_done());
    assert!(ctl.state.borrow().order().is_empty() && !gone.exists());
    let proposed = || {
        ctl.act(Act::ScanFilm);
        let folder = common::spelt(std::path::Path::new(s.get_folder_path().as_str()));
        s.invoke_closed();
        folder
    };
    assert_eq!(proposed(), common::spelt(&home), "where the roll lay, as no roll can be made in a folder gone");
    // Twin: a folder there that is no roll is proposed itself, never the one it lies in.
    app.read(&home);
    assert_eq!(proposed(), common::spelt(&home));
    std::fs::create_dir(&gone).unwrap();
    app.read(&gone);
    assert_eq!(proposed(), common::spelt(&gone));
}
