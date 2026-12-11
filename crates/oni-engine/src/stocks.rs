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
pub(crate) fn shown_brand(kind: &FilmStockKind) -> &'static str {
    if kind.generic { oni_i18n::tr(kind.brand) } else { kind.brand }
}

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
