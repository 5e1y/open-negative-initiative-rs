//! The print's finish in the Paper section of the Colour tab: Colour compression, Black lift and White lift shown with
//! or without a paper, on one rail for every paper; compression at none without a paper and on a paper's own once
//! picked, the lifts at none on every paper; a number typed taken and rendered anew, and a rest laying the rest back.

use crate::common;
use i_slint_backend_testing::{AccessibleRole as Role, ElementHandle};
use oni_app::fields::Field;
use oni_app::{MainWindow, PanelState, PanelTab, Store};
use oni_settings::PaperStock;
use oni_settings::tone::Print;
use slint::ComponentHandle;
use std::time::Duration;

const LABEL: &str = "Colour compression";

fn slider_value(w: &MainWindow) -> String {
    let mut found = ElementHandle::find_by_accessible_label(w, LABEL).filter(|e| e.accessible_role() == Some(Role::Slider));
    found.next().expect("the slider shown").accessible_value().unwrap_or_default().to_string()
}

pub(crate) fn the_finish_lies_under_lighting_with_or_without_a_paper_on_each_papers_compression() {
    let root = common::Root::new("paper-finish");
    common::plain_tiff(&root.scans().join("A.tif"), 960, 640, 0.35);
    let Some(app) = common::launch(root).size(1512, 1600).scale(1.0).show() else { return };
    let common::App { rig, shell, .. } = &app;
    app.edit_first();
    let (w, ctl) = (&shell.window, shell.ctl.clone());
    let (panel, store) = (w.global::<PanelState>(), w.global::<Store>());
    panel.set_tab(PanelTab::Color);
    panel.invoke_tab_picked(PanelTab::Color);
    panel.invoke_film_type_picked(0);
    rig.settle();
    let settings = || ctl.state.borrow().store().settings().clone();
    let count = |label: &str| common::placed(w, Role::Slider, label).len();
    let chosen = |paper: PaperStock| PaperStock::all().iter().position(|p| *p == paper).unwrap() as i32 + 1;

    // On ONI Flat, no paper: the three sliders, at none, under Lighting.
    assert_eq!(settings().print_paper, Some(PaperStock::ONI_DEFAULT), "a new photo prints on ONI Default");
    panel.invoke_paper_chosen(0);
    rig.settle();
    assert!(settings().paper().is_none());
    assert_eq!((count(LABEL), count("Black lift"), count("White lift")), (1, 1, 1));
    assert_eq!((settings().colour_compression(), settings().lifts(), slider_value(w)), (0.0, (0.0, 0.0), "0.00".to_string()));
    let (lighting, slider) = (common::the(w, Role::Slider, "Exposure"), common::the(w, Role::Slider, LABEL));
    assert!(lighting.y < slider.y, "the finish under Lighting");
    // A strength typed acts on the pure inversion, rendered anew.
    let renders = ctl.state.borrow().renders();
    store.invoke_typed(Field::ColourCompression.index(), 100);
    rig.pump();
    assert_eq!(settings().print.colour_compression, Some(1.0));
    rig.until("the inversion compressed", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);

    // Royal Digital picked: its own compression, the knob on it along the one rail, 0 to 2.5; the lifts stay at none.
    let royal = PaperStock::of("kodak-royal-digital");
    let rests = royal.rests().expect("its rests");
    panel.invoke_paper_chosen(chosen(royal));
    rig.settle();
    assert_eq!((settings().print.colour_compression, settings().colour_compression()), (None, rests.compression));
    assert_eq!((slider_value(w), settings().lifts()), (format!("{:.2}", rests.compression), (0.0, 0.0)));
    let fraction = store.get_colour_compression_fraction();
    assert!((fraction - rests.compression / Print::COMPRESSION_RANGE.1).abs() < 0.02, "{fraction}");
    rig.settle();
    println!("shot {}", rig.shot("paper-block-finish-royal").display());
    // A strength typed past the rail lands on its end; the rest lays the paper's own back.
    store.invoke_typed(Field::ColourCompression.index(), 1000);
    rig.pump();
    assert_eq!(settings().print.colour_compression, Some(Print::COMPRESSION_RANGE.1));
    store.invoke_rest(Field::ColourCompression.index());
    rig.pump();
    assert_eq!((settings().colour_compression(), slider_value(w)), (rests.compression, format!("{:.2}", rests.compression)));
    // Twin: back on no paper, the sliders stay, at none.
    panel.invoke_paper_chosen(0);
    rig.settle();
    assert_eq!((count(LABEL), count("White lift"), settings().lifts()), (1, 1, (0.0, 0.0)));
}
