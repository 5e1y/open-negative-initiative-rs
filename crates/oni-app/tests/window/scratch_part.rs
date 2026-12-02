//! A faint scratch over a part of the film: Sensitivity shows and hides it with no other click, its lines and its repair
//! stop about where it does, and the slider is kept for the next photo.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, Canvas, Library, Scratches};
use oni_settings::sidecar::{self, WriteOptions};
use slint::{ComponentHandle, Model};
use std::time::Duration;

use crate::common;
use crate::scratches::{HIGH, film_of, negative, row};

const WIDE: u32 = 2600;
/// Where the scratch shows.
const SHOWN: std::ops::Range<f64> = 900.0..1500.0;
/// The share of the silver it took on A, shown at rest and not at the least Sensitivity, and on B, whose repair shows.
const SHARES: [(&str, f64); 2] = [("A.tif", 0.04), ("B.tif", 0.3)];

pub(crate) fn a_faint_part_of_a_scratch_answers_the_slider_and_its_repair_stops_with_it() {
    let root = common::Root::new("scratch-part");
    let (folder, caches) = (root.scans(), root.caches());
    let settings = negative(Some([0.12, 0.14, 0.16]));
    let base = oni_measure::scratch::base::light(&settings).expect("a base");
    for (name, share) in SHARES {
        film_of(&folder.join(name), base, (WIDE, 0), |x| if SHOWN.contains(&x) { share } else { 0.0 });
        sidecar::write(&settings, &folder.join(name), WriteOptions::default()).unwrap();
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
        lib.invoke_tile_clicked(tile, false, false);
        lib.invoke_tile_clicked(tile, false, false);
        rig.until("the photo on the canvas", Duration::from_secs(120), || ctl.state.borrow().placed().is_some());
        rig.settle();
        ctl.act(Act::Scratches);
        rig.settle();
    };
    let click = |x: f64| {
        let (px, py, pw, ph) = (c.get_picture_x(), c.get_picture_y(), c.get_picture_width(), c.get_picture_height());
        c.invoke_scratch_clicked(px + pw * (x / f64::from(WIDE)) as f32, py + ph * (row(x) / f64::from(HIGH)) as f32);
        rig.until("the search", Duration::from_secs(60), || !t.get_note().starts_with("Looking"));
    };
    let level = || t.get_sensitivity();
    open(0);
    assert_eq!((level(), t.get_sensitivity_text().as_str()), (0.5, "50%"), "at rest in the middle");
    click(1200.0);
    assert!(t.get_found(), "{}", t.get_note());

    // Down, the line goes and the tool says to raise it; back up, the same line shows, nothing clicked again.
    let lines = c.get_scratch_lines();
    while level() > 0.0 && t.get_found() {
        t.invoke_sensitivity_step(-5);
    }
    let fell = level();
    assert!(!t.get_found() && c.get_scratch_lines().is_empty(), "shown still at {fell}");
    assert!(t.get_note().contains("raise Sensitivity"), "{}", t.get_note());
    while level() < 0.5 {
        t.invoke_sensitivity_step(5);
    }
    assert!(t.get_found() && c.get_scratch_lines() == lines, "the same line back");
    println!("the line goes at {fell}");
    rig.settle();
    println!("shot {}", rig.shot("scratch_part_found").display());
    // Twin: a click where it shows no more finds none at the same Sensitivity.
    click(2300.0);
    assert!(!t.get_found(), "{}", t.get_note());

    // The slider stays where the hand leaves it on the next photo; a double press rests it.
    t.invoke_sensitivity_step(20);
    let kept = level();
    assert!((kept - 0.7).abs() < 1e-3, "{kept}");
    ctl.act(Act::ToggleMode);
    std::thread::sleep(oni_app::system::double_click() + Duration::from_millis(50));
    open(1);
    assert_eq!(level(), kept);
    assert!(!t.invoke_sensitivity_press(false), "twin: one press rests nothing");
    assert!(t.invoke_sensitivity_press(false));
    assert_eq!(level(), 0.5);

    click(1200.0);
    let pixels = || c.get_frame().to_rgba8().expect("a photo on the canvas");
    let before = pixels();
    common::click(rig, w, common::the(w, Role::Button, "REPAIR").middle());
    rig.until("its patches", Duration::from_secs(60), || t.get_rows().row_count() == 1 && t.get_rows().iter().all(|r| !r.pending && !r.failed));
    let path = ctl.state.borrow().store().settings().scratches[0].path.clone();
    let (first, last) = (path[0].x * f64::from(WIDE), path[path.len() - 1].x * f64::from(WIDE));
    assert!((500.0..=900.0).contains(&first) && (1500.0..=1900.0).contains(&last), "{first} to {last}");
    // The photo itself: changed along the scratch, and past the repair's ends by no more than each render's dither.
    let wide = before.width() as usize;
    let scale = wide as f64 / f64::from(WIDE);
    let moved = |from: f64, to: f64| {
        let now = pixels();
        let columns = (from * scale).ceil() as usize..(to * scale).floor() as usize;
        assert!(columns.len() > 20 && now.as_slice().len() == before.as_slice().len());
        let off = |(i, (a, b)): (usize, (&slint::Rgba8Pixel, &slint::Rgba8Pixel))| if columns.contains(&(i % wide)) { a.g.abs_diff(b.g) } else { 0 };
        now.as_slice().iter().zip(before.as_slice()).enumerate().map(off).max().unwrap_or(0)
    };
    rig.until("the repair on the photo", Duration::from_secs(30), || moved(SHOWN.start, SHOWN.end) > 6);
    rig.settle();
    let (off_before, off_after) = (moved(0.0, first - 20.0), moved(last + 20.0, f64::from(WIDE)));
    assert!(off_before <= 2 && off_after <= 2, "past its ends: {off_before} and {off_after}");
    println!("shot {}", rig.shot("scratch_part_repaired").display());
}
