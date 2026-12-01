//! The automatic modes: on by default, Auto White Point gives a digital photo never white-pointed its own White point as
//! it opens, Prepare the Roll reading none, Exposure at rest; a photo never balanced opens on the balance Settings chooses, Auto Warm by
//! default; a frame left out of the roll keeps the hand's. A photo's Reset and Compare's before land on what the modes
//! Settings holds found on it. Twins: the white off rests it, the balance Off the filters, at Prepare, opening and Reset.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::fields::{Block, Field};
use oni_app::{Act, App, AppSettings, Library, PanelState, Preparing, Store};
use oni_core::balance::Auto;
use oni_core::compare;
use oni_settings::prepare::{Draft, Mark};
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::{ComponentHandle, Model};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

pub(crate) fn a_prepare_ends_on_each_photo_s_own_lighting_and_on_the_balance_settings_chose() {
    let root = common::Root::new("auto-after-prepare");
    let folder = root.join("Phone");
    let canonical = |name: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(name)));
    let rest = PipelineSettings::rest(ConversionMode::Digital, false);
    // Two photos of their own light: one dim, one bright.
    for (name, tone) in [("A.tif", 0.45), ("B.tif", 0.95)] {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
        sidecar::write(&rest, &canonical(name), WriteOptions::default()).unwrap();
    }
    let b = canonical("B.tif");
    let stored = |p: &Path| sidecar::read(p, false).unwrap().settings;
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w) = (shell.ctl.clone(), &shell.window);
    let (p, settings_sheet) = (w.global::<Preparing>(), w.global::<AppSettings>());
    let open = || ctl.state.borrow().store().settings().clone();
    let lit = |s: &PipelineSettings| s.print.white_point;
    // The editor's menu item on a digital roll prepares it at once, no step on screen.
    let prepare = |asked: &str| {
        let before = ctl.state.borrow().rolls_prepared();
        w.global::<App>().invoke_menu(Act::PrepareRoll);
        rig.until(asked, Duration::from_secs(120), || ctl.state.borrow().rolls_prepared() > before);
        assert!(!p.get_shown(), "a digital roll is prepared with no step on screen");
        rig.settle();
    };

    app.read(&folder);
    rig.settle();
    let indices: Vec<i32> = oni_app::app::tiles(w).iter().map(|t| t.index).collect();
    let (first, last) = (*indices.iter().min().unwrap(), *indices.iter().max().unwrap());
    let tile = |name: &str| if name == "A.tif" { first } else { last };
    w.global::<Library>().invoke_tile_opened(tile("A.tif"));
    rig.until("A open", Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("A.tif")));
    // A photo never balanced opens on Settings' own, Auto Warm, read as it opens.
    rig.until("A on Warm", Duration::from_secs(60), || open().auto_balance_mode() == Some(Auto::Warm));
    rig.settle();
    ctl.act(Act::Settings);
    rig.pump();
    assert!(settings_sheet.get_auto_white_point() && settings_sheet.get_auto_balance() == 4, "Settings shows Auto White Point on and Auto Warm");
    ctl.act(Act::CloseSettings);
    rig.pump();
    let warm = open().print.filters();
    assert_ne!(warm, rest.print.filters());

    prepare("the roll prepared with Auto White Point");
    let (a_lit, b_lit) = (lit(&open()), lit(&stored(&b)));
    println!("A: White point {a_lit:+.3}; B: White point {b_lit:+.3}");
    assert_eq!((open().print.exposure, stored(&b).print.exposure), (rest.print.exposure, rest.print.exposure), "Exposure stays at rest");
    assert_ne!(a_lit, lit(&rest), "the open photo took its own White point as it opened, never white-pointed");
    assert_eq!((b_lit, stored(&b).auto_white_point), (lit(&rest), None), "B's waits on its own opening: the Prepare reads nothing");
    assert_eq!(open().print.filters(), warm, "the Prepare leaves the balance A opened on");
    assert_eq!(stored(&b).balance_mode, None, "B's balance waits on its opening");
    ctl.act(Act::Undo);
    rig.pump();
    assert_eq!((lit(&open()), lit(&stored(&b))), (a_lit, lit(&rest)), "one undo takes the Prepare back, A keeping its opening's");

    // Twin: Auto White Point off leaves the white at rest.
    ctl.act(Act::AutoWhitePointAfterPrepare);
    rig.pump();
    assert!(!settings_sheet.get_auto_white_point());
    prepare("the roll prepared with no White point");
    assert_eq!((lit(&open()), lit(&stored(&b))), (a_lit, lit(&rest)), "twin: Auto White Point off lays none, A keeping its own");
    ctl.act(Act::Undo);
    rig.pump();

    // Twin: with the balance Off, B opens as it stands, read all the same; Warm again, it opens on Warm.
    settings_sheet.invoke_auto_balance_picked(0);
    rig.pump();
    let open_b = |what: &str| {
        w.global::<Library>().invoke_tile_opened(tile("B.tif"));
        rig.until(what, Duration::from_secs(60), || {
            let s = ctl.state.borrow();
            s.open_path().is_some_and(|o| o.ends_with("B.tif")) && oni_app::measuring::kept(&common::spelt(&b), s.store().settings()).is_some()
        });
        rig.settle();
    };
    open_b("B read with the balance Off");
    assert_eq!((open().print.filters(), open().balance_mode), (rest.print.filters(), None), "the balance Off lays nothing");
    w.global::<Library>().invoke_tile_opened(tile("A.tif"));
    rig.until("A again", Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("A.tif")));
    settings_sheet.invoke_auto_balance_picked(4);
    rig.pump();
    open_b("B again with Auto Warm");
    assert_eq!(open().auto_balance_mode(), Some(Auto::Warm), "B opens on Warm, kept, at once");
    w.global::<Library>().invoke_tile_opened(tile("A.tif"));
    rig.until("A once more", Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("A.tif")));
    rig.settle();

    // A's rest is what both modes found on it: the hand moves Lighting and Temperature, the bar's Reset lands back on its
    // own White point and on Warm, lit, and Compare's before holds them.
    ctl.act(Act::AutoWhitePointAfterPrepare);
    prepare("the roll prepared with both modes");
    let (store, panel) = (w.global::<Store>(), w.global::<PanelState>());
    let (white, warm) = (lit(&open()), open().print.filters());
    assert!(white != lit(&rest) && open().auto_balance_mode() == Some(Auto::Warm), "{white} {warm:?}");
    assert!(!store.get_lighting_modified() && !store.get_color_modified(), "Lighting and Colour rest on what the modes found");
    for (f, notches) in [(Field::WhitePoint, 6), (Field::Exposure, 4), (Field::Temperature, 5)] {
        store.invoke_step(f.index(), notches);
        rig.pump();
    }
    assert!(lit(&open()) != white && panel.get_balance_mode() == -1 && store.get_lighting_modified());
    ctl.act(Act::Reset);
    rig.pump();
    let back = open();
    assert_eq!((lit(&back), back.print.exposure, back.print.filters()), (white, rest.print.exposure, warm), "Reset lands on A's own rest");
    assert_eq!(panel.get_balance_mode(), 3, "Warm lit again");
    let before = compare::reference(&back);
    assert_eq!((lit(&before), before.print.filters()), (white, warm), "Compare's before holds them");
    // A block's reset lays them as the bar's does: Lighting's on A's own White point, Colour's on Warm.
    let block = |b: Block| Block::ALL.iter().position(|x| *x == b).unwrap() as i32;
    let moved = |f: Field, notches: i32| {
        store.invoke_step(f.index(), notches);
        rig.pump();
    };
    moved(Field::WhitePoint, 6);
    moved(Field::Temperature, 5);
    assert!(lit(&open()) != white && open().print.filters() != warm);
    store.invoke_reset(block(Block::Lighting));
    rig.pump();
    assert_eq!(lit(&open()), white, "Lighting's reset lands on A's own White point");
    store.invoke_reset(block(Block::Color));
    rig.pump();
    assert_eq!((open().print.filters(), panel.get_balance_mode()), (warm, 3), "Colour's reset lands on Warm, lit");
    // Twins: Settings turns both modes off; Reset and the before forget them as any other value.
    ctl.act(Act::AutoWhitePointAfterPrepare);
    settings_sheet.invoke_auto_balance_picked(0);
    rig.pump();
    assert!(store.get_lighting_modified() && store.get_color_modified(), "off, both stand off their rest");
    ctl.act(Act::Reset);
    rig.pump();
    let (bare, before) = (open(), compare::reference(&open()));
    assert_eq!((lit(&bare), bare.print.filters()), (lit(&rest), rest.print.filters()), "off, Reset rests the White point and the filters");
    assert_eq!((lit(&before), before.print.filters()), (lit(&rest), rest.print.filters()), "off, the before shows neither");
    assert_eq!(panel.get_balance_mode(), -1);
    moved(Field::WhitePoint, 6);
    store.invoke_reset(block(Block::Lighting));
    rig.pump();
    assert_eq!(lit(&open()), lit(&rest), "off, Lighting's reset rests the White point");
}

pub(crate) fn a_negative_roll_ends_on_each_ticked_frame_s_own_lighting_and_a_frame_left_out_keeps_the_hand_s() {
    let root = common::Root::new("auto-after-prepare-negative");
    let folder = root.join("Scans");
    let canonical = |name: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(name)));
    for (name, tone) in [("A.tif", 0.8), ("B.tif", 0.5), ("C.tif", 0.3)] {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
    }
    // C set by the hand, then left out of the roll its draft resumes on the window step.
    let mut hand = PipelineSettings::rest(ConversionMode::Negative, false);
    (hand.print.white_point, hand.print.exposure) = (-0.1, 0.7);
    sidecar::write(&hand, &canonical("C.tif"), WriteOptions::default()).unwrap();
    let frames = [("A.tif", true), ("B.tif", true), ("C.tif", false)].map(|(n, ticked)| (n.to_string(), Mark { ticked })).into();
    let draft = Draft {
        id: Id::new(),
        step: "window".into(),
        film: ConversionMode::Negative,
        stock: None,
        capture: "camera".into(),
        pass_order: None,
        pass_offset: None,
        flat_field: None,
        window: None,
        frames,
    };
    let names: Vec<String> = ["A.tif", "B.tif", "C.tif"].map(String::from).into();
    oni_settings::prepare::write(Path::new(&oni_library::paths::canonical(&folder)), &names, Some(&draft)).unwrap();
    let stored = |n: &str| sidecar::read(&canonical(n), false).unwrap().settings;
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w, p) = (shell.ctl.clone(), &shell.window, shell.window.global::<Preparing>());
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(60), || ctl.state.borrow().read_done());
    let first = oni_app::app::tiles(w).into_iter().min_by_key(|t| t.index).unwrap().index;
    w.global::<Library>().invoke_tile_clicked(first, false, false);
    rig.pump();
    w.global::<oni_app::App>().invoke_menu(Act::PrepareRoll);
    rig.until("the roll's surface", Duration::from_secs(30), || p.get_shown() && p.get_cells().row_count() == 3);
    rig.until("the draft resumed on the window", Duration::from_secs(60), || p.get_step() == 1 && p.get_action_enabled());
    rig.settle();
    assert_eq!(p.get_action_title().as_str(), "PREPARE ROLL");
    common::click(rig, w, common::the(w, Role::Button, "PREPARE ROLL").middle());
    rig.until("the roll prepared", Duration::from_secs(120), || !p.get_shown());
    rig.settle();
    let rest = PipelineSettings::rest(ConversionMode::Negative, false);
    let lit = |s: &PipelineSettings| s.print.white_point;
    let (a, b) = (lit(&stored("A.tif")), lit(&stored("B.tif")));
    println!("A: White point {a:+.3}; B: White point {b:+.3}");
    assert!(stored("A.tif").roll_reference.is_some(), "A measured with the roll");
    assert_eq!((stored("A.tif").print.exposure, stored("B.tif").print.exposure), (0.0, 0.0), "Exposure stays at rest");
    assert_ne!(a, lit(&rest), "A takes its own White point");
    assert_ne!(b, lit(&rest), "B its own");
    assert_ne!(a, b, "each frame its own");
    // Twin: the frame left out keeps the hand's Lighting and no roll.
    let c = stored("C.tif");
    assert_eq!((lit(&c), c.print.exposure, c.roll_reference.is_none()), (lit(&hand), hand.print.exposure, true), "C as the hand left it");

    // The Prepare read its white where the Auto key reads it: a press on the frame open moves nothing.
    let open = || ctl.state.borrow().store().settings().clone();
    let panel = w.global::<oni_app::PanelState>();
    let press = || {
        panel.invoke_auto_lighting();
        rig.until("the key's landing", Duration::from_secs(60), || !panel.get_lighting());
        rig.pump();
    };
    let prepared = lit(&open());
    press();
    let (now, by) = (lit(&open()), |a: f32, b: f32| (a - b).abs());
    assert!(by(now, prepared) < 2e-3, "the key lands where the Prepare did: {now:?} {prepared:?}");
    // Twin: the White point moved by hand, the key takes it back to the same place.
    let panel_tab = w.global::<oni_app::PanelState>();
    panel_tab.set_tab(oni_app::PanelTab::Color);
    panel_tab.invoke_tab_picked(oni_app::PanelTab::Color);
    rig.settle();
    w.global::<oni_app::Store>().invoke_step(oni_app::fields::Field::WhitePoint.index(), 4);
    rig.settle();
    assert!(by(lit(&open()), prepared) > 0.02, "{:?} {prepared:?}", lit(&open()));
    press();
    assert!(by(lit(&open()), prepared) < 2e-3);
}
