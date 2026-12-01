//! A thumbnail is drawn once while nothing it depicts moves: a digital roll prepared over its drawn tiles, or straight
//! after its read, draws no tile twice. Twin: a paste that moves every photo's look draws each again.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::fields::Field;
use oni_app::{App, Library, Preparing};
use slint::ComponentHandle;
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::common;

const PHOTOS: usize = 24;

fn drawn() -> usize {
    oni_app::thumbnails::DRAWN.load(Ordering::Relaxed)
}

pub(crate) fn a_digital_roll_prepared_draws_no_thumbnail_twice() {
    let root = common::Root::new("thumbnail-once");
    let (drawn_first, at_once) = (root.join("Drawn"), root.join("AtOnce"));
    for i in 0..PHOTOS {
        let tone = 0.2 + 0.6 * i as f32 / PHOTOS as f32;
        common::graded_tiff(&drawn_first.join(format!("P{i:03}.tif")), 96, 64, tone);
        common::graded_tiff(&at_once.join(format!("Q{i:03}.tif")), 96, 64, tone);
    }
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, p) = (w.global::<Library>(), w.global::<Preparing>());
    // Every redraw drawn, the open photo's own included, which comes once its sidecar rests.
    let rested = || {
        rig.until("every redraw drawn", Duration::from_secs(60), || {
            rig.pump();
            !ctl.state.borrow().drawing() && ctl.state.borrow().loaded() >= PHOTOS
        });
        let quiet = std::time::Instant::now();
        while quiet.elapsed() < oni_app::thumbnails::REFRESH_DELAY + Duration::from_millis(500) {
            rig.pump();
            std::thread::sleep(Duration::from_millis(20));
        }
        rig.until("the open photo's redraw drawn", Duration::from_secs(30), || {
            rig.pump();
            !ctl.state.borrow().drawing()
        });
    };
    let prepare = |folder: &Path, first: &str| {
        lib.invoke_tile_clicked(0, false, false);
        rig.until("the film step", Duration::from_secs(30), || {
            rig.pump();
            p.get_staged() && p.get_capture() == 0
        });
        rig.settle();
        common::click(rig, w, common::the(w, Role::Tab, "Digital").middle());
        rig.settle();
        common::click(rig, w, common::the(w, Role::Button, "PREPARE ROLL").middle());
        let first = oni_library::paths::canonical(&folder.join(first));
        rig.until("the roll landed, its first photo open", Duration::from_secs(60), || {
            rig.pump();
            !w.global::<App>().get_gallery() && ctl.state.borrow().open_path() == Some(first.as_str())
        });
    };

    // Every tile drawn, then the roll prepared: each file already depicts its photo, the open one's alone drawn again.
    app.read(&drawn_first);
    rig.until("every thumbnail drawn", Duration::from_secs(60), || ctl.state.borrow().loaded() >= PHOTOS);
    let before = drawn();
    assert!(before >= PHOTOS, "the pass drew the folder: {before}");
    prepare(&drawn_first, "P000.tif");
    rested();
    let again = drawn() - before;
    println!("prepared over its drawn tiles: {again} drawn again");
    assert!(again <= 1, "a digital roll prepared over its drawn tiles draws {again} of {PHOTOS} again");

    // Twin: Exposure moved and pasted on the roll, every other photo's look moves and its tile is drawn again.
    w.global::<oni_app::Store>().invoke_step(Field::Exposure.index(), 5);
    rig.settle();
    ctl.act(oni_app::Act::Copy);
    w.global::<oni_app::Presets>().invoke_save_confirmed();
    let pasted = drawn();
    ctl.act(oni_app::Act::PasteToRoll);
    rig.until("the pasted roll drawn again", Duration::from_secs(60), || {
        rig.pump();
        drawn() - pasted >= PHOTOS - 1
    });
    rested();

    // Prepared straight after its read: the pass's tiles and the roll's redraws draw each photo once.
    ctl.act(oni_app::Act::ToggleMode);
    rig.settle();
    let started = drawn();
    app.read(&at_once);
    prepare(&at_once, "Q000.tif");
    rested();
    let total = drawn() - started;
    println!("prepared at once: {total} drawn for {PHOTOS} photos");
    assert!(total <= PHOTOS + 1, "each tile drawn once, the open photo's twice at most: {total} for {PHOTOS}");
}
