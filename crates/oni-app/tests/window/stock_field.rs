//! The stocks' field types as a combobox: the words filter its list, each sought in a stock's brand and name, Return
//! picks the stock lit or the first left, Escape closes it with nothing changed, the list dropping whole untyped.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{PanelState, PanelTab, Stocks};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

use crate::common;
use crate::stock_hero::{drop_menu, dropped, menu, shell_on};

pub(crate) fn the_stocks_field_filters_as_it_is_typed_and_return_picks() {
    let root = common::Root::new("stock-field");
    let Some((app, folder)) = shell_on(root, 1200) else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (panel, stocks, lib) = (w.global::<PanelState>(), w.global::<Stocks>(), w.global::<oni_app::Library>());
    let marker = || oni_library::folders::roll(&folder.to_string_lossy()).and_then(|f| f.stock);
    lib.invoke_tile_opened(0);
    rig.until("the photo rendered", Duration::from_secs(120), || ctl.state.borrow().renders() >= 1);
    let _open = PathBuf::from(ctl.state.borrow().open_path().expect("a photo open"));
    panel.set_tab(PanelTab::Roll);
    panel.invoke_tab_picked(PanelTab::Roll);
    rig.settle();

    // The stock is the sheet's own card, its key Change; the field shows only once Change drops its list.
    assert!(common::placed(w, Role::TextInput, "Select Film Stock").is_empty(), "twin: no field before Change");
    // Dropped untyped, every stock; "portra 4" leaves Kodak's Portra 400s alone.
    drop_menu(rig, w);
    assert!(!common::placed(w, Role::TextInput, "Select Film Stock").is_empty(), "the field under the card, its words typed there");
    let (every, _) = menu(&stocks);
    rig.key("portra 4");
    rig.pump();
    let (names, brands) = menu(&stocks);
    println!("typed \"portra 4\": {names:?} under {brands:?}");
    assert!(!names.is_empty() && names.iter().all(|n| n.contains("Portra 4")) && brands == ["Kodak"], "{names:?} {brands:?}");
    assert!(names.len() < every.len() && !names.iter().any(|n| n == "Kodak Gold 200"), "twin: the rest left out");
    assert!(dropped(w), "the list stands while the words are typed");
    rig.settle();
    println!("shot {}", rig.shot("stock-field-portra").display());

    // Escape closes it, nothing written, the field emptied of its words.
    rig.key("\u{1b}");
    rig.settle();
    assert!(!dropped(w) && marker().is_none(), "Escape changes nothing");
    assert!(common::placed(w, Role::TextInput, "Select Film Stock").is_empty(), "the field goes with its list");
    assert!(common::placed(w, Role::Text, "portra 4").is_empty(), "the words gone with the list");

    // Typed again, Return picks the first stock left, the roll's own as one step.
    drop_menu(rig, w);
    rig.key("portra 4");
    rig.pump();
    let first = menu(&stocks).0[0].clone();
    rig.key(&slint::SharedString::from(slint::platform::Key::Return));
    rig.landed(&ctl);
    rig.settle();
    assert!(!dropped(w), "Return closes the list");
    let picked = marker().and_then(|id| oni_settings::film::film_stock(Some(&id)).map(|k| k.display_name.to_string()));
    assert_eq!(picked.as_deref(), Some(first.as_str()), "Return picks the first stock the words leave");
    assert_eq!(panel.get_stock().name.as_str(), first.as_str(), "the hero names it");
}
