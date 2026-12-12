//! The editor's tools on a photo: a frame's corner dragged into a crop, the measuring window set and dragged, a dust stroke kept on the scan, a version
//! kept, Compare split, a speck found and removed by Auto De-dust, and Escape stepping back one layer at a time (a
//! tab's own mode, as Crop's frame, staying while its tab shows).

use crate::common::{self, Root};

#[test]
fn a_crop_a_dust_stroke_and_a_version_are_kept() {
    let root = Root::new("tools");
    let frames = common::roll(&root, &["A.tif"]);
    let before = common::sidecar(&frames[0]);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "arm crop.frame",
        "wait 400",
        "state cropping",
        "frame 1 60 40",
        "wait 600",
        "arm crop.window",
        "wait 400",
        "state window",
        "frame 1 30 20",
        "wait 600",
        "keys escape",
        "wait 400",
        "state unwindowed",
        "arm crop.frame",
        "wait 400",
        "arm dedust.paint",
        "wait 400",
        "stroke 0.3 0.4 0.5 0.45",
        "wait 800",
        "arm dedust.paint",
        "pin",
        "wait 600",
        "compare",
        "wait 400",
        "state compared",
        "back",
        "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("cropping")["armed"], "crop.frame", "Crop armed");
    assert_eq!(root.state("window")["armed"], "crop.window", "Set Window arms the measuring window");
    assert_eq!(root.state("unwindowed")["armed"], "crop.frame", "Escape gives the hand back to the crop");
    let loaded = common::loaded(&frames[0]);
    let after = loaded.settings;
    assert_ne!(after.geometry.crop, before.geometry.crop, "the corner dragged crops the frame: {:?}", after.geometry.crop);
    let window = after.geometry.measure_window;
    assert!(window.is_some_and(|w| Some(w) != before.geometry.measure_window), "the window's corner dragged moves it: {window:?}");
    assert!(before.corrections.is_empty(), "twin: no stroke at first");
    assert!(!after.corrections.is_empty(), "the dust stroke kept on the scan");
    assert_eq!(loaded.versions.len(), 1, "one version kept");
    assert!(root.state("compared")["split"].is_number(), "Compare splits the canvas");
}

#[test]
fn auto_dedust_finds_a_speck_and_removes_it_in_one_correction() {
    let root = Root::new("auto-dust");
    let photo = root.scans().join("A.tif");
    oni_fixtures::tiff::pixels_tiff(&photo, 1600, 1200, |x, y| {
        let speck = (800..806).contains(&x) && (600..606).contains(&y);
        let v = 0.45 + 0.35 * x as f32 / 1600.0 + 0.05 * ((x as f32 * 0.13).sin() * (y as f32 * 0.17).cos());
        if speck { [0.0; 3] } else { [v, 0.9 * v, 0.8 * v] }
    });
    let steps = [
        "wait 2000",
        "prepare negative",
        "wait 400",
        "prepare negative",
        "until prepared 30000",
        "edit",
        "until shown 20000",
        "pass",
        "wait 1500",
        "state opened",
        "arm dedust.paint",
        "wait 300",
        "detect",
        "wait 200",
        "until dust 30000",
        "state detected",
        "tab colour",
        "wait 300",
        "state left",
        "arm dedust.paint",
        "wait 300",
        "remove-found",
        "wait 1500",
        "back",
        "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    let opened = root.state("opened");
    assert!(opened["editing"] == true && opened["armed"].is_null(), "the roll prepared and its base skipped: {opened}");
    assert!(root.state("detected")["dust_found"].as_u64().is_some_and(|n| n >= 1), "the speck found: {}", root.state("detected")["dust_found"]);
    // The reading's veil lies on De-dust's canvas alone; twin: it stood there before the tab changed.
    assert_eq!((root.state("detected")["dust_veil"].clone(), root.state("left")["dust_veil"].clone()), (true.into(), false.into()));
    assert_eq!(common::sidecar(&photo).corrections.len(), 1, "one correction laid for the speck");
}

#[test]
fn escape_closes_compare_then_disarms_then_goes_back() {
    let root = Root::new("escape");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "keys enter",
        "wait 2500",
        "state opened",
        "compare",
        "arm dedust.paint",
        "wait 300",
        "keys escape",
        "wait 300",
        "state one",
        "keys escape",
        "wait 300",
        "state two",
        "keys escape",
        "wait 600",
        "state three",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("opened")["editing"], true, "Return opens the photo");
    let one = root.state("one");
    assert!(one["split"].is_null() && one["armed"] == "dedust.paint", "the first Escape closes Compare alone: {one}");
    let two = root.state("two");
    assert!(two["armed"].is_null() && two["editing"] == true, "the second disarms De-dust's brush: {two}");
    assert_eq!(root.state("three")["editing"], false, "the third goes back to the gallery");
}

#[test]
fn a_flat_field_taken_evens_the_light_a_lamp_left() {
    let root = Root::new("flat-field");
    let (w, h) = (240usize, 160usize);
    let light = move |x: usize, y: usize| {
        let (dx, dy) = ((x as f32 - w as f32 / 2.0) / w as f32, (y as f32 - h as f32 / 2.0) / h as f32);
        1.0 - 1.2 * (dx * dx + dy * dy)
    };
    let flat = root.scans().parent().unwrap().join("Flat.tif");
    oni_fixtures::tiff::pixels_tiff(&flat, w, h, |x, y| [0.9 * light(x, y); 3]);
    let photo = root.scans().join("A.tif");
    oni_fixtures::tiff::pixels_tiff(&photo, w, h, |x, y| {
        let c = (0.35 + 0.4 * x as f32 / w as f32) * light(x, y);
        [c, 0.8 * c, 0.6 * c]
    });
    common::prepared(&[&photo]);
    let out = |n: &str| root.scans().parent().unwrap().join(format!("{n}.tif"));
    let steps = [
        "wait 1500".to_string(),
        "edit".into(),
        "until shown 20000".into(),
        "export-set format 0".into(),
        format!("photo-flat {}", flat.display()),
        "wait 2500".into(),
        format!("export {}", out("Even").display()),
        "wait 300".into(),
        "until exported 30000".into(),
        "photo-flat off".into(),
        "wait 1500".into(),
        format!("export {}", out("Uneven").display()),
        "wait 300".into(),
        "until exported 30000".into(),
    ];
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    // The photo's tone depends on x alone once the lamp's light is taken away: its corner and the middle of its edge agree.
    let gap = |n: &str| {
        let image = image::open(out(n)).unwrap_or_else(|e| panic!("{n} not exported: {e}\n{}", root.said())).to_rgb32f();
        let at = |x: u32, y: u32| image.get_pixel(x, y).0[1];
        let x = image.width() / 8;
        (at(x, image.height() / 10) - at(x, image.height() / 2)).abs()
    };
    let (even, uneven) = (gap("Even"), gap("Uneven"));
    assert!(even < 0.02, "the flat-field evens the edge: {even} (without it {uneven})");
    assert!(uneven > 3.0 * even.max(0.005), "twin: without it the lamp's fall-off shows: {uneven}");
}

#[test]
fn a_mask_renamed_keeps_its_id_on_the_photo_choosing_it() {
    let root = Root::new("mask-rename");
    let flat = root.scans().parent().unwrap().join("Flat.tif");
    oni_fixtures::tiff::pixels_tiff(&flat, 64, 48, |_, _| [0.8; 3]);
    let photo = root.scans().join("A.tif");
    oni_fixtures::tiff::linear_tiff(&photo, 64, 48, 0.6);
    common::prepared(&[&photo]);
    let mut steps: Vec<String> = ["wait 1500", "edit", "until shown 20000", "tab roll"].map(String::from).into();
    steps.extend([format!("photo-flat {}", flat.display()), "wait 2500".into(), "state loaded".into(), "fold Flat-Field".into()]);
    steps.extend(["wait 300", "photo-flat options", "wait 300", "click photo-flat-rename 0.5 0.5", "wait 300"].map(String::from));
    steps.extend(["stroke cmd-a".to_string()].into_iter().chain("Valoi".chars().map(|c| format!("stroke {c}"))));
    steps.extend(["stroke enter", "wait 300", "back", "wait 600", "state renamed"].map(String::from));
    common::run(&root, &steps.iter().map(String::as_str).collect::<Vec<_>>(), &[]);

    let loaded = root.state("loaded")["masks"].clone();
    let (id, before) = loaded.as_object().and_then(|m| m.iter().next()).map(|(k, v)| (k.clone(), v.clone())).unwrap_or_else(|| panic!("no mask loaded: {loaded}\n{}", root.said()));
    assert_ne!(before, "Valoi", "twin: the mask is not named so before the rename");
    assert_eq!(root.state("renamed")["masks"][&id], "Valoi", "the mask is renamed in the list, its id kept: {}", root.said());
    assert_eq!(common::sidecar(&photo).flat_field.custom.as_deref(), Some(id.as_str()), "the photo still chooses it by its id");
}

#[test]
fn straighten_s_dial_turns_with_the_hand_and_a_press_never_jumps_it() {
    let root = Root::new("dial");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "tab crop",
        "wait 400",
        "click track:crop.angle 0.9 0.5",
        "wait 300",
        "state pressed",
        "drag-on track:crop.angle 0.5 0.5 0.4 0.5",
        "wait 300",
        "state turned",
    ];
    common::run(&root, &steps, &[]);

    let angle = |n: &str| common::number(&root.state(n)["values"]["crop.angle"]);
    assert!(angle("pressed").abs() < 1e-6, "a press holds the angle where it stands: {}\n{}", angle("pressed"), root.said());
    let turned = angle("turned");
    assert!(turned > 0.5 && turned < 4.0, "the ring drawn left a tenth of its width turns the angle up by about two degrees: {turned}\n{}", root.said());
}

#[test]
fn escape_or_cancel_puts_back_what_a_tool_changed_and_return_keeps_it() {
    let root = Root::new("tool-session");
    common::roll(&root, &["A.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "state found",
        "tab crop",
        "wait 400",
        "frame 1 60 40",
        "wait 600",
        "state worked",
        "keys escape",
        "wait 600",
        "state cancelled",
        "keys cmd-z",
        "wait 600",
        "state undone",
        "tab crop",
        "wait 400",
        "frame 1 -40 -30",
        "wait 600",
        "keys enter",
        "wait 600",
        "state done",
        "tab de-dust",
        "wait 600",
        "stroke 0.3 0.4 0.5 0.45",
        "wait 800",
        "state painted",
        "keys escape",
        "wait 600",
        "state unpainted",
        "tab de-dust",
        "wait 600",
        "stroke 0.3 0.4 0.5 0.45",
        "wait 800",
        "keys enter",
        "wait 600",
        "state kept",
    ];
    common::run(&root, &steps, &[]);

    let crop = |n: &str| root.state(n)["geometry"]["crop"].clone();
    let tab = |n: &str| root.state(n)["tab"].as_str().map(String::from);
    assert_ne!(crop("worked"), crop("found"), "twin: the frame dragged moves the crop");
    assert_eq!((tab("cancelled"), crop("cancelled")), (Some("Colour".into()), crop("found")), "Escape leaves the crop and puts back the frame it found");
    assert_eq!(crop("undone"), crop("worked"), "⌘Z takes the cancel back");
    assert_eq!(tab("done").as_deref(), Some("Colour"), "Return leaves the crop");
    assert_ne!(crop("done"), crop("undone"), "and keeps the frame moved");
    assert_eq!(root.state("painted")["corrections"], 1, "twin: the stroke lays a correction");
    assert_eq!((tab("unpainted").as_deref(), root.state("unpainted")["corrections"].as_u64()), (Some("Colour"), Some(0)), "Escape takes the correction back");
    assert_eq!(root.state("kept")["corrections"], 1, "Return keeps it");
}

#[test]
fn the_arrows_walk_the_photos_space_fits_and_beside_the_crop_they_move_its_frame() {
    let root = Root::new("arrow-keys");
    let frames = common::roll(&root, &["A.tif", "B.tif"]);
    // A photo larger than the window, so a zoom in leaves the fit.
    oni_fixtures::tiff::linear_tiff(&frames[0], 2400, 1600, 1.0);
    let steps = [
        "wait 2000",
        "edit",
        "wait 2500",
        "keys down",
        "wait 1500",
        "state down",
        "keys up",
        "wait 1500",
        "state up",
        "keys cmd-=",
        "wait 400",
        "state zoomed",
        "keys space",
        "wait 400",
        "state fitted",
        "tab crop",
        "wait 400",
        "frame 1 60 40",
        "wait 600",
        "state framed",
        "keys left",
        "keys left",
        "keys shift-up",
        "wait 600",
        "state nudged",
    ];
    common::run(&root, &steps, &[]);

    assert_eq!(root.state("down")["photo"], "B.tif", "↓ walks to the next photo");
    assert_eq!(root.state("up")["photo"], "A.tif", "↑ walks back");
    assert_eq!((&root.state("zoomed")["fitted"], &root.state("fitted")["fitted"]), (&false.into(), &true.into()), "Space fits a photo zoomed in");
    let crop = |n: &str| -> Vec<f64> {
        let pairs = root.state(n)["geometry"]["crop"].as_array().cloned().unwrap_or_default();
        pairs.iter().flat_map(|p| p.as_array().cloned().unwrap_or_default()).filter_map(|v| v.as_f64()).collect()
    };
    let (framed, nudged) = (crop("framed"), crop("nudged"));
    assert_ne!(framed, crop("up"), "twin: the corner dragged shrinks the crop");
    assert_eq!(root.state("nudged")["photo"], "A.tif", "beside the crop an arrow walks no photo");
    // The corner dragged in leaves the frame on the photo's right and bottom edges, y up in the fractions.
    assert!(nudged[0] < framed[0] && nudged[1] > framed[1], "← moves the frame left and ⇧↑ up: {framed:?} to {nudged:?}");
    assert!((nudged[2] - framed[2]).abs() < 1e-9 && (nudged[3] - framed[3]).abs() < 1e-9, "the body moves, its size kept: {framed:?} to {nudged:?}");
}

#[test]
fn the_crop_pasted_on_the_roll_carries_the_framing_alone_one_step() {
    let root = Root::new("crop-to-roll");
    let frames = common::roll(&root, &["A.tif", "B.tif", "C.tif"]);
    let steps = [
        "wait 2000",
        "edit",
        "until shown 4000",
        "tab crop",
        "keys cmd-shift-m",
        "set lighting.exposure 0.5",
        "wait 600",
        "click copy-crop 0.5 0.5",
        "wait 300",
        "click paste-crop-roll 0.5 0.5",
        "wait 1500",
        "state pasted",
        "keys cmd-z",
        "wait 1500",
    ];
    common::run(&root, &steps, &[]);

    let pasted = root.state("pasted");
    assert_eq!(pasted["notice"], "Paste to Roll\nCrop pasted on 2 photos of the roll.", "the notice counts the photos it reached");
    assert_eq!(pasted["notice_key"], "Undo", "its key walks the paste back");
    assert!(common::sidecar(&frames[0]).geometry.mirrored, "twin: the open photo keeps its own framing");
    for f in &frames[1..] {
        assert!(!common::sidecar(f).geometry.mirrored, "{}: one undo takes the paste off every photo", f.display());
        assert_eq!(common::kept(f, "lighting.exposure"), 0.0, "{}: the exposure never travels with the crop", f.display());
    }
}
