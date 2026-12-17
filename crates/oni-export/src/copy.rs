//! A JPEG made from a 16-bit TIFF the app exported: its samples rounded to 8 bits, its profile and the metadata it
//! states carried over, so a TIFF already written is shared as a JPEG without rendering the photo again.

use std::io::Cursor;

use oni_colour::Quantised;
use ::tiff::ColorType;
use ::tiff::decoder::{Decoder, DecodingResult, Limits};
use ::tiff::tags::Tag;

use crate::metadata::{ExifMetadata, stated};
use crate::{Failure, jpeg};

/// The TIFF `bytes` as a JPEG at `quality`, 0 to 1; `Decode` for a file this writer did not lay out.
pub fn jpeg_of_tiff(bytes: &[u8], quality: f64) -> Result<Vec<u8>, Failure> {
    let mut decoder = Decoder::new(Cursor::new(bytes)).map_err(|_| Failure::Decode)?.with_limits(Limits::unlimited());
    let (w, h) = decoder.dimensions().map_err(|_| Failure::Decode)?;
    let channels = match decoder.colortype().map_err(|_| Failure::Decode)? {
        ColorType::RGBA(16) => 4,
        ColorType::RGB(16) => 3,
        _ => return Err(Failure::Decode),
    };
    let icc = decoder.get_tag_u8_vec(Tag::IccProfile).map_err(|_| Failure::Profile)?;
    let DecodingResult::U16(samples) = decoder.read_image().map_err(|_| Failure::Decode)? else { return Err(Failure::Decode) };
    let (w, h) = (w as usize, h as usize);
    if samples.len() != w * h * channels {
        return Err(Failure::Decode);
    }
    let rgba = match channels {
        4 => samples,
        _ => samples.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], u16::MAX]).collect(),
    };
    if !jpeg::fits(w, h, icc.len()) {
        return Err(Failure::TooLargeForJpeg);
    }
    let (primary, exif) = stated(&written(bytes));
    jpeg::encoded(w, h, &Quantised::Sixteen(rgba), quality, &icc, &primary, &exif).ok_or(Failure::Render)
}

/// What a file this writer made states, read back field by field as `stated` wrote it.
fn written(bytes: &[u8]) -> ExifMetadata {
    let mut out = ExifMetadata::default();
    let Ok(found) = exif::Reader::new().read_raw(bytes.to_vec()) else { return out };
    let text = |tag: exif::Tag| match found.get_field(tag, exif::In::PRIMARY).map(|f| &f.value) {
        Some(exif::Value::Ascii(parts)) => parts.first().map(|p| String::from_utf8_lossy(p).trim_end_matches('\0').to_owned()).unwrap_or_default(),
        _ => String::new(),
    };
    out.camera_make = text(exif::Tag::Make);
    out.camera = text(exif::Tag::Model);
    out.artist = text(exif::Tag::Artist);
    out.copyright = text(exif::Tag::Copyright);
    out.film = text(exif::Tag::ImageDescription);
    out.lens = text(exif::Tag::LensModel);
    out.lens_make = text(exif::Tag::LensMake);
    out.date = text(exif::Tag::DateTimeOriginal);
    if let Some(iso) = found.get_field(exif::Tag::PhotographicSensitivity, exif::In::PRIMARY).and_then(|f| f.value.get_uint(0)) {
        out.iso = iso.to_string();
    }
    if let Some(exif::Value::Rational(r)) = found.get_field(exif::Tag::LensSpecification, exif::In::PRIMARY).map(|f| &f.value)
        && let [a, b, c, d] = r.as_slice()
    {
        let tenths = |v: &exif::Rational| if v.denom == 0 { 0 } else { v.num * 10 / v.denom };
        out.lens_specification = Some(oni_settings::LensSpecification {
            focal_min: tenths(a),
            focal_max: tenths(b),
            aperture_at_min: tenths(c),
            aperture_at_max: tenths(d),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_keeps_the_tiffs_size_profile_and_stated_metadata() {
        let (w, h) = (48, 32);
        let pixels: Vec<u16> = (0..w * h).flat_map(|i| [((i % w) * 1300) as u16, ((i / w) * 2000) as u16, 30_000, u16::MAX]).collect();
        let metadata = ExifMetadata { camera: "Nikon F3".into(), date: "2026:12:17 10:00:00".into(), iso: "400".into(), ..Default::default() };
        let (primary, exif) = stated(&metadata);
        let icc = oni_colour::Space::Srgb.icc_data().expect("a profile");
        let tiff = crate::tiff::encoded(w, h, &Quantised::Sixteen(pixels), true, &icc, &primary, &exif).expect("a TIFF");
        let jpeg = jpeg_of_tiff(&tiff, 0.85).expect("a JPEG");
        let mut decoder = jpeg_decoder::Decoder::new(jpeg.as_slice());
        decoder.decode().expect("a JPEG read back");
        let info = decoder.info().expect("its size");
        assert_eq!((usize::from(info.width), usize::from(info.height)), (w, h));
        assert_eq!(decoder.icc_profile().as_deref(), Some(icc.as_slice()));
        assert_eq!(written(&tiff), metadata);
        // Twin: a file of another layout is refused, not read as noise.
        assert!(jpeg_of_tiff(&jpeg, 0.85).is_err());
    }
}
