//! A loose photo's film read off its preview: a colour negative's dyes spread its pixels' hues under its orange mask, a
//! black and white one's silver keeps every pixel on one hue, and a colour photo with no mask is a digital one.

use oni_settings::ConversionMode;
use std::path::Path;

/// The side the preview is read at: enough pixels for the hues' spread, read in milliseconds.
const SIDE: usize = 256;
/// The spread of the pixels' log hue ratios past which the film is a colour one: a black and white scan holds under
/// 0.02 on both axes, a colour negative's dyes spread 0.05 and more.
const COLOUR_SPREAD: f64 = 0.035;
/// How far past daylight a camera's balance lifts blue over red when it was picked on the orange film itself: 1.78 on
/// such scans, 1.23 at most over 200 cameras' own photos, candlelight included.
const BALANCED_ON_FILM: f32 = 1.5;
/// The orange mask's log ratios, laid over the whole film: red over green on its least orange tenth, on its median and on
/// its brightest twentieth, the bare film, then red over blue there; a positive stays under one of them.
const MASK: Mask = Mask { least: 0.1, median: 0.2, bare: 0.1, bare_blue: 0.2 };
/// The code from which a pixel white on all three channels is the lamp seen past the film, through a perforation or beside
/// it, and how far its glow reaches round it, a part of the longer side.
const LAMP: u8 = 235;
const GLOW: f64 = 1.0 / 128.0;

struct Mask {
    least: f64,
    median: f64,
    bare: f64,
    bare_blue: f64,
}

/// `path`'s film, a colour negative, a black and white one or a digital photo; none where its preview reads nothing.
pub fn film_of(path: &Path) -> Option<ConversionMode> {
    if balanced_on_film(path) {
        return Some(ConversionMode::Negative);
    }
    let (rgba, w, _) = crate::preview::as_shown(path, SIDE)?;
    film_of_pixels(&rgba, w)
}

/// Whether the camera's white balance was picked on a colour negative's orange film, which its preview then shows neutral.
fn balanced_on_film(path: &Path) -> bool {
    oni_decode::decodes_via_mosaic(path) && oni_decode::camera::describe(path).is_ok_and(|d| d.blue_lift > BALANCED_ON_FILM)
}

/// The film read off RGBA codes in rows of `w`, the lamp left out: one hue, silver; an orange mask over all of it, a
/// colour negative; else a digital photo.
pub fn film_of_pixels(rgba: &[u8], w: usize) -> Option<ConversionMode> {
    let film: Vec<[u8; 3]> = off_lamp(rgba, w).filter(|p| p.iter().all(|&c| c >= 16)).collect();
    let spread = colour_spread(&film)?;
    Some(match () {
        _ if spread <= COLOUR_SPREAD => ConversionMode::Monochrome,
        _ if masked(&film) => ConversionMode::Negative,
        _ => ConversionMode::Digital,
    })
}

/// The pixels no lamp lights straight, nor its glow.
fn off_lamp(rgba: &[u8], w: usize) -> impl Iterator<Item = [u8; 3]> + '_ {
    let h = rgba.len() / 4 / w.max(1);
    let glow = (w.max(h) as f64 * GLOW).round() as usize;
    let mut lit = vec![false; w * h];
    for (i, _) in rgba.chunks_exact(4).take(w * h).enumerate().filter(|(_, p)| p[..3].iter().all(|&c| c >= LAMP)) {
        let (x, y) = (i % w, i / w);
        for row in y.saturating_sub(glow)..(y + glow + 1).min(h) {
            lit[row * w + x.saturating_sub(glow)..row * w + (x + glow + 1).min(w)].fill(true);
        }
    }
    rgba.chunks_exact(4).zip(lit).filter(|(_, lit)| !lit).map(|(p, _)| [p[0], p[1], p[2]])
}

/// The widest spread of the log red over green and green over blue about their means, on the mid tones alone, where
/// neither a clipped light nor a black's noise bends the ratios; none under 64 of them.
fn colour_spread(film: &[[u8; 3]]) -> Option<f64> {
    let ratios: Vec<[f64; 2]> = film
        .iter()
        .filter(|p| p.iter().all(|&c| c <= 240))
        .map(|p| {
            let [r, g, b] = p.map(|c| f64::from(c).ln());
            [r - g, g - b]
        })
        .collect();
    if ratios.len() < 64 {
        return None;
    }
    let n = ratios.len() as f64;
    let spread = |axis: usize| {
        let mean = ratios.iter().map(|r| r[axis]).sum::<f64>() / n;
        (ratios.iter().map(|r| (r[axis] - mean).powi(2)).sum::<f64>() / n).sqrt()
    };
    Some(spread(0).max(spread(1)))
}

/// Whether an orange mask lies over all of the film, its brightest and its least orange parts included, as no light or
/// subject of a photo does.
fn masked(film: &[[u8; 3]]) -> bool {
    let mut px: Vec<[f64; 3]> = film
        .iter()
        .map(|p| {
            let [r, g, b] = p.map(|c| f64::from(c).ln());
            [r + g + b, r - g, r - b]
        })
        .collect();
    let quantile = |px: &mut [[f64; 3]], of: usize, at: f64| {
        let i = ((px.len() - 1) as f64 * at) as usize;
        px.select_nth_unstable_by(i, |a, b| a[of].total_cmp(&b[of])).1[of]
    };
    let least = quantile(&mut px, 1, 0.1);
    let median = quantile(&mut px, 1, 0.5);
    quantile(&mut px, 0, 0.95);
    let from = ((px.len() - 1) as f64 * 0.95) as usize;
    let bare = &mut px[from..];
    let (bare_green, bare_blue) = (quantile(bare, 1, 0.5), quantile(bare, 2, 0.5));
    least > MASK.least && median > MASK.median && bare_green > MASK.bare && bare_blue > MASK.bare_blue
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
            let Some((rgba, w, _)) = crate::preview::as_shown(&entry.path(), SIDE) else { continue };
            assert_eq!(film_of(&entry.path()), Some(ConversionMode::Negative), "{:?}", entry.path().file_name());
            // Twin: each pixel's light kept, its hue the orange cast of a scan, the same on every pixel.
            let mono: Vec<u8> = rgba
                .chunks_exact(4)
                .flat_map(|p| {
                    let y = (0.3 * f64::from(p[0]) + 0.59 * f64::from(p[1]) + 0.11 * f64::from(p[2])) / 255.0;
                    [y, y * 0.8, y * 0.62].map(|c| (c * 255.0).round().clamp(0.0, 255.0) as u8).into_iter().chain([255])
                })
                .collect();
            assert_eq!(film_of_pixels(&mono, w), Some(ConversionMode::Monochrome), "{:?}", entry.path().file_name());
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
                let px = if x > 60 { [255, 255, 255] } else { [(120 + x * 2) as u8, (100 + y) as u8, (180 - x) as u8] };
                px.into_iter().chain([255])
            })
            .collect();
        assert_eq!(film_of_pixels(&scene, 64), Some(ConversionMode::Digital));
        // Twin: each channel dimmed as a mask dims it, the lights orange.
        let masked: Vec<u8> = scene.chunks_exact(4).flat_map(|p| [p[0], (f64::from(p[1]) * 0.62) as u8, (f64::from(p[2]) * 0.45) as u8, 255]).collect();
        assert_eq!(film_of_pixels(&masked, 64), Some(ConversionMode::Negative));
    }

    /// A colour negative scanned with the lamp seen past the film, its perforations white, reads negative all the same.
    #[test]
    fn a_negative_reads_through_the_lamp_beside_it() {
        let film = |x: u32, y: u32| [(120 + x * 2) as u8, (50 + y + x / 2) as u8, (40 + x / 3 + y / 2) as u8];
        let scan = |lamp: [u8; 3]| -> Vec<u8> {
            let px = (0..4096u32).map(|i| (i % 64, i / 64));
            px.flat_map(|(x, y)| if y < 8 { lamp } else { film(x, y) }.into_iter().chain([255])).collect()
        };
        assert_eq!(film_of_pixels(&scan([255; 3]), 64), Some(ConversionMode::Negative));
        // Twin: as much of a light grey, too dim for a lamp, is a part of the picture under no mask.
        assert_eq!(film_of_pixels(&scan([225; 3]), 64), Some(ConversionMode::Digital));
    }

    /// Too few mid tones to read a spread: no film is guessed.
    #[test]
    fn a_black_frame_reads_no_film() {
        assert_eq!(film_of_pixels(&[0u8; 4 * 1024], 32), None);
        // Twin: the same count of mid grey pixels reads black and white.
        assert_eq!(film_of_pixels(&[128u8; 4 * 1024], 32), Some(ConversionMode::Monochrome));
    }
}
