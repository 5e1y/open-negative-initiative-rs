//! The stock a roll is prepared on once its film type is pressed: its own where that type takes it, else the type's
//! generic one; a digital roll's photos shot on that stock's film.

use oni_settings::film::{FilmType, film_stock, stocks};
use oni_settings::{ConversionMode, VirtualStock};

/// The stock a roll prepared as `film` is prepared on: `stock` where that film takes it (a negative a colour or cinema
/// negative, a slide a reversal film, black and white a silver film, a digital roll a film a digital photo is offered).
pub fn prepared_on(stock: &str, film: ConversionMode) -> &str {
    let takes = film_stock(Some(stock)).is_some_and(|k| match film {
        ConversionMode::Digital => k.film.is_some_and(|v| v.entry().offered()),
        ConversionMode::Negative => (k.offered || k.line) && matches!(k.kind, FilmType::ColourNegative | FilmType::CineNegative),
        ConversionMode::Positive => (k.offered || k.line) && k.kind == FilmType::ColourSlide,
        ConversionMode::Monochrome => (k.offered || k.line) && k.kind == FilmType::BlackAndWhite,
    });
    if takes { stock } else { generic(film) }
}

/// A film type's generic stock: a digital roll's, the neutral film's.
fn generic(film: ConversionMode) -> &'static str {
    let neutral = || stocks().iter().find(|k| k.film == Some(VirtualStock::NEUTRAL)).map(|k| k.id);
    oni_settings::film::default_stock_id(film).or_else(neutral).unwrap_or_default()
}

/// The film a digital roll's photos are shot on where none chose its own: its stock's, else the neutral one.
pub fn digital_base(stock: Option<&str>) -> VirtualStock {
    film_stock(stock).and_then(|k| k.film).filter(|v| v.entry().offered()).unwrap_or(VirtualStock::NEUTRAL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stock_its_film_type_takes_is_kept_any_other_falls_back_on_the_types_generic_one() {
        assert_eq!(prepared_on("kodak-portra400", ConversionMode::Negative), "kodak-portra400");
        assert_eq!(prepared_on("kodak-ektachrome", ConversionMode::Positive), "kodak-ektachrome");
        // Twin: each type's generic stock in place of one it does not take.
        assert_eq!(prepared_on("kodak-portra400", ConversionMode::Positive), "generic-color-positive");
        assert_eq!(prepared_on("kodak-ektachrome", ConversionMode::Monochrome), "generic-black-and-white");
        assert_eq!(prepared_on("generic-black-and-white", ConversionMode::Negative), "generic-color-negative");
        assert_eq!(prepared_on("generic-neutral", ConversionMode::Negative), "generic-color-negative", "a film digital photos alone are shot on");
        assert_eq!(prepared_on("generic-color-negative", ConversionMode::Digital), "generic-neutral", "a stock no digital photo is shot on");
        assert_eq!(prepared_on("kodak-portra400", ConversionMode::Digital), "kodak-portra400");
    }

    #[test]
    fn a_digital_roll_is_shot_on_its_stocks_film_else_on_the_neutral_one() {
        assert_eq!(digital_base(Some("kodak-portra400")), VirtualStock::of("kodak-portra-400"));
        // Twin: no stock, or one no digital photo is shot on, leaves the neutral film.
        assert_eq!(digital_base(None), VirtualStock::NEUTRAL);
        assert_eq!(digital_base(Some("generic-color-negative")), VirtualStock::NEUTRAL);
    }
}
