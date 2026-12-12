//! The screens laid over the studio, each opened and closed without leaving a trace: WRAPPED, the report's sheet, the
//! presets' editor, then the welcome, which Escape only hurries past its overture; the Diagnostic Log, a window of its
//! own, stays open through them; and the export's sheet, whose format and size the next export writes.

use crate::common::{self, Root};

#[test]
fn every_overlay_opens_and_closes() {
    let root = Root::new("overlays");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "state bare",
        "wrapped 0",
        "wait 600",
        "state wrapped",
        "keys escape",
        "wait 600",
        "log",
        "wait 400",
        "state log",
        "keys escape",
        "wait 400",
        "menu ReportProblem",
        "wait 400",
        "state report",
        "keys escape",
        "wait 400",
        "edit",
        "wait 2500",
        "presets",
        "wait 400",
        "state presets",
        "keys escape",
        "wait 400",
        "state closed",
        "welcome",
        "wait 600",
        "state welcome",
    ];
    common::run(&root, &steps, &[]);

    let bare = root.state("bare");
    assert!(bare["overlays"].as_object().unwrap().values().all(|v| v == false), "twin: nothing laid at first: {}", bare["overlays"]);
    assert_eq!(root.state("wrapped")["overlays"]["wrapped"], true, "WRAPPED opens");
    let log = root.state("log");
    assert!(log["overlays"]["log"] == true && log["overlays"]["wrapped"] == false, "Escape closed WRAPPED, the log shows: {}", log["overlays"]);
    let report = root.state("report");
    // The log is its own window: neither the main window's Escape nor the report's sheet closes it.
    assert!(report["sheets"]["report"] == true && report["overlays"]["log"] == true, "the report's sheet opens beside the log: {report}");
    assert_eq!(root.state("presets")["overlays"]["presets_editor"], true, "the presets' editor opens");
    let closed = root.state("closed");
    let laid = |v: &serde_json::Value| v["overlays"].as_object().unwrap().iter().filter(|(k, v)| *k != "log" && **v != false).count();
    assert_eq!(laid(&closed), 0, "each closed: {}", closed["overlays"]);
    assert_eq!(closed["overlays"]["log"], true, "the log's window left open: {}", closed["overlays"]);
    assert!(closed["sheets"].as_object().unwrap().values().all(|v| v == false), "and no sheet left: {}", closed["sheets"]);
    assert_eq!(closed["editing"], true, "Escape on the editor's sheet leaves the editor shown");
    assert_eq!(root.state("welcome")["overlays"]["welcome"], true, "the welcome opens");
}

#[test]
fn the_export_sheet_s_format_and_size_are_what_the_export_writes() {
    let root = Root::new("export-sheet");
    common::roll(&root, &["A.tif", "B.tif"]);
    let out = root.scans().parent().unwrap().join("Out");
    std::fs::create_dir_all(&out).unwrap();
    let steps = [
        "wait 2000",
        "export-sheet",
        "wait 300",
        "state open",
        "export-set format 0",
        "export-set size 48",
        "export-sheet",
        "wait 300",
        "select 0 1",
        &format!("export {}", out.display()),
        "wait 300",
        "until exported 30000",
        "state done",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("open")["sheets"]["export"], true, "the sheet opens");
    let written: Vec<_> = std::fs::read_dir(&out).unwrap().flatten().map(|e| e.path()).collect();
    assert_eq!(written.len(), 2, "{written:?}\n{}", root.said());
    for file in &written {
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
        assert!(ext == "tif" || ext == "tiff", "TIFF picked, TIFF written: {}", file.display());
        let image = image::open(file).unwrap();
        assert_eq!(image.width().max(image.height()), 48, "the long edge at the size typed: {}x{}", image.width(), image.height());
        assert!(matches!(image.color(), image::ColorType::Rgb16 | image::ColorType::Rgba16), "16 bits a channel: {:?}", image.color());
    }
}

#[test]
fn the_report_s_message_takes_several_lines() {
    let root = Root::new("report-lines");
    common::roll(&root, &["A.tif"]);
    let typed = ["stroke h", "stroke i", "stroke enter", "stroke t", "stroke w", "stroke o", "wait 300", "stroke up", "wait 100", "stroke x"];
    let steps: Vec<&str> = ["wait 1500", "menu ReportProblem", "wait 500"].into_iter().chain(typed).chain(["wait 300", "state typed"]).collect();
    common::run(&root, &steps, &[]);

    let message = root.state("typed")["report_message"].clone();
    assert_eq!(message, "hix\ntwo", "Return breaks the line and ↑ goes back up to the end of the first: {message}");
}

#[test]
fn the_export_column_weighs_the_file_and_saves_a_preset_under_the_name_typed() {
    let root = Root::new("export-weight");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "export-sheet",
        "export-set format 1",
        "export-set quality 30",
        "wait 3000",
        "state low",
        "export-set quality 100",
        "wait 3000",
        "state high",
        "export-set quality 77",
        "export-set preset-name Mine",
        "export-set save-preset",
        "wait 300",
        "state saved",
    ];
    common::run(&root, &steps, &[]);

    let (low, high) = (root.state("low")["export"].clone(), root.state("high")["export"].clone());
    assert_eq!(low["quality"], 0.3, "the quality typed is the one kept: {low}");
    let weighed = |e: &serde_json::Value| e["weight"].as_u64().unwrap_or_else(|| panic!("the file is weighed: {e}\n{}", root.said()));
    assert!(weighed(&high) > weighed(&low), "a finer JPEG weighs more: {} against {}", weighed(&high), weighed(&low));
    assert!(!low["presets"].as_array().unwrap().iter().any(|n| n == "Mine"), "no preset of that name before it is saved");
    assert!(root.state("saved")["export"]["presets"].as_array().unwrap().iter().any(|n| n == "Mine"), "the preset saved under its name");
}

#[test]
fn the_export_card_writes_the_photo_s_line_with_the_stock_picked_and_keeps_what_was_typed() {
    let root = Root::new("export-line");
    let frames = common::roll(&root, &["A.tif"]);
    let file = root.scans().join("A-out.jpg");
    let export = format!("export {}", file.display());
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "export-sheet",
        "wait 600",
        "state opened",
        "export-set camera Leica M6",
        "export-set name Kept frame",
        "context line film",
        "wait 200",
        "state menu",
        "context pick 0",
        "wait 200",
        "state picked",
        export.as_str(),
        "wait 300",
        "until exported 30000",
    ];
    common::run(&root, &steps, &[]);

    let opened = root.state("opened")["export"]["line"].clone();
    assert_eq!(opened["name"], "A", "the line opens on the photo's own name: {opened}\n{}", root.said());
    assert_ne!(opened["camera"], "Leica M6", "no camera of that name before it is typed: {opened}");
    let menu = root.state("menu")["export"]["menu"].clone();
    assert!(menu.as_array().is_some_and(|m| m.len() > 5), "the chevron lists every film stock: {menu}");
    let picked = root.state("picked")["export"]["line"].clone();
    assert_eq!(picked["film"], menu[0], "the stock picked is the line's film: {picked}");
    assert_eq!((&picked["camera"], &picked["name"]), (&"Leica M6".into(), &"Kept frame".into()), "the camera and name typed: {picked}");
    assert!(file.exists(), "the file is written\n{}", root.said());
    let kept = common::loaded(&frames[0]).exif;
    assert_eq!(kept.camera.as_deref(), Some("Leica M6"), "the camera typed is kept in the photo's sidecar: {kept:?}");
}

#[test]
fn the_version_s_picture_stands_over_the_window_as_a_launch_shows_it() {
    let root = Root::new("starter");
    common::roll(&root, &["A.tif"]);
    let steps = ["wait 300", "state before", "starter", "wait 500", "state shown", "click starter 0.5 0.5", "wait 300", "state pressed"];
    common::run(&root, &steps, &[]);
    // Twin: a scripted run holds no picture of its own.
    assert_eq!(root.state("before")["starter"], false, "a script's launch shows no picture");
    assert_eq!(root.state("shown")["starter"], true, "the picture stands once shown");
    assert_eq!(root.state("pressed")["starter"], true, "a press on the picture neither closes it nor reaches the app");
    assert_eq!(root.state("pressed")["editing"], root.state("shown")["editing"]);
}

#[test]
fn a_key_s_tip_says_what_its_press_does() {
    let root = Root::new("tips");
    common::roll(&root, &["A.tif"]);
    let steps = ["edit", "wait 2500", "tab crop", "wait 500", "state bare", "hover copy-crop 0.5 0.5", "wait 1200", "state crop"];
    let steps = [&steps[..], &["tab colour", "wait 500", "hover auto-balance.soft 0.5 0.5", "wait 1200", "state soft"]].concat();
    let steps = [&steps[..], &["hover key-lighting.exposure-+ 0.5 0.5", "wait 1200", "state plus"]].concat();
    common::run(&root, &steps, &[]);
    // Twin: no tip before the pointer rests on a key.
    assert!(root.state("bare")["tip"].is_null(), "no tip unasked");
    assert_eq!(root.state("crop")["tip"], "Copies this photo's crop: its frame, ratio, angle, turns, mirrors and measuring window.");
    assert_eq!(root.state("soft")["tip"], "Turns the frame's light halfway to grey, on the photos selected", "an automation's tip comes from the registry");
    assert_eq!(root.state("plus")["tip"], "Exposure +: higher by 0.03 EV", "a slider's key names the slider, the way and its step");
}
