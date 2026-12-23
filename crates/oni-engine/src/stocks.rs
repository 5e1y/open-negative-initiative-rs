//! The stocks' names and lists as every window shows them, read off the catalogue.

use oni_settings::film::FilmStockKind;

/// The support folder's own stock files, which add stocks or stand in for one by key.
pub const FOLDER: &str = "Stocks";

/// The stock's name as the screen shows it: a trade name as its file writes it, a generic stock's description
/// translated where the catalogue holds it.
pub(crate) fn shown_name(kind: &FilmStockKind) -> &'static str {
    if kind.generic { oni_i18n::tr(kind.display_name) } else { kind.display_name }
}

/// A brand as the screen shows it, the generic stocks' translated.
pub fn shown_brand(kind: &FilmStockKind) -> &'static str {
    if kind.generic { oni_i18n::tr(kind.brand) } else { kind.brand }
}

/// The shipped generic stocks' words, which their files hold and the screen shows translated.
pub const GENERIC_WORDS: [&str; 9] = [
    oni_i18n::marked("Generic"),
    oni_i18n::marked("Generic Azure"),
    oni_i18n::marked("Generic Black & White"),
    oni_i18n::marked("Generic Colour Negative"),
    oni_i18n::marked("Generic Colour Negative, White Light"),
    oni_i18n::marked("Generic Colour Positive"),
    oni_i18n::marked("Generic Redscale"),
    oni_i18n::marked("Neutral"),
    oni_i18n::marked("Digital"),
];

/// A key no file defines, as a menu or a hero names it: the key itself, marked missing.
pub fn missing(key: &str) -> String {
    oni_i18n::tr!("{key} (file missing)", key = key)
}

/// Every stock a roll never prepared may name, its film type still to press: a roll's and a digital photo's films.
pub fn every_by_brand(current: Option<&str>) -> Vec<(&'static str, Vec<usize>)> {
    among(|k| k.offered || (k.line && current == Some(k.id)) || k.film.is_some_and(|v| v.entry().offered()))
}

pub fn among(shown: impl Fn(&FilmStockKind) -> bool) -> Vec<(&'static str, Vec<usize>)> {
    grouped(oni_settings::film::stocks().iter().enumerate().filter(|(_, k)| shown(k)).map(|(i, k)| (i, shown_brand(k))))
}

/// Each entry under its brand, the brands in the order they first come.
pub fn grouped(entries: impl Iterator<Item = (usize, &'static str)>) -> Vec<(&'static str, Vec<usize>)> {
    let mut out: Vec<(&'static str, Vec<usize>)> = Vec::new();
    for (i, brand) in entries {
        match out.iter_mut().find(|(b, _)| *b == brand) {
            Some((_, list)) => list.push(i),
            None => out.push((brand, vec![i])),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shipped generic stock's name and brand is marked, so the catalogue holds its translation; twin: a
    /// generic word no mark lists is caught.
    #[test]
    fn every_generic_stock_s_words_are_marked_for_the_catalogue() {
        let unmarked = |words: &[&str]| words.iter().filter(|w| !GENERIC_WORDS.contains(w)).count();
        let generic: Vec<&str> = oni_settings::film::stocks().iter().filter(|k| k.generic).flat_map(|k| [k.display_name, k.brand]).collect();
        assert!(generic.len() >= 10, "the generic stocks were found: {generic:?}");
        assert_eq!(unmarked(&generic), 0, "{generic:?}");
        assert_eq!(unmarked(&["Generic Sepia"]), 1, "twin: a generic word no mark lists is caught");
    }
}
