//! `QuitGuard` on the headless window: closing writes the open frame's last settings at once, the window live while the
//! write runs, and a write that fails asks before quitting, Return choosing Cancel.

use oni_app::fields::Field;
use oni_app::{Confirm, Library, Store};
use slint::platform::WindowEvent;
use slint::ComponentHandle;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use crate::common;

/// The Exposure the sidecar file holds, read past any write not yet on disk.
fn written_exposure(path: &Path) -> Option<f32> {
    let bytes = std::fs::read(oni_settings::sidecar::url_for(path)).ok()?;
    oni_settings::document::decode(&bytes).ok().map(|d| Field::Exposure.knob().get(&d.settings))
}

/// A photo of a fresh roll open in the editor, and its original.
fn opened(name: &str) -> Option<(common::App, PathBuf)> {
    let root = common::Root::new(name);
    let folder = root.scans();
    common::linear_tiff(&folder.join("A.tif"), 96, 64, 0.7);
    let a = PathBuf::from(oni_library::paths::canonical(&folder.join("A.tif")));
    let app = common::launch(root).show()?;
    app.read(&folder);
    let lib = app.shell.window.global::<Library>();
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(0, false, false);
    let ctl = app.shell.ctl.clone();
    app.rig.until("A open", Duration::from_secs(60), || ctl.state.borrow().open_path().is_some());
    Some((app, a))
}

/// Exposure dragged by `by` and let go; the value it holds.
fn dragged(app: &common::App, by: f32) -> f32 {
    let g = app.shell.window.global::<Store>();
    let field = Field::Exposure.index();
    g.invoke_press(field, false);
    g.invoke_drag(field, by, 300.0, false);
    g.invoke_release(field);
    app.rig.pump();
    oni_app::store::get(app.shell.ctl.state.borrow().store(), Field::Exposure)
}

pub(crate) fn closing_writes_the_last_settings_and_a_failed_write_asks_first() {
    let Some((app, a)) = opened("quit") else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let drag = |by: f32| dragged(&app, by);

    // A drag, then the window closed at once: the write is not left to the pause.
    let moved = drag(30.0);
    assert!(written_exposure(&a).is_none_or(|e| (e - moved).abs() > 1e-4), "twin: the pause has not written it yet");
    rig.window.dispatch_event(WindowEvent::CloseRequested);
    let landed = || written_exposure(&a).is_some_and(|e| (e - moved).abs() < 1e-4);
    rig.until("closing wrote the last value", Duration::from_secs(10), landed);
    assert!(!w.global::<Confirm>().get_shown());

    // A folder standing where the sidecar goes, a new value cannot be written on either system: the
    // close asks, and Return keeps the app open.
    let again = drag(60.0);
    let sidecar = oni_settings::sidecar::url_for(&a);
    std::fs::remove_file(&sidecar).unwrap();
    std::fs::create_dir(&sidecar).unwrap();
    rig.window.dispatch_event(WindowEvent::CloseRequested);
    let confirm = w.global::<Confirm>();
    rig.until("the refused write asks", Duration::from_secs(10), || confirm.get_shown());
    let shown = confirm.get_shown();
    let title = confirm.get_title().to_string();
    assert!(confirm.get_cancel_default() && !confirm.get_destructive(), "Cancel is the alert's default");
    rig.key("\n");
    std::fs::remove_dir(&sidecar).unwrap();
    assert!(shown, "a failed write asks before quitting");
    assert_eq!(title, "Your latest settings could not be saved");
    assert!(!confirm.get_shown(), "Return chose Cancel");
    assert!((oni_app::store::get(ctl.state.borrow().store(), Field::Exposure) - again).abs() < 1e-6, "the work stays open");

    // The ask names the photo whose settings quitting now loses.
    std::fs::create_dir(&sidecar).unwrap();
    rig.window.dispatch_event(WindowEvent::CloseRequested);
    rig.until("the refused write asks again", Duration::from_secs(10), || confirm.get_shown());
    let said = confirm.get_message().to_string();
    confirm.invoke_answered(false);
    std::fs::remove_dir(&sidecar).unwrap();
    assert!(said.contains(&format!("Quitting now loses the latest settings of {}.", oni_i18n::named("A.tif"))), "{said}");
}

/// What a quit the system asked was told, in order: whether the app ends.
fn system() -> (Rc<RefCell<Vec<bool>>>, impl Fn(bool) + 'static) {
    let told = Rc::new(RefCell::new(Vec::new()));
    let tells = told.clone();
    (told, move |ends| tells.borrow_mut().push(ends))
}

/// Sidecars held as a silent disk holds them, let go on the check's word or after 30 s, which says something waited.
struct Silent {
    release: mpsc::Sender<()>,
    holder: std::thread::JoinHandle<()>,
    fired: Arc<AtomicBool>,
}

impl Silent {
    fn hold(originals: Vec<PathBuf>) -> Silent {
        let (release, released) = mpsc::channel::<()>();
        let (holding, held) = mpsc::channel::<()>();
        let fired = Arc::new(AtomicBool::new(false));
        let fires = fired.clone();
        let holder = std::thread::spawn(move || {
            let _held: Vec<_> = originals.iter().map(|o| oni_settings::sidecar::held::hold(o)).collect();
            holding.send(()).unwrap();
            if released.recv_timeout(Duration::from_secs(30)).is_err() {
                fires.store(true, Ordering::SeqCst);
            }
        });
        held.recv().unwrap();
        Silent { release, holder, fired }
    }

    fn answers(self) {
        let _ = self.release.send(());
        self.holder.join().unwrap();
        assert!(!self.fired.load(Ordering::SeqCst), "the window or the quit waited for a silent disk");
    }
}

/// Silent disks under the open photo's write and a paste's: the close returns, the window live, then asks to wait or to
/// lose the photos it names; the system's quit is answered once the close decides, and the last writes never wait.
pub(crate) fn closing_on_silent_disks_asks_to_wait_or_to_lose_the_photos_it_names() {
    let root = common::Root::new("quit-silent");
    let folder = root.scans();
    for name in ["A.tif", "B.tif"] {
        common::linear_tiff(&folder.join(name), 96, 64, 0.7);
    }
    let [a, b] = ["A.tif", "B.tif"].map(|n| PathBuf::from(oni_library::paths::canonical(&folder.join(n))));
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let confirm = w.global::<Confirm>();
    app.edit_first();
    let copied = dragged(&app, 30.0);
    ctl.act(oni_app::Act::Copy);
    w.global::<oni_app::Presets>().invoke_save_confirmed();
    let moved = dragged(&app, 30.0);
    ctl.act(oni_app::Act::ToggleMode);
    rig.settle();
    let holds = |p: &Path, e: f32| written_exposure(p).is_some_and(|x| (x - e).abs() < 1e-4);
    assert!(holds(&a, moved) && written_exposure(&b).is_none(), "the edit landed before the disks went silent");
    // Twin: with nothing waiting, a quit the system asks lets the app end at once.
    let (told, tell) = system();
    assert!(ctl.quit_asked(tell) && told.borrow().is_empty(), "nothing waits: the quit goes at once");
    w.global::<oni_app::Bar>().invoke_act(oni_app::Act::SelectAll);
    rig.pump();
    let silent = Silent::hold(vec![a.clone(), b.clone()]);
    // The pump waits out a gesture's writes: the paste's waits on a silent disk.
    let waits = rig.writing.borrow_mut().take();
    ctl.act(oni_app::Act::Paste);
    rig.until("the paste's write waits at its silent disk", Duration::from_secs(10), || oni_settings::sidecar::pending::waits(&b));
    let landed = || holds(&a, copied) && holds(&b, copied);
    let (told, tell) = system();
    assert!(!ctl.quit_asked(tell), "the quit waits as the close does");
    assert!(w.window().is_visible() && !confirm.get_shown(), "the close waits for the writes, the window live");
    rig.until("the silent disk asks", Duration::from_secs(10), || confirm.get_shown());
    let said = oni_i18n::spoken(&confirm.get_message());
    assert_eq!(confirm.get_title(), "A disk is not answering");
    assert!(said.contains("A.tif") && said.contains("B.tif"), "the photos whose settings quitting loses are named: {said}");
    // Twin of the logout's answer: nothing is told while the close waits, Cancel waiting on for the disk.
    rig.key("\n");
    assert!(w.window().is_visible() && told.borrow().is_empty() && !landed());
    silent.answers();
    rig.until("the writes land once their disks answer", Duration::from_secs(10), landed);
    rig.until("the system is told the app ends", Duration::from_secs(10), || !told.borrow().is_empty());
    assert_eq!(*told.borrow(), [true], "the logout goes on once the close decided");
    *rig.writing.borrow_mut() = waits;

    // Quit Anyway on a silent disk: the system told at once, the photo's settings left at the disk, the last writes free.
    let silent = Silent::hold(vec![a.clone()]);
    let again = dragged(&app, 30.0);
    let (told, tell) = system();
    assert!(!ctl.quit_asked(tell));
    rig.until("the silent disk asks again", Duration::from_secs(10), || confirm.get_shown());
    let said = oni_i18n::spoken(&confirm.get_message());
    assert!(said.contains("A.tif") && !said.contains("B.tif"), "B's settings are written, A's alone are lost: {said}");
    confirm.invoke_answered(true);
    assert_eq!(*told.borrow(), [true]);
    let failure = shell.last_writes();
    assert!(failure.is_none() && holds(&a, copied), "the last writes leave the write at its silent disk: {failure:?}");
    silent.answers();
    rig.until("the write lands once its disk answers", Duration::from_secs(10), || holds(&a, again));
}

/// New Roll's carry stalled at a silent disk between its photos: the close waits for it, the window live, then asks,
/// naming the gesture and its photos, and never ends halfway; Cancel waits on, and the app ends once the carry lands.
pub(crate) fn closing_while_a_carry_waits_on_a_silent_disk_names_it_and_never_ends_halfway() {
    let root = common::Root::new("quit-carry");
    let folder = root.scans();
    for name in ["A.tif", "B.tif"] {
        common::linear_tiff(&folder.join(name), 96, 64, 0.7);
    }
    let b = PathBuf::from(oni_library::paths::canonical(&folder.join("B.tif")));
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, confirm) = (w.global::<Library>(), w.global::<Confirm>());
    app.read(&folder);
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(1, true, false);
    rig.pump();
    ctl.act(oni_app::Act::NewRoll);
    rig.until("New Roll's confirm", Duration::from_secs(10), || confirm.get_shown());
    // B's sidecar held as a silent disk holds it: the carry stops at B.
    let silent = Silent::hold(vec![b]);
    let waits = rig.writing.borrow_mut().take();
    confirm.invoke_answered(true);
    rig.pump();
    assert!(ctl.state.borrow().disk_busy(), "the carry runs");
    rig.window.dispatch_event(WindowEvent::CloseRequested);
    assert!(w.window().is_visible() && !confirm.get_shown(), "the close waits for the carry, the window live");
    rig.until("the silent carry asks", Duration::from_secs(10), || {
        assert!(w.window().is_visible(), "the close never ends while the carry is halfway");
        confirm.get_shown()
    });
    let said = oni_i18n::spoken(&confirm.get_message());
    assert_eq!(confirm.get_title(), "A disk is not answering");
    assert!(said.contains("“Moving the photos into the roll”") && said.contains("B.tif"), "the gesture and its photos are named: {said}");
    rig.key("\n");
    assert!(w.window().is_visible(), "Cancel waits for the carry");
    silent.answers();
    *rig.writing.borrow_mut() = waits;
    rig.until("the app ends once the carry has landed", Duration::from_secs(30), || !w.window().is_visible());
    let dated = folder.join(oni_library::roll_folder::dated(oni_settings::Date::now()));
    assert!(["A.tif", "B.tif"].iter().all(|n| dated.join(n).exists()), "both photos lie in the new roll");
}
