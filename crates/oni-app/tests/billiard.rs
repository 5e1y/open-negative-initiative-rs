//! Auto White Balance on the billiard, P1073620: a blue felt over most of the frame, whose right balance its photographer
//! set by hand (Temperature +0.59, Tint +0.25). FFCC on the witnesses lands where it was measured, its Tint magenta.

use oni_app::render::{self, Reading};
use oni_measure::filter_balance::{filters_to_axes, printable, witness};
use oni_measure::key::{self, Decoded, Measurer};
use oni_settings::PipelineSettings;
use std::path::Path;

/// Where the key landed when it was adopted (Temperature, Tint), and how far a reading may drift from it.
const MEASURED: (f32, f32) = (0.11, 0.32);
const TOLERANCE: f32 = 0.05;

#[test]
fn the_billiard_balances_where_it_was_measured_its_tint_magenta() {
    let check = "billiard";
    let Some(dir) = oni_fixtures::present(oni_fixtures::BILLIARD_DIR, check) else { return };
    if !oni_fixtures::heavy(check) {
        return;
    }
    // A copy, so no read of the frame ever writes beside the photographer's own files.
    let scratch = oni_fixtures::scratch("billiard");
    for name in ["P1073620.RW2", "P1073620.RW2.json"] {
        std::fs::copy(dir.join(name), scratch.join(name)).expect("the billiard's files");
    }
    let photo = scratch.join("P1073620.RW2");
    let s = oni_settings::sidecar::read(&photo, true).expect("its sidecar").settings;
    let Some(graph) = render::graph() else { return println!("SKIPPED {check}: no GPU") };
    let m = Measurer::new(
        graph,
        Box::new(|path: &Path, s: &PipelineSettings| {
            let d = render::decode_for(path, Reading::of(s), render::PREVIEW_SIDE)?;
            Ok(Decoded { width: d.linear.width as u32, height: d.linear.height as u32, pixels: d.linear.pixels, full_width: d.full_width })
        }),
        Box::new(|path: &Path, s: &PipelineSettings| format!("{path:?} {:?}", Reading::of(s))),
    );
    let path = photo.to_string_lossy().into_owned();
    let found = m.with(&path, &s, |r, copy| Some((key::filters(r, copy, &s, witness)?, key::filters(r, copy, &s, printable)?)));
    let (kept, every) = found.expect("the billiard reads");
    let ((t, n), (et, en)) = (filters_to_axes(kept), filters_to_axes(every));
    println!("the billiard: Temperature {t:+.3}, Tint {n:+.3}; on every printable pixel {et:+.3}, {en:+.3}");
    assert!((t - MEASURED.0).abs() < TOLERANCE && (n - MEASURED.1).abs() < TOLERANCE, "{t:+.3} {n:+.3}");
    assert!(n > 0.0, "the Tint turns magenta, as the photographer's own balance does");
    // Twin: read on the felt too, FFCC takes the felt for a blue light and warms the frame far away.
    assert!((et - MEASURED.0).hypot(en - MEASURED.1) > 4.0 * TOLERANCE, "{et:+.3} {en:+.3}");
    let _ = std::fs::remove_dir_all(&scratch);
}
