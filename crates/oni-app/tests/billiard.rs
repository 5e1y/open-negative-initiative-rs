//! Auto White Balance on the billiard, P1073620: a blue felt over most of the frame, whose right balance its photographer
//! set by hand (Temperature +0.59, Tint +0.25), and on P1073628, a street at night under sodium lamps, on the same roll.

use oni_app::render::{self, Reading};
use oni_measure::filter_balance::{filters_to_axes, printable, unlit, witness};
use oni_measure::key::{self, Decoded, Measurer};
use oni_settings::PipelineSettings;
use std::path::Path;

/// Where the key landed when it was adopted (Temperature, Tint), and how far a reading may drift from it.
const MEASURED: (f32, f32) = (0.11, 0.32);
const TOLERANCE: f32 = 0.05;

/// The frame's settings and the key's reader, on a copy, so no read ever writes beside the photographer's own files.
fn read(check: &str, name: &str) -> Option<(Measurer, String, PipelineSettings)> {
    let dir = oni_fixtures::present(oni_fixtures::BILLIARD_DIR, check)?;
    if !oni_fixtures::heavy(check) {
        return None;
    }
    let scratch = oni_fixtures::scratch(check);
    for file in [name.to_string(), format!("{name}.json")] {
        std::fs::copy(dir.join(&file), scratch.join(&file)).expect("the roll's files");
    }
    let photo = scratch.join(name);
    let s = oni_settings::sidecar::read(&photo, true).expect("its sidecar").settings;
    let graph = render::graph().or_else(|| {
        println!("SKIPPED {check}: no GPU");
        None
    })?;
    let m = Measurer::new(
        graph,
        Box::new(|path: &Path, s: &PipelineSettings| {
            let d = render::decode_for(path, Reading::of(s), render::PREVIEW_SIDE)?;
            Ok(Decoded { width: d.linear.width as u32, height: d.linear.height as u32, pixels: d.linear.pixels, full_width: d.full_width })
        }),
        Box::new(|path: &Path, s: &PipelineSettings| format!("{path:?} {:?}", Reading::of(s))),
    );
    Some((m, photo.to_string_lossy().into_owned(), s))
}

#[test]
fn the_billiard_balances_where_it_was_measured_its_tint_magenta() {
    let Some((m, path, s)) = read("billiard", "P1073620.RW2") else { return };
    let found = m.with(&path, &s, |r, copy| Some((key::filters(r, copy, &s, witness)?, key::filters(r, copy, &s, printable)?)));
    let (kept, every) = found.expect("the billiard reads");
    let ((t, n), (et, en)) = (filters_to_axes(kept), filters_to_axes(every));
    println!("the billiard: Temperature {t:+.3}, Tint {n:+.3}; on every printable pixel {et:+.3}, {en:+.3}");
    assert!((t - MEASURED.0).abs() < TOLERANCE && (n - MEASURED.1).abs() < TOLERANCE, "{t:+.3} {n:+.3}");
    assert!(n > 0.0, "the Tint turns magenta, as the photographer's own balance does");
    // Twin: read on the felt too, FFCC takes the felt for a blue light and warms the frame far away.
    assert!((et - MEASURED.0).hypot(en - MEASURED.1) > 4.0 * TOLERANCE, "{et:+.3} {en:+.3}");
}

/// The witnesses judged by five to one between channels: every grey under a sodium lamp left out.
fn five_to_one(p: [f32; 3]) -> bool {
    printable(p) && p[0].max(p[1]).max(p[2]) <= 5.0 * p[0].min(p[1]).min(p[2]).max(0.0)
}

/// Its crossing's white paint and asphalt grey under Temperature −2.6 and Tint +1.1; the key cools it most of the way.
#[test]
fn a_night_under_sodium_lamps_is_cooled_not_left_as_shot() {
    let Some((m, path, s)) = read("night", "P1073628.RW2") else { return };
    let off = |l: [f32; 3]| (l[0] / l[1]).ln().hypot((l[2] / l[1]).ln());
    let found = m.with(&path, &s, |r, copy| {
        let bare = unlit(&s);
        Some((key::filters(r, copy, &s, witness)?, key::light(r, copy, &bare, [0.0; 3], witness)?, key::light(r, copy, &bare, [0.0; 3], five_to_one)?))
    });
    let (filters, lamps, few) = found.expect("the night reads");
    let (t, n) = filters_to_axes(filters);
    println!("the night: Temperature {t:+.3}, Tint {n:+.3}; read at no filter {lamps:?}, on five to one {few:?}");
    assert!(t < -2.0 && n > 0.8, "the lamps' orange is taken away: {t:+.3} {n:+.3}");
    assert!(off(lamps) > 0.8, "the lamps' light read at no filter: {lamps:?}");
    // Twin: judged by five to one, the witnesses are the few white-lit pixels, which FFCC reads near grey.
    assert!(off(few) < 0.2, "{few:?}");
}
