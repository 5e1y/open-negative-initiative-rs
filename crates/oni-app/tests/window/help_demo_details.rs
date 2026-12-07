//! The Dust & Scratches mark plays its own demo on its card; the Info sidebar's Film Stock mark, a note no
//! wordless clip can show, opens its card with no clip box.

use oni_app::InfoKind;
use oni_app::PanelTab;
use oni_app::{PanelState, Tip};
use oni_settings::Film;
use i_slint_backend_testing::AccessibleRole as Role;
use slint::ComponentHandle;
use std::time::{Duration, Instant};

use crate::common;
use crate::help_demo::{clip_pixels, press_help};

const DUST: &str = "Paint over a speck or a scratch: a matching patch of the same photo covers it.";
const FILM_STOCK: &str = "Pick the film this roll was shot on. Exports name it; a digital roll's photos are shot on it.";

/// The card a mark opened, where the window stands it.
fn card(w: &oni_app::MainWindow, subject: &str) -> common::Placed {
    common::the(w, Role::Groupbox, &format!("Help on {subject}"))
}

/// Whether the mark of `subject` lies wholly right of `c`.
fn mark_is_right_of(w: &oni_app::MainWindow, subject: &'static str, c: &common::Placed) -> bool {
    crate::help_demo::mark(w, subject).x >= c.x + c.width
}

pub(crate) fn the_dust_mark_plays_its_demo_and_the_film_stock_mark_shows_no_clip() {
    let root = common::Root::new("help-demo-details");
    let folder = root.scans();
    common::plain_tiff(&folder.join("A.tif"), 96, 64, 0.6);
    oni_library::folders::set_roll(Some(&Film::new("Roll 7")), &oni_library::paths::canonical(&folder)).unwrap();
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, tip) = (w.global::<oni_app::Library>(), w.global::<Tip>());
    app.read(&folder);

    // The gallery's Info sidebar, right of the window, on the roll a selected tile stands on.
    lib.invoke_tile_clicked(0, false, false);
    rig.settle();
    assert_eq!(lib.get_info_kind(), InfoKind::Roll, "the selection stands on a roll");
    press_help(rig, w, "Film Stock");
    assert_eq!(tip.get_open(), FILM_STOCK, "the Film Stock mark opens its card");
    assert_eq!(tip.get_demo(), "", "the mark names no topic");
    assert!(!tip.get_has_clip() && clip_pixels(&tip).is_none(), "a note without a demo has no clip box");
    let without = card(w, "Film Stock");
    // Left of the Info column, level with its mark, as the panel's cards stand left of the panel.
    let film_stock = crate::help_demo::mark(w, "Film Stock");
    assert!((without.x + without.width - (w.get_panel_x() - 8.0)).abs() < 0.5, "left of Info: {without:?}");
    assert!((without.y - film_stock.y).abs() < 0.5, "level with its mark: {without:?} {film_stock:?}");
    assert!(mark_is_right_of(w, "Film Stock", &without), "twin: its mark stands in the column, not under the card");

    // The editor's De-dust tab, by a double click: the Dust & Scratches mark's card plays its demo.
    lib.invoke_tile_clicked(0, false, false);
    lib.invoke_tile_clicked(0, false, false);
    rig.until("A rendered", Duration::from_secs(120), || ctl.state.borrow().renders() >= 1);
    w.global::<PanelState>().set_tab(PanelTab::Dedust);
    w.global::<PanelState>().invoke_tab_picked(PanelTab::Dedust);
    rig.settle();
    press_help(rig, w, "Dust & Scratches");
    assert_eq!(tip.get_open(), DUST, "the Dust & Scratches mark opens its card");
    assert_eq!(tip.get_demo(), "dust", "the mark names its topic");
    assert!(tip.get_has_clip(), "the card holds a clip box");
    rig.until("the demo's first frame", Duration::from_secs(5), || clip_pixels(&tip).is_some());
    let first = clip_pixels(&tip).unwrap();
    // The hand reaches the speck within a second and paints: past that, the picture has changed.
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1500) {
        rig.pump();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_ne!(first, clip_pixels(&tip).expect("still playing"), "the demo's frame advances while the card is open");
    let with_clip = card(w, "Dust & Scratches");
    assert!(with_clip.height > with_clip.width, "the square clip stands above the note: {with_clip:?}");
    assert!(without.height < with_clip.height - with_clip.width / 2.0, "the Film Stock card had no box above its note: {without:?}");
    rig.shot("help-demo-dust");
}
