//! A loose photo's film read off its preview: a colour negative's dyes spread its pixels' hues, a black and white one's
//! silver keeps every pixel on one hue, whatever cast its scan or a camera's balance laid over all of them.

use crate::display::Screen;
use oni_settings::ConversionMode;
use oni_settings::frame::Geometry;
use std::path::Path;

/// The side the preview is read at: enough pixels for the hues' spread, read in milliseconds.
const SIDE: usize = 256;
/// The spread of the pixels' log hue ratios past which the film is a colour one: a black and white scan holds under
/// 0.02 on both axes, a colour negative's dyes spread 0.05 and more.
const COLOUR_SPREAD: f64 = 0.035;

/// `path`'s film, a colour negative or a black and white one; none where its preview reads nothing.
pub fn film_of(path: &Path) -> Option<ConversionMode> {
    let (rgba, _, _) = crate::preview::preview(path, SIDE, Screen::Srgb, &Geometry::default())?;
    film_of_pixels(&rgba)
}

/// The film read off RGBA codes: the spread of each pixel's log red over green and green over blue about their means,
/// on the mid tones alone, where neither a clipped light nor a black's noise bends the ratios.
pub fn film_of_pixels(rgba: &[u8]) -> Option<ConversionMode> {
    let ratios: Vec<(f64, f64)> = rgba
        .chunks_exact(4)
        .filter(|p| p[..3].iter().all(|&c| (16..=240).contains(&c)))
        .map(|p| {
            let [r, g, b] = [p[0], p[1], p[2]].map(|c| f64::from(c).ln());
            (r - g, g - b)
        })
        .collect();
    if ratios.len() < 64 {
        return None;
    }
    let n = ratios.len() as f64;
    let mean = ratios.iter().fold((0.0, 0.0), |m, r| (m.0 + r.0 / n, m.1 + r.1 / n));
    let spread = |pick: fn(&(f64, f64)) -> f64, m: f64| (ratios.iter().map(|r| (pick(r) - m).powi(2)).sum::<f64>() / n).sqrt();
    let (a, b) = (spread(|r| r.0, mean.0), spread(|r| r.1, mean.1));
    Some(if a.max(b) > COLOUR_SPREAD { ConversionMode::Negative } else { ConversionMode::Monochrome })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A colour negative's preview reads as colour; the same photo on one hue, as a black and white scan holds it under
    /// a cast, reads as black and white. Real files where `ONI_RAW_DIR` names a folder of colour negatives.
    #[test]
    fn a_colour_negative_reads_colour_and_its_one_hue_twin_black_and_white() {
        let Some(dir) = std::env::var_os("ONI_RAW_DIR") else { return eprintln!("SKIPPED: no ONI_RAW_DIR") };
        let mut read = 0;
        for entry in std::fs::read_dir(dir).unwrap().filter_map(Result::ok).take(6) {
            let Some((rgba, _, _)) = crate::preview::preview(&entry.path(), SIDE, Screen::Srgb, &Geometry::default()) else { continue };
            assert_eq!(film_of_pixels(&rgba), Some(ConversionMode::Negative), "{:?}", entry.path().file_name());
            // Twin: each pixel's light kept, its hue the orange cast of a scan, the same on every pixel.
            let mono: Vec<u8> = rgba
                .chunks_exact(4)
                .flat_map(|p| {
                    let y = (0.3 * f64::from(p[0]) + 0.59 * f64::from(p[1]) + 0.11 * f64::from(p[2])) / 255.0;
                    [y, y * 0.8, y * 0.62].map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8).into_iter().chain([255])
                })
                .collect();
            assert_eq!(film_of_pixels(&mono), Some(ConversionMode::Monochrome), "{:?}", entry.path().file_name());
            read += 1;
        }
        assert!(read > 0, "no preview read");
    }

    /// Too few mid tones to read a spread: no film is guessed.
    #[test]
    fn a_black_frame_reads_no_film() {
        assert_eq!(film_of_pixels(&[0u8; 4 * 1024]), None);
        // Twin: the same count of mid grey pixels reads black and white.
        assert_eq!(film_of_pixels(&[128u8; 4 * 1024]), Some(ConversionMode::Monochrome));
    }
}
