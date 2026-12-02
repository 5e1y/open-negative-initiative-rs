//! One grey channel: its tones the colour file's luminance in the same space, its file one sample a pixel
//! with the space's grey profile, read back by independent readers, each against its twin.

use std::io::Cursor;

use lcms2::{ColorSpaceSignature, Profile, Tag, TagSignature};
use oni_colour::curve::Curve;
use oni_colour::{Quantised, Space};
use oni_export::{ExifMetadata, Format, Image, Settings, converted, encoded, estimate};
use tiff::tags::Tag as TiffTag;

mod common;
use common::{frame, jpeg_profile, read_tiff, settings};

/// A black and white print with a warm tone over a colour frame: what the grey must weigh, and its twins catch.
fn print(w: usize, h: usize) -> Image {
    let mut image = frame(w, h);
    for (i, p) in image.pixels.chunks_exact_mut(4).enumerate().filter(|(i, _)| i % w < w / 2) {
        let v = (i / w) as f32 / h as f32;
        p[..3].copy_from_slice(&[v * 1.02, v, v * 0.95]);
    }
    image
}

/// `export` in one grey channel, or back in colour.
fn with_grey(export: &Settings, on: bool) -> Settings {
    let mut out = export.clone();
    out.greyscale = on;
    out
}

fn grey(export: &Settings) -> Settings {
    with_grey(export, true)
}

fn samples(q: &Quantised) -> Vec<f64> {
    match q {
        Quantised::Eight(v) => v.iter().map(|s| f64::from(*s)).collect(),
        Quantised::Sixteen(v) => v.iter().map(|s| f64::from(*s)).collect(),
    }
}

/// The colour file's luminance as one code a pixel: each channel read through its curve, weighed by `weights`,
/// laid on `curve`.
fn luminance(colour: &[f64], scale: f64, space: &Space, weights: [f64; 3], curve: &Curve) -> Vec<f64> {
    let profile = space.icc_profile().unwrap();
    let curves: Vec<Curve> = [&profile.red_trc, &profile.green_trc, &profile.blue_trc].iter().map(|t| Curve::new(t.as_ref().unwrap()).unwrap()).collect();
    let light = |p: &[f64]| (0..3).map(|c| weights[c] * curves[c].eval(p[c] / scale)).sum::<f64>();
    colour.chunks_exact(4).map(|p| curve.inverse(light(p)) * scale).collect()
}

fn apart(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max)
}

#[test]
fn the_grey_equals_the_colour_file_s_luminance_in_every_space_and_format() {
    let image = print(97, 61);
    for format in Format::ALL {
        for space in Space::BUILT_IN.into_iter().filter(|s| format == Format::Tiff16 || !s.needs_sixteen_bits()) {
            let export = settings(format, space.clone());
            let (colour, grey) = (converted(&image, &export).unwrap(), converted(&image, &grey(&export)).unwrap());
            assert_eq!((colour.channels, grey.channels), (4, 1));
            let (scale, tolerance) = if format.bits() == 16 { (65535.0, 2.0) } else { (255.0, 1.0) };
            let profile = space.icc_profile().unwrap();
            let own = Curve::new(profile.green_trc.as_ref().unwrap()).unwrap();
            let weights = profile.rgb_to_xyz_matrix().v[1];
            let written = samples(&grey.pixels);
            let read = luminance(&samples(&colour.pixels), scale, &space, weights, &own);
            let gap = apart(&written, &read);
            println!("{format:?} {}: the grey {gap:.3} levels off the colour file's luminance", space.title());
            assert!(gap <= tolerance, "{format:?} {}: {gap}", space.title());
            // Twins: R, G and B averaged alike, or the luminance laid on ProPhoto's or sRGB's curve, land elsewhere.
            let averaged = luminance(&samples(&colour.pixels), scale, &space, [1.0 / 3.0; 3], &own);
            assert!(apart(&written, &averaged) > 4.0 * tolerance, "{format:?} {}: averaged", space.title());
            let other = if space == Space::ProPhoto { Space::Srgb } else { Space::ProPhoto };
            let other_curve = Curve::new(other.icc_profile().unwrap().green_trc.as_ref().unwrap()).unwrap();
            let elsewhere = luminance(&samples(&colour.pixels), scale, &space, weights, &other_curve);
            assert!(apart(&written, &elsewhere) > 4.0 * tolerance, "{format:?} {}: another curve", space.title());
        }
    }
}

/// The grey profile embedded, as lcms2 reads it: a grey on `space`'s own curve.
fn read_grey_profile(icc: &[u8], space: &Space) -> f64 {
    let profile = Profile::new_icc(icc).unwrap();
    assert_eq!(profile.color_space(), ColorSpaceSignature::GrayData);
    let Tag::ToneCurve(curve) = profile.read_tag(TagSignature::GrayTRCTag) else { panic!("a grey curve") };
    let own = Curve::new(space.icc_profile().unwrap().green_trc.as_ref().unwrap()).unwrap();
    (0..=20).map(|i| i as f64 / 20.0).map(|x| (f64::from(curve.eval(x as f32)) - own.eval(x)).abs()).fold(0.0, f64::max)
}

#[test]
fn the_grey_tiff_is_one_sixteen_bit_black_is_zero_channel_with_its_grey_profile() {
    let export = grey(&settings(Format::Tiff16, Space::AdobeRgb));
    let rendered = converted(&print(120, 80), &export).unwrap();
    let file = encoded(&rendered, &export, &ExifMetadata::default()).unwrap();
    let mut d = read_tiff(&file);
    assert_eq!(d.colortype().unwrap(), tiff::ColorType::Gray(16));
    assert_eq!(d.get_tag_u32(TiffTag::SamplesPerPixel).unwrap(), 1);
    assert_eq!(d.get_tag_u32_vec(TiffTag::BitsPerSample).unwrap(), [16]);
    assert_eq!(d.get_tag_u32(TiffTag::PhotometricInterpretation).unwrap(), 1, "BlackIsZero");
    assert!(d.get_tag(TiffTag::ExtraSamples).is_err(), "no alpha beside the grey");
    let icc = d.get_tag_u8_vec(TiffTag::IccProfile).unwrap();
    assert_eq!(Some(icc.clone()), Space::AdobeRgb.grey_icc_data());
    let off = read_grey_profile(&icc, &Space::AdobeRgb);
    assert!(off < 1e-3, "Adobe RGB's gamma 2.2 read {off} off");
    let tiff::decoder::DecodingResult::U16(read) = d.read_image().unwrap() else { panic!("16-bit samples") };
    assert_eq!(Quantised::Sixteen(read), rendered.pixels, "ZIP is lossless to the sample");
    // Twin: the colour file of the same frame is RGBA under RGB's photometric and its RGB profile.
    let colour = settings(Format::Tiff16, Space::AdobeRgb);
    let file = encoded(&converted(&print(120, 80), &colour).unwrap(), &colour, &ExifMetadata::default()).unwrap();
    let mut d = read_tiff(&file);
    assert_eq!((d.colortype().unwrap(), d.get_tag_u32(TiffTag::PhotometricInterpretation).unwrap()), (tiff::ColorType::RGBA(16), 2));
    assert!(read_grey_profile(&Space::ProPhoto.grey_icc_data().unwrap(), &Space::AdobeRgb) > 0.01, "ProPhoto's grey is not Adobe's");
}

#[test]
fn the_grey_jpeg_is_one_component_with_its_grey_profile_in_app2() {
    let image = print(256, 160);
    let mut export = grey(&settings(Format::Jpeg, Space::Srgb));
    export.jpeg_quality = 1.0;
    let rendered = converted(&image, &export).unwrap();
    let file = encoded(&rendered, &export, &ExifMetadata::default()).unwrap();
    let mut d = jpeg_decoder::Decoder::new(Cursor::new(&file));
    let read = d.decode().unwrap();
    assert_eq!(d.info().unwrap().pixel_format, jpeg_decoder::PixelFormat::L8, "one component");
    let icc = jpeg_profile(&file).unwrap();
    assert!(file.windows(12).any(|w| w == b"ICC_PROFILE\0"), "the profile rides in APP2");
    assert_eq!(Some(icc.clone()), Space::Srgb.grey_icc_data());
    assert!(read_grey_profile(&icc, &Space::Srgb) < 1e-3);
    let mean = read.iter().zip(samples(&rendered.pixels)).map(|(a, b)| (f64::from(*a) - b).abs()).sum::<f64>() / read.len() as f64;
    println!("the grey JPEG at 100 % reads {mean:.3} levels off its tones on average");
    assert!(mean < 0.5, "{mean}");
    // Twin: the colour file is three components under its RGB profile.
    let colour = with_grey(&export, false);
    let file = encoded(&converted(&image, &colour).unwrap(), &colour, &ExifMetadata::default()).unwrap();
    let mut d = jpeg_decoder::Decoder::new(Cursor::new(&file));
    d.decode().unwrap();
    assert_eq!(d.info().unwrap().pixel_format, jpeg_decoder::PixelFormat::RGB24);
    assert_eq!(jpeg_profile(&file), Space::Srgb.icc_data());
}

#[test]
fn a_grey_file_weighs_its_one_channel_and_lifts_on_hdr_screens_as_a_colour_one() {
    let image = print(200, 120);
    let mut export = grey(&settings(Format::Tiff16, Space::Srgb));
    export.compress_tiff = false;
    let pixels = (200 * 120) as f64;
    let file = encoded(&converted(&image, &export).unwrap(), &export, &ExifMetadata::default()).unwrap();
    assert_eq!(estimate(&image, pixels, &export), pixels as u64 * 2);
    assert!(file.len() as u64 >= pixels as u64 * 2 && file.len() as u64 - pixels as u64 * 2 < 2048, "{}", file.len());
    // Twin: the colour file weighs four channels.
    assert_eq!(estimate(&image, pixels, &with_grey(&export, false)), pixels as u64 * 8);
    // A grey JPEG takes the gain map as a colour one does, and its base stays one grey channel.
    let mut hdr = grey(&settings(Format::Jpeg, Space::Srgb));
    hdr.hdr = true;
    let built = encoded(&converted(&image, &hdr).unwrap(), &hdr, &ExifMetadata::default()).unwrap();
    assert!(ultrahdr_rs::Decoder::new(&built).unwrap().is_ultrahdr());
    let mut d = jpeg_decoder::Decoder::new(Cursor::new(&built));
    d.decode().unwrap();
    assert_eq!(d.info().unwrap().pixel_format, jpeg_decoder::PixelFormat::L8);
}

#[test]
fn a_printer_s_profile_writes_no_grey_and_the_settings_grey_only_where_offered() {
    let printer = Space::Profile(oni_colour::OutputProfile::new("/nowhere/Paper.icc"));
    let export = grey(&settings(Format::Tiff16, printer));
    assert_eq!(converted(&frame(8, 8), &export).unwrap_err(), oni_export::Failure::Profile);
    let asked = grey(&Settings::default());
    assert!(asked.greyed(true).greyscale && asked.greyed(true).channels() == 1);
    // Twin: where it is not offered, the hand's choice writes colour.
    assert!(!asked.greyed(false).greyscale && asked.greyed(false).channels() == 4);
    assert_eq!(asked.greyed(false), Settings::default());
}
