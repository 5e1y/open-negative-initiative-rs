//! Pick Film Base shows the whole scan while it is armed, as bare film mostly lies past the crop: a click lands on the
//! picture seen, and every way out, the pick, Escape or the key again, shows the crop again, kept as it was.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Canvas, Library, PanelState, PanelTab};
use oni_settings::cg::{Point, Rect};
use oni_settings::frame::{Geometry, RollReference};
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;

const SIZE: (usize, usize) = (300, 200);
/// The bare film, a strip down the scan's left edge, past the crop; the picture, grey, within it.
const BARE: [f32; 3] = [0.9, 0.7, 0.5];
const PICTURE: [f32; 3] = [0.35, 0.35, 0.35];
const STRIP: usize = 60;

/// A cropped roll awaiting its bare film, each frame a bare strip past its crop: its root, folder and geometry.
fn cropped_roll(name: &str, frames: &[&str]) -> (common::Root, std::path::PathBuf, Geometry) {
    let root = common::Root::new(name);
    let folder = root.scans();
    let crop = Geometry { crop: Rect::new(0.3, 0.0, 0.7, 1.0), ..Geometry::default() };
    let mut s = PipelineSettings::rest(ConversionMode::Negative, false);
    s.geometry = crop;
    s.roll_reference = Some(RollReference { id: Id::new(), stops: [0.0; 3], black: [0.1; 3], white: [0.7; 3], base: None, median: None, awaiting_base: true });
    for name in frames {
        common::pixels_tiff(&folder.join(name), SIZE.0, SIZE.1, |x, _| if x < STRIP { BARE } else { PICTURE });
        sidecar::write(&s, &folder.join(name), WriteOptions::default()).unwrap();
    }
    (root, folder, crop)
}

pub(crate) fn pick_film_base_shows_the_whole_scan_and_every_way_out_its_crop_again() {
    let (root, folder, crop) = cropped_roll("base-view", &["A.tif", "B.tif"]);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, panel, c) = (w.global::<Library>(), w.global::<PanelState>(), w.global::<Canvas>());
    app.read(&folder);
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().placed().is_some());
    panel.set_tab(PanelTab::Color);
    panel.invoke_tab_picked(PanelTab::Color);
    rig.until("the block", Duration::from_secs(60), || panel.get_base_shown() && panel.get_base_awaited());
    rig.settle();
    let framed = || ctl.state.borrow().placed().and_then(|p| p.geometry).expect("one photo's picture");
    let said = |w: usize| format!("{w} × {}", SIZE.1);
    let key = || common::click(rig, w, common::the(w, Role::Button, "PICK FILM BASE").middle());
    // Opening lays its measure window within the crop: the geometry held, not the one written, is the crop to show.
    let (written, crop) = (crop, ctl.state.borrow().store().settings().geometry);
    assert_eq!((crop.crop, framed()), (written.crop, crop), "opened on its crop");
    assert!(c.get_status().contains(&said(210)), "{}", c.get_status());

    // Armed, the whole scan and its size; Escape and the key again each give the crop back.
    let whole = crop.without_crop();
    key();
    rig.until("the whole scan", Duration::from_secs(30), || framed() == whole);
    assert!(c.get_picking_base() && c.get_status().contains(&said(300)), "{}", c.get_status());
    rig.key("\u{1b}");
    rig.until("the crop after Escape", Duration::from_secs(30), || framed() == crop);
    key();
    rig.until("the whole scan again", Duration::from_secs(30), || framed() == whole);
    key();
    rig.until("the crop after the key", Duration::from_secs(30), || framed() == crop);

    // A click on the bare strip, a place the crop hides, picks it; twin: under the crop the same place is picture.
    key();
    rig.until("the whole scan to pick on", Duration::from_secs(30), || framed() == whole && c.get_picture_width() > 0.0);
    rig.settle();
    println!("shot {}", rig.shot("base-view-armed").display());
    // The block says the whole scan shows, and the measuring window's frame lies within the crop on it, never over the
    // bare film past it; twin, unarmed, the note is the block's own.
    let note = "Whole scan, without its crop. Click bare film; the crop returns after.";
    assert!(!common::placed(w, Role::Text, note).is_empty(), "the note says the whole scan shows");
    let (left, width) = (c.get_picture_x() + c.get_picture_width() * 0.3, c.get_picture_width() * 0.7);
    assert!(c.get_window_shown(), "the measuring window shown");
    let (wx, ww) = (c.get_window_x(), c.get_window_width());
    assert!(wx >= left - 1.0 && wx + ww <= left + width + 1.0, "the window {wx} + {ww} within the crop {left} + {width}");
    let at = Point::new(0.1, 0.5);
    let size = (SIZE.0 as f64, SIZE.1 as f64);
    let on = whole.placing(size).on_frame(at);
    let under_crop = crop.placing(size).on_scan(on);
    assert!(under_crop.x * size.0 > STRIP as f64, "twin: under the crop the place is picture, {under_crop:?}");
    c.invoke_base_picked(c.get_picture_x() + c.get_picture_width() * on.x as f32, c.get_picture_y() + c.get_picture_height() * on.y as f32);
    rig.until("the base laid", Duration::from_secs(60), || panel.get_base_picked());
    rig.until("the crop after the pick", Duration::from_secs(30), || framed() == crop);
    assert!(common::placed(w, Role::Text, note).is_empty(), "twin: the pick let go, the block's own note");
    let base = ctl.state.borrow().store().settings().roll_reference.as_ref().and_then(|r| r.base).expect("a base");
    // The strip's red and blue stand apart as the bare film holds them; the grey picture reads them alike.
    assert!((base[0] / base[2] - 1.0).abs() > 0.2, "the bare strip picked, not the picture: {base:?}");
    assert!(c.get_status().contains(&said(210)), "{}", c.get_status());
}

/// Skip pressed while the pick is armed lets the pick go with the block it folds, and the canvas shows the crop again. A
/// roll of one photo has no other frame's write to land after it, which would render the crop anyway.
pub(crate) fn skip_while_the_pick_is_armed_shows_the_crop_again() {
    let (root, folder, written) = cropped_roll("base-view-skip", &["A.tif"]);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, panel) = (w.global::<Library>(), w.global::<PanelState>());
    app.read(&folder);
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().placed().is_some());
    panel.set_tab(PanelTab::Color);
    panel.invoke_tab_picked(PanelTab::Color);
    rig.until("the block", Duration::from_secs(60), || panel.get_base_shown() && panel.get_base_awaited());
    rig.settle();
    let framed = || ctl.state.borrow().placed().and_then(|p| p.geometry).expect("one photo's picture");
    let crop = ctl.state.borrow().store().settings().geometry;
    assert_eq!(crop.crop, written.crop, "opened on its crop");
    // Twin: armed, the canvas shows the whole scan.
    common::click(rig, w, common::the(w, Role::Button, "PICK FILM BASE").middle());
    rig.until("the whole scan", Duration::from_secs(30), || framed() == crop.without_crop());
    common::click(rig, w, common::the(w, Role::Button, "Skip").middle());
    rig.until("the roll skipped", Duration::from_secs(60), || !panel.get_base_awaited() && panel.get_base_folded());
    rig.until("the crop after Skip", Duration::from_secs(30), || framed() == crop);
    assert!(!w.global::<Canvas>().get_picking_base(), "the pick let go with the block");
}
