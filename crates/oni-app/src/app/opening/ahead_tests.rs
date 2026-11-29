//! The photos either side of the one open are kept in memory, the farther ones on disk alone.

use super::*;

#[test]
fn the_photos_either_side_are_kept_in_memory_and_the_farther_ones_on_disk() {
    let dir = std::env::var_os("ONI_RAW_DIR").map(std::path::PathBuf::from);
    // An exFAT disk's `._` companions bear a RAW's extension and read as none.
    let raw = |p: &std::path::Path| oni_decode::is_raw(p) && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._"));
    let mut raws: Vec<String> = dir
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|r| r.flatten().map(|e| e.path()).filter(|p| raw(p)).map(|p| p.to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    raws.sort();
    let Ok(device) = render::Device::open() else { return eprintln!("no adapter: the photos ahead are not exercised") };
    if raws.len() < 3 {
        return eprintln!("ONI_RAW_DIR holds fewer than three RAWs: the photos ahead are not exercised");
    }
    let engine = render::Engine::shared(&device);
    let previews: Arc<Mutex<render::Previews>> = Arc::default();
    let near = raws[..3].to_vec();
    assert!(decoded_ahead(&engine, &previews, near.clone(), || true));
    let reading = |p: &str| render::sidecar_reading(Path::new(p));
    let kept = previews.lock().unwrap();
    assert!(kept.holds_read(&near[0], &reading(&near[0])) && kept.holds_read(&near[1], &reading(&near[1])), "the photo after and the photo before, in memory");
    assert!(!kept.holds_read(&near[2], &reading(&near[2])), "twin: the farther one is decoded to disk alone");
    drop(kept);
    // Twin: an opening that superseded the ask lays nothing more.
    let fresh: Arc<Mutex<render::Previews>> = Arc::default();
    assert!(!decoded_ahead(&engine, &fresh, near, || false));
    assert!(!fresh.lock().unwrap().holds_read(&raws[0], &reading(&raws[0])));
}
