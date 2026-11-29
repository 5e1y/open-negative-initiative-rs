//! The Paper section of the Colour tab in the headless window, open right after Lighting: a negative on no paper at rest,
//! its field and the finish's three sliders; a paper picked by its name, its lifts at none with its own black and white
//! marked, rendering anew as White lift lands on its mark, the enlarger's filtration and Lighting's Brightness; another paper, the Frontier SP-3000 among
//! them, and no paper again; a slide projected, the Paper section gone and the Projector's Projected blacks in its place;
//! a digital photo on no paper at rest.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::app::{Options, Shell};
use oni_app::fields::Field;
use oni_app::{Library, PanelState, Store};
use oni_core::{Archive, EditorStore};
use oni_settings::PaperStock;
use slint::platform::WindowEvent;
use slint::{ComponentHandle, Model};
use std::time::Duration;

use crate::common;

pub(crate) fn a_negative_shows_no_paper_then_prints_on_each_it_picks_and_a_slide_is_projected() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the paper is not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-paper-{}", std::process::id()));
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
    panel.invoke_film_type_picked(0);
    rig.pump();
    let count = |role: Role, label: &str| common::placed(w, role, label).len();

    // On ONI Flat, the pure inversion; a new photo prints on ONI Default.
    assert_eq!(settings().print_paper, Some(PaperStock::ONI_DEFAULT));
    panel.invoke_paper_chosen(0);
    rig.settle();
    // A negative never prepared on ONI Flat, its pure inversion: the Tone section, open, holds its field and the
    // finish's three sliders, with no filtration, no Brightness and no Colour compensation.
    let histogram = || ctl.state.borrow().histogram().cloned();
    let chosen = |paper: PaperStock| PaperStock::all().iter().position(|p| *p == paper).unwrap() as i32 + 1;
    assert!(panel.get_paper_offered() && !panel.get_paper_shown() && panel.get_paper_title() == "ONI Flat", "{}", panel.get_paper_title());
    assert!(settings().print_paper.is_none() && settings().shows_inversion());
    let switches = || (count(Role::Checkbox, "Virtual enlarger"), count(Role::Checkbox, "Print on paper"), count(Role::Checkbox, "Print lift"));
    let finish = || (count(Role::Slider, "Colour compression"), count(Role::Slider, "Black lift"), count(Role::Slider, "White lift"));
    assert_eq!((switches(), finish()), ((0, 0, 0), (1, 1, 1)));
    assert_eq!(settings().lifts(), (0.0, 0.0), "pure ends without a paper");
    assert_eq!((count(Role::Slider, "Brightness"), count(Role::Checkbox, "Colour compensation")), (0, 0));
    assert_eq!((count(Role::Button, "ONI Flat"), panel.get_paper_filtration().as_str()), (1, ""));
    section_laid_after_lighting(w);
    rig.until("the inversion's histogram", Duration::from_secs(60), || ctl.state.borrow().shown_settings().is_some() && histogram().is_some());
    let inverted = histogram();
    rig.settle();
    println!("shot {}", rig.shot("colour-negative-on-no-paper").display());
    // Endura Premier picked by its name: the negative prints on it, another picture, its lifts at none and its own black
    // and white marked on their tracks, the enlarger's filtration and Lighting's Brightness.
    let renders = ctl.state.borrow().renders();
    panel.invoke_paper_chosen(chosen(PaperStock::of("kodak-endura-premier")));
    rig.pump();
    assert!(panel.get_paper_offered() && panel.get_paper_shown() && panel.get_paper_title() == "Kodak Endura Premier", "{}", panel.get_paper_title());
    assert_eq!(settings().paper(), Some(PaperStock::of("kodak-endura-premier")));
    rig.until("the frame printed on Endura Premier", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    rig.until("Endura Premier's own histogram", Duration::from_secs(60), || histogram().is_some_and(|h| Some(&h) != inverted.as_ref()));
    assert_eq!((switches(), finish()), ((0, 0, 0), (1, 1, 1)));
    assert_eq!((count(Role::Slider, "Brightness"), count(Role::Checkbox, "Colour compensation")), (1, 0));
    // Its compression's rest read on the slider, though no stored value moved.
    let rest = PaperStock::of("kodak-endura-premier").rests().expect("its rests").compression;
    assert_eq!(w.global::<Store>().get_colour_compression_readout().as_str(), format!("{rest:.2}"));
    let own = PaperStock::of("kodak-endura-premier").rests().expect("its rests").lifts();
    assert!(settings().lifts() == (0.0, 0.0) && own.1 > 0.2, "pure ends at rest: {own:?}");
    let marks = w.global::<Store>().get_marks();
    let mark = marks.row_data(Field::WhiteLift.index() as usize).unwrap_or(-1.0);
    assert!((mark - own.1 / oni_settings::tone::Print::WHITE_LIFT_RANGE.1).abs() < 1e-4, "the paper's white marked: {mark}");
    assert_eq!(marks.row_data(Field::Exposure.index() as usize), Some(-1.0), "no mark elsewhere");
    assert!(panel.get_paper_filtration().starts_with("Enlarger filtration: C "), "{}", panel.get_paper_filtration());
    let (field, lift) = (common::the(w, Role::Button, "Kodak Endura Premier"), common::the(w, Role::Slider, "White lift"));
    let filtration = common::the(w, Role::Text, &panel.get_paper_filtration());
    assert!(field.y < lift.y && lift.y < filtration.y, "the paper, then its finish and its filtration");
    section_laid_after_lighting(w);
    rig.settle();
    println!("shot {}", rig.shot("colour-negative-on-endura-premier").display());
    rig.until("the paper's histogram", Duration::from_secs(60), || ctl.state.borrow().shown_settings().is_some() && histogram().is_some());
    let renders = ctl.state.borrow().renders();
    let pure = histogram();
    // White lift typed onto the paper's own white: another picture, its own histogram.
    let steps = (own.1 * 100.0).round() as i32;
    w.global::<Store>().invoke_typed(Field::WhiteLift.index(), steps);
    rig.pump();
    assert!((settings().print.white_lift - own.1).abs() < 0.006, "{}", settings().print.white_lift);
    rig.until("the print on the paper's white", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    let lowered = |s: &oni_settings::PipelineSettings| s.print.white_lift > 0.0;
    rig.until("the paper's white's histogram", Duration::from_secs(60), || ctl.state.borrow().shown_settings().is_some_and(lowered) && histogram().is_some_and(|h| Some(&h) != pure.as_ref()));
    println!("shot {}", rig.shot("colour-negative-white-lift-own").display());
    // Its rest lays pure white back, rendered anew.
    let renders = ctl.state.borrow().renders();
    w.global::<Store>().invoke_rest(Field::WhiteLift.index());
    rig.pump();
    assert_eq!(settings().print.white_lift, 0.0);
    rig.until("the print on pure white again", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    let renders = ctl.state.borrow().renders();
    w.global::<Store>().invoke_step(Field::Brightness.index(), 4);
    rig.pump();
    assert!(settings().print.brightness > 0.0, "{}", settings().print.brightness);
    rig.until("the print brightened", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    let (mut names, mut listed) = (papers_listed(&panel), PaperStock::all().iter().map(|p| p.name().to_string()).collect::<Vec<_>>());
    assert_eq!(names.remove(0), "ONI Flat", "no paper leads the menu");
    names.sort();
    listed.sort();
    assert_eq!(names, listed, "then every paper once");
    let renders = ctl.state.borrow().renders();
    let crystal_archive = chosen(PaperStock::of("fujifilm-crystal-archive-digital-dpii"));
    panel.invoke_paper_chosen(crystal_archive);
    rig.pump();
    assert_eq!(settings().print_paper, Some(PaperStock::of("fujifilm-crystal-archive-digital-dpii")));
    assert_eq!(panel.get_paper_title(), "Fujifilm Crystal Archive Digital Type DP II");
    rig.until("the frame printed on Crystal Archive", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    // The Frontier SP-3000 is one more paper: picked by its name, the frame prints on it again.
    let shown = |paper: PaperStock| ctl.state.borrow().shown_settings().is_some_and(|s| s.print_paper == Some(paper));
    rig.until("Crystal Archive's histogram", Duration::from_secs(60), || shown(PaperStock::of("fujifilm-crystal-archive-digital-dpii")) && histogram().is_some());
    let crystal = histogram();
    let renders = ctl.state.borrow().renders();
    let frontier = chosen(PaperStock::of("fujifilm-frontier-sp-3000"));
    panel.invoke_paper_chosen(frontier);
    rig.pump();
    assert_eq!(settings().print_paper, Some(PaperStock::of("fujifilm-frontier-sp-3000")));
    assert_eq!(panel.get_paper_title(), "Fujifilm Frontier SP-3000");
    rig.until("the frame printed on the Frontier", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    rig.until("the Frontier's own histogram", Duration::from_secs(60), || histogram().is_some_and(|h| Some(&h) != crystal.as_ref()));
    // Twin: the same paper picked again writes nothing, so nothing renders anew.
    let (renders, revision) = (ctl.state.borrow().renders(), ctl.state.borrow().store().revision());
    panel.invoke_paper_chosen(frontier);
    rig.pump();
    assert_eq!((ctl.state.borrow().renders(), ctl.state.borrow().store().revision()), (renders, revision));
    // No paper picked again: the paper's rows leave, its Brightness kept for the next paper, the finish on no paper's rests.
    panel.invoke_paper_chosen(0);
    rig.pump();
    assert!(settings().print_paper.is_none() && !panel.get_paper_shown() && panel.get_paper_title() == "ONI Flat");
    assert!(settings().print.brightness > 0.0 && settings().lifts() == (0.0, 0.0), "a paper's Brightness kept, pure ends");
    assert_eq!(w.global::<Store>().get_marks().row_data(Field::WhiteLift.index() as usize), Some(-1.0), "no paper, no mark");
    rig.until("the frame's inversion again", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    assert_eq!((switches(), finish(), count(Role::Slider, "Brightness")), ((0, 0, 0), (1, 1, 1), 0));
    panel.invoke_paper_chosen(crystal_archive);
    rig.pump();

    // A slide is projected, never printed: switched to a slide, the Paper section and Colour compensation leave, the
    // Projector section shows its film and lamp and Projected blacks, off at rest; the paper stays stored for a negative.
    let renders = ctl.state.borrow().renders();
    panel.invoke_film_type_picked(1);
    rig.pump();
    assert!(!panel.get_paper_shown() && panel.get_projected(), "a slide takes no paper");
    assert_eq!(settings().print_paper, Some(PaperStock::of("fujifilm-crystal-archive-digital-dpii")));
    assert!(settings().paper().is_none() && oni_pipeline::conversion::stage47(&settings()).paper().is_none());
    rig.until("the slide projected", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    rig.pump();
    assert_eq!((switches(), finish(), count(Role::Slider, "Brightness"), count(Role::Checkbox, "Colour compensation")), ((0, 0, 0), (0, 0, 0), 0, 0));
    assert_eq!(count(Role::Checkbox, "Projected blacks"), 1);
    assert!(!panel.get_projected_blacks() && !settings().print.projected_blacks, "off at rest");
    assert_eq!(panel.get_projector_note(), "Kodak Ektachrome under a 3200 K projector lamp");
    rig.settle();
    println!("shot {}", rig.shot("slide-projected").display());
    // On, the screen's own black and white, rendered anew; off again, back on pure ends.
    let renders = ctl.state.borrow().renders();
    panel.invoke_projected_blacks_toggled(true);
    rig.pump();
    assert!(settings().print.projected_blacks && panel.get_projected_blacks());
    rig.until("the slide on its screen's own black", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    rig.settle();
    println!("shot {}", rig.shot("slide-projected-blacks").display());
    panel.invoke_projected_blacks_toggled(false);
    rig.pump();
    assert!(!settings().print.projected_blacks);
    // Twin: back on a negative, the Projector leaves and the paper it kept prints again.
    panel.invoke_film_type_picked(0);
    rig.pump();
    assert!(!panel.get_projected() && panel.get_paper_shown());
    assert_eq!(count(Role::Checkbox, "Projected blacks"), 0);
    let _ = std::fs::remove_dir_all(&root);
}

/// The papers the menu lists as it drops, by name, the makers' lines left out.
fn papers_listed(panel: &PanelState) -> Vec<String> {
    panel.invoke_paper_dropping();
    let lines = panel.get_paper_lines();
    (0..lines.row_count()).filter_map(|i| lines.row_data(i)).filter(|l| !l.brand).map(|l| l.name.to_string()).collect()
}

/// The Paper section open, its fold key under Lighting's.
fn section_laid_after_lighting(w: &oni_app::MainWindow) {
    let key = |name: &str| common::placed(w, Role::Button, name);
    let (paper, folded) = (key("Hide Tone"), key("Show Tone"));
    assert!(paper.len() == 1 && folded.is_empty(), "the section open: {paper:?} {folded:?}");
    let lighting = key("Hide Lighting");
    assert!(lighting.len() == 1 && lighting[0].y < paper[0].y, "{lighting:?} {paper:?}");
}

pub(crate) fn a_digital_photo_names_no_paper_at_rest() {
    let gpu = match oni_app::render::Device::open() {
        Ok(gpu) => gpu,
        Err(e) => return eprintln!("{e}: the digital photo's paper is not exercised"),
    };
    let root = std::env::temp_dir().join(format!("oni-app-paper-digital-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (folder, support, caches) = (root.join("Scans"), root.join("Support"), root.join("Caches"));
    common::plain_tiff(&folder.join("A.tif"), 96, 64, 0.6);
    let rig = common::rig();
    let store = EditorStore::new(Archive::new(Vec::new(), oni_decode::decodes_via_mosaic));
    let engine = oni_app::render::Engine::shared(&gpu);
    let options = Options { support, caches, picker: Box::new(|| None), ..Options::default() };
    let shell = Shell::new(store, engine, options).unwrap();
    rig.window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 1.0 });
    // Tall enough for a digital photo's Film block, its effects in it, and the Tone section under Lighting.
    rig.window.set_size(slint::PhysicalSize::new(1280, 2200));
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
    let renders = ctl.state.borrow().renders();
    panel.invoke_film_type_picked(3);
    rig.pump();
    assert!(settings().mode.is_digital(), "{:?}", settings().mode);
    rig.until("the photo shot on its film", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    // On ONI Flat, the pure inversion; a new photo prints on ONI Default.
    assert_eq!(settings().print_paper, Some(PaperStock::ONI_DEFAULT));
    panel.invoke_paper_chosen(0);
    rig.settle();
    // A digital photo on ONI Flat, its negative's pure inversion: the paper's field and the finish's sliders.
    assert!(settings().paper().is_none() && settings().shows_inversion(), "on no paper");
    assert!(panel.get_paper_offered() && !panel.get_paper_shown() && panel.get_paper_title() == "ONI Flat");
    let count = |role: Role, label: &str| common::placed(w, role, label).len();
    assert_eq!((count(Role::Slider, "White lift"), count(Role::Checkbox, "Colour compensation"), count(Role::Slider, "Brightness")), (1, 0, 0));
    // Twin: the photo's Film block leads the tab, the Paper section still right under Lighting.
    section_laid_after_lighting(w);
    rig.settle();
    println!("shot {}", rig.shot("colour-digital-on-no-paper").display());
    drop(ctl);
    drop(shell);
    let _ = std::fs::remove_dir_all(&root);
}
