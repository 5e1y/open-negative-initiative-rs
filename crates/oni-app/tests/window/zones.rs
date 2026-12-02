//! The Zone System's overlay switched, kept, laid with its render, following the view, hidden where it must be and
//! given back by an Undo; on, a slider's picture comes at most a frame later and the histogram keeps its pace.

use i_slint_backend_testing::{AccessibleRole, ElementHandle};
use oni_app::fields::Field;
use oni_app::preferences::{self, Preferences};
use oni_app::{Act, Canvas, Library, Store, Zones};
use slint::platform::Key;
use slint::{ComponentHandle, Model};
use std::time::{Duration, Instant};

use crate::common;

/// Where the layout put the element `id`, in window points.
fn rect(w: &oni_app::MainWindow, id: &str) -> [f32; 4] {
    let e = ElementHandle::find_by_element_id(w, id).next().unwrap_or_else(|| panic!("the element {id}"));
    let (at, size) = (e.absolute_position(), e.size());
    [at.x, at.y, size.width, size.height]
}

fn near(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(&b).all(|(p, q)| (p - q).abs() <= 0.5)
}

/// The overlay on the canvas, read by assistive tools as the strip's line; a hidden one is out of the search.
fn overlay(w: &oni_app::MainWindow) -> Option<common::Placed> {
    common::placed(w, AccessibleRole::Image, &w.global::<Zones>().get_summary()).first().copied()
}

/// Where the whole photo lies, in window points: the render's place moved to the image's.
fn photo(w: &oni_app::MainWindow) -> [f32; 4] {
    let c = w.global::<Canvas>();
    let after = rect(w, "CanvasCard::after");
    [after[0] - c.get_frame_x() + c.get_image_x(), after[1] - c.get_frame_y() + c.get_image_y(), c.get_image_width(), c.get_image_height()]
}

/// The window in each language it reads, the zones laid anew in it; English alone on the live interface.
fn shots(app: &common::App, name: &str) {
    use oni_i18n::Language::{English, French, Spanish};
    let (ctl, z) = (&app.shell.ctl, app.shell.window.global::<Zones>());
    for language in [French, Spanish, English] {
        common::speak(&app.shell.window, language);
        app.rig.settle();
        if common::placed(&app.shell.window, AccessibleRole::Button, oni_i18n::tr("EXPORT")).is_empty() {
            println!("{language:?}: the live interface reads English, judged on the app profile");
            continue;
        }
        // The strip's line follows the language picked, read off the zones shown.
        if ctl.state.borrow().zones_shown().is_some() {
            let head = oni_i18n::tr!("Zones: {shares}", shares = "");
            assert!(z.get_summary().starts_with(head.as_str()), "{language:?}: {}", z.get_summary());
            assert!(language == English || head != "Zones: ", "twin: English would read so");
        }
        println!("shot {}", app.rig.shot(&format!("zones_{name}-{}", language.key())).display());
    }
}

/// A drag of `notches` steps on `field` at a trackpad's pace, every landing laid as it comes.
fn drag(app: &common::App, field: Field, notches: usize) {
    let store = app.shell.window.global::<Store>();
    let field = field.index();
    store.invoke_press(field, false);
    for k in 1..=notches {
        store.invoke_drag(field, 2.0 * k as f32, 300.0, false);
        let next = Instant::now() + Duration::from_micros(8_333);
        while Instant::now() < next {
            app.rig.pump();
            std::thread::sleep(Duration::from_micros(500));
        }
    }
    store.invoke_release(field);
    app.rig.quiet(&app.shell.ctl);
}

pub(crate) fn the_zones_switch_follow_the_photo_and_hide_under_its_tools() {
    let root = common::Root::new("zones");
    let folder = root.scans();
    common::graded_tiff(&folder.join("A.tif"), 3000, 2000, 0.6);
    common::graded_tiff(&folder.join("B.tif"), 3000, 2000, 0.4);
    let support = root.support();
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (z, c) = (w.global::<Zones>(), w.global::<Canvas>());
    app.edit_first();
    rig.quiet(&ctl);

    // Off at first: nothing measured, nothing shown, the key offers them.
    assert!(!z.get_on() && !z.get_laid() && overlay(w).is_none());
    assert_eq!(app.zones_measured(), 0, "off, no render measures a zone");
    let key = common::keys_named(w, "Show the Zones");
    assert_eq!(key.len(), 1, "one key by the zoom");
    common::click(rig, w, key[0].middle());
    rig.until("the zones laid", Duration::from_secs(60), || z.get_laid());
    rig.settle();
    assert!(z.get_on(), "the switch on");
    // Shown once the photo's flight and its stand-in have landed.
    rig.until("the overlay shown", Duration::from_secs(10), || overlay(w).is_some());
    assert_eq!(common::keys_named(w, "Hide the Zones").len(), 1, "the key offers to hide them");
    let laid = ctl.state.borrow().zones_shown().expect("the zones the canvas shows");
    assert_eq!(z.get_lines().as_str(), oni_app::zones::outline(&laid.map), "the lines are the render's own zones'");
    assert!(z.get_labels().row_count() > 1, "the graded photo holds several zones");
    let shares: f32 = z.get_slots().iter().map(|s| s.share).sum();
    assert!(z.get_slots().row_count() == 11 && (shares - 1.0).abs() < 1e-3, "eleven slots sharing the frame: {shares}");
    assert!(near(rect(w, "ZonesLayer::overlay"), photo(w)), "on the photo at fit");
    assert_eq!(Preferences::load(&support).bool(preferences::ZONES), Some(true), "kept for the next launch");
    shots(&app, "on");

    // Lifted ends hatch the zones the print cannot reach; the lifts undone, every zone is in reach again.
    drag(&app, Field::BlackLift, 50);
    drag(&app, Field::WhiteLift, 50);
    let reach = || z.get_slots().iter().map(|s| s.reach).collect::<Vec<_>>();
    assert!(!reach()[0] && !reach()[10], "{:?}", reach());
    shots(&app, "hatched");
    (0..2).for_each(|_| ctl.act(Act::Undo));
    rig.quiet(&ctl);
    assert!(reach().iter().all(|r| *r), "twin: at rest every zone is in reach");
    let measured = app.zones_measured();

    // The widest figures the strip can hold, every slot at 100 %, stay inside the panel.
    let kept = z.get_slots();
    let full: Vec<oni_app::ZoneSlot> = kept.iter().map(|s| oni_app::ZoneSlot { percent: "100%".into(), ..s }).collect();
    z.set_slots(slint::ModelRc::new(slint::VecModel::from(full)));
    rig.settle();
    let strip = common::the(w, AccessibleRole::Text, &z.get_summary());
    let figures = common::placed(w, AccessibleRole::Text, "100%");
    assert_eq!(figures.len(), 11);
    let end = figures.iter().map(|f| f.x + f.width).fold(0.0, f32::max);
    assert!(end <= strip.x + strip.width + 0.5, "the figures run to {end}, past the strip {strip:?}");
    assert!(figures.windows(2).all(|p| p[1].x >= p[0].x + p[0].width), "the figures overlap: {figures:?}");
    println!("shot {}", rig.shot("zones_full").display());
    z.set_slots(kept);

    // 100 % and a pan: the overlay follows the photo, its zones kept.
    let fit = photo(w);
    c.invoke_double_clicked();
    rig.quiet(&ctl);
    c.invoke_grabbed(400.0, 300.0);
    (1..=4).for_each(|k| c.invoke_dragged(400.0 - 15.0 * k as f32, 300.0 - 10.0 * k as f32));
    rig.quiet(&ctl);
    assert!(photo(w)[2] > fit[2] * 1.5, "twin: the photo grew {fit:?} → {:?}", photo(w));
    assert!(near(rect(w, "ZonesLayer::overlay"), photo(w)), "on the photo zoomed and panned");
    assert_eq!(app.zones_measured(), measured, "a zoom and a pan read the zones kept");
    ctl.act(Act::Fit);
    rig.quiet(&ctl);

    // Compare: the After side alone, the overlay still on the photo.
    ctl.act(Act::Compare);
    rig.until("the before", Duration::from_secs(60), || c.get_before().size().width > 0);
    rig.quiet(&ctl);
    let (layer, side) = (overlay(w).expect("the overlay under Compare"), rect(w, "ZonesLayer::after-side"));
    assert!((side[0] - layer.x - layer.width * c.get_split()).abs() <= 0.5 && side[0] > layer.x, "from the split on: {side:?}");
    assert!(near(rect(w, "ZonesLayer::overlay"), photo(w)));
    shots(&app, "compare");
    ctl.act(Act::Compare);
    rig.quiet(&ctl);

    // Under a tool none shows, back as it is left.
    for tool in [Act::Framing, Act::Correction, Act::Scratches] {
        ctl.act(tool);
        rig.quiet(&ctl);
        assert!(overlay(w).is_none(), "{tool:?} hides the zones");
        ctl.act(tool);
        rig.until("the zones back", Duration::from_secs(60), || z.get_laid());
        rig.settle();
        assert!(overlay(w).is_some(), "back after {tool:?}");
    }

    // A slider moves the zones; Undo gives the earlier ones back.
    let before = z.get_lines();
    drag(&app, Field::Exposure, 12);
    assert_ne!(z.get_lines(), before, "twin: Exposure moved the zones");
    ctl.act(Act::Undo);
    rig.quiet(&ctl);
    assert_eq!(z.get_lines(), before, "Undo gives the zones back");

    // The shortcut switches them off, and nothing is measured then; on again.
    rig.chord_with(&[Key::Control, Key::Alt], "y");
    rig.quiet(&ctl);
    assert!(!z.get_on() && !z.get_laid() && overlay(w).is_none());
    assert_eq!(Preferences::load(&support).bool(preferences::ZONES), Some(false));
    let measured = app.zones_measured();
    drag(&app, Field::Exposure, 6);
    assert_eq!(app.zones_measured(), measured, "off, a slider measures no zone");
    ctl.act(Act::Undo);
    rig.chord_with(&[Key::Control, Key::Alt], "y");
    rig.until("the zones on by the shortcut", Duration::from_secs(60), || z.get_laid());

    // Two photos together: none shows, the readout says why.
    ctl.act(Act::ToggleMode);
    rig.pump();
    let lib = w.global::<Library>();
    (0..2).for_each(|i| lib.invoke_tile_clicked(i, i > 0, false));
    rig.pump();
    lib.invoke_tile_opened(0);
    rig.until("two frames together", Duration::from_secs(120), || c.get_status().as_str() == "2 frames together");
    rig.quiet(&ctl);
    assert!(overlay(w).is_none() && !z.get_laid() && z.get_note().as_str() == "Zones show on one photo at a time");
    shots(&app, "together");
}

/// The notch renders' p99 end to end and the image's gap p50 since `from`, in ms, read off the bench's line.
fn centiles(ctl: &oni_app::app::Ctl, from: usize) -> (f64, f64) {
    let line = ctl.state.borrow().notches().summary(from, "zones");
    let after = |key: &str| line.split(key).nth(1).and_then(|r| r.trim_start().split(' ').next()).and_then(|v| v.parse().ok()).unwrap_or(f64::NAN);
    println!("{line}");
    (after("p99 "), after("gap p50 "))
}

/// A bench, `ONI_BENCH_ZONES=1`, on a quiet machine: the bounds compare two timed drags, which a run of every check at
/// once makes noise of.
pub(crate) fn a_slider_s_picture_comes_at_most_a_frame_later_with_the_zones_and_the_histogram_keeps_its_pace() {
    if std::env::var_os("ONI_BENCH_ZONES").is_none() {
        return eprintln!("ONI_BENCH_ZONES is unset: the zones' latency is not timed");
    }
    let root = common::Root::new("zones-latency");
    common::graded_tiff(&root.scans().join("A.tif"), 4000, 2667, 0.6);
    let Some(app) = common::launch(root).size(1440, 900).show() else { return };
    let (ctl, z) = (app.shell.ctl.clone(), app.shell.window.global::<Zones>());
    app.edit_first();
    app.rig.quiet(&ctl);
    // Off, then on: the same drag of 120 notches, each run after one to warm the kernels.
    let mut runs = Vec::new();
    for on in [false, true] {
        if z.get_on() != on {
            ctl.act(Act::Zones);
            app.rig.until("the zones laid", Duration::from_secs(60), || z.get_laid());
        }
        drag(&app, Field::Exposure, 30);
        ctl.act(Act::Undo);
        app.rig.quiet(&ctl);
        let (from, counted, began) = (ctl.state.borrow().notches().count(), ctl.state.borrow().notches().histogram_count(), Instant::now());
        drag(&app, Field::Exposure, 120);
        let took = began.elapsed().as_secs_f64();
        let histograms = (ctl.state.borrow().notches().histogram_count() - counted) as f64 / took;
        let (p99, gap) = centiles(&ctl, from);
        println!("zones {}: p99 {p99:.1} ms, gap p50 {gap:.1} ms, {histograms:.0} histograms a second", if on { "on" } else { "off" });
        runs.push((p99, gap, histograms));
        ctl.act(Act::Undo);
        app.rig.quiet(&ctl);
    }
    // Panned at 100 %, each frame drawn whole: the overlay's lines and numerals on the window's own cost.
    app.shell.window.global::<Canvas>().invoke_double_clicked();
    app.rig.quiet(&ctl);
    for on in [false, true] {
        if z.get_on() != on {
            ctl.act(Act::Zones);
            app.rig.quiet(&ctl);
        }
        let c = app.shell.window.global::<Canvas>();
        c.invoke_grabbed(600.0, 400.0);
        let mut draws: Vec<f64> = (1..=60)
            .map(|k| {
                c.invoke_dragged(600.0 - 3.0 * k as f32, 400.0 - 2.0 * k as f32);
                let began = Instant::now();
                app.rig.drawn();
                began.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        draws.sort_by(f64::total_cmp);
        println!("panned, zones {}: a frame drawn in p50 {:.1} ms, p99 {:.1} ms", if on { "on" } else { "off" }, draws[30], draws[59]);
        app.rig.quiet(&ctl);
    }
    if common::stretch() > 1 {
        return println!("SKIPPED the latency's bound: a software adapter");
    }
    let ((off, _, off_rate), (on, gap, on_rate)) = (runs[0], runs[1]);
    assert!(on - off <= 8.3, "the zones add {:.1} ms to the p99 end to end ({off:.1} → {on:.1})", on - off);
    assert!(gap <= 1000.0 / 60.0, "the image at {:.0} fps with the zones", 1000.0 / gap);
    assert!(on_rate >= off_rate * 0.8, "the histogram slowed from {off_rate:.0} to {on_rate:.0} a second");
}
