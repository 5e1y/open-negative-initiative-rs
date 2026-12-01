//! The gallery's film step: the film type picked on its tabs and PREPARE ROLL lay it on the roll and go on with it; a
//! stock its type does not take falls back on the type's generic one, written on the roll so its card shows it, told once
//! the roll lands with a key to the Roll tab; a digital roll is shot on its stock.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, Library, PanelState, PanelTab, Preparing, Stocks, Told};
use oni_settings::{ConversionMode, VirtualStock};
use slint::ComponentHandle;
use std::path::PathBuf;
use std::time::Duration;

use crate::common;

fn stock(id: &str) -> i32 {
    oni_settings::film::stocks().iter().position(|k| k.id == id).unwrap() as i32
}

pub(crate) fn each_type_prepared_lays_it_a_stock_it_does_not_take_falls_back_and_a_digital_roll_takes_its_stock() {
    let root = common::Root::new("prepare-as");
    let folder = root.join("Scans");
    let other = root.join("Other");
    for (name, tone) in [("A.tif", 0.8), ("B.tif", 0.5)] {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
        common::graded_tiff(&other.join(name), 240, 160, tone);
    }
    // The Roll tab's Film Stock folded by a hand before.
    std::fs::create_dir_all(root.support()).unwrap();
    std::fs::write(root.support().join("preferences.json"), r#"{"sectionFold.Film Stock": "folded"}"#).unwrap();
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (lib, p, stocks) = (w.global::<Library>(), w.global::<Preparing>(), w.global::<Stocks>());
    app.read(&folder);
    let canonical = |n: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(n)));
    let marked = || oni_library::folders::roll(&oni_library::paths::canonical(&folder)).and_then(|f| f.stock);
    let staged = || {
        if !w.global::<oni_app::App>().get_gallery() {
            ctl.act(Act::ToggleMode);
            rig.settle();
        }
        lib.invoke_tile_clicked(0, false, false);
        rig.until("the film step in the sidebar", Duration::from_secs(20), || {
            rig.pump();
            p.get_staged() && !p.get_shown()
        });
        rig.settle();
    };
    let pick = |id: &str| {
        lib.invoke_select_roll_type();
        rig.pump();
        stocks.invoke_chosen(stock(id));
        rig.landed(&ctl);
        rig.settle();
    };
    let press = |key: &str| common::click(rig, w, common::the(w, Role::Button, key).middle());
    // The film type picked on its tab, then the column's PREPARE ROLL.
    let prepare = |tab: &str| {
        common::click(rig, w, common::the(w, Role::Tab, tab).middle());
        rig.pump();
        press("PREPARE ROLL");
    };

    // The film step opens on its film type, PREPARE ROLL after its last block, as wide as the column's content; twin, no
    // key a film type.
    staged();
    let (types, stock, key) = (common::the(w, Role::Text, "Film type"), common::the(w, Role::Text, "Film Stock"), common::the(w, Role::Button, "PREPARE ROLL"));
    assert!(types.y < stock.y && stock.y < key.y, "the film type first, the key last: {types:?} {stock:?} {key:?}");
    let column = i_slint_backend_testing::ElementRoot::root_element(w).query_descendants().match_inherits("Info").find_first().expect("the column");
    let (left, right) = (column.absolute_position().x, column.absolute_position().x + column.size().width);
    assert!(((key.x - left) - (right - key.x - key.width)).abs() < 1.0 && key.width > column.size().width / 2.0, "full width: {key:?} {left} {right}");
    assert!(common::placed(w, Role::Button, "NEGATIVE").is_empty(), "twin: no key a film type");

    // Portra 400 is a colour negative: prepared as one it is kept, the roll going on to the window.
    pick("kodak-portra400");
    prepare("Negative");
    rig.until("the window step", Duration::from_secs(10), || p.get_shown() && p.get_film() == 0);
    assert_eq!(marked().as_deref(), Some("kodak-portra400"), "the stock its type takes kept");
    ctl.act(Act::LeaveRoll);
    // Twin: Positive and B&W do not take it, and lay their generic stock in its place, the card naming it.
    for (key, film, generic) in [("Positive", 1, "generic-color-positive"), ("B&W", 2, "generic-black-and-white")] {
        staged();
        pick("kodak-portra400");
        prepare(key);
        rig.until("the window step", Duration::from_secs(10), || p.get_shown() && p.get_film() == film);
        assert_eq!(marked().as_deref(), Some(generic), "{key}: its generic stock in place of Portra 400");
        ctl.act(Act::LeaveRoll);
        staged();
        let named = oni_app::stocks::shown_name(&oni_settings::film::film_stock(Some(generic)).unwrap());
        assert_eq!(lib.get_stock().name.as_str(), named, "{key}: the card names it");
    }

    // Digital prepares at once, every photo shot on Portra 400's film, no step on screen.
    staged();
    pick("kodak-portra400");
    prepare("Digital");
    let film = |n: &str| oni_settings::sidecar::read(&canonical(n), false).ok().and_then(|l| l.settings.film()).map(|f| f.stock);
    rig.until("the roll digital", Duration::from_secs(30), || {
        rig.pump();
        ["A.tif", "B.tif"].iter().all(|n| film(n).is_some())
    });
    assert!(!p.get_shown(), "no step on screen");
    assert_eq!((film("A.tif"), film("B.tif")), (Some(VirtualStock::of("kodak-portra-400")), Some(VirtualStock::of("kodak-portra-400"))));
    let told = w.global::<Told>();
    assert!(!told.get_shown(), "twin: a stock its type takes is told nothing");
    assert_eq!(marked().as_deref(), Some("kodak-portra400"));
    // Twin: one undo, then a stock no digital photo is shot on, falls back on the neutral film.
    ctl.act(Act::Undo);
    rig.landed(&ctl);
    rig.until("the roll back", Duration::from_secs(10), || {
        rig.pump();
        film("A.tif").is_none()
    });
    staged();
    pick("generic-color-negative");
    prepare("Digital");
    rig.until("the roll digital again", Duration::from_secs(30), || {
        rig.pump();
        ["A.tif", "B.tif"].iter().all(|n| film(n).is_some())
    });
    assert_eq!(film("B.tif"), Some(VirtualStock::NEUTRAL), "the neutral film in place of a stock no digital photo is shot on");
    assert_eq!(marked().as_deref(), Some("generic-neutral"));
    let modes = ["A.tif", "B.tif"].map(|n| oni_settings::sidecar::read(&canonical(n), false).unwrap().settings.mode);
    assert_eq!(modes, [ConversionMode::Digital; 2]);
    rig.until("the notice", Duration::from_secs(10), || told.get_shown());
    assert_eq!(told.get_message().as_str(), "Generic Colour Negative has no film for digital photos: the roll uses Neutral.");
    told.invoke_closed();

    // A slide film prepared as a negative on another roll: measured, the roll lands in the editor and says so once, its
    // key opening the Roll tab with Film Stock unfolded, a block folded by default left so.
    shell.open_folder(&other);
    rig.until("the other roll read", Duration::from_secs(30), || ctl.state.borrow().read_done() && ctl.state.borrow().order().len() == 2);
    staged();
    pick("kodak-ektachrome");
    prepare("Negative");
    rig.until("the window step", Duration::from_secs(10), || p.get_shown() && p.get_action_title().as_str() == "PREPARE ROLL");
    rig.settle();
    press("PREPARE ROLL");
    rig.until("the roll landed", Duration::from_secs(60), || {
        rig.pump();
        !p.get_shown() && !w.global::<oni_app::App>().get_gallery() && told.get_shown()
    });
    let ektachrome = oni_app::stocks::shown_name(&oni_settings::film::film_stock(Some("kodak-ektachrome")).unwrap());
    assert_eq!(told.get_message().as_str(), format!("{ektachrome} isn't a colour negative: the roll uses Generic Colour Negative."));
    assert_eq!(told.get_action().as_str(), "Open Roll Settings");
    let panel = w.global::<PanelState>();
    assert!(panel.get_tab() != PanelTab::Roll, "the editor on its own tab until the key");
    // The Roll tab visited first, its blocks laid with Film Stock folded, then left.
    let tab = |t: PanelTab| {
        panel.set_tab(t);
        panel.invoke_tab_picked(t);
        rig.settle();
    };
    tab(PanelTab::Roll);
    assert_eq!(common::placed(w, Role::Button, "Show Film Stock").len(), 1, "Film Stock folded as the hand left it");
    tab(PanelTab::Color);
    told.invoke_acted();
    rig.settle();
    assert_eq!(panel.get_tab(), PanelTab::Roll, "the key opens the Roll tab");
    assert_eq!(common::placed(w, Role::Button, "Hide Film Stock").len(), 1, "Film Stock unfolded");
    assert_eq!(common::placed(w, Role::Button, "Show Flat-Field").len(), 1, "twin: Flat-Field folded as it was");
    assert!(!told.get_shown(), "told once");
}
