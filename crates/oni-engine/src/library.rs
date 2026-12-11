//! A roll's stock as its line draws it, the gallery's filter, and a row read again off its sidecar into the
//! SQLite index, which is a disposable cache of the photos' own files.

use oni_library::Entry;
use oni_settings::film::film_stock;

/// A roll's stock as its line draws it: the one picked on `film`, else the generic stock of `first`'s
/// mode, the negative's while that photo has none.
pub fn roll_stock(film: Option<&oni_settings::Film>, first: Option<&Entry>) -> &'static str {
    let picked = film.and_then(|f| film_stock(f.stock.as_deref())).map(|k| k.id);
    let mode = first.and_then(|e| e.mode).unwrap_or(oni_settings::ConversionMode::Negative);
    picked.or_else(|| oni_settings::film::default_stock_id(mode)).unwrap_or(GENERIC_NEGATIVE)
}

/// The canister a folder shows while nothing names its film: the generic negative's.
pub(crate) const GENERIC_NEGATIVE: &str = "generic-color-negative";

mod filter;
mod reading;
pub mod tidy;
pub use filter::{Filter, gear_names};
pub use reading::{Said, refresh, refreshed};

#[cfg(test)]
mod tests;
