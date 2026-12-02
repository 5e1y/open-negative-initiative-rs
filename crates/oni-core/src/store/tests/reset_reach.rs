//! Reset the Roll lays what its reach found off the host's thread, and reads no file of its own: a frame's passes it
//! named stay reached even once its sidecar names none. Twin: a reach found after that change reaches the lead alone.

use super::*;
use oni_settings::frame::RgbPasses;

#[test]
fn reset_the_roll_rewrites_the_files_its_reach_found_and_reads_none() {
    let dir = std::env::temp_dir().join(format!("oni-core-reset-reach-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = |n: &str| dir.join(n).to_string_lossy().into_owned();
    let (lead, green, blue, open) = (path("r.tif"), path("g.tif"), path("b.tif"), path("x.tif"));
    let passes = RgbPasses { red: "r.tif".into(), green: "g.tif".into(), blue: "b.tif".into(), registration: None };
    let mut cropped = PipelineSettings::default();
    cropped.geometry.angle = 2.0;
    let laid = [
        (&lead, PipelineSettings { rgb_passes: Some(passes), ..cropped.clone() }),
        (&green, PipelineSettings { pass_of: Some("r.tif".into()), ..cropped.clone() }),
        (&blue, PipelineSettings { pass_of: Some("r.tif".into()), ..cropped.clone() }),
        (&open, PipelineSettings::default()),
    ];
    for (p, settings) in &laid {
        std::fs::write(p, b"").unwrap();
        sidecar::write(settings, Path::new(p), WriteOptions::default()).unwrap();
    }
    let library = vec![lead.clone(), green.clone(), blue.clone(), open.clone()];
    let reach = oni_library::roll_membership::reset_reach(std::slice::from_ref(&lead), &library);
    assert_eq!(reach.files.len(), 3, "the lead spelt out as its three passes");
    // The lead's sidecar names its passes no more: only a reset reading it again would miss them.
    sidecar::write(&cropped, Path::new(&lead), WriteOptions::default()).unwrap();
    let mut store = EditorStore::new(Archive::new(library.clone(), |_: &Path| false));
    store.open(&open).unwrap();
    assert_eq!(store.reset_to_default(&reach), 1);
    store.flush();
    let angle = |p: &str| sidecar::read(Path::new(p), false).unwrap().settings.geometry.angle;
    assert_eq!((angle(&green), angle(&blue)), (0.0, 0.0), "the passes the reach found are reset");
    // Twin: a reach found now reaches the lead alone.
    let again = oni_library::roll_membership::reset_reach(std::slice::from_ref(&lead), &library);
    assert_eq!(again.files, vec![lead.clone()]);
    let _ = std::fs::remove_dir_all(&dir);
}
