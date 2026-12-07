//! An opening on a silent disk: the window answers while its photo's reads wait, its load bar says it loads, a photo of
//! another disk opens meanwhile, and the photo asked last is the one that stays once the silent disk answers.

use slint::ComponentHandle;
use slint::platform::Key;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::common;

/// A volume held silent from a thread of its own, the reads and writes waiting on it counted, let go on the check's
/// word or once `longest` has passed.
struct Silent {
    release: mpsc::Sender<()>,
    holder: std::thread::JoinHandle<bool>,
    waiting: Arc<AtomicUsize>,
}

impl Silent {
    fn hold(volume: &Path, longest: Duration) -> Silent {
        let (volume, (release, released), (holding, held)) = (volume.to_path_buf(), mpsc::channel(), mpsc::channel());
        let waiting = Arc::new(AtomicUsize::new(0));
        let counts = waiting.clone();
        let holder = std::thread::spawn(move || {
            let silent = oni_settings::atomic::silence(&volume);
            holding.send(()).unwrap();
            let until = Instant::now() + longest;
            loop {
                counts.store(silent.waiting(), Ordering::SeqCst);
                match released.recv_timeout(Duration::from_millis(5)) {
                    Err(mpsc::RecvTimeoutError::Timeout) if Instant::now() < until => {}
                    answered => return answered.is_err(),
                }
            }
        });
        held.recv().unwrap();
        Silent { release, holder, waiting }
    }

    fn waiting(&self) -> usize {
        self.waiting.load(Ordering::SeqCst)
    }

    /// Lets the disk answer; whether it went on answering nothing until its longest wait.
    fn answers(self) -> bool {
        let _ = self.release.send(());
        self.holder.join().unwrap()
    }
}

/// An arrow onto a silent disk's photo returns at once, the bar saying it loads; a photo dropped from another disk opens
/// meanwhile and stays once the silent one answers. Twin: the store's own opening, run on this thread, waits on the disk.
pub(crate) fn an_opening_on_a_silent_disk_holds_no_window_and_another_disk_opens() {
    let root = common::Root::new("silent-opening").canonical();
    let volumes = root.join("Volumes");
    let (one, two) = (volumes.join("One/Roll"), volumes.join("Two/Roll"));
    for (folder, names) in [(&one, ["A.tif", "B.tif"].as_slice()), (&two, ["C.tif"].as_slice())] {
        for name in names {
            common::graded_tiff(&folder.join(name), 96, 64, 0.5);
        }
    }
    let (b, c) = (one.join("B.tif"), two.join("C.tif"));
    let computer = oni_library::navigator::Computer { home: root.join("home").to_string_lossy().into_owned(), volumes: volumes.to_string_lossy().into_owned() };
    let Some(app) = common::launch(root).with(|o| o.computer = computer).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    app.read(&one);
    let lib = w.global::<oni_app::Library>();
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("A rendered", Duration::from_secs(120), || ctl.state.borrow().renders() >= 1);
    rig.quiet(&ctl);
    let open_on = |name: &str| ctl.state.borrow().open_path().is_some_and(|p| p.ends_with(name));
    assert!(open_on("A.tif"));

    let silent = Silent::hold(&volumes.join("One"), Duration::from_secs(20));
    // The pump waits out an opening's reads: B's wait on its silent disk.
    let waits = rig.writing.borrow_mut().take();
    let quick = Duration::from_millis(50) * common::stretch();
    w.invoke_refocus();
    let asked = Instant::now();
    rig.key(&slint::SharedString::from(Key::RightArrow));
    let answered = asked.elapsed();
    assert!(answered < quick, "the arrow returns at once: {answered:?}");
    let mut longest = Duration::ZERO;
    let start = Instant::now();
    while silent.waiting() == 0 || ctl.state.borrow().load_bar().is_none_or(|b| b.title != "Loading the photo") {
        assert!(start.elapsed() < Duration::from_secs(10) * common::stretch(), "B's read never waited on its disk, or no bar said so");
        let pumped = Instant::now();
        rig.pump();
        longest = longest.max(pumped.elapsed());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(longest < quick, "the window answers while B's read waits: {longest:?} at worst");
    assert!(open_on("A.tif"), "A stays shown until B's reads land");

    assert!(ctl.dropped(&[c]), "C, dropped from the other disk, is taken");
    rig.until("C opens while One is silent", Duration::from_secs(30), || open_on("C.tif"));
    assert!(silent.waiting() >= 1, "B's read still waits on its disk");
    assert!(!silent.answers(), "nothing waited out the silent disk");
    *rig.writing.borrow_mut() = waits;
    rig.settle();
    assert!(open_on("C.tif"), "B's reads, landing late, lay nothing over the photo asked since");

    // Twin: the store's opening, run on this thread as the window's once was, waits as long as the disk is silent.
    let silent = Silent::hold(&volumes.join("One"), Duration::from_millis(300));
    let began = Instant::now();
    let mut store = oni_core::EditorStore::new(oni_core::Archive::new(vec![common::spelt(&b)], oni_decode::decodes_via_mosaic));
    store.open(&common::spelt(&b)).unwrap();
    let held = began.elapsed();
    assert!(silent.answers() && held >= Duration::from_millis(250), "twin: the store's own opening waits on the disk: {held:?}");
}
