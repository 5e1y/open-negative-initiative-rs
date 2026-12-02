//! A digital photo's film effects, in its Film block under Shooting exposure, through the window's pointer: a press on
//! Grain's or Halation's rail lays it, the block's Reset shows and the frame renders again; a fainter dose glows less,
//! never none; a film mode shows none.

use i_slint_backend_testing::AccessibleRole;
use oni_app::{Canvas, Library, PanelState, Store};
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

/// The open's balance and, the mode on a photo it serves, its White point read ahead kept in the sidecar for the photo as
/// it stands, late on a software adapter: a check taking the sidecar as it rests waits for both.
pub(crate) fn readings_kept(rig: &common::Rig, ctl: &oni_app::app::Ctl, path: &Path) {
    let read = || oni_app::measuring::fingerprint(&path.to_string_lossy(), ctl.state.borrow().store().settings());
    let balance = || oni_settings::sidecar::auto_balance(path, false).map(|k| k.fingerprint);
    let white = || oni_settings::sidecar::auto_white(path, false).map(|k| k.fingerprint);
    let whites = oni_core::auto::Modes::current().white && oni_core::auto::whitens(ctl.state.borrow().store().settings());
    rig.until("the readings ahead kept", Duration::from_secs(30), || read().is_some() && balance() == read() && (!whites || white() == read()));
}

/// The photo shown: the first photo of `ONI_RAW_DIR`, else a graded TIFF.
pub(crate) fn photo(folder: &Path) -> String {
    std::fs::create_dir_all(folder).unwrap();
    if let Some(dir) = std::env::var_os("ONI_RAW_DIR") {
        let kind = |p: &Path| p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut photos: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| ["nef", "rw2", "jpg", "tif"].contains(&kind(p).as_str())).collect();
        photos.sort();
        if let Some(photo) = photos.first() {
            let name = photo.file_name().unwrap().to_string_lossy().into_owned();
            std::fs::copy(photo, folder.join(&name)).unwrap();
            return name;
        }
    }
    common::graded_tiff(&folder.join("A.tif"), 2400, 1600, 0.7);
    "A.tif".into()
}

/// A press on the rail of the slider named `label`, at `share` of its travel.
pub(crate) fn press_rail(rig: &common::Rig, w: &oni_app::MainWindow, label: &str, share: f32) {
    let slider = common::rail(w, label);
    let at = LogicalPosition::new(slider.x + 10.0 + share * (slider.width - 20.0), slider.y + slider.height - 13.0);
    rig.window.dispatch_event(WindowEvent::PointerMoved { position: at });
    rig.window.dispatch_event(WindowEvent::PointerPressed { position: at, button: PointerEventButton::Left });
    rig.window.dispatch_event(WindowEvent::PointerReleased { position: at, button: PointerEventButton::Left });
    rig.pump();
}

/// A shell on the scans' one photo, open in the editor and rendered as a digital photo.
pub(crate) fn opened(root: common::Root) -> Option<common::App> {
    // Tall enough for every Film Effects row, the colour line included, unscrolled.
    let app = common::launch(root).size(1280, 2160).show()?;
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    app.read(&app.root.scans());
    w.global::<Library>().invoke_tile_opened(0);
    rig.until("the photo rendered", Duration::from_secs(120), || ctl.state.borrow().renders() >= 1);
    rig.settle();
    let n = ctl.state.borrow().renders();
    w.global::<PanelState>().invoke_film_type_picked(3);
    rig.until("the digital photo rendered", Duration::from_secs(60), || ctl.state.borrow().renders() > n);
    rig.settle();
    assert_eq!(ctl.state.borrow().store().settings().mode, oni_settings::ConversionMode::Digital);
    Some(app)
}

/// The view stepped up to 100 %.
pub(crate) fn at_full_size(rig: &common::Rig, ctl: &std::rc::Rc<oni_app::app::Ctl>) {
    for _ in 0..oni_app::viewport::ZOOM_STEPS.len() {
        if ctl.state.borrow().viewport().scale == Some(1.0) {
            break;
        }
        let n = ctl.state.borrow().renders();
        ctl.act(oni_app::Act::Larger);
        rig.until("a rung's render", Duration::from_secs(60), || ctl.state.borrow().renders() > n);
    }
    rig.settle();
    assert_eq!(ctl.state.borrow().viewport().scale, Some(1.0), "the view at 100 %");
}

pub(crate) fn a_press_on_grains_rail_lays_the_grain_and_renders_it() {
    let root = common::Root::new("film-grain");
    let name = photo(&root.join("Scans"));
    let Some(app) = opened(root) else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    assert!(ctl.state.borrow().open_path().is_some_and(|p| p.ends_with(&name)));

    let grain = || ctl.state.borrow().store().settings().grain;
    let g = w.global::<Store>();
    let rest = oni_settings::blocks::Grain::default();
    assert!(grain().amount == oni_settings::blocks::Grain::DIGITAL_AMOUNT && !g.get_film_modified(), "the photo opens with its grain at rest");
    // Grain size reads in the photo's own full-resolution pixels.
    let long = ctl.state.borrow().scan_long().expect("the decode landed");
    println!("a scan {long} px long: Grain size {}", g.get_grain_size_readout());
    let readout = g.get_grain_size_readout().to_string();
    assert!(readout.starts_with(&format!("{:.1} px · ", oni_settings::blocks::Grain::pixels(rest.size, long))), "{readout} on a scan {long} long");
    let renders = ctl.state.borrow().renders();
    press_rail(rig, w, "Grain", 0.8);
    rig.until("the grain rendered", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    rig.settle();
    let laid = grain();
    // The rail's notch nearest the press: the fifth of six.
    assert_eq!(laid.amount, oni_settings::effect_levels::GRAIN_AMOUNT[4], "the press lays Grain on the notch under it: {laid:?}");
    assert!(g.get_film_modified(), "the block's Reset shows");
    // Twin: the press reached Grain alone, its size at rest.
    assert_eq!(laid.size, rest.size, "Grain size moved: {laid:?}");
    println!("shot {}", rig.shot("film-effects-grain-fit").display());
    // At 100 %, where the grain's cells are a pixel or two.
    at_full_size(rig, &ctl);
    println!("shot {}", rig.shot("film-effects-grain-100").display());
    // The effects follow Shooting exposure in the Film block, over the Colour block; twin: a negative keeps its grain unshown.
    let at = |role, text| common::placed(w, role, text).into_iter().map(|p| p.y).fold(f32::NAN, f32::max);
    let (exposure, grain_rail, colour) = (at(AccessibleRole::Slider, "Shooting exposure"), at(AccessibleRole::Slider, "Grain"), at(AccessibleRole::Text, "Colour"));
    assert!(exposure < grain_rail && grain_rail < colour, "Grain under Shooting exposure, in the Film block: {exposure} {grain_rail} {colour}");
    assert!(common::placed(w, AccessibleRole::Text, "Film Effects").is_empty(), "no Film Effects block of its own");
    w.global::<PanelState>().invoke_film_type_picked(0);
    rig.settle();
    assert_eq!(grain(), laid, "a film mode keeps the grain for a later Digital");
    assert!(common::placed(w, AccessibleRole::Slider, "Grain").is_empty(), "a negative lays no film effect");
}

pub(crate) fn a_press_on_halations_rail_makes_a_highlight_glow_red() {
    let root = common::Root::new("film-halation");
    // A night: a lit window, a lamp and a thin wire of light on a dark ground.
    std::fs::create_dir_all(root.join("Scans")).unwrap();
    common::pixels_tiff(&root.join("Scans/A.tif"), 2400, 1600, |x, y| {
        let (fx, fy) = (x as f32, y as f32);
        let window = (900.0..1300.0).contains(&fx) && (500.0..900.0).contains(&fy);
        let lamp = (fx - 1700.0).powi(2) + (fy - 1100.0).powi(2) < 60.0 * 60.0;
        let wire = (fy - 1300.0).abs() < 2.0 && (400.0..1400.0).contains(&fx);
        if window || lamp || wire { [1.0; 3] } else { [0.0; 3] }
    });
    let Some(app) = opened(root) else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let halation = || ctl.state.borrow().store().settings().halation;
    let g = w.global::<Store>();
    let rest = oni_settings::VirtualStock::NEUTRAL.effects().halation;
    assert!(halation() == rest && rest.amount > 0.0 && !g.get_film_modified(), "the photo opens on the neutral film's halation");
    // The red of a band beside the lit window's right edge, 6 to 30 pixels of the scan out, on the canvas.
    let canvas = w.global::<Canvas>();
    let ring = || -> f32 {
        let frame = canvas.get_frame().to_rgba8().expect("the canvas shows the photo");
        let k = frame.width() as f32 / 2400.0;
        let band = |a: f32, b: f32| (a * k).ceil() as usize..(b * k).floor() as usize;
        let reds: Vec<f32> = band(600.0, 800.0).flat_map(|y| band(1306.0, 1330.0).map(move |x| (x, y))).map(|(x, y)| f32::from(frame.as_slice()[y * frame.width() as usize + x].r)).collect();
        reds.iter().sum::<f32>() / reds.len() as f32
    };
    let rendered = |rig: &common::Rig, what: &str, press: &dyn Fn()| {
        let renders = ctl.state.borrow().renders();
        press();
        rig.until(what, Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
        rig.settle();
    };
    rendered(rig, "no halation rendered", &|| press_rail(rig, w, "Halation", 0.02));
    assert_eq!(halation().amount, 0.0, "a press at the rail's foot lays none");
    let unlit = ring();
    rendered(rig, "the halation rendered", &|| {
        press_rail(rig, w, "Halation", 0.95);
        press_rail(rig, w, "Halation size", 0.95);
    });
    let laid = halation();
    assert_eq!((laid.amount, laid.size), (0.92, 400.0), "the presses lay Halation and its size on their top notches: {laid:?}");
    assert!(g.get_film_modified(), "the block's Reset shows");
    // Twin: the presses reached Halation alone, the grain at rest.
    assert_eq!(ctl.state.borrow().store().settings().grain.amount, oni_settings::blocks::Grain::DIGITAL_AMOUNT);
    println!("shot {}", rig.shot("film-effects-halation-fit").display());
    let glow = ring();
    assert!(glow > unlit + 4.0, "the window glows, {unlit} then {glow}");
    // A faint dose still glows, less: no threshold leaves a light dark.
    rendered(rig, "the faint halation rendered", &|| press_rail(rig, w, "Halation", 0.3));
    let faint = ring();
    println!("the ring's red: {unlit:.1} unlit, {glow:.1} at a dose of {:.3}, {faint:.1} at {:.3}", laid.amount, halation().amount);
    assert!(faint > unlit + 0.5 && faint < glow - 2.0, "a fainter dose glows less: {unlit}, {faint}, {glow}");
    // Bloom lays the film's own blur, its readout on the film.
    rendered(rig, "the film's blur rendered", &|| press_rail(rig, w, "Bloom", 0.95));
    let settings = ctl.state.borrow().store().settings().clone();
    assert_eq!(settings.bloom.size, oni_settings::effect_levels::bloom(settings.film().expect("a film").stock)[3], "Bloom's press lays its widest notch");
    at_full_size(rig, &ctl);
    println!("shot {}", rig.shot("film-effects-halation-100").display());
}
