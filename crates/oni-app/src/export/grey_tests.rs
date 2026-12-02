//! One grey channel is offered for black and white photos alone, each in a file of its own on a matrix space, and
//! written there whatever the stored choice says; its tones are the colour file's luminance.

use super::*;
use crate::render::Engine;
use oni_export::file::Ledger;
use oni_export::{ExifMetadata, Landing};
use oni_settings::ConversionMode;
use std::sync::atomic::AtomicBool;

fn mono() -> PipelineSettings {
    PipelineSettings::rest(ConversionMode::Monochrome, false)
}

fn colour() -> PipelineSettings {
    PipelineSettings::rest(ConversionMode::Negative, false)
}

/// The stored choice, one grey channel asked, in a TIFF of `space`.
fn asked(space: Space) -> Settings {
    let mut export = Settings::default();
    export.set_format(Format::Tiff16);
    export.set_space(space);
    export.greyscale = true;
    export
}

#[test]
fn only_black_and_white_photos_each_in_its_own_file_on_a_matrix_space_take_one_grey_channel() {
    let (p3, printer) = (Space::DisplayP3, Space::Profile(OutputProfile::new("/nowhere/Paper.icc")));
    let (m, c) = (mono(), colour());
    assert_eq!(in_colour([&m], false, &p3), None);
    assert_eq!(in_colour([&m, &m], false, &p3), None);
    assert_eq!(in_colour([&c], false, &p3), Some(InColour::Colour));
    assert_eq!(in_colour([&m, &c], false, &p3), Some(InColour::Mixed));
    assert_eq!(in_colour([&m, &m], true, &p3), Some(InColour::Sheet), "a contact sheet stays in colour");
    assert_eq!(in_colour([&m], false, &printer), Some(InColour::Printer));
    // The stored choice reaches the file only where it is offered: never a colour photo, a mixed batch or a sheet.
    let stored = asked(Space::AdobeRgb);
    assert!(writing(&stored, [&m], false).greyscale);
    assert!(!writing(&stored, [&c], false).greyscale && !writing(&stored, [&m, &c], false).greyscale && !writing(&stored, [&m, &m], true).greyscale);
    // Twin: a black and white photo the hand left in colour stays in colour.
    let mut left = asked(Space::AdobeRgb);
    left.greyscale = false;
    assert!(!writing(&left, [&m], false).greyscale);
}

/// A scan of tones across the frame, rows apart so a negative's inversion spreads them.
fn scan(dir: &Path, name: &str) -> PathBuf {
    let (w, h) = (96u32, 64u32);
    let data: Vec<u16> = (0..w * h).flat_map(|i| {
        let (x, y) = (i % w, i / w);
        let v = (3000 + x * 600 + y * 90) as u16;
        [v, v.saturating_add(800), v.saturating_sub(500)]
    }).collect();
    let path = dir.join(name);
    let file = std::fs::File::create(&path).unwrap();
    tiff::encoder::TiffEncoder::new(file).unwrap().write_image::<tiff::encoder::colortype::RGB16>(w, h, &data).unwrap();
    path
}

/// A written TIFF's colour type and 16-bit samples.
fn read(path: &Path) -> (tiff::ColorType, Vec<u16>) {
    let mut d = tiff::decoder::Decoder::new(std::fs::File::open(path).unwrap()).unwrap();
    let kind = d.colortype().unwrap();
    let tiff::decoder::DecodingResult::U16(samples) = d.read_image().unwrap() else { panic!("16-bit samples") };
    (kind, samples)
}

/// An RGBA file's luminance in `space`, each channel through its curve, laid on `curve`, in 16-bit codes.
fn luminance(rgba: &[u16], space: &Space, curve: &oni_colour::curve::Curve) -> Vec<f64> {
    let profile = space.icc_profile().unwrap();
    let weights = profile.rgb_to_xyz_matrix().v[1];
    let curves: Vec<_> = [&profile.red_trc, &profile.green_trc, &profile.blue_trc].iter().map(|t| oni_colour::curve::Curve::new(t.as_ref().unwrap()).unwrap()).collect();
    rgba.chunks_exact(4).map(|p| curve.inverse((0..3).map(|c| weights[c] * curves[c].eval(f64::from(p[c]) / 65535.0)).sum()) * 65535.0).collect()
}

#[test]
fn a_black_and_white_photo_written_grey_is_its_colour_file_s_luminance_and_a_colour_one_never_is() {
    let Ok(device) = crate::render::Device::open() else {
        eprintln!("no adapter: the grey files are not exercised");
        return;
    };
    let engine = Engine::shared(&device);
    let root = std::env::temp_dir().join(format!("oni-export-grey-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let (a, b) = (scan(&root, "A.tiff"), scan(&root, "B.tiff"));
    let space = Space::AdobeRgb;
    let one = |target: &Target, export: &Settings, name: &str| {
        let path = root.join(name);
        write_one(&engine, target, Landing { path: &path, ledger: &mut Ledger::none(), replacing: false }, export, &ExifMetadata::default(), &Default::default()).unwrap();
        read(&path)
    };
    let silver = Target { path: a.clone(), settings: mono() };
    let (grey_kind, grey) = one(&silver, &asked(space.clone()), "grey.tiff");
    let (colour_kind, rgba) = one(&silver, &asked(space.clone()).greyed(false), "colour.tiff");
    assert_eq!((grey_kind, colour_kind), (tiff::ColorType::Gray(16), tiff::ColorType::RGBA(16)));
    let own = oni_colour::curve::Curve::new(space.icc_profile().unwrap().green_trc.as_ref().unwrap()).unwrap();
    let gap = |curve: &oni_colour::curve::Curve| grey.iter().zip(luminance(&rgba, &space, curve)).map(|(g, l)| (f64::from(*g) - l).abs()).fold(0.0, f64::max);
    let (on_own, srgb) = (gap(&own), gap(&oni_colour::curve::Curve::new(Space::Srgb.icc_profile().unwrap().green_trc.as_ref().unwrap()).unwrap()));
    println!("a black and white photo's grey file {on_own:.3} levels off its colour file's luminance, {srgb:.0} on sRGB's curve");
    assert!(on_own <= 2.0, "{on_own}");
    // Twin: the same luminance laid on sRGB's curve is another grey.
    assert!(srgb > 8.0, "{srgb}");

    // A colour photo stored with one grey channel asked is written in colour, alone or beside a black and white one.
    let tinted = Target { path: b.clone(), settings: colour() };
    assert_eq!(one(&tinted, &asked(space.clone()), "tinted.tiff").0, tiff::ColorType::RGBA(16));
    let batch = |targets: &[&Target], folder: &str| {
        let dir = root.join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let job = |t: &Target| {
            let destination = dir.join(oni_export::name(&t.path, "", Format::Tiff16));
            batch::Job { target: t.clone(), destination, metadata: ExifMetadata::default(), typed: Default::default() }
        };
        let jobs: Vec<batch::Job> = targets.iter().map(|t| job(t)).collect();
        let (end, _) = batch::write_batch(&engine, &jobs, &asked(space.clone()), &mut Ledger::none(), false, &AtomicBool::new(false), |_| {});
        assert_eq!(end, batch::End::Done);
        jobs.iter().map(|j| read(&j.destination).0).collect::<Vec<_>>()
    };
    assert_eq!(batch(&[&silver, &tinted], "mixed"), [tiff::ColorType::RGBA(16); 2], "a mixed batch stays in colour");
    // Twin: a batch of black and white photos alone is written grey.
    let other = Target { path: b, settings: mono() };
    assert_eq!(batch(&[&silver, &other], "silver"), [tiff::ColorType::Gray(16); 2]);
    let _ = std::fs::remove_dir_all(&root);
}
