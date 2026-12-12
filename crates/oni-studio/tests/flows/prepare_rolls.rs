//! Prepare on a folder of rolls and on RGB passes: each roll opens on the choices its own first frame holds, the window
//! step keeps its roll whatever the selection or the filter does, and a roll of passes asked again keeps its triplets.

use crate::common::{self, Root};
use oni_settings::PipelineSettings;
use oni_settings::frame::{FlatField, FlatFieldMask};
use oni_settings::sidecar::{self, WriteOptions};
use std::path::PathBuf;

/// Rolls A and B of two unprepared frames each, B's first frame naming a mask of its own, A made last so it shows first.
fn rolls(root: &Root) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let roll = |name: &str| {
        let at = root.scans().join(name);
        std::fs::create_dir_all(&at).unwrap();
        let frames: Vec<PathBuf> = (1..=2).map(|i| at.join(format!("{name}{i}.tif"))).collect();
        frames.iter().enumerate().for_each(|(i, f)| oni_fixtures::tiff::graded_tiff(f, 96, 64, 0.9 - 0.1 * i as f32));
        frames
    };
    let b = roll("B");
    let flat_field = FlatField { mask: FlatFieldMask::ValoiEasy35V1, ..FlatField::default() };
    sidecar::write(&PipelineSettings { flat_field, ..PipelineSettings::default() }, &b[0], WriteOptions::default()).unwrap();
    (roll("A"), b)
}

#[test]
fn the_window_step_keeps_its_roll_and_each_roll_opens_on_its_own_first_frame_s_flat_field() {
    let root = Root::new("prepare-rolls-held");
    rolls(&root);
    let steps = [
        "wait 2500", "select 0", "wait 400", "state a_film", "select 2", "wait 400", "state b_film", "select 0", "wait 400", "prepare negative",
        "wait 1000", "state a_window", "select 2", "wait 400", "filter", "wait 400", "state moved",
    ];
    common::run(&root, &steps, &[]);
    let step = |n: &str| root.state(n)["prepare_step"].clone();
    let photos = root.state("a_film")["photos"].clone();
    assert_eq!(photos, serde_json::json!(["A1.tif", "A2.tif", "B1.tif", "B2.tif"]), "the newest roll first\n{}", root.said());
    assert_eq!((step("a_film")["roll"].clone(), step("a_film")["flat"]["mask"].clone()), ("A".into(), "None".into()));
    assert_eq!(step("b_film")["flat"]["mask"], "Valoi Easy35 V1", "twin: roll B's film step takes its own first frame's flat-field");
    let names = |n: &str| step(n)["frames"].clone();
    assert_eq!(names("a_window"), serde_json::json!(["A1.tif", "A2.tif"]), "the window step walks roll A's frames");
    let moved = root.state("moved");
    assert!(moved["window_step"] == true && step("moved")["roll"] == "A", "the selection and filter moved, the step stays on A: {}", step("moved"));
    assert_eq!(names("moved"), names("a_window"), "its frames A's still");
}

#[test]
fn once_a_roll_lands_the_next_opens_on_its_own_choices() {
    let root = Root::new("prepare-rolls-landed");
    let (a, b) = rolls(&root);
    let steps = [
        "wait 2500", "select 0", "wait 400", "prepare bw", "wait 1000", "state a_window", "prepare bw", "until prepared 30000", "wait 800", "back",
        "wait 800", "select 2", "wait 600", "state b_after",
    ];
    common::run(&root, &steps, &[]);
    assert_eq!(root.state("a_window")["prepare_film"], "Monochrome", "twin: roll A stands on the film picked\n{}", root.said());
    let measured = |f: &PathBuf| oni_settings::sidecar::read(f, false).is_ok_and(|l| l.settings.roll_reference.is_some());
    assert!(a.iter().all(measured) && !b.iter().any(measured), "roll A measured, roll B left as it was");
    let (after, step) = (root.state("b_after"), root.state("b_after")["prepare_step"].clone());
    assert_eq!((step["roll"].clone(), after["prepare_film"].clone()), ("B".into(), "Negative".into()), "B opens on its own film type");
    assert_eq!(step["flat"]["mask"], "Valoi Easy35 V1", "and its own flat-field, none of A's choices left");
}

#[test]
fn a_roll_of_passes_asked_again_keeps_the_triplets_it_was_given() {
    let root = Root::new("prepare-passes-again");
    let files: Vec<PathBuf> = (1..=6).map(|i| root.scans().join(format!("P{i}.tif"))).collect();
    files.iter().enumerate().for_each(|(i, f)| oni_fixtures::tiff::graded_tiff(f, 96, 64, 0.9 - 0.1 * (i % 3) as f32));
    let steps = [
        "wait 2000", "select 0", "wait 300", "flat passes", "wait 1500", "prepare negative", "wait 1000", "state first", "prepare negative",
        "until shown 40000", "wait 800", "back", "wait 800", "menu PrepareRoll", "wait 2500", "state again", "prepare negative", "until shown 40000",
        "wait 800",
    ];
    common::run(&root, &steps, &[]);
    let frames = |n: &str| root.state(n)["prepare_step"]["frames"].clone();
    let leads = frames("first");
    assert_eq!(leads.as_array().map_or(0, Vec::len), 2, "six passes make two frames: {leads}\n{}", root.said());
    let (lead, pass) = (common::sidecar(&files[0]), common::sidecar(&files[1]));
    assert!(lead.rgb_passes.is_some() && pass.pass_of.is_some(), "the measure joins each pass to its lead");
    assert_eq!(frames("again"), leads, "asked again, the roll walks the same two frames, not its leads grouped by threes");
    assert_eq!(common::sidecar(&files[0]).rgb_passes, lead.rgb_passes, "and its measure keeps each lead's passes");
    assert!(files.iter().skip(1).filter(|f| !leads.to_string().contains(&*f.file_name().unwrap().to_string_lossy())).all(|f| common::sidecar(f).pass_of.is_some()));
}
