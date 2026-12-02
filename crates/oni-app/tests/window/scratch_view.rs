//! Scratches shows the whole scan under its turns, mirrors and angle, a click lies on the picture seen, and every way
//! out shows the crop again, kept as it was.

use oni_app::{Act, Canvas, Library, PanelState, PanelTab, Scratches};
use oni_settings::PipelineSettings;
use oni_settings::cg::{Point, Rect};
use oni_settings::frame::Geometry;
use oni_settings::sidecar::{self, WriteOptions};
use slint::ComponentHandle;
use std::time::Duration;

use crate::common;
use crate::scratches::{HIGH, WIDE, film, negative, row};

pub(crate) fn scratches_shows_the_whole_scan_and_every_way_out_its_crop_again() {
    let root = common::Root::new("scratch-view");
    let (folder, caches) = (root.scans(), root.caches());
    let size = (f64::from(WIDE), f64::from(HIGH));
    let based = negative(Some([0.12, 0.14, 0.16]));
    let base = oni_measure::scratch::base::light(&based).expect("a base");
    // A crop counts up from the scan's foot. The scratch, about 0.38 down the scan, lies past the first three crops and
    // within the last.
    let hidden = Geometry { crop: Rect::new(0.2, 0.05, 0.6, 0.45), ..Geometry::default() };
    let (mut turned, mut mirrored) = (hidden, hidden.straightened(2.0, size));
    turned.rotate(1, size);
    mirrored.mirror();
    let seen = Geometry { crop: Rect::new(0.3, 0.4, 0.5, 0.4), ..Geometry::default() };
    let framings = [("A.tif", hidden), ("B.tif", turned), ("C.tif", mirrored), ("D.tif", seen)];
    for (name, geometry) in framings {
        film(&folder.join(name), base, WIDE);
        sidecar::write(&PipelineSettings { geometry, ..based.clone() }, &folder.join(name), WriteOptions::default()).unwrap();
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
    let gallery = || {
        ctl.act(Act::ToggleMode);
        std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    };
    let open = |tile: i32| {
        lib.invoke_tile_clicked(tile, false, false);
        lib.invoke_tile_clicked(tile, false, false);
        rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().placed().is_some());
        rig.settle();
    };
    let shown = || ctl.state.borrow().placed().expect("a picture on the canvas");
    let framed = || shown().geometry.expect("one photo's picture");
    let saved = || ctl.state.borrow().store().settings().clone();
    let tool = || w.global::<PanelState>().get_tab() == PanelTab::Scratches;
    // A place of the scan on the canvas, by a framing of it laid where the picture lies.
    let click = |geometry: &Geometry, at: Point| {
        let p = geometry.placing(size).on_frame(at);
        let (x, y, pw, ph) = (c.get_picture_x(), c.get_picture_y(), c.get_picture_width(), c.get_picture_height());
        c.invoke_scratch_clicked(x + pw * p.x as f32, y + ph * p.y as f32);
    };
    let on = Point::new(700.0 / size.0, row(700.0) / size.1);
    let followed = || {
        rig.until("the scratch found", Duration::from_secs(60), || !t.get_note().starts_with("Looking"));
        assert!(t.get_found() && !c.get_scratch_lines().is_empty(), "{}", t.get_note());
    };
    for (i, (name, geometry)) in framings.iter().enumerate() {
        open(i as i32);
        let (before, cropped) = (saved(), shown());
        assert_eq!((before.geometry, framed()), (*geometry, *geometry), "{name}: opened on its crop");
        let file = std::fs::read(sidecar::url_for(&folder.join(name))).unwrap();
        let whole = geometry.without_crop();
        ctl.act(Act::Scratches);
        rig.until("the whole scan", Duration::from_secs(30), || framed() == whole);
        rig.settle();
        println!("shot {}", rig.shot(&format!("scratch_view_{}", &name[..1])).display());
        // The status line says the size shown, the whole scan's; twin: the photo's own, cropped, is another.
        let said = |full: (f64, f64)| format!("{:.0} × {:.0}", full.0, full.1);
        assert!(c.get_status().ends_with(&said(shown().full)) && said(shown().full) != said(cropped.full), "{}", c.get_status());
        // Twin: the crop showed less of it.
        assert!(shown().full.0 * shown().full.1 > 1.5 * cropped.full.0 * cropped.full.1, "{name}: {:?} {:?}", shown().full, cropped.full);
        let p = geometry.placing(size).on_frame(on);
        let inside = (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y);
        assert_eq!(inside, i == 3, "{name}: past the crop, but for the last");
        click(&whole, on);
        followed();
        if geometry.angle != 0.0 {
            // The whole view's bare corner is no film: a click there asks nothing. Twin: it lies off the scan.
            let corner = whole.placing(size).on_scan(Point::new(0.002, 0.002));
            assert!(!(0.0..=1.0).contains(&corner.x) || !(0.0..=1.0).contains(&corner.y), "{corner:?}");
            let note = t.get_note();
            click(&whole, corner);
            assert_eq!((t.get_note(), t.get_found()), (note, true), "{name}: the corner asks nothing");
        }
        // Out by each way in turn, the crop back on the canvas and nothing written.
        let ways: [(&str, &dyn Fn()); 5] = [
            ("its key", &|| ctl.act(Act::Scratches)),
            ("Cancel", &|| ctl.act(Act::CancelTool)),
            ("Escape", &|| rig.key("\u{1b}")),
            ("Return", &|| rig.key("\r")),
            ("another tool", &|| {
                ctl.act(Act::Correction);
                assert!(!tool());
                ctl.act(Act::Correction);
            }),
        ];
        for (way, out) in ways {
            if !tool() {
                ctl.act(Act::Scratches);
                rig.until("the whole scan again", Duration::from_secs(30), || framed() == whole);
            }
            out();
            assert!(!tool(), "{name}: {way} leaves the tool");
            rig.until("the crop again", Duration::from_secs(30), || framed() == *geometry);
            rig.until("its own size said again", Duration::from_secs(10), || c.get_status().ends_with(&said(cropped.full)));
            assert_eq!((shown().full, saved() == before), (cropped.full, true), "{name}: {way}");
        }
        // Left for the gallery from the tool, the photo opens on its crop.
        ctl.act(Act::Scratches);
        rig.until("the whole scan once more", Duration::from_secs(30), || framed() == whole);
        gallery();
        rig.settle();
        assert_eq!(std::fs::read(sidecar::url_for(&folder.join(name))).unwrap(), file, "{name}: its file as it was");
    }

    // A click before the whole scan lands lies on the cropped picture still seen; twin: read on the whole scan, the
    // same place of the canvas lies off the scratch.
    open(3);
    let seen_scan = seen.placing(size).on_frame(on);
    let misread = seen.without_crop().placing(size).on_scan(seen_scan);
    assert!((misread.y * size.1 - row(misread.x * size.0)).abs() > 30.0, "{misread:?}");
    let renders = app.hold_renders();
    ctl.act(Act::Scratches);
    assert_eq!(framed(), seen, "the crop still seen");
    click(&seen, on);
    drop(renders);
    followed();
    rig.until("the whole scan at last", Duration::from_secs(30), || framed() == seen.without_crop());
    rig.settle();
    assert!(t.get_found() && !c.get_scratch_lines().is_empty(), "its lines follow onto the whole scan");
    println!("shot {}", rig.shot("scratch_view_early").display());
}
