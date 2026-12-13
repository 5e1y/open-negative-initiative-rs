//! The export as a hand meets it: the open photo flying onto its preview and back, a batch stopped counted under the
//! title, the film stock named in the screen's language and written in the file's, and a preset kept by Return alone.

use crate::common::{self, Root};

#[test]
fn the_open_photo_flies_onto_the_export_s_preview_and_back_onto_the_canvas() {
    let root = Root::new("export-flight");
    common::roll(&root, &["A.tif", "B.tif"]);
    // Each leg is read as it starts, so a busy machine's slow frames cannot land it first.
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 30000", "wait 1200", "state editing", "export-sheet", "state into", "wait 3000", "state landed",
        "export-sheet", "state out", "wait 1500", "state home",
    ];
    common::run(&root, &steps, &[]);
    let flight = |n: &str| root.state(n)["export"]["lines"]["flight"].clone();
    assert_eq!(flight("into"), "flying", "the photo leaves the canvas for the preview: {}", root.said());
    assert!(flight("landed").is_null(), "and hands over to the preview's render once it lands");
    assert_eq!(root.state("out")["stand_in"], "export", "closing, it flies back onto the canvas");
    assert!(root.state("home")["stand_in"].is_null(), "and the canvas's own picture takes over as it lands");
    // Twin: nothing flies while the editor stands.
    assert!(root.state("editing")["stand_in"].is_null() && flight("editing").is_null());

    let gallery = Root::new("export-flight-gallery");
    common::roll(&gallery, &["A.tif", "B.tif"]);
    common::run(&gallery, &["wait 2000", "select 0", "export-sheet", "state into", "export-sheet", "state out"], &[]);
    assert!(gallery.state("into")["export"]["lines"]["flight"].is_null(), "twin: from the gallery no photo flies in");
    assert!(gallery.state("out")["stand_in"].is_null(), "nor back out");
}

#[test]
fn an_export_stopped_under_the_sheet_says_how_many_files_it_wrote() {
    let root = Root::new("export-stopped");
    let frames: Vec<_> = (0..8).map(|i| root.scans().join(format!("{i}.tif"))).collect();
    for (i, f) in frames.iter().enumerate() {
        oni_fixtures::tiff::graded_tiff(f, 1200, 800, 1.0 - 0.05 * i as f32);
    }
    common::prepared(&frames);
    let out = root.scans().parent().unwrap().join("Stopped");
    std::fs::create_dir_all(&out).unwrap();
    let export = format!("export {}", out.display());
    let all = format!("select {}", (0..8).map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    let steps = ["wait 2500", &all, &export, "export-sheet", "stop-export", "until exported 30000", "wait 300", "state stopped", "export-sheet", "export-sheet", "wait 300", "state again"];
    common::run(&root, &steps, &[]);
    let written = std::fs::read_dir(&out).unwrap().count();
    let subtitle = |n: &str| root.state(n)["export"]["lines"]["subtitle"].as_str().unwrap_or_default().to_string();
    let said = if written == 1 { format!("Stopped after {written} file was written.") } else { format!("Stopped after {written} files were written.") };
    assert_eq!(subtitle("stopped"), said, "the sheet counts the files the stop left: {}", root.said());
    assert_ne!(subtitle("again"), said, "twin: the sheet opened again asks the next export");
}

#[test]
fn the_film_stock_shows_in_the_screen_s_language_and_writes_its_own_name() {
    let root = Root::new("export-film-fr");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000", "select 0", "edit", "until shown 30000", "export-sheet", "wait 1500", "export-set film Négatif couleur générique", "wait 300", "state french",
        "export-set film Generic Colour Negative", "wait 300", "state english",
    ];
    common::run(&root, &steps, &[("ONI_LANGUAGE", "fr")]);
    let film = |n: &str| root.state(n)["export"]["lines"]["rows"][0]["film"].clone();
    assert_eq!(film("french")["shown"], "Négatif couleur générique", "the field names the stock in French: {}", root.said());
    assert_eq!(film("french")["written"], "Generic Colour Negative", "and the file keeps the stock's own name");
    assert_eq!(film("english")["written"], "Generic Colour Negative", "the name the file writes is understood too");
    // Twin: in English the screen and the file say the same.
    let english = Root::new("export-film-en");
    common::roll(&english, &["A.tif"]);
    let steps = ["wait 2000", "select 0", "edit", "until shown 30000", "export-sheet", "wait 1500", "export-set film Generic Colour Negative", "wait 300", "state english"];
    common::run(&english, &steps, &[]);
    let film = english.state("english")["export"]["lines"]["rows"][0]["film"].clone();
    assert_eq!(film["shown"], film["written"]);
}

#[test]
fn a_preset_s_name_is_kept_by_return_alone() {
    let root = Root::new("export-preset-name");
    common::roll(&root, &["A.tif"]);
    // The picker's line after its presets asks the name.
    let save = format!("click popup-line-{} 0.5 0.5", oni_export::presets::Preset::ALL.len());
    let name = |words: &str| ["click export-preset 0.5 0.5".to_string(), "wait 300".into(), save.clone(), "wait 300".into(), words.into()];
    let opened = ["wait 2000", "select 0", "edit", "until shown 30000", "export-sheet", "wait 800", "export-set format 1", "export-set quality 77", "wait 300"];
    let mut steps: Vec<String> = opened.map(String::from).to_vec();
    // A field committed otherwise than by Return, as Tab or a press elsewhere leaves it, keeps no preset; a background
    // window sends no blur, so the commit is made by hand.
    steps.extend(name("type Mine"));
    steps.extend(["state named", "export-set preset-name Mine", "wait 300", "state left", "click naming-cancel 0.5 0.5", "wait 300", "state cancelled"].map(String::from));
    steps.extend(name("type Gone"));
    steps.extend(["hit escape", "wait 300", "state reverted"].map(String::from));
    steps.extend(name("type Kept"));
    steps.extend(["hit enter", "wait 300", "state saved", "hit escape", "wait 600", "state escaped"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);
    let presets = |n: &str| root.state(n)["export"]["presets"].as_array().cloned().unwrap_or_default();
    assert_eq!(root.state("named")["export"]["naming"], true, "the picker's last line asks a name: {}", root.said());
    assert!(!presets("left").iter().any(|p| p == "Mine"), "a name committed but by Return keeps nothing");
    assert_eq!(root.state("left")["export"]["naming"], true, "and leaves the sheet open");
    assert!(!presets("cancelled").iter().any(|p| p == "Mine"), "Cancel keeps nothing either");
    assert_eq!(root.state("cancelled")["export"]["naming"], false, "and closes the sheet");
    // Twin: Return keeps the name typed.
    assert!(presets("saved").iter().any(|p| p == "Kept"), "Return keeps the preset under its name");
    // The sheet gone by Escape or Return, its field's keys go back to the window, whose Escape then leaves the export.
    let home = |n: &str| root.state(n)["keyboard"]["home"].clone();
    assert!(!presets("reverted").iter().any(|p| p == "Gone") && root.state("reverted")["export"]["naming"] == false);
    assert_eq!((home("reverted"), home("saved")), (true.into(), true.into()), "the window holds the keys again");
    assert_eq!(root.state("escaped")["sheets"]["export"], false, "and its Escape leaves the export");
    // Twin: while the sheet stands its field holds them.
    assert_eq!(home("named"), false);
}
