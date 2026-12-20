//! A loose photo's film read off its preview: a colour negative's dyes spread its pixels' hues under its orange mask, a
//! black and white one's silver keeps every pixel on one hue, and a colour photo with no mask is a digital one.

use crate::display::Screen;
use oni_settings::ConversionMode;
use oni_settings::frame::Geometry;
use std::path::Path;

/// The side the preview is read at: enough pixels for the hues' spread, read in milliseconds.
const SIDE: usize = 256;
/// The spread of the pixels' log hue ratios past which the film is a colour one: a black and white scan holds under
/// 0.02 on both axes, a colour negative's dyes spread 0.05 and more.
const COLOUR_SPREAD: f64 = 0.035;
/// The orange mask's log red over blue and red over green, on the median pixel and on the brightest 2 %, the bare film:
/// a colour negative's camera scan holds 0.34 and more on all three, a positive stays near neutral on at least one.
const MASK: [f64; 3] = [0.25, 0.2, 0.25];

/// `path`'s film, a colour negative, a black and white one or a digital photo; none where its preview reads nothing.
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
    Some(match () {
        _ if a.max(b) <= COLOUR_SPREAD => ConversionMode::Monochrome,
        _ if masked(rgba) => ConversionMode::Negative,
        _ => ConversionMode::Digital,
    })
}

/// Whether the whole picture lies under a colour negative's orange mask: its median pixel and its brightest, the bare
/// film, both far toward red; a positive's lights are near white, a clipped one exactly.
fn masked(rgba: &[u8]) -> bool {
    let mut px: Vec<(u32, f64, f64)> = rgba
        .chunks_exact(4)
        .filter(|p| p[..3].iter().all(|&c| c >= 4))
        .map(|p| {
            let [r, g, b] = [p[0], p[1], p[2]].map(f64::from);
            (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]), (r / b).ln(), (r / g).ln())
        })
        .collect();
    if px.is_empty() {
        return false;
    }
    let median = |pick: fn(&(u32, f64, f64)) -> f64| {
        let mut v: Vec<f64> = px.iter().map(pick).collect();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    let (rb, rg) = (median(|p| p.1), median(|p| p.2));
    px.sort_by_key(|p| p.0);
    let top = &px[px.len() * 98 / 100..];
    let lights = top.iter().map(|p| p.1).sum::<f64>() / top.len() as f64;
    rb > MASK[0] && rg > MASK[1] && lights > MASK[2]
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

    /// A colour photo with no mask, its lights white, reads digital; the same photo under an orange mask reads negative.
    #[test]
    fn a_positive_reads_digital_and_its_masked_twin_a_negative() {
        let scene: Vec<u8> = (0..4096u32)
            .flat_map(|i| {
                let (x, y) = (i % 64, i / 64);
                let px = if x > 60 { [255, 255, 255] } else { [(40 + x * 3) as u8, (60 + y * 2) as u8, (200 - x * 2) as u8] };
                px.into_iter().chain([255])
            })
            .collect();
        assert_eq!(film_of_pixels(&scene), Some(ConversionMode::Digital));
        // Twin: each channel dimmed as a mask dims it, the lights orange.
        let masked: Vec<u8> = scene.chunks_exact(4).flat_map(|p| [p[0], (f64::from(p[1]) * 0.62) as u8, (f64::from(p[2]) * 0.45) as u8, 255]).collect();
        assert_eq!(film_of_pixels(&masked), Some(ConversionMode::Negative));
    }

    /// Too few mid tones to read a spread: no film is guessed.
    #[test]
    fn a_black_frame_reads_no_film() {
        assert_eq!(film_of_pixels(&[0u8; 4 * 1024]), None);
        // Twin: the same count of mid grey pixels reads black and white.
        assert_eq!(film_of_pixels(&[128u8; 4 * 1024]), Some(ConversionMode::Monochrome));
    }
}
