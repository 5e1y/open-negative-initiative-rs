//! Secret Sauce under Lighting's points, where the pure inversion or a paper shows the window's shares: a number typed
//! taken whole as it shows and rendered anew, one past the track on its end, Lighting's reset laying none; a slide shows it alike.

use crate::common;
use i_slint_backend_testing::{AccessibleRole as Role, ElementHandle};
use oni_app::fields::{Block, Field};
use oni_app::{MainWindow, PanelState, PanelTab, Store};
use slint::ComponentHandle;
use std::time::Duration;

const LABEL: &str = "Secret Sauce";

fn slider_value(w: &MainWindow) -> String {
    let mut found = ElementHandle::find_by_accessible_label(w, LABEL).filter(|e| e.accessible_role() == Some(Role::Slider));
    found.next().expect("the slider shown").accessible_value().unwrap_or_default().to_string()
}

pub(crate) fn secret_sauce_lies_under_lighting_where_the_shares_show_and_a_number_typed_renders_anew() {
    let root = common::Root::new("shoulder");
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
    let count = || common::placed(w, Role::Slider, LABEL).len();

    // A negative's pure inversion: the slider at none, under Black point.
    assert_eq!((count(), settings().print.shoulder, slider_value(w)), (1, 0.0, "0".to_string()));
    assert!(common::the(w, Role::Slider, "Black point").y < common::the(w, Role::Slider, LABEL).y, "under the points");
    let renders = ctl.state.borrow().renders();
    store.invoke_typed(Field::Shoulder.index(), 25);
    rig.pump();
    assert_eq!((settings().print.shoulder, slider_value(w)), (25.0, "+25".to_string()));
    assert!(store.get_lighting_modified(), "Lighting reads moved");
    rig.until("the shares bent", Duration::from_secs(60), || ctl.state.borrow().renders() > renders);
    store.invoke_typed(Field::Shoulder.index(), -80);
    rig.pump();
    assert_eq!(settings().print.shoulder, -50.0, "past the track, its end");
    rig.settle();
    println!("shot {}", rig.shot("secret-sauce-lighting").display());
    let lighting = Block::ALL.iter().position(|b| *b == Block::Lighting).unwrap() as i32;
    store.invoke_reset(lighting);
    rig.pump();
    assert_eq!((settings().print.shoulder, slider_value(w)), (0.0, "0".to_string()));

    // A slide's shares show as a negative's: the slider at none there too.
    panel.invoke_film_type_picked(1);
    rig.settle();
    assert_eq!((count(), settings().print.shoulder), (1, 0.0), "a slide shows Secret Sauce");
}
