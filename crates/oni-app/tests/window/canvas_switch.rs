//! A photo switched to on the GPU canvas: the last photo's picture held until its own comes, never its before; its
//! corrections numbered from one; the De-dust key and brush; a heal that failed is not started again on every notch.

use oni_app::PanelTab;
use oni_app::fields::Field;
use oni_app::{Canvas, Dedust, Library, PanelState, Store};
use oni_settings::cg::Point;
use oni_settings::frame::Correction;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::{ComponentHandle, Model};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::common;

/// A sidecar holding `n` short strokes across the middle of the frame.
fn with_corrections(path: &Path, n: usize) {
    let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
    s.corrections = (0..n)
        .map(|k| {
            let x = 0.3 + 0.2 * k as f64;
            Correction { id: Id::new(), stroke: vec![Point { x, y: 0.5 }, Point { x: x + 0.05, y: 0.5 }], radius: 3.0, gesture: None }
        })
        .collect();
    sidecar::write(&s, path, WriteOptions::default()).unwrap();
}

fn rows(w: &oni_app::MainWindow) -> Vec<(String, bool)> {
    w.global::<Dedust>().get_rows().iter().map(|r| (r.label.to_string(), r.pending)).collect()
}

fn labels(w: &oni_app::MainWindow) -> Vec<String> {
    rows(w).into_iter().map(|(l, _)| l).collect()
}

fn healed(w: &oni_app::MainWindow) -> bool {
    rows(w).iter().all(|(_, pending)| !pending)
}

pub(crate) fn a_photo_switched_to_holds_the_last_until_its_own_and_numbers_its_corrections_from_one() {
    let root = common::Root::new("canvas-switch");
    let (folder, caches) = (root.scans(), root.caches());
    common::plain_tiff(&folder.join("A.tif"), 96, 64, 0.5);
    common::plain_tiff(&folder.join("B.tif"), 96, 64, 0.6);
    with_corrections(&folder.join("A.tif"), 1);
    with_corrections(&folder.join("B.tif"), 2);
    // SAFETY: set before any thread of this process reads it; the patches land in the check's own folder.
    unsafe { std::env::set_var("ONI_CACHES", &caches) };
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, c, d) = (w.global::<Library>(), w.global::<Canvas>(), w.global::<Dedust>());
    // B's file taken away below stays its frame's: no watch reads the folder again behind the check.
    ctl.set_watching(false);
    app.read(&folder);
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("A on the canvas", Duration::from_secs(120), || ctl.state.borrow().renders() >= 1 && c.get_frame().size().width > 0);
    // The corrections' rows are De-dust's own: written while its tab shows.
    ctl.act(oni_app::Act::Correction);
    rig.until("A's patch", Duration::from_secs(60), || rows(w).len() == 1 && healed(w));
    assert_eq!(labels(w), ["Correction 1"]);
    ctl.act(oni_app::Act::Correction);
    ctl.act(oni_app::Act::Compare);
    rig.until("A's before", Duration::from_secs(60), || c.get_before().size().width > 0);

    // B, a TIFF with no thumbnail yet, has no picture of its own: A's stays whole until B's render lands, never A's
    // before under B's name.
    ctl.state.borrow_mut().forget_tiles();
    let (renders, a_picture) = (ctl.state.borrow().renders(), c.get_frame());
    let b = lib.get_rows().iter().position(|r| r.kind == 2 && r.title == "B").expect("B's row");
    lib.invoke_row_clicked(b as i32, false, false);
    // B's reads landed, its render not yet.
    rig.pump();
    assert!(ctl.state.borrow().open_path().unwrap().ends_with("B.tif"));
    assert_eq!(c.get_frame(), a_picture, "A's picture held until B has one");
    assert_eq!(c.get_before().size().width, 0, "nothing of A's before stands under B's name");
    rig.until("B's own render", Duration::from_secs(30), || ctl.state.borrow().renders() > renders && c.get_frame().size().width > 0);
    assert_ne!(c.get_frame(), a_picture, "twin: B's render takes A's place");
    assert_eq!(labels(w), ["Correction 1"], "twin: another tab's notch or photo writes no row of De-dust's");

    // The De-dust key is on while the tab it opens shows, and goes dark when the header's DONE leaves it.
    ctl.act(oni_app::Act::Correction);
    assert_eq!(w.global::<PanelState>().get_tab(), PanelTab::Dedust, "the key lights on De-dust");
    rig.until("B's patches", Duration::from_secs(60), || rows(w).len() == 2 && healed(w));
    assert_eq!(labels(w), ["Correction 1", "Correction 2"], "B's corrections number from one, as A's did");
    d.invoke_act(oni_app::Act::Correction);
    assert_ne!(w.global::<PanelState>().get_tab(), PanelTab::Dedust, "twin: DONE leaving De-dust darkens it");
    ctl.act(oni_app::Act::Correction);

    // A double press on the brush resets its size at once, before the release.
    let rested = format!("{} px", Correction::DEFAULT_RADIUS);
    assert!(!d.invoke_press(false));
    d.invoke_drag(80.0, 200.0, false);
    d.invoke_release();
    assert_ne!(d.get_readout().as_str(), rested, "twin: the drag moved the brush");
    let start = Instant::now();
    while start.elapsed() < oni_app::system::double_click() + Duration::from_millis(50) {
        rig.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!d.invoke_press(false));
    assert!(d.invoke_press(false), "the second press is a double press");
    assert_eq!(d.get_readout().as_str(), rested, "the reset shows while the press is held");
    d.invoke_release();
    // The wheel along the brush resizes it, as every slider; a scroll across it is the pane's.
    assert!(!d.invoke_scroll(0.0, 40.0, 200.0, false), "a scroll across the track is the pane's");
    assert_eq!(d.get_readout().as_str(), rested, "twin: the scroll across left the size");
    assert!(d.invoke_scroll(40.0, 0.0, 200.0, false));
    assert_ne!(d.get_readout().as_str(), rested, "the scroll along resized the brush");

    // A notch leaves the corrections' list as it was; a correction painted adds its row to it.
    let (list, before) = (d.get_rows(), rows(w));
    w.global::<Store>().invoke_step(Field::Exposure.index(), 1);
    assert!(d.get_rows() == list && rows(w) == before, "a notch rebuilds no correction row");

    // A correction whose patch cannot be generated, its frame's file gone, is not tried again.
    std::fs::remove_file(folder.join("B.tif")).unwrap();
    let (fx, fy, fw, fh) = (c.get_frame_x(), c.get_frame_y(), c.get_frame_width(), c.get_frame_height());
    c.invoke_paint_start(fx + fw * 0.5, fy + fh * 0.3);
    c.invoke_paint_move(fx + fw * 0.6, fy + fh * 0.3);
    c.invoke_paint_end();
    assert!(d.get_rows() == list && rows(w).len() == before.len() + 1, "twin: a painted correction grows the list it has");
    assert_eq!(rows(w).last(), Some(&("Correction 3".to_string(), true)), "its patch is being generated");
    rig.until("the generation's failure", Duration::from_secs(60), || healed(w));
    w.global::<Store>().invoke_step(Field::Exposure.index(), 1);
    assert!(healed(w), "a notch starts no generation again");
}
