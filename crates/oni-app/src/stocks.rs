//! `FilmStockIcon`: each stock's own artwork in its colours, its SVG read from the stocks' files at run time and decoded
//! once per content, at a picker's size or drawn once at a row's; the menus' lists and names, read off the catalogue.

use oni_settings::film::FilmStockKind;
use oni_settings::stocks::{self, Canister};
use slint::Image;
use std::cell::RefCell;
use std::collections::HashMap;

pub use oni_engine::stocks::*;

thread_local! {
    static DECODED: RefCell<HashMap<u64, Image>> = RefCell::new(HashMap::new());
    static ROW_ICONS: RefCell<HashMap<(u64, u32), Image>> = RefCell::new(HashMap::new());
}

/// Every artwork's root opens on this side, which `sized` sets to the pixels wanted.
const ARTWORK_HEAD: &str = r#"<svg width="48" height="48""#;

/// The canister a stock's file names: its own, its line's, or its type's generic stock's where it names none or its
/// SVG is missing.
fn artwork(id: &str) -> Option<Canister> {
    let catalogue = stocks::current();
    let kind = catalogue.film(id)?;
    let own = kind.canister.and_then(|svg| catalogue.canister(svg));
    let generic = || catalogue.film(kind.kind.generic()).and_then(|g| g.canister).and_then(|svg| catalogue.canister(svg));
    own.or_else(generic).cloned()
}

/// The stock's canister, `None` for a stock the catalogue lacks.
pub fn icon(id: &str) -> Option<Image> {
    let art = artwork(id)?;
    DECODED.with(|d| {
        if let Some(image) = d.borrow().get(&art.hash) {
            return Some(image.clone());
        }
        let image = Image::load_from_svg_data(&art.bytes).ok()?;
        d.borrow_mut().insert(art.hash, image.clone());
        Some(image)
    })
}

/// The stock's artwork drawn once at `side` pixels, which every row a virtualised tree makes shares:
/// an SVG source is drawn again, filters included, by each row it lands in.
pub fn row_icon(id: &str, side: u32) -> Option<Image> {
    drawn(&artwork(id)?, side)
}

/// A paper's box drawn once at `side` pixels, as a stock's canister is; none for a paper without one.
pub fn paper_icon(paper: oni_settings::PaperStock, side: u32) -> Option<Image> {
    let catalogue = stocks::current();
    drawn(catalogue.canister(paper.canister()?)?, side)
}

fn drawn(art: &Canister, side: u32) -> Option<Image> {
    ROW_ICONS.with(|cache| {
        if let Some(image) = cache.borrow().get(&(art.hash, side)) {
            return Some(image.clone());
        }
        let pixels = Image::load_from_svg_data(&sized(&art.bytes, side)?).ok()?.to_rgba8()?;
        let image = Image::from_rgba8(pixels);
        cache.borrow_mut().insert((art.hash, side), image.clone());
        Some(image)
    })
}

/// A tree row's stock side in the window's pixels, `RowStyle.slot` at its scale.
pub fn row_side(w: &crate::MainWindow) -> u32 {
    use slint::ComponentHandle;
    (w.global::<crate::DS>().get_control_film_sidebar_stock_icon_size() * w.window().scale_factor()).round().max(1.0) as u32
}

/// The artwork with its root's side set to `side` pixels; `None` for a root of another shape.
fn sized(data: &[u8], side: u32) -> Option<Vec<u8>> {
    let rest = std::str::from_utf8(data).ok()?.strip_prefix(ARTWORK_HEAD)?;
    Some(format!(r#"<svg width="{side}" height="{side}"{rest}"#).into_bytes())
}

/// A stock as its card shows it, `note` under its name, else its brand as the sheet's cards say it; the generic
/// negative's canister and no name for none.
pub fn canister(kind: Option<FilmStockKind>, note: String) -> crate::Canister {
    let artwork = icon(kind.map_or(crate::library::GENERIC_NEGATIVE, |k| k.id));
    let note = match kind {
        Some(k) if note.is_empty() => shown_brand(&k).to_string(),
        _ => note,
    };
    crate::Canister {
        name: kind.map_or_else(Default::default, |k| shown_name(&k).into()),
        note: note.into(),
        has_artwork: artwork.is_some(),
        artwork: artwork.unwrap_or_default(),
    }
}

/// A digital photo's film no file defines any more, as its hero shows it: its key marked missing, the generic negative's
/// canister.
pub fn missing_canister(key: &str) -> crate::Canister {
    crate::Canister { name: missing(key).into(), ..canister(None, String::new()) }
}

#[cfg(test)]
mod tests;
