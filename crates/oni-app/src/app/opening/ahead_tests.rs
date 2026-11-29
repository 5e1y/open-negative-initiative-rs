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

#[test]
fn the_neighbours_jpegs_are_framed_ahead_and_kept() {
    let dir = std::env::var_os("ONI_RAW_DIR").map(std::path::PathBuf::from);
    let raw = |p: &std::path::Path| oni_decode::is_raw(p) && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("._"));
    let mut raws: Vec<String> = dir
        .and_then(|d| std::fs::read_dir(d).ok())
        .map(|r| r.flatten().map(|e| e.path()).filter(|p| raw(p)).map(|p| p.to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    raws.sort();
    if raws.len() < 2 {
        return eprintln!("ONI_RAW_DIR holds fewer than two RAWs: the JPEGs ahead are not exercised");
    }
    let near = raws[..2].to_vec();
    let geometry = |p: &str| oni_settings::sidecar::read(Path::new(p), true).map(|l| l.settings.geometry).unwrap_or_default();
    let previews: Arc<Mutex<render::Previews>> = Arc::default();
    stood_ahead(&previews, &near, 800, crate::display::Screen::Srgb, || true);
    let kept = previews.lock().unwrap();
    for p in &near {
        let stand_in = kept.stand_in(p, &geometry(p)).expect("its JPEG framed ahead");
        assert!(stand_in.pixels.width().max(stand_in.pixels.height()) >= 800, "at the canvas's side");
    }
    drop(kept);
    // Twin: an ask superseded frames nothing.
    let fresh: Arc<Mutex<render::Previews>> = Arc::default();
    stood_ahead(&fresh, &near, 800, crate::display::Screen::Srgb, || false);
    assert!(fresh.lock().unwrap().stand_in(&near[0], &geometry(&near[0])).is_none());
}

