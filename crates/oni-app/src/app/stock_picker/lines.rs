//! The stocks' lists a field drops, the editor's and an export's alike: each stock its brand's under its name, the
//! words typed leaving the stocks holding each of them in their brand or name, as the stock sheet's search does.

use super::super::Ctl;
use super::find::Find;
use crate::{Exporting, StockLine, Stocks};
use oni_settings::film::stocks;
use slint::{ComponentHandle, ModelRc, VecModel};

/// The lines of `listed` the words leave, each brand's name over its stocks, a brand they leave none of left out.
fn found(listed: Vec<(&'static str, Vec<usize>)>, words: &str, side: u32) -> Vec<StockLine> {
    let (all, find) = (stocks(), Find { words: words.to_string(), brand: None });
    let mut lines = Vec::new();
    for (brand, kinds) in listed {
        let kept: Vec<usize> = kinds.into_iter().filter(|&i| find.shows(brand, crate::stocks::shown_name(&all[i]))).collect();
        if kept.is_empty() {
            continue;
        }
        lines.push(StockLine { index: -1, name: brand.into(), brand: true, ..Default::default() });
        for i in kept {
            let artwork = crate::stocks::row_icon(all[i].id, side);
            lines.push(StockLine {
                index: i as i32,
                name: crate::stocks::shown_name(&all[i]).into(),
                has_artwork: artwork.is_some(),
                artwork: artwork.unwrap_or_default(),
                brand: false,
            });
        }
    }
    lines
}

/// The line of the stock `id`, -1 where the words left it out.
fn line_of(lines: &[StockLine], id: Option<&str>) -> i32 {
    let all = stocks();
    lines.iter().position(|l| !l.brand && Some(all[l.index as usize].id) == id).map_or(-1, |i| i as i32)
}

impl Ctl {
    /// The editor's list on the open photo's film as the words leave it: a digital photo's virtual films alone, else
    /// every stock a roll takes, its line shown among them; the stock in use checked.
    pub(in crate::app) fn lay_stock_menu(&self, words: &str) {
        let Some(w) = self.window() else { return };
        let (film, own) = {
            let s = self.state.borrow();
            (s.store.settings().film().is_some(), s.open_stock().map(|k| k.id))
        };
        let listed = if film { crate::stocks::virtual_by_brand() } else { crate::stocks::by_brand(own) };
        let lines = found(listed, words, crate::stocks::row_side(&w));
        let g = w.global::<Stocks>();
        g.set_in_use(line_of(&lines, own));
        g.set_lines(ModelRc::new(VecModel::from(lines)));
        // The tables baked as the list drops cover every line a search keeps.
        if words.is_empty() {
            self.state.borrow_mut().menu_baked = false;
        }
    }

    /// An export line's film list as the words leave it, every stock a roll takes, the line's own checked.
    pub(in crate::app) fn lay_export_films(&self, row: usize, words: &str) {
        let Some(w) = self.window() else { return };
        let film = self.export.borrow().rows.get(row).cloned().flatten().map(|r| r.row.metadata.film).unwrap_or_default();
        let own = stocks().iter().find(|k| k.display_name == film).map(|k| k.id);
        let lines = found(crate::stocks::by_brand(own), words, crate::stocks::row_side(&w));
        let e = w.global::<Exporting>();
        e.set_film_in_use(line_of(&lines, own));
        e.set_film_lines(ModelRc::new(VecModel::from(lines)));
    }
}
