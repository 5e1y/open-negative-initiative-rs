//! Auto White Point laid by the store: each frame takes its own White point, nothing else, in one step.

use super::*;
use oni_settings::tone::Print;
use std::collections::HashMap;

#[test]
fn auto_white_point_lays_each_frame_s_own_white_and_one_undo_takes_it_back() {
    let dir = std::env::temp_dir().join(format!("oni-core-store-lighting-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let paths: Vec<String> = ["a.tif", "b.tif", "c.tif"].iter().map(|n| dir.join(n).to_string_lossy().into_owned()).collect();
    let mut exposed = PipelineSettings::default();
    exposed.print.exposure = 0.7;
    for p in &paths {
        std::fs::write(p, b"").unwrap();
        sidecar::write(&exposed, Path::new(p), WriteOptions::default()).unwrap();
    }
    let read = |p: &str| sidecar::read(Path::new(p), false).unwrap().settings;
    let mut store = EditorStore::new(Archive::new(paths.clone(), |_: &Path| false));
    store.open(&paths[0]).unwrap();
    let before = store.settings().clone();
    let found = HashMap::from([(paths[0].clone(), 0.2), (paths[1].clone(), -0.4)]);
    assert_eq!(store.auto_white_point(&found), 2);
    store.flush();
    let open = store.settings().clone();
    assert_eq!((open.print.white_point, open.print.exposure), (0.2, 0.7), "the white laid, Exposure where it was");
    assert_eq!(Print { white_point: before.print.white_point, ..open.print }, before.print, "nothing else in the print");
    assert_eq!(PipelineSettings { print: before.print, ..open.clone() }, before, "nothing else in the frame");
    let b = read(&paths[1]);
    assert_eq!((b.print.white_point, b.print.exposure), (-0.4, 0.7), "a frame together takes its own");
    // Twin: a frame the measure left out keeps its own, so the landing above is each frame's.
    assert_eq!(read(&paths[2]), exposed);
    store.undo();
    store.flush();
    assert_eq!(*store.settings(), before, "one undo takes the open frame back");
    assert_eq!(read(&paths[1]).print.white_point, exposed.print.white_point, "and the frame together");
    let _ = std::fs::remove_dir_all(&dir);
}
