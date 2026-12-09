//! A stock's canister, its SVG in its own colours, read once from the stocks' files.

use gpui::{Image, ImageFormat};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

thread_local! {
    static DRAWN: RefCell<HashMap<&'static str, Option<Arc<Image>>>> = RefCell::default();
}

/// The canister of the stock `id`, its type's generic one where it draws none of its own.
pub fn of(id: &'static str) -> Option<Arc<Image>> {
    DRAWN.with(|d| d.borrow_mut().entry(id).or_insert_with(|| art(id)).clone())
}

fn art(id: &str) -> Option<Arc<Image>> {
    let catalogue = oni_settings::stocks::current();
    let kind = catalogue.film(id)?;
    let own = kind.canister.and_then(|svg| catalogue.canister(svg));
    let generic = || catalogue.film(kind.kind.generic()).and_then(|g| g.canister).and_then(|svg| catalogue.canister(svg));
    let art = own.or_else(generic)?;
    Some(Arc::new(Image::from_bytes(ImageFormat::Svg, art.bytes.to_vec())))
}
