//! Auto White Balance on the billiard, P1073620: a blue felt over most of the frame, whose right balance its photographer
//! set by hand (Temperature +0.59, Tint +0.25), and on P1073628, a street at night under sodium lamps, on the same roll.

use oni_measure::filter_balance::{self, filters_to_axes, printable, unlit, witness};
use oni_measure::key::{self, Measurer};
use oni_settings::PipelineSettings;

/// Where the key lands (Temperature, Tint), and how far a reading may drift from it.
const MEASURED: (f32, f32) = (0.05, 0.41);
const TOLERANCE: f32 = 0.05;

/// Each frame's sidecar as the key was measured on, kept here, the night's as it turned magenta: the photographer's own
/// goes on changing with the roll, and the night's bare film picked again no longer leads the walk astray.
const SIDECARS: [(&str, &str); 2] =
    [("P1073620.RW2", include_str!("billiard/P1073620.RW2.json")), ("P1073628.RW2", include_str!("billiard/P1073628.RW2.json"))];

/// The frame's settings and the app's own reader, laying the roll's flat-field mask, on a copy of the original beside
/// its kept sidecar, so no read ever writes beside the photographer's own files.
fn read(check: &str, name: &str) -> Option<(&'static Measurer, String, PipelineSettings)> {
    let dir = oni_fixtures::present(oni_fixtures::BILLIARD_DIR, check)?;
    let support = oni_fixtures::present(oni_fixtures::BILLIARD_SUPPORT, check)?;
    if !oni_fixtures::heavy(check) {
        return None;
    }
    let scratch = oni_fixtures::scratch(check);
    std::fs::copy(dir.join(name), scratch.join(name)).expect("the roll's original");
    let kept = SIDECARS.iter().find(|(n, _)| *n == name).expect("a kept sidecar").1;
    std::fs::write(scratch.join(format!("{name}.json")), kept).unwrap();
    let photo = scratch.join(name);
    let s = oni_settings::sidecar::read(&photo, true).expect("its sidecar").settings;
    let mask = s.flat_field.custom.as_deref().unwrap_or_default();
    if !oni_engine::flat_fields::folder(&support).join(format!("{mask}.tiff")).is_file() {
        println!("SKIPPED {check}: no flat-field mask {mask} in {}", support.display());
        return None;
    }
    oni_engine::measuring::set_folders(&support, None);
    let m = oni_engine::measuring::measurer().or_else(|| {
        println!("SKIPPED {check}: no GPU");
        None
    })?;
    Some((m, photo.to_string_lossy().into_owned(), s))
}

#[test]
fn the_billiard_balances_where_it_was_measured_its_tint_magenta() {
    let Some((m, path, s)) = read("billiard", "P1073620.RW2") else { return };
    let on_paper = PipelineSettings { print_paper: Some(oni_settings::PaperStock::of("oni-default")), ..s.clone() };
    let found = m.with(&path, &s, |r, copy| Some((key::filters(r, copy, &s, witness)?, key::filters(r, copy, &s, printable)?, key::filters(r, copy, &on_paper, witness)?)));
    let (kept, every, printed) = found.expect("the billiard reads");
    assert_eq!(printed, kept, "on ONI Default the key reads the photo before its paper");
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

/// Where the key lands on the night (Temperature, Tint); its crossing's paint and asphalt read grey at −2.81, +1.24.
const NIGHT: (f32, f32) = (-2.37, 1.08);

#[test]
fn a_night_under_sodium_lamps_is_cooled_onto_its_greys() {
    let Some((m, path, s)) = read("night", "P1073628.RW2") else { return };
    let off = |l: [f32; 3]| (l[0] / l[1]).ln().hypot((l[2] / l[1]).ln());
    let found = m.with(&path, &s, |r, copy| {
        let bare = unlit(&s);
        let chosen_again = filter_balance::filters(false, |f| key::light(r, copy, &bare, f, witness))?;
        Some((key::filters(r, copy, &s, witness)?, chosen_again, key::light(r, copy, &bare, [0.0; 3], witness)?, key::light(r, copy, &bare, [0.0; 3], five_to_one)?))
    });
    let (filters, again, lamps, few) = found.expect("the night reads");
    let ((t, n), (at, an)) = (filters_to_axes(filters), filters_to_axes(again));
    println!("the night: Temperature {t:+.3}, Tint {n:+.3}; witnesses chosen at each step {at:+.3}, {an:+.3}; read at no filter {lamps:?}, on five to one {few:?}");
    assert!((t - NIGHT.0).hypot(n - NIGHT.1) < TOLERANCE, "{t:+.3} {n:+.3}");
    assert!(off(lamps) > 0.4, "the lamps' light read at no filter: {lamps:?}");
    // Twins: witnesses chosen again under each filter, the walk filters them away into the corner of its range, the night
    // magenta; judged by five to one, the witnesses are the few white-lit pixels, which FFCC reads nearer grey.
    assert!((at - NIGHT.0).hypot(an - NIGHT.1) > 1.0, "{at:+.3} {an:+.3}");
    assert!(off(few) < off(lamps) / 2.0, "{few:?} {lamps:?}");
}
