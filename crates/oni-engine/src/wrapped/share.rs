//! Sharing: a scene's card, 1080 by 1920 as a phone's story takes it, written as a JPEG into the
//! year's folder, or handed to the pasteboard.

use std::path::{Path, PathBuf};

/// A story's picture, in pixels.
pub const CARD: (usize, usize) = (1080, 1920);
/// High enough that flat inks and small type keep their edges.
pub const QUALITY: u8 = 95;

pub fn jpeg(rgba: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    let (w, h) = (u16::try_from(width).ok()?, u16::try_from(height).ok()?);
    if width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return None;
    }
    let mut out = Vec::new();
    jpeg_encoder::Encoder::new(&mut out, QUALITY).encode(rgba, w, h, jpeg_encoder::ColorType::Rgba).ok()?;
    Some(out)
}

/// The picture as a TIFF, the form the Mac's pasteboard hands every app that pastes an image.
pub fn tiff(rgba: &[u8], width: usize, height: usize) -> Option<Vec<u8>> {
    if width == 0 || height == 0 || rgba.len() != width * height * 4 {
        return None;
    }
    let rgb: Vec<u8> = rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
    let mut out = std::io::Cursor::new(Vec::new());
    tiff::encoder::TiffEncoder::new(&mut out).and_then(|mut e| e.write_image::<tiff::encoder::colortype::RGB8>(width as u32, height as u32, &rgb)).ok()?;
    Some(out.into_inner())
}

/// The folder a year's cards are saved in, inside the person's Downloads.
pub fn folder(downloads: &Path, year: i32) -> PathBuf {
    downloads.join(folder_name(year))
}

pub fn folder_name(year: i32) -> String {
    format!("ONI Wrapped {year}")
}

/// A card's file name: the year and the scene's place in the story, from 1. A card saved again takes
/// the place of the one saved before, in the folder that is the cards' own.
pub fn file_name(year: i32, scene: usize) -> String {
    format!("ONI Wrapped {year} - {:02}.jpg", scene + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture whose every pixel holds its own column and row.
    fn picture(width: usize, height: usize) -> Vec<u8> {
        (0..height).flat_map(|y| (0..width).flat_map(move |x| [x as u8, y as u8, 7, 255])).collect()
    }

    #[test]
    fn a_card_is_a_jpeg_of_its_own_size_in_the_years_folder() {
        let rgba = picture(18, 32);
        let data = jpeg(&rgba, 18, 32).unwrap();
        let mut decoder = jpeg_decoder::Decoder::new(data.as_slice());
        decoder.decode().unwrap();
        let info = decoder.info().unwrap();
        assert_eq!((info.width, info.height), (18, 32));
        assert_eq!(jpeg(&rgba, 18, 31), None, "twin: a size its pixels do not make");
        assert_eq!(CARD.0 * 16, CARD.1 * 9, "a story's 9 by 16");
        assert_eq!(file_name(2026, 0), "ONI Wrapped 2026 - 01.jpg");
        assert_eq!(folder(Path::new("/home/Downloads"), 2026), Path::new("/home/Downloads/ONI Wrapped 2026"));
    }

    #[test]
    fn a_card_is_handed_to_the_pasteboard_as_a_tiff() {
        let rgba = picture(3, 2);
        let data = tiff(&rgba, 3, 2).unwrap();
        let mut decoder = tiff::decoder::Decoder::new(std::io::Cursor::new(&data)).unwrap();
        assert_eq!(decoder.dimensions().unwrap(), (3, 2));
        let tiff::decoder::DecodingResult::U8(pixels) = decoder.read_image().unwrap() else { panic!("eight bits a channel") };
        assert_eq!(pixels, [0, 0, 7, 1, 0, 7, 2, 0, 7, 0, 1, 7, 1, 1, 7, 2, 1, 7]);
        // Twin: a buffer that is not the size given makes no file.
        assert_eq!(tiff(&rgba, 3, 3), None);
    }
}
