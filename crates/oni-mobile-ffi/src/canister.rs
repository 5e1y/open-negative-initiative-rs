//! A film stock's canister drawn for the phone from the SVG the desktop draws, so both show the same can.

use crate::Picture;
use crate::roll::Film;
use oni_settings::film::FilmType;
use resvg::{tiny_skia, usvg};

/// The canister of `stock`, else of `film`'s generic (a digital photo's the neutral film's), else the colour negative's, on a square `side` pixels wide (16 to
/// 512), centred as its 48-unit artwork is: premultiplied RGBA, rows top first; none if no SVG resolves or parses.
#[uniffi::export]
pub fn canister(stock: Option<String>, film: Option<Film>, side: u32) -> Option<Picture> {
    let side = side.clamp(16, 512);
    // A digital photo's generic is the neutral film, which no film type names.
    let neutral = || oni_settings::film::stocks().iter().find(|k| k.film == Some(oni_settings::VirtualStock::NEUTRAL)).map(|k| k.id.to_string());
    let stock = stock.or_else(|| film.filter(|f| *f == Film::Digital).and_then(|_| neutral()));
    let kind = film.and_then(|f| match f {
        Film::Colour => Some(FilmType::ColourNegative),
        Film::Monochrome => Some(FilmType::BlackAndWhite),
        Film::Digital => None,
    });
    drawn(&oni_settings::stocks::canister_svg(stock.as_deref(), kind)?, side, side as f32 / ARTWORK)
}

/// The side of every canister's artwork, in its SVG's units.
const ARTWORK: f32 = 48.0;

/// `svg` scaled by `scale` on a transparent square `side` pixels wide.
fn drawn(svg: &[u8], side: u32, scale: f32) -> Option<Picture> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(side, side)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    Some(Picture { width: side, height: side, rgba: pixmap.take() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first and last columns and rows of `p` holding any ink.
    fn inked(p: &Picture) -> Option<(u32, u32, u32, u32)> {
        let ink: Vec<(u32, u32)> = p.rgba.chunks_exact(4).enumerate().filter(|(_, px)| px[3] > 0).map(|(i, _)| (i as u32 % p.width, i as u32 / p.width)).collect();
        let (xs, ys) = (ink.iter().map(|i| i.0), ink.iter().map(|i| i.1));
        Some((xs.clone().min()?, xs.max()?, ys.clone().min()?, ys.max()?))
    }

    fn can(stock: Option<&str>, film: Option<Film>, side: u32) -> Vec<u8> {
        canister(stock.map(str::to_owned), film, side).expect("a canister").rgba
    }

    #[test]
    fn every_shipped_stock_and_both_generics_draw_a_canister() {
        let keys: Vec<&str> = oni_settings::stocks::current().films().iter().map(|k| k.id).collect();
        assert!(keys.contains(&"generic-color-negative") && keys.contains(&"generic-black-and-white"));
        for key in keys {
            let p = canister(Some(key.to_owned()), None, 144).unwrap_or_else(|| panic!("{key} draws nothing"));
            assert_eq!((p.width, p.height, p.rgba.len()), (144, 144, 144 * 144 * 4), "{key}");
            assert!(inked(&p).is_some(), "{key} draws no ink");
        }
        // Twin: a bare square reads no ink.
        assert!(inked(&Picture { width: 144, height: 144, rgba: vec![0; 144 * 144 * 4] }).is_none());
    }

    #[test]
    fn a_canister_is_centred_on_its_square_as_its_artwork() {
        let svg = oni_settings::stocks::canister_svg(Some("kodak-portra800"), None).expect("Portra 800's canister");
        // The artwork lies on 12 to 36 of its 48 units: as many pixels free either side.
        let (left, right, ..) = inked(&drawn(&svg, 144, 144.0 / ARTWORK).expect("drawn")).expect("ink");
        assert!((left as i32 - (143 - right as i32)).abs() <= 1, "{left}..{right} of 144");
        // Twin: drawn at its artwork's own size, it lies on the square's left.
        let (left, right, ..) = inked(&drawn(&svg, 144, 1.0).expect("drawn")).expect("ink");
        assert!((left as i32 - (143 - right as i32)).abs() > 1, "{left}..{right} of 144");
    }

    #[test]
    fn a_push_draws_its_stock_s_can_and_each_stock_its_own() {
        assert_eq!(can(Some("kodak-portra800-push1"), None, 96), can(Some("kodak-portra800"), None, 96));
        // Twin: two stocks of one line draw two cans.
        assert_ne!(can(Some("kodak-portra800"), None, 96), can(Some("kodak-portra400"), None, 96));
    }

    #[test]
    fn an_unknown_stock_draws_its_film_s_generic() {
        let mono = can(None, Some(Film::Monochrome), 96);
        assert_eq!(can(Some("no-such-stock"), Some(Film::Monochrome), 96), mono);
        // Twin: the colour negative's generic is another can.
        assert_ne!(can(None, Some(Film::Colour), 96), mono);
    }

    #[test]
    fn neither_stock_nor_film_draws_the_colour_negative() {
        assert_eq!(can(None, None, 96), can(None, Some(Film::Colour), 96));
        // Twin: the black and white generic is another can.
        assert_ne!(can(None, None, 96), can(None, Some(Film::Monochrome), 96));
        let sides = |side| canister(None, None, side).map(|p| (p.width, p.height));
        assert_eq!((sides(4), sides(9999)), (Some((16, 16)), Some((512, 512))));
    }
}
