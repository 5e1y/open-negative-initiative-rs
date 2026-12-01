//! A roll its frames alone name, no folder marking it, prepared with a stock its draft picked: the stock lands on each
//! frame in the measure's own step, and the gallery's rows read after that write name it.

use i_slint_backend_testing::AccessibleRole as Role;
use oni_app::{Act, Library, Preparing};
use oni_settings::film::Film;
use oni_settings::prepare::{Draft, Mark};
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::{ComponentHandle, Model};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

const STOCK: &str = "kodak-portra400";

pub(crate) fn a_roll_its_frames_name_takes_the_stock_picked_in_the_measures_own_step() {
    let root = common::Root::new("prepare-named-roll");
    let folder = root.join("Scans");
    let names = ["A.tif", "B.tif", "C.tif"];
    let film = Film::new("Holiday");
    for (name, tone) in names.iter().zip([0.8, 0.5, 0.3]) {
        common::graded_tiff(&folder.join(name), 240, 160, tone);
        let named = PipelineSettings { film: Some(film.clone()), ..PipelineSettings::default() };
        sidecar::write(&named, &folder.join(name), WriteOptions::default()).unwrap();
    }
    let draft = Draft {
        id: Id::new(),
        step: "window".into(),
        film: ConversionMode::Negative,
        stock: Some(STOCK.into()),
        capture: "camera".into(),
        pass_order: None,
        pass_offset: None,
        flat_field: None,
        window: None,
        frames: names.map(|n| (n.to_string(), Mark { ticked: true })).into(),
    };
    let listed: Vec<String> = names.map(String::from).into();
    oni_settings::prepare::write(Path::new(&oni_library::paths::canonical(&folder)), &listed, Some(&draft)).unwrap();
    let canonical = |n: &str| PathBuf::from(oni_library::paths::canonical(&folder.join(n)));
    let stock_of = |n: &str| sidecar::read(&canonical(n), false).ok().and_then(|l| l.settings.film).and_then(|f| f.stock);
    let Some(app) = common::launch(root).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let (ctl, w, p, lib) = (shell.ctl.clone(), &shell.window, shell.window.global::<Preparing>(), shell.window.global::<Library>());
    shell.open_folder(&folder);
    rig.until("the folder read", Duration::from_secs(60), || ctl.state.borrow().read_done());
    let first = oni_app::app::tiles(w).into_iter().min_by_key(|t| t.index).unwrap().index;
    lib.invoke_tile_clicked(first, false, false);
    rig.settle();
    let card = || lib.get_stock().name.to_string();
    let portra = oni_app::stocks::shown_name(&oni_settings::film::film_stock(Some(STOCK)).unwrap());
    // Twin: before the Prepare, neither the frames nor the gallery's card name the stock.
    assert!(names.iter().all(|n| stock_of(n).is_none()) && card() != portra, "no stock yet: {}", card());

    w.global::<oni_app::App>().invoke_menu(Act::PrepareRoll);
    rig.until("the roll's surface", Duration::from_secs(30), || p.get_shown() && p.get_cells().row_count() == 3);
    rig.until("the draft resumed on the window", Duration::from_secs(60), || p.get_step() == 1 && p.get_action_enabled());
    rig.settle();
    common::click(rig, w, common::the(w, Role::Button, "PREPARE ROLL").middle());
    rig.until("the roll prepared", Duration::from_secs(120), || {
        rig.pump();
        !p.get_shown() && !ctl.state.borrow().disk_busy()
    });
    rig.settle();
    assert!(names.iter().all(|n| stock_of(n).as_deref() == Some(STOCK)), "every frame names the stock");
    let label = ctl.state.borrow().store().history().undo_label().map(str::to_owned);
    assert_eq!(label.as_deref(), Some("Prepare the roll of 3 photos"), "the stock laid in the measure's own step");
    if !w.global::<oni_app::App>().get_gallery() {
        ctl.act(Act::ToggleMode);
        rig.settle();
    }
    lib.invoke_tile_clicked(first, false, false);
    rig.settle();
    assert_eq!(card(), portra, "the gallery's rows, read after the write, name the stock");
}
