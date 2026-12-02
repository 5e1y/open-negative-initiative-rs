//! A black and white photo's Tone menu lists Ilford's grades between ONI's tones and the colour papers, and its Lighting help
//! names no colour slider it hides; a colour photo's lists none, and a photo on a grade turned to colour takes its mode's rest.

use oni_app::app::{Options, Shell};
use oni_app::{Library, PanelState, PanelTab};
use oni_core::{Archive, EditorStore};
use oni_settings::{ConversionMode, PaperStock};
use slint::platform::WindowEvent;
use slint::{ComponentHandle, Model};
use std::time::Duration;

use crate::common;

/// The menu's lines as it drops: a maker's name, or a paper by its name, ONI Flat included.
fn dropped(panel: &PanelState) -> Vec<(bool, String)> {
    panel.invoke_paper_dropping();
    let lines = panel.get_paper_lines();
    (0..lines.row_count()).filter_map(|i| lines.row_data(i)).map(|l| (l.brand, l.name.to_string())).collect()
}

pub(crate) fn the_grades_are_offered_on_a_black_and_white_photo_alone() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the papers' menu is not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-silver-menu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (folder, support, caches) = (root.join("Scans"), root.join("Support"), root.join("Caches"));
    common::plain_tiff(&folder.join("A.tif"), 96, 64, 0.6);
    let rig = common::rig();
    let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
    let engine = oni_app::render::Engine::shared(&gpu);
    let options = Options { support, caches, picker: Box::new(|| None), ..Options::default() };
    let shell = Shell::new(store, engine, options).unwrap();
    rig.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    rig.window.set_size(slint::PhysicalSize::new(1280, 1600));
    shell.window.show().unwrap();
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, panel) = (w.global::<Library>(), w.global::<PanelState>());
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(30), || ctl.state.borrow().read_done());
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("A rendered", Duration::from_secs(120), || ctl.state.borrow().renders() >= 1);
    rig.pump();
    let settings = || ctl.state.borrow().store().settings().clone();
    let place = |paper: PaperStock| PaperStock::all().iter().position(|p| *p == paper).unwrap() as i32 + 1;
    let grades: Vec<PaperStock> = PaperStock::all().into_iter().filter(|p| p.is_silver()).collect();
    let names: Vec<String> = ["00", "0", "1", "2", "3", "4", "5"].iter().map(|g| format!("Ilford Multigrade FB Classic {g}")).collect();
    assert_eq!(grades.iter().map(|p| p.name().to_string()).collect::<Vec<_>>(), names, "the seven grades ship, softest first");

    // Black and white: ONI's tones, then Ilford's grades, then the colour papers.
    panel.invoke_film_type_picked(2);
    rig.pump();
    assert!(settings().mode == ConversionMode::Monochrome && settings().print_paper == Some(PaperStock::ONI_DEFAULT));
    let lines = dropped(&panel);
    let makers: Vec<&str> = lines.iter().filter(|(brand, _)| *brand).map(|(_, n)| n.as_str()).collect();
    let at = |name: &str| lines.iter().position(|(brand, n)| !brand && n == name).unwrap_or_else(|| panic!("{name} listed: {lines:?}"));
    println!("on a black and white photo: {makers:?}");
    assert_eq!(makers[..2], ["ONI", "Ilford"], "ONI's tones, then the grades");
    let ilford = lines.iter().position(|l| *l == (true, "Ilford".to_string())).unwrap();
    let listed: Vec<String> = lines[ilford + 1..ilford + 8].iter().map(|(_, n)| n.clone()).collect();
    assert_eq!(listed, names, "the grades in order under their maker");
    assert!(at("ONI Default") < ilford && ilford < at("Kodak Endura Premier"), "the colour papers after them");
    // A grade picked prints the photo, which renders anew.
    let renders = ctl.state.borrow().renders();
    let three = PaperStock::of("ilford-multigrade-fb-classic-3");
    panel.invoke_paper_chosen(place(three));
    rig.pump();
    assert!(settings().paper() == Some(three) && panel.get_paper_title() == "Ilford Multigrade FB Classic 3", "{}", panel.get_paper_title());
    rig.until("the photo printed on grade 3", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    rig.settle();
    println!("shot {}", rig.shot("black-and-white-on-grade-3").display());
    let compression = || !common::placed(w, i_slint_backend_testing::AccessibleRole::Slider, "Colour compression").is_empty();
    assert!(!compression(), "a black and white photo has no colour to compress");
    let lighting = || {
        panel.set_tab(PanelTab::Color);
        panel.invoke_tab_picked(PanelTab::Color);
        rig.settle();
        crate::help_demo::press_help(&rig, w, "Lighting");
        let note = w.global::<oni_app::Tip>().get_open().to_string();
        crate::help_demo::leave_help(&rig, w);
        note
    };
    let grey = lighting();
    assert!(grey.ends_with("Exposure is the light, Contrast the grade.") && !grey.contains("Temperature"), "{grey}");

    // Turned to a colour negative, it leaves the grade for its mode's rest, and the menu lists no grade.
    panel.invoke_film_type_picked(0);
    rig.pump();
    assert_eq!(settings().print_paper, Some(PaperStock::ONI_DEFAULT), "a colour photo keeps no black and white paper");
    let colour = dropped(&panel);
    assert!(!colour.iter().any(|(_, n)| n.starts_with("Ilford Multigrade")), "{colour:?}");
    assert!(colour.iter().any(|(_, n)| n == "Kodak Endura Premier"));
    rig.settle();
    assert!(compression(), "twin: a colour photo offers Colour compression");
    let tinted = lighting();
    assert!(tinted.contains("Temperature and Tint its filters"), "twin: a colour photo's Lighting names them: {tinted}");
    // Twin: a colour paper chosen on the black and white photo stays as it turns to colour.
    panel.invoke_film_type_picked(2);
    rig.pump();
    let endura = PaperStock::of("kodak-endura-premier");
    panel.invoke_paper_chosen(place(endura));
    panel.invoke_film_type_picked(0);
    rig.pump();
    assert_eq!(settings().print_paper, Some(endura));
    drop(ctl);
    drop(shell);
    let _ = std::fs::remove_dir_all(&root);
}
