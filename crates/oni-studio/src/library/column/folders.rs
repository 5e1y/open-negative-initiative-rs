//! The library's folders under their heading, then the ONI Trash's rows, in one list the wheel scrolls; in the gallery a
//! press on them gives them the keys, and the arrows walk them as the Finder's sidebar does until a press elsewhere.

use super::rows::cut_title;
use super::{FOLDERS, STEP, glyph, row};
use crate::ds;
use crate::ds::theme::{self, c, px};
use crate::library::navigator::Nav;
use crate::studio::Studio;
use gpui::{AnyElement, Context, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, SharedString, Window, div, prelude::*};
use oni_i18n::tr;
use oni_library::navigator::{Computer, LIBRARY_ROW, is_heading};
use oni_library::paths;

/// What a key asks of the folders while they hold the keys, none for one they leave to the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RowKey {
    Up,
    Down,
    Unfold,
    Fold,
    Toggle,
    Rename,
    Open,
    Parent,
}

/// A key's meaning in the folders, as the Finder's sidebar reads it: ⌘↓ opens and ⌘↑ climbs, Return renames.
pub(crate) fn row_key(key: &str, command: bool) -> Option<RowKey> {
    Some(match (key, command) {
        ("up", false) => RowKey::Up,
        ("down", false) => RowKey::Down,
        ("right", false) => RowKey::Unfold,
        ("left", false) => RowKey::Fold,
        ("space", false) => RowKey::Toggle,
        ("enter", false) => RowKey::Rename,
        ("down", true) => RowKey::Open,
        ("up", true) => RowKey::Parent,
        _ => return None,
    })
}

impl Studio {
    /// The folders then the ONI Trash, scrolled by the wheel; in the gallery a press on them takes the keys.
    pub(super) fn folder_rows(&self, cx: &Context<Self>) -> AnyElement {
        let Some(nav) = self.gallery.sides.nav.as_ref() else { return div().into_any_element() };
        let rows = div().px(px(theme::SPACE_MD)).children(self.nav_rows(nav, cx)).children(self.trash_rows(cx));
        let list = ds::scroller::scrolled_on(FOLDERS, rows).flex_1().min_h_0();
        match self.editing {
            true => list.into_any_element(),
            false => list.track_focus(&nav.focus).on_key_down(cx.listener(Studio::nav_key)).into_any_element(),
        }
    }

    /// The library's heading, then its folders, each under the one it lies in, its name cut in the middle.
    fn nav_rows(&self, nav: &Nav, cx: &Context<Self>) -> Vec<AnyElement> {
        let computer = Computer::system();
        // Two of the library's folders named alike carry the folders above them.
        let trails = oni_library::navigator::trails(&nav.library.by_name());
        let ringed = nav.ringed && !self.editing;
        nav.rows.iter().enumerate().map(|(i, (path, depth))| {
            if let Some((_, field)) = nav.renaming.as_ref().filter(|(p, f)| p == path && !self.band_renames(f)) {
                return div().pl(px(theme::SPACE_XS + STEP * *depth as f32)).child(field.clone()).into_any_element();
            }
            let heading = is_heading(path);
            let open = if heading { !nav.model.folded.contains(LIBRARY_ROW) } else { nav.model.unfolded.contains(path) };
            let facts = nav.facts.get(path);
            let away = crate::library::tree::row_words(crate::library::tree::presence(path, facts, self.gallery.sides.mounted.as_deref(), &computer), path, &computer);
            // Out of reach, it promises no folder inside.
            let empty = away.is_some() || nav.model.listings.get(path).is_some_and(Vec::is_empty);
            let chosen = nav.model.selected.as_deref() == Some(path.as_str()) && !heading;
            // Lit while its roll shows: the ONI Trash lights its own row.
            let picked = chosen && self.on_a_roll() && !self.gallery.trash_open;
            let (fold, click, asked) = (path.clone(), path.clone(), path.clone());
            let title = if heading { tr("Library").to_string() } else { paths::name(path) };
            let mark = (!empty).then(|| super::rows::chevron(&format!("nav-{}", super::rows::node(path)), open, &title));
            let chevron = div().id(SharedString::from(format!("nav-fold-{i}"))).w(px(theme::CHEVRON_ZONE)).flex_none().children(mark);
            let chevron = chevron.on_click(cx.listener(move |this, _e, _w, cx| {
                cx.stop_propagation();
                if is_heading(&fold) { this.nav_clicked(&fold, cx) } else { this.nav_folded(&fold, cx) }
            }));
            let id = SharedString::from(format!("nav-{i}"));
            if heading {
                let words = div().text_size(px(theme::CAPTION_SIZE)).font_weight(FontWeight::SEMIBOLD).text_color(c(theme::TEXT_TERTIARY)).child(tr("Library"));
                let row = div().id(id).h(px(theme::ROW)).pl(px(theme::SPACE_XS)).flex().items_center().gap(px(theme::SPACE_XS)).cursor_pointer();
                return row.child(chevron).child(words).on_click(cx.listener(move |this, _e, _w, cx| this.nav_clicked(&click, cx))).into_any_element();
            }
            let trail = trails.get(path).filter(|_| *depth == 0).map(|t| div().flex_none().text_color(c(theme::TEXT_TERTIARY)).child(t.clone()));
            let canister = facts.and_then(|f| f.roll).filter(|id| away.is_none() && crate::ds::canisters::of(id).is_some());
            let mark = match canister {
                Some(id) => crate::ds::canisters::icon(id, theme::STOCK_SLOT).into_any_element(),
                None => glyph(if picked { "folder-open" } else { "folder" }).into_any_element(),
            };
            let unprepared = away.is_none() && facts.is_some_and(|f| f.unprepared);
            let (caption, help) = away.map_or((None, None), |(caption, help)| (Some(caption), Some(help)));
            let help = help.or_else(|| unprepared.then(|| tr("Not prepared yet").to_string()));
            let warned = unprepared.then(|| div().flex_none().child(crate::ds::icons::icon("warning", theme::ICON, theme::WARNING)));
            let caption = caption.map(|w| div().flex_none().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(w));
            let row = row(id, *depth, picked).when(caption.is_some(), |r| r.text_color(c(theme::TEXT_TERTIARY)));
            // The keys' place, ringed once a key has acted on it.
            let row = row.when(ringed && chosen, |r| r.border(px(theme::RING)).border_color(c(theme::SELECTED)));
            let row = match help {
                Some(help) => ds::Told::told(row, help),
                None => row,
            };
            row.child(chevron)
                .child(crate::ds::geom::probe(format!("nav-{i}")))
                .child(mark)
                .child(cut_title(&paths::name(path)))
                .children(trail)
                .children(caption)
                .children(warned)
                .on_click(cx.listener(move |this, _e, _w, cx| this.nav_clicked(&click, cx)))
                .on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.folder_menu(asked.clone(), e.position, cx)))
                .into_any_element()
        }).collect()
    }

    /// A key while the folders hold the keys: theirs taken and stopped there, any other left to the window.
    fn nav_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if crate::ds::text_field::typing(window) || k.modifiers.alt || k.modifiers.shift || k.modifiers.control {
            return;
        }
        let Some(key) = row_key(&k.key, k.modifiers.platform) else { return };
        cx.stop_propagation();
        self.nav_walked(key, window, cx);
    }

    /// The folders' answer to a key: the arrows walk the folders over the heading and fold them, ← climbing from one
    /// folded, Space folds, Return renames, ⌘↓ opens and ⌘↑ climbs.
    pub(crate) fn nav_walked(&mut self, key: RowKey, window: &mut Window, cx: &mut Context<Self>) {
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        nav.ringed = true;
        let rows: Vec<String> = nav.rows.iter().map(|(p, _)| p.clone()).collect();
        let at = nav.model.selected.as_deref().and_then(|s| nav.model.row_of(&rows, s));
        let picked = at.and_then(|i| rows.get(i).cloned());
        let folder = |i: &usize| rows.get(*i).is_some_and(|r| !is_heading(r));
        let first = (0..rows.len()).find(folder);
        let walk = match key {
            RowKey::Up => at.map_or(first, |at| (0..at).rev().find(folder).or(Some(at))),
            RowKey::Down => at.map_or(first, |at| (at + 1..rows.len()).find(folder).or(Some(at))),
            _ => None,
        };
        let mut open = None;
        match (key, picked) {
            (RowKey::Up | RowKey::Down, _) => walk.into_iter().for_each(|i| nav.model.pick(&rows, i)),
            (RowKey::Unfold, Some(p)) if !nav.model.unfolded.contains(&p) => nav.model.toggle(&p),
            (RowKey::Fold, Some(p)) if nav.model.unfolded.contains(&p) => nav.model.toggle(&p),
            // Folded already, ← climbs to the row holding it, as the Finder's outline does; ⌘↑ alike.
            (RowKey::Fold | RowKey::Parent, Some(p)) => {
                let (up, at) = (paths::parent(&p), at.unwrap_or_default());
                if let Some(i) = (0..at).rev().take_while(|&j| !is_heading(&rows[j])).find(|&j| rows[j] == up) {
                    nav.model.pick(&rows, i);
                }
            }
            (RowKey::Toggle, Some(p)) => nav.model.toggle(&p),
            (RowKey::Rename, Some(p)) if self.folder_presence(&p).is_present() => return self.rename_folder(p, window, cx),
            (RowKey::Open, Some(p)) => open = Some(p),
            _ => {}
        }
        if let Some(i) = self.gallery.sides.nav.as_ref().and_then(|n| n.model.selected.as_deref().and_then(|s| n.model.row_of(&rows, s))) {
            ds::scroller::handle(FOLDERS).scroll_to_item(i);
        }
        self.remember_folds();
        if let Some(folder) = open {
            self.open_folder(std::path::Path::new(&folder), cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folders_read_the_finders_keys() {
        assert_eq!(row_key("enter", false), Some(RowKey::Rename), "Return renames, as in the Finder");
        assert_eq!(row_key("down", true), Some(RowKey::Open), "⌘↓ opens");
        assert_eq!((row_key("right", false), row_key("space", false)), (Some(RowKey::Unfold), Some(RowKey::Toggle)));
        // Twin: a key the folders do not read is left to the window, and a plain ↓ only walks.
        assert_eq!(row_key("a", false), None);
        assert_ne!(row_key("down", false), Some(RowKey::Open));
    }
}
