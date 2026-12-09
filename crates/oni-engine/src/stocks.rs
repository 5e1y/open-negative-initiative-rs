//! The stocks' names and lists as every window shows them, read off the catalogue.

use oni_settings::film::{FilmStockKind, film_stock};
use oni_settings::stocks;

/// The support folder's own stock files, which add stocks or stand in for one by key.
pub const FOLDER: &str = "Stocks";

/// The stock's name as the screen shows it: a trade name as its file writes it, a generic stock's description
/// translated where the catalogue holds it.
pub fn shown_name(kind: &FilmStockKind) -> &'static str {
    if kind.generic { oni_i18n::tr(kind.display_name) } else { kind.display_name }
}

/// A brand as the screen shows it, the generic stocks' translated.
pub fn shown_brand(kind: &FilmStockKind) -> &'static str {
    if kind.generic { oni_i18n::tr(kind.brand) } else { kind.brand }
}

/// The shipped generic stocks' words, which their files hold and the screen shows translated.
pub const GENERIC_WORDS: [&str; 8] = [
    oni_i18n::marked("Generic"),
    oni_i18n::marked("Generic Azure"),
    oni_i18n::marked("Generic Black & White"),
    oni_i18n::marked("Generic Colour Negative"),
    oni_i18n::marked("Generic Colour Positive"),
    oni_i18n::marked("Generic Redscale"),
    oni_i18n::marked("Neutral"),
    oni_i18n::marked("Digital"),
];

/// A key no file defines, as a menu or a hero names it: the key itself, marked missing.
pub fn missing(key: &str) -> String {
    oni_i18n::tr!("{key} (file missing)", key = key)
}

/// What a line, its stock never named, says under its name wherever it is shown; nothing for a precise stock.
pub fn unspecified(kind: &FilmStockKind) -> &'static str {
    if kind.line { oni_i18n::tr("Stock not specified") } else { "" }
}

/// The virtual film a stock of the catalogue is, when a digital photo can be shot on it.
pub fn virtual_stock(id: &str) -> Option<oni_settings::VirtualStock> {
    film_stock(Some(id)).and_then(|k| k.film)
}

/// The brands in the catalogue's order, each with the stocks it offers, as
/// indices into the catalogue; `current`, when a line, stays at its place among the line's stocks.
pub fn by_brand(current: Option<&str>) -> Vec<(&'static str, Vec<usize>)> {
    among(|k| k.offered || (k.line && current == Some(k.id)))
}

/// Every stock a roll never prepared may name, its film type still to press: a roll's and a digital photo's films.
pub fn every_by_brand(current: Option<&str>) -> Vec<(&'static str, Vec<usize>)> {
    among(|k| k.offered || (k.line && current == Some(k.id)) || k.film.is_some_and(|v| v.entry().offered()))
}

/// The stocks a digital photo is offered, by brand as `by_brand` lists them.
pub fn virtual_by_brand() -> Vec<(&'static str, Vec<usize>)> {
    among(|k| k.film.is_some_and(|v| v.entry().offered()))
}

/// The papers by maker, in the catalogue's order, as indices into it.
pub fn papers_by_maker() -> Vec<(&'static str, Vec<usize>)> {
    grouped(stocks::current().papers().iter().map(|p| p.brand).enumerate())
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
