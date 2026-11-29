//! A slide roll: Prepare the Roll places one window on every slide, its gains at rest on the decode's white, each
//! projected on no paper; never a roll reference nor a contact sheet.

use oni_app::{Framing, Library, PanelState, Preparing};
use oni_settings::frame::RollReference;
use oni_settings::sidecar::{self, WriteOptions};
use oni_settings::{ConversionMode, Id, PipelineSettings};
use slint::{ComponentHandle, Model};
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::common;

const FRAMES: usize = 3;

/// Frames with a warm cast, red brightest and blue darkest, as a slide's own colour.
fn cast(folder: &Path) {
    for i in 0..FRAMES {
        let tone = 0.5 + 0.2 * i as f32;
        common::pixels_tiff(&folder.join(format!("F{i}.tif")), 300, 200, |x, y| {
            let v = 0.1 + 0.8 * tone * (x + y) as f32 / 500.0;
            [v, 0.8 * v, 0.6 * v]
        });
    }
}

fn alike(s: &PipelineSettings) -> bool {
    s.levels.red == s.levels.green && s.levels.green == s.levels.blue
}

pub(crate) fn a_slide_roll_lays_one_window_and_its_gains_at_rest_on_every_slide() {
    let root = common::Root::new("slides");
    let (slides, negatives) = (root.join("Slides"), root.join("Negatives"));
    cast(&slides);
    cast(&negatives);
    let canonical = |folder: &Path, i: usize| PathBuf::from(oni_library::paths::canonical(&folder.join(format!("F{i}.tif"))));
    // The negatives stand on a roll already, so they open in the editor.
    let mut measured = PipelineSettings::rest(ConversionMode::Negative, false);
    measured.roll_reference = Some(RollReference { id: Id::new(), stops: [0.0; 3], black: [0.0; 3], white: [1.0; 3], base: None, median: None, awaiting_base: false });
    // The slides are unprepared positives, so one opens in the editor before any roll; a hand's gains on them.
    let mut slide = PipelineSettings::rest(ConversionMode::Positive, false);
    slide.gains.stops = [0.3, 0.0, -0.2];
    for i in 0..FRAMES {
        sidecar::write(&measured, &canonical(&negatives, i), WriteOptions::default()).unwrap();
        sidecar::write(&slide, &canonical(&slides, i), WriteOptions::default()).unwrap();
    }
    let Some(app) = common::launch(root).with(|o| o.require_roll = true).show() else { return };
    let common::App { rig, shell, .. } = &app;
    let ctl = shell.ctl.clone();
    let w = &shell.window;
    let (lib, p, panel) = (w.global::<Library>(), w.global::<Preparing>(), w.global::<PanelState>());
    let first = || oni_app::app::tiles(w).iter().map(|t| t.index).min().unwrap();
    let settings = || ctl.state.borrow().store().settings().clone();

    shell.open_folder(&slides);
    rig.until("the slides read", Duration::from_secs(30), || ctl.state.borrow().read_done());
    rig.settle();
    // A slide never prepared opens in the editor, no roll asked.
    let opened = oni_app::app::tiles(w).iter().map(|t| t.index).max().unwrap();
    lib.invoke_tile_opened(opened);
    rig.until("a slide open", Duration::from_secs(30), || ctl.state.borrow().open_path().is_some_and(|o| o.ends_with("F2.tif")));
    rig.settle();
    assert!(!p.get_shown(), "a slide asks for no roll");
    assert!(!w.global::<Framing>().get_has_window(), "nor opens on a window");

    ctl.act(oni_app::Act::ToggleMode);
    rig.pump();

    // A slide once measured as its own negative is measured again on its gains alone.
    let mut once = sidecar::read(&canonical(&slides, 1), false).unwrap().settings;
    (once.mode, once.inverted_source) = (ConversionMode::Negative, true);
    sidecar::write(&once, &canonical(&slides, 1), WriteOptions::default()).unwrap();
    lib.invoke_tile_clicked(first(), false, false);
    rig.pump();
    ctl.act(oni_app::Act::PrepareRoll);
    rig.until("the roll's surface", Duration::from_secs(10), || p.get_shown() && p.get_cells().row_count() == FRAMES);
    let tab = |n: &str| !common::placed(w, i_slint_backend_testing::AccessibleRole::Tab, n).is_empty();
    // Twin first: a digital roll walks its film step alone, so the check reads the steps a film walks.
    p.invoke_film_picked(3);
    rig.settle();
    assert!(tab("Film Type") && !tab("Window"));
    assert_eq!(p.get_action_title().as_str(), "PREPARE ROLL");
    p.invoke_film_picked(1);
    rig.settle();
    assert!(tab("Film Type") && tab("Window") && !tab("Base"), "a slide roll walks its film and its window, no white picked");
    assert_eq!(p.get_action_title().as_str(), "NEXT");
    p.invoke_advance();
    rig.pump();
    assert_eq!(p.get_step(), 1, "the film leads to the window");
    assert_eq!(p.get_readouts().row_data(4).unwrap().as_str(), "1 / 3", "every slide measured");
    assert!(p.get_window_shown());
    let disk = |i: usize| sidecar::read(&canonical(&slides, i), false).unwrap().settings;
    let rest = disk(1);
    p.invoke_advance();
    rig.until("the slides levelled", Duration::from_secs(60), || !p.get_shown());
    rig.settle();
    rig.until("a slide open", Duration::from_secs(30), || ctl.state.borrow().open_path().is_some());
    rig.settle();
    assert!(rest.gains.stops != [0.0; 3], "twin: the slides came with a hand's gains");
    // The open frame landed in memory, the others on disk; each its gains and its windows at rest.
    let open = ctl.state.borrow().open_path().map(str::to_string).unwrap();
    let laid = |i: usize| if open.ends_with(&format!("F{i}.tif")) { settings() } else { disk(i) };
    let frames: Vec<PipelineSettings> = (0..FRAMES).map(laid).collect();
    let window = frames[0].geometry.measure_window;
    for (i, s) in frames.iter().enumerate() {
        assert_eq!((s.mode, s.roll_reference.is_none(), s.inverted_source), (ConversionMode::Positive, true, false), "F{i}");
        assert!(alike(s) && s.gains.stops == [0.0; 3] && s.measured_gains.is_none(), "F{i}: its gains at rest, nothing measured: {:?} {:?}", s.levels, s.gains);
        assert!(window.is_some() && s.geometry.measure_window == window, "F{i}: one window for the roll");
        assert!(s.paper().is_none() && s.print_paper.is_none() && s.projector().is_some(), "F{i}: projected, on no paper");
    }
    assert!(panel.get_slide(), "the Roll tab drops the measure's warning, the dyes and the ceiling");
    assert!(!w.global::<oni_app::Store>().get_source_balance_modified(), "the gains at rest: no reset offered");
    assert!(w.global::<Framing>().get_has_window() && !w.global::<Framing>().get_armed(), "the Crop tab shows the window, unarmed");
    // The measure lays no contact sheet beside the slides.
    let sheets = || {
        let mut found: Vec<PathBuf> = std::fs::read_dir(&slides)
            .unwrap()
            .filter_map(|e| Some(e.ok()?.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "tif") && p.to_string_lossy().contains("contact sheet"))
            .collect();
        found.sort();
        found
    };
    assert!(sheets().is_empty(), "{:?}", sheets());
    assert_eq!(ctl.state.borrow().picked().len(), 1, "the measure lands on the roll's first slide alone");
    // A gallery undo takes back every frame of the measure, a redo lays them again.
    ctl.act(oni_app::Act::ToggleMode);
    rig.pump();
    ctl.act(oni_app::Act::Undo);
    rig.pump();
    rig.until("every slide back", Duration::from_secs(10), || (0..FRAMES).all(|i| disk(i).gains == rest.gains && disk(i).geometry.measure_window.is_none()));
    ctl.act(oni_app::Act::Redo);
    rig.pump();
    rig.until("every slide at rest again", Duration::from_secs(10), || (0..FRAMES).all(|i| disk(i).gains.stops == [0.0; 3] && disk(i).geometry.measure_window.is_some()));
}
