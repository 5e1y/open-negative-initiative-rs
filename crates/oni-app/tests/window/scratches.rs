//! Scratches, as a hand uses it: a click off one finds none, a click on one draws its lines and changes nothing, Repair
//! keeps it and the photo shown no longer holds it, and an undo, its row's key and the tool's Cancel each take it back.

use oni_app::{Act, Canvas, Library, PanelState, PanelTab, Scratches};
use oni_settings::frame::RollReference;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings, SourceEncoding};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, Model};
use std::path::Path;
use std::time::Duration;

use crate::common;

pub(crate) const WIDE: u32 = 1500;
pub(crate) const HIGH: u32 = 700;
/// The film's silver, in natural log light under its base.
const SILVER: f64 = 1.4;

pub(crate) fn row(x: f64) -> f64 {
    260.0 + x * 0.006
}

/// A grained negative in linear light, a scratch along it from end to end.
pub(crate) fn film(path: &Path, base: [f32; 3], wide: u32) {
    film_above(path, base, wide, 0);
}

/// `film` over `clear` rows of bare film along its foot.
pub(crate) fn film_above(path: &Path, base: [f32; 3], wide: u32, clear: u32) {
    film_of(path, base, (wide, clear), |_| 0.3);
}

/// `film_above`, its scratch taking `share` of the silver at each column.
pub(crate) fn film_of(path: &Path, base: [f32; 3], (wide, clear): (u32, u32), share: impl Fn(f64) -> f64) {
    let mut state = 5u64;
    let mut draw = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (state >> 33) as f64 / f64::from(1u32 << 31) - 0.5
    };
    let mut pixels = Vec::with_capacity((wide * HIGH * 3) as usize);
    for y in 0..HIGH {
        for x in 0..wide {
            let grain = 0.15 * (draw() + draw() + draw());
            let density = if y >= HIGH - clear { 0.0 } else { SILVER + grain };
            let d = f64::from(y) + 0.5 - row(f64::from(x) + 0.5);
            let left = density * (1.0 - share(f64::from(x)) * (-d * d / 2.0).exp());
            pixels.extend(base.map(|b| (f64::from(b) * (-left).exp() * 65535.0).round().clamp(0.0, 65535.0) as u16));
        }
    }
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let file = std::fs::File::create(path).unwrap();
    tiff::encoder::TiffEncoder::new(file).unwrap().write_image::<tiff::encoder::colortype::RGB16>(wide, HIGH, &pixels).unwrap();
}

pub(crate) fn negative(base: Option<[f32; 3]>) -> PipelineSettings {
    let black = [0.12, 0.14, 0.16];
    let roll = RollReference { id: Id::new(), stops: [0.0; 3], black, white: [0.7; 3], base, median: None, awaiting_base: false };
    PipelineSettings { source_encoding: Some(SourceEncoding::Linear), ..oni_core::balance::written(&roll, &PipelineSettings::rest(ConversionMode::Negative, false)) }
}

/// The window in each language it reads, `again` publishing the tool's words anew; English alone on the live
/// interface, the others judged on the app profile.
fn shots(app: &common::App, name: &str, again: impl Fn()) {
    use oni_i18n::Language::{English, French, Spanish};
    for language in [French, Spanish, English] {
        common::speak(&app.shell.window, language);
        app.rig.settle();
        if common::placed(&app.shell.window, i_slint_backend_testing::AccessibleRole::Button, oni_i18n::tr("EXPORT")).is_empty() {
            println!("{language:?}: the live interface reads English, judged on the app profile");
            continue;
        }
        again();
        app.rig.settle();
        // Every text the Rust side laid follows the language picked: the photo's place and the library's filter.
        if language != English {
            let (c, lib) = (app.shell.window.global::<Canvas>(), app.shell.window.global::<Library>());
            assert!(!c.get_status().contains(" Frame ") && lib.get_filter_face() == oni_i18n::tr("All Photos"), "{:?}: {}", language, c.get_status());
            assert_ne!(oni_i18n::tr("All Photos"), "All Photos", "twin: English would read so");
        }
        println!("shot {}", app.rig.shot(&format!("scratches_{name}-{}", language.key())).display());
    }
}

pub(crate) fn a_click_finds_a_scratch_repair_keeps_it_and_every_way_back_takes_it_away() {
    let root = common::Root::new("scratches");
    let (folder, caches) = (root.scans(), root.caches());
    let based = negative(Some([0.12, 0.14, 0.16]));
    let base = oni_measure::scratch::base::light(&based).expect("a base");
    for (name, settings) in [("A.tif", &based), ("B.tif", &negative(None))] {
        film(&folder.join(name), base, WIDE);
        sidecar::write(settings, &folder.join(name), WriteOptions::default()).unwrap();
    }
    // SAFETY: set before any thread of this process reads it; the patches land in the check's own folder.
    unsafe { std::env::set_var("ONI_CACHES", &caches) };
    let Some(app) = common::launch(root).show() else { return };
    app.lays_patches();
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, c, t) = (w.global::<Library>(), w.global::<Canvas>(), w.global::<Scratches>());
    app.read(&folder);
    let open = |tile: i32| {
        let renders = ctl.state.borrow().renders();
        lib.invoke_tile_clicked(tile, false, false);
        lib.invoke_tile_clicked(tile, false, false);
        rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().renders() > renders && c.get_frame().size().width > 0);
    };
    let kept = || ctl.state.borrow().store().settings().scratches.len();
    let tab = || w.global::<PanelState>().get_tab();
    open(0);
    assert!(!c.get_scratching());
    ctl.act(Act::Scratches);
    assert_eq!((tab(), c.get_scratching(), t.get_found()), (PanelTab::Scratches, true, false));
    let reopened = || (0..2).for_each(|_| ctl.act(Act::Scratches));
    shots(&app, "open", reopened);
    let spot = |x: f64, y: f64| {
        let (px, py, pw, ph) = (c.get_picture_x(), c.get_picture_y(), c.get_picture_width(), c.get_picture_height());
        c.invoke_scratch_clicked(px + pw * (x / f64::from(WIDE)) as f32, py + ph * (y / f64::from(HIGH)) as f32);
    };
    // How much darker the scratch shows than the film 8 rows off it, in levels of the photo on the canvas.
    let line = || {
        let shown = c.get_frame().to_rgba8().expect("a photo on the canvas");
        let (wide, high) = (shown.width() as usize, shown.height() as usize);
        let at = |x: usize, off: i32| f64::from(shown.as_slice()[(((row((x as f64 + 0.5) * f64::from(WIDE) / wide as f64) * high as f64 / f64::from(HIGH)) as i32 + off) as usize) * wide + x].g);
        // Both ends are measured as the middle is.
        let dark = |columns: std::ops::Range<usize>| {
            let n = columns.len() as f64;
            let mean = |off: i32| columns.clone().map(|x| at(x, off)).sum::<f64>() / n;
            (mean(-8) + mean(8)) / 2.0 - mean(0).min(mean(1)).min(mean(-1))
        };
        [dark(0..wide / 20), dark(wide / 20..wide - wide / 20), dark(wide - wide / 20..wide)]
    };
    let gone = || line().iter().all(|d| *d < 6.0);
    let there = || line().iter().all(|d| *d > 15.0);
    let landed = |what: &str| rig.until(what, Duration::from_secs(60), || !t.get_note().starts_with("Looking"));

    // Clicked as the tool opens, its full resolution perhaps still to come: it is searched once there.
    spot(700.0, 480.0);
    landed("the search off the scratch");
    assert!(t.get_note().starts_with("No scratch") && !t.get_found() && c.get_scratch_lines().is_empty(), "{}", t.get_note());

    // On the scratch, four rows off it: its lines stand, and nothing of the photo changed.
    let before = ctl.state.borrow().store().settings().clone();
    spot(700.0, row(700.0) + 4.0);
    landed("the search on the scratch");
    assert!(t.get_found() && !c.get_scratch_lines().is_empty() && !c.get_scratch_laid(), "{}", t.get_note());
    assert_eq!(*ctl.state.borrow().store().settings(), before, "nothing changes until Repair");
    // Twin: the same measure sees the scratch, from end to end, until its repair.
    assert!(there() && !gone(), "{:?}", line());
    shots(&app, "found", || {
        spot(700.0, row(700.0) + 4.0);
        rig.until("the scratch found again", Duration::from_secs(60), || t.get_found());
    });
    // The engine held, its row says it is being repaired.
    let renders = app.hold_renders();
    common::click(rig, w, common::the(w, i_slint_backend_testing::AccessibleRole::Button, "REPAIR").middle());
    assert_eq!((kept(), t.get_found(), t.get_rows().row_count()), (1, false, 1));
    assert!(t.get_rows().iter().all(|r| r.pending && !r.failed));
    let shown = |row| t.invoke_shown(row);
    shots(&app, "repairing", || [0, -1].into_iter().for_each(shown));
    drop(renders);
    let path = ctl.state.borrow().store().settings().scratches[0].path.clone();
    assert!(path.iter().all(|p| (p.y * f64::from(HIGH) - row(p.x * f64::from(WIDE))).abs() < 1.5), "{path:.4?}");
    assert_eq!((path[0].x, path.last().unwrap().x), (0.0, 1.0), "from end to end");
    let made = || t.get_rows().iter().all(|r| !r.pending && !r.failed);
    rig.until("its patches", Duration::from_secs(60), made);
    let patches = || std::fs::read_dir(oni_app::patches::caches().join("Corrections")).map_or(0, |d| d.count());
    assert_eq!(patches(), path.len().saturating_sub(1).div_ceil(8), "one file a part, none taken for another's");

    rig.until("the repair on the photo shown, its ends too", Duration::from_secs(30), gone);

    // Its row under the hand shows its lines; clicked again, it is told repaired.
    t.invoke_shown(0);
    assert!(c.get_scratch_laid() && !c.get_scratch_lines().is_empty());
    shots(&app, "repaired", || [-1, 0].into_iter().for_each(shown));
    t.invoke_shown(-1);
    assert!(c.get_scratch_lines().is_empty(), "twin: the hand gone, none");
    // The keyboard reaching the row's key shows them too, and leaving it takes them away.
    let on_row = || common::focused_label(w).contains("Remove the Repair of Scratch 1");
    for _ in 0..80 {
        if on_row() {
            break;
        }
        rig.key("\t");
    }
    assert!(on_row() && c.get_scratch_laid() && !c.get_scratch_lines().is_empty(), "{:?}", common::focused_label(w));
    rig.key("\t");
    assert!(!on_row() && c.get_scratch_lines().is_empty(), "twin: {:?}", common::focused_label(w));
    spot(1100.0, row(1100.0));
    landed("the search on the repaired scratch");
    assert!(t.get_note().contains("already") && !t.get_found(), "{}", t.get_note());

    // Undone, made again, taken away by its row's key, then each put back.
    ctl.act(Act::Undo);
    assert_eq!((kept(), t.get_rows().row_count()), (0, 0));
    rig.until("the scratch back on the photo", Duration::from_secs(30), there);
    ctl.act(Act::Redo);
    assert_eq!(kept(), 1);
    rig.until("its patches again", Duration::from_secs(60), made);
    rig.until("the repair again", Duration::from_secs(30), gone);
    t.invoke_remove(0);
    assert_eq!((kept(), patches()), (0, 0), "the repair and its files gone");
    rig.until("the scratch back once its repair is removed", Duration::from_secs(30), there);
    ctl.act(Act::Undo);
    assert_eq!(kept(), 1);
    rig.until("its patches made anew", Duration::from_secs(60), || made() && patches() > 0);
    rig.until("the repair made anew on the photo", Duration::from_secs(30), gone);

    // DONE keeps it. The tool opened again, Cancel takes back only what it did since.
    ctl.act(Act::Scratches);
    assert_eq!((tab() == PanelTab::Scratches, c.get_scratching(), kept()), (false, false, 1));
    ctl.act(Act::Scratches);
    t.invoke_remove(0);
    assert_eq!(kept(), 0);
    ctl.act(Act::CancelTool);
    assert_eq!((tab() == PanelTab::Scratches, kept()), (false, 1), "Cancel puts back what the tool found");

    // A roll with no base picked: the tool says what to do, and a click looks for nothing. A photo opens with no tool.
    ctl.act(Act::Scratches);
    ctl.act(Act::ToggleMode);
    open(1);
    assert!(!c.get_scratching(), "a photo opens with no tool");
    ctl.act(Act::Scratches);
    assert!(t.get_note().contains("clear film"), "{}", t.get_note());
    spot(700.0, row(700.0));
    rig.settle();
    assert!(t.get_note().contains("clear film") && !t.get_found() && kept() == 0, "{}", t.get_note());
    shots(&app, "no_base", reopened);
}

/// Past the preview's side, so the full resolution is a build of its own.
const WIDER: u32 = 2600;

/// Every full resolution asked from now on waits until this drops: an open photo asks its own after about a second.
fn held_full() -> std::sync::mpsc::Sender<()> {
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let (started, running) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let full = &oni_app::decode_gate::FULL;
        full.run(full.ask(), || {
            let _ = started.send(());
            let _ = wait.recv();
        })
    });
    running.recv().expect("the gate taken");
    release
}

pub(crate) fn a_hand_clicks_to_seek_and_drags_to_pan_and_every_failure_is_told() {
    let root = common::Root::new("scratches-hand");
    let (folder, caches) = (root.scans(), root.caches());
    let settings = negative(Some([0.12, 0.14, 0.16]));
    let base = oni_measure::scratch::base::light(&settings).expect("a base");
    // B keeps a scratch whose base is darker than its film: no silver to measure, so no repair.
    let path = (0..=9).map(|i| f64::from(i) / 9.0).map(|x| oni_settings::cg::Point::new(x, row(x * f64::from(WIDER)) / f64::from(HIGH))).collect();
    let unmeasured = PipelineSettings { scratches: vec![oni_settings::frame::Scratch::new(path, [1e-4; 3])], ..settings.clone() };
    for (name, settings) in [("A.tif", &settings), ("B.tif", &unmeasured), ("C.tif", &settings)] {
        film(&folder.join(name), base, WIDER);
        sidecar::write(settings, &folder.join(name), WriteOptions::default()).unwrap();
    }
    // SAFETY: set before any thread of this process reads it; the patches land in the check's own folder.
    unsafe { std::env::set_var("ONI_CACHES", &caches) };
    let Some(app) = common::launch(root).show() else { return };
    app.lays_patches();
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, c, t) = (w.global::<Library>(), w.global::<Canvas>(), w.global::<Scratches>());
    app.read(&folder);
    let open = |tile: i32| {
        let renders = ctl.state.borrow().renders();
        lib.invoke_tile_clicked(tile, false, false);
        lib.invoke_tile_clicked(tile, false, false);
        rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().renders() > renders && c.get_frame().size().width > 0);
        rig.settle();
        ctl.act(Act::Scratches);
        rig.settle();
    };
    // A place of the scan, where the window shows it.
    let corner = (w.global::<oni_app::Flight>().get_canvas_x(), w.global::<oni_app::Flight>().get_canvas_y());
    let place = |x: f64, y: f64| {
        let (px, py, pw, ph) = (c.get_picture_x(), c.get_picture_y(), c.get_picture_width(), c.get_picture_height());
        (corner.0 + px + pw * (x / f64::from(WIDER)) as f32, corner.1 + py + ph * (y / f64::from(HIGH)) as f32)
    };
    let click = |x: f64, y: f64| common::click(rig, w, place(x, y));
    let looking = || t.get_note().starts_with("Looking");
    let landed = |what: &str| rig.until(what, Duration::from_secs(60), || !looking());
    // A full resolution slow to come: the click waits on it, and is searched as it lands.
    let slow = held_full();
    open(0);
    click(1300.0, row(1300.0));
    rig.settle();
    assert!(looking() && !t.get_found() && !ctl.state.borrow().full_built(), "{}", t.get_note());
    drop(slow);
    landed("the waiting click");
    // Twin: the same click finds its scratch once the full resolution is there.
    assert!(t.get_found() && ctl.state.borrow().full_built(), "{}", t.get_note());

    // Two clicks before either lands: the second alone is answered.
    click(1300.0, row(1300.0));
    click(1300.0, 560.0);
    landed("the second click");
    rig.settle();
    assert!(t.get_note().starts_with("No scratch") && !t.get_found(), "{}", t.get_note());

    // Zoomed in, a drag begun on the scratch pans and seeks nothing; a click there still does.
    ctl.act(Act::Larger);
    ctl.act(Act::Larger);
    rig.settle();
    let (note, view) = (t.get_note(), ctl.state.borrow().viewport());
    let (x, y) = place(1300.0, row(1300.0));
    let at = |by: f32| slint::LogicalPosition::new(x + by, y);
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: at(0.0) });
    rig.window.dispatch_event(WindowEvent::PointerPressed { position: at(0.0), button: PointerEventButton::Left });
    for by in [10.0, 25.0, 40.0] {
        rig.window.dispatch_event(WindowEvent::PointerMoved { position: at(by) });
    }
    rig.window.dispatch_event(WindowEvent::PointerReleased { position: at(40.0), button: PointerEventButton::Left });
    rig.settle();
    assert_eq!((t.get_note(), t.get_found()), (note, false), "a drag seeks nothing");
    assert_ne!(ctl.state.borrow().viewport().offset, view.offset, "it pans");
    click(1300.0, row(1300.0));
    landed("the click after the drag");
    assert!(t.get_found(), "twin: {}", t.get_note());

    // A repair that cannot be made says so on its row, and stays the photo's own.
    ctl.act(Act::ToggleMode);
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    open(1);
    let failed = || t.get_rows().iter().map(|r| r.failed).collect::<Vec<_>>();
    rig.until("the repair told failed", Duration::from_secs(60), || failed() == [true]);
    shots(&app, "failed", || [0, -1].into_iter().for_each(|row| t.invoke_shown(row)));
    assert_eq!(ctl.state.borrow().store().settings().scratches.len(), 1);

    // A full resolution that cannot be read ends the wait and says so.
    ctl.act(Act::ToggleMode);
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    let slow = held_full();
    open(2);
    assert!(!ctl.state.borrow().full_built() && failed().is_empty());
    std::fs::write(folder.join("C.tif"), b"no photo").unwrap();
    click(1300.0, row(1300.0));
    assert!(looking(), "{}", t.get_note());
    drop(slow);
    landed("the full resolution refused");
    assert!(t.get_note().contains("full size") && !t.get_found(), "{}", t.get_note());
    println!("shot {}", rig.shot("scratches_unread").display());
}
