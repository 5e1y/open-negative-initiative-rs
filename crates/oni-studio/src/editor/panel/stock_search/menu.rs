//! A stocks' menu: its lines under their brands, each a stock's canister and name, the one in use checked and the one
//! lit banded, on a raised panel dropped under its field, or over it where six lines do not fit, never on it.

use super::{Picks, StockSearch};
use crate::ds::text_field::{Commit, Down, Up};
use crate::ds::theme::{self, c, px};
use crate::ds::{geom, icons::icon, menu};
use crate::prepare::Offered;
use crate::studio::Studio;
use gpui::{Anchor, AnyElement, Context, MouseButton, SharedString, anchored, deferred, div, point, prelude::*};

/// A line: the key a pick hands on, none for the line of no stock, its name, and the stock whose canister it shows.
pub struct Line {
    pub key: Option<&'static str>,
    pub name: String,
    pub art: Option<&'static str>,
}

/// The lines under their brands, in the order they show.
pub type Lines = Vec<(String, Vec<Line>)>;

/// The lines of `lines` whose brand and name hold every word of `words`, a brand kept while it holds one.
pub(crate) fn sought(lines: Lines, words: &str) -> Lines {
    let words: Vec<String> = words.split_whitespace().map(str::to_lowercase).collect();
    let holds = |brand: &str, name: &str| words.iter().all(|w| format!("{brand} {name}").to_lowercase().contains(w.as_str()));
    let kept = lines.into_iter().map(|(brand, l)| {
        let l: Vec<Line> = l.into_iter().filter(|l| holds(&brand, &l.name)).collect();
        (brand, l)
    });
    kept.filter(|(_, l)| !l.is_empty()).collect()
}

/// A roll's stocks as lines, each showing its own canister.
pub(super) fn offered(groups: Offered) -> Lines {
    let line = |(id, name): (&'static str, String)| Line { key: Some(id), name, art: Some(id) };
    groups.into_iter().map(|(brand, stocks)| (brand.to_string(), stocks.into_iter().map(line).collect())).collect()
}

/// The place of `key`'s line among the menu's rows, each brand's name a row above its lines.
fn row_of(lines: &Lines, key: Option<&str>) -> Option<usize> {
    let mut row = 0;
    for (_, l) in lines {
        if let Some(i) = l.iter().position(|l| l.key == key) {
            return Some(row + 1 + i);
        }
        row += 1 + l.len();
    }
    None
}

/// The probe a menu drops from: its field's own, so its lines never lie where the opener stood before the field, else
/// its opener's.
fn under(prefix: &str, field: bool) -> String {
    format!("{prefix}-{}", if field { "field" } else { "under" })
}

/// The probe of a menu's opener whole, a press on which keeps the menu to its key.
fn opener(prefix: &str) -> String {
    format!("{prefix}-opener")
}

impl Studio {
    /// The menu `list` under `head`, its opener: its field while it searches, and its lines dropped under both,
    /// `current` checked; a press or Return hands a line to `picks`, a press beside them closes it.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn stock_menu(
        &self,
        prefix: &str,
        list: &'static str,
        head: Option<AnyElement>,
        lines: Lines,
        current: Option<Option<&'static str>>,
        picks: Picks,
        cx: &Context<Self>,
    ) -> AnyElement {
        let search = self.searching(list);
        let lines = match search {
            Some(s) => sought(lines, &s.words),
            None => lines,
        };
        let keys: Vec<Option<&'static str>> = lines.iter().flat_map(|(_, l)| l.iter().map(|l| l.key)).collect();
        if let Some(s) = search {
            s.first.set(keys.iter().find_map(|k| *k));
            s.current.set(current);
            *s.laid.borrow_mut() = keys;
        }
        let field = search.and_then(|s| s.field.clone()).map(|f| {
            // Return and the arrows reach the menu before the field, whose own keys the menu does not hear apart.
            let field = div().relative().child(f).child(geom::anchor(under(prefix, true)));
            let field = field.capture_action(cx.listener(|this, _: &Commit, _w, cx| this.stock_menu_key("enter", cx)));
            let field = field.capture_action(cx.listener(|this, _: &Down, _w, cx| this.stock_menu_key("down", cx)));
            field.capture_action(cx.listener(|this, _: &Up, _w, cx| this.stock_menu_key("up", cx)))
        });
        let dropped = (self.listing == Some(list)).then(|| self.menu_panel(prefix, search, lines, current, picks, cx)).flatten();
        let bare = field.is_none().then(|| geom::anchor(under(prefix, false)));
        let whole = div().relative().flex().flex_col().gap(px(theme::SPACE_SM)).children(head).children(field).children(bare);
        whole.child(geom::anchor(opener(prefix))).children(dropped).into_any_element()
    }

    /// The raised panel of `lines`, laid over everything under the probe its menu drops under.
    fn menu_panel(&self, prefix: &str, search: Option<&StockSearch>, lines: Lines, current: Option<Option<&'static str>>, picks: Picks, cx: &Context<Self>) -> Option<AnyElement> {
        let field = search.is_some_and(|s| s.field.is_some());
        let (b, whole) = (geom::get(&under(prefix, field))?, geom::get(&opener(prefix))?);
        let (line, view, margin) = (theme::STOCK_LINE, menu::view(), theme::SPACE_XXS + theme::SPACE_MD);
        let (below, above) = ((f32::from(view.height - b.bottom()) - margin).floor(), (f32::from(b.top()) - margin).floor());
        let (known, least) = (view.height > px(0.0), theme::STOCK_LINES * line);
        // Over the field only where six lines do not fit under it and more do over it, so the menu never lies on it.
        let up = known && below < least && above > below;
        let room = match (known, up) {
            (false, _) => theme::MENU_TALLEST,
            (true, true) => above,
            (true, false) => below.max(least),
        };
        self.reveal(prefix, search, &lines, current);
        let lit = search.and_then(|s| s.lit);
        let art = lines.iter().flat_map(|(_, l)| l).any(|l| l.art.is_some());
        let mut list = div().flex().flex_col();
        if lines.is_empty() {
            let none = div().h(px(line)).flex_none().px(px(theme::SPACE_SM)).flex().items_center().text_color(c(theme::TEXT_SECONDARY));
            list = list.child(none.child(oni_i18n::tr("No film stock matches these words.")));
        }
        for (brand, stocks) in lines {
            let head = div().h(px(line)).flex_none().px(px(theme::SPACE_SM)).flex().items_end().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_SECONDARY));
            list = list.child(head.whitespace_nowrap().overflow_hidden().text_ellipsis().child(brand));
            for l in stocks {
                list = list.child(self.menu_line(prefix, &l, Some(l.key) == current, Some(l.key) == lit, art, picks, cx));
            }
        }
        let span = f32::from(b.size.width).round().max(theme::MENU_WIDTH);
        let list = crate::ds::scroller::scrolled_on(SharedString::from(format!("{prefix}s")), list).max_h(px(room - 2.0 * theme::SPACE_XS));
        let panel = menu::surface(format!("{prefix}-menu")).w(px(span)).child(list).child(menu::view_probe());
        let panel = panel.on_hover(cx.listener(|this, over: &bool, _w, cx| if !*over { this.light(None, cx) }));
        let panel = panel.on_mouse_down_out(cx.listener(move |this, e: &gpui::MouseDownEvent, _w, cx| {
            if e.button == MouseButton::Left && !whole.contains(&e.position) {
                this.close_stocks(cx);
            }
        }));
        let (corner, at) = match up {
            true => (Anchor::BottomLeft, point(b.left(), b.top() - px(theme::SPACE_XXS))),
            false => (Anchor::TopLeft, point(b.left(), b.bottom() + px(theme::SPACE_XXS))),
        };
        let serial = search.map_or(0, |s| s.serial);
        let dropped = deferred(anchored().anchor(corner).position(at).child(menu::fading(panel, serial))).with_priority(1);
        Some(div().absolute().size_0().child(dropped).into_any_element())
    }

    /// At the menu's first lay its list from the top, the line in use in view, then each line an arrow lights; the list
    /// moves only as far as it must, once laid, as the view's height is known only then.
    fn reveal(&self, prefix: &str, search: Option<&StockSearch>, lines: &Lines, current: Option<Option<&'static str>>) {
        let Some(s) = search else { return };
        let (fresh, handle) = (!s.opened.replace(true), crate::ds::scroller::handle(&format!("{prefix}s")));
        if fresh {
            handle.set_offset(point(px(0.0), px(0.0)));
        }
        if let Some(row) = (if fresh { current } else { s.reach.take() }).and_then(|k| row_of(lines, k)) {
            handle.scroll_to_item(row);
        }
    }

    /// One stock's line: its check, its canister where the menu shows any, and its name; the hand lights it.
    #[allow(clippy::too_many_arguments)]
    fn menu_line(&self, prefix: &str, l: &Line, checked: bool, lit: bool, art: bool, picks: Picks, cx: &Context<Self>) -> AnyElement {
        let key = l.key;
        let check = div().size(px(theme::MENU_CHECK)).flex_none().children(checked.then(|| icon("check", theme::MENU_CHECK, theme::TEXT)));
        let canister = art.then(|| div().size(px(theme::STOCK_SLOT)).flex_none().children(l.art.map(|id| crate::ds::canisters::icon(id, theme::STOCK_SLOT))));
        let name = div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().child(l.name.clone());
        let row = div().id(SharedString::from(format!("{prefix}-{}", key.unwrap_or("none")))).h(px(theme::STOCK_LINE)).px(px(theme::SPACE_SM)).flex_none();
        let row = row.flex().items_center().gap(px(theme::SPACE_SM)).rounded(theme::radius_track()).cursor_pointer().when(lit, |d| d.bg(c(theme::MENU_LIT)));
        let row = row.child(check).children(canister).child(name).child(geom::probe(format!("{prefix}-{}", key.unwrap_or("none"))));
        let row = row.on_hover(cx.listener(move |this, over: &bool, _w, cx| if *over { this.light(Some(key), cx) }));
        row.on_click(cx.listener(move |this, _e, _w, cx| this.pick_line(picks, key, cx))).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines() -> Lines {
        let line = |key: &'static str, name: &str| Line { key: Some(key), name: name.into(), art: None };
        vec![("Kodak".into(), vec![line("p4", "Portra 400"), line("g2", "Gold 200")]), ("Ilford".into(), vec![line("h5", "HP5 Plus")])]
    }

    #[test]
    fn each_word_is_sought_in_a_lines_brand_and_name_and_a_brand_left_empty_goes() {
        let keys = |l: &Lines| l.iter().flat_map(|(_, l)| l.iter().map(|l| l.key.unwrap_or_default())).collect::<Vec<_>>();
        assert_eq!(keys(&sought(lines(), "kodak 400")), ["p4"]);
        assert_eq!(sought(lines(), "hp5").len(), 1, "Kodak holds none of it and goes");
        assert_eq!(keys(&sought(lines(), "")), ["p4", "g2", "h5"]);
        assert!(sought(lines(), "kodak hp5").is_empty(), "twin: a word sought alone would keep HP5 and both of Kodak's");
    }

    #[test]
    fn a_line_is_found_among_the_rows_each_brand_s_name_a_row_above_its_lines() {
        // Kodak's name, Portra, Gold, Ilford's name, HP5.
        assert_eq!([Some("p4"), Some("g2"), Some("h5"), Some("xx")].map(|k| row_of(&lines(), k)), [Some(1), Some(2), Some(4), None]);
        // Twin: counting the lines alone would put HP5 on Ilford's name.
        assert_ne!(row_of(&lines(), Some("h5")), Some(2));
    }
}
