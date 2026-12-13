//! The library's column: Archive and Projects as tabs, the gallery's filter, the library's folders under their heading
//! and the ONI Trash; beside a photo the folder's tree rises from the column's foot under the folders, and the projects'
//! tree rises over the archive as its tab is picked.

mod archive;
mod folders;
mod head;
pub(crate) mod rows;
mod trash_rows;

pub(crate) use head::{Choice, stored};

use crate::ds;
use crate::ds::icons::icon;
use crate::ds::motion;
use crate::ds::theme::{self, c, px};
use crate::studio::{self, Studio};
use gpui::{AnyElement, Bounds, Context, Div, Pixels, SharedString, Stateful, canvas, div, prelude::*};
use oni_i18n::tr;

/// Each level of the tree steps its row this far right.
pub(crate) const STEP: f32 = 16.0;
/// The folders' scrolled list, its rows the items its scroller's handle brings into view.
pub(crate) const FOLDERS: &str = "nav-rows";
/// The column's room inside its edges.
pub(crate) const INNER: f32 = theme::LIBRARY_WIDTH - 2.0 * theme::SPACE_MD;
/// The gallery's filter over the folders, its pill and the space under it.
const FILTER_ROW: f32 = theme::MINI_KEY + theme::SPACE_SM;

/// How a row is lit: in the selection's band, or held in the hand's while it is picked and opens nothing of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lit {
    Held,
    Selected,
}

/// A row's ground: its fold's room, its glyph's slot and its words, lit while picked.
pub(crate) fn row(id: SharedString, depth: usize, picked: bool) -> gpui::Stateful<Div> {
    lit_row(id, depth, picked.then_some(Lit::Selected))
}

/// `row`, lit as `lit` says; an unlit row's words in the secondary ink, the hand's band under the pointer.
pub(crate) fn lit_row(id: SharedString, depth: usize, lit: Option<Lit>) -> gpui::Stateful<Div> {
    let row = div().id(id).h(px(theme::ROW)).flex_none().pl(px(theme::SPACE_XS + STEP * depth as f32)).pr(px(theme::SPACE_SM)).flex().items_center();
    let row = row.gap(px(theme::SPACE_XS)).rounded(theme::radius_badge()).text_size(px(theme::LABEL_SIZE)).cursor_pointer();
    match lit {
        Some(Lit::Selected) => row.bg(c(theme::TRACK)).text_color(c(theme::TEXT)),
        Some(Lit::Held) => row.bg(c(theme::HAND)).text_color(c(theme::TEXT)),
        None => row.text_color(c(theme::TEXT_SECONDARY)).hover(|s| s.bg(c(theme::HAND))),
    }
}

/// A row's glyph in its slot.
pub(crate) fn glyph(name: &str) -> Div {
    div().w(px(theme::STOCK_SLOT)).flex_none().flex().items_center().justify_center().child(icon(name, theme::ICON, theme::TEXT_SECONDARY))
}

/// A part of the column laid at `top`, `height` tall, its content laid at `inner`'s height from its top and clipped.
fn part(top: f32, height: f32, inner: f32, content: impl IntoElement) -> Div {
    let laid = div().absolute().top_0().left_0().w_full().h(px(inner.round())).flex().flex_col().child(content);
    div().absolute().left_0().w_full().top(px(top.round())).h(px(height.round().max(0.0))).overflow_hidden().child(laid)
}

impl Studio {
    /// The column: its tabs, then its room holding the archive and the projects, each in its part as they move.
    pub fn nav_column(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let nav = self.gallery.sides.nav.as_ref()?;
        // The Projects tab lays every project in the gallery: a folder opened since stands on the Archive's.
        let on_projects = self.projects.tab && self.projects.showing.is_some();
        let tab = |id: &'static str, words: &'static str, on: bool| {
            ds::segment(id, tr(words), on).flex_1().on_click(cx.listener(move |this, _e, _w, cx| this.show_projects(id == "projects-tab", cx)))
        };
        let tabs = ds::segmented().child(tab("archive-tab", oni_i18n::marked("Archive"), !on_projects)).child(tab("projects-tab", oni_i18n::marked("Projects"), on_projects));
        let column = div().id("nav-column").w(px(theme::LIBRARY_WIDTH)).flex_none().h_full().flex().flex_col().bg(c(theme::PANEL));
        let column = column.child(div().px(px(theme::SPACE_MD)).pb(px(theme::SPACE_SM)).child(tabs));
        // The folder's photos rise from the column's foot as the editor opens; the projects over the archive.
        let unfold = motion::eased("library-unfold", if self.editing { 1.0 } else { 0.0 }, motion::TRAVEL, motion::WEIGHTED);
        let lift = motion::eased("library-lift", if on_projects { 1.0 } else { 0.0 }, motion::TRAVEL, motion::WEIGHTED);
        let (u, l) = (unfold.at.clamp(0.0, 1.0), lift.at.clamp(0.0, 1.0));
        let (room, rows) = (nav.room, nav.height);
        let drawer = self.editing || u > 0.0;
        let rise_from = if drawer { room - u * (room - rows).max(0.0) } else { room };
        let edge = rise_from * (1.0 - l);
        let projects = on_projects || l > 0.0;
        let archive = !on_projects || l < 1.0;
        let me = cx.weak_entity();
        // The room's height measured as laid, a change laying the parts again at once.
        let measure = canvas(
            move |bounds: Bounds<Pixels>, _w, cx| {
                let height = f32::from(bounds.size.height).round();
                let _ = me.update(cx, |s, cx| {
                    if let Some(nav) = s.gallery.sides.nav.as_mut().filter(|n| n.room != height) {
                        nav.room = height;
                        cx.notify();
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        let mut parts = div().relative().flex_1().min_h_0().w_full().child(measure);
        if archive {
            parts = parts.child(part(0.0, if projects { edge } else { room }, room, self.archive_part(u, drawer, cx)));
        }
        if projects {
            parts = parts.child(part(edge, room - edge, room, self.projects_section(cx)));
        }
        let frames = unfold.frames().into_iter().chain(lift.frames());
        Some(column.child(parts.children(frames)).into_any_element())
    }

    /// The archive's part: in the gallery its filter, then the folders and the ONI Trash; beside a photo the folders
    /// keep their own height over the photos' tree, its filter tucked away under the tabs as the photos rise.
    fn archive_part(&self, unfold: f32, drawer: bool, cx: &Context<Self>) -> Div {
        let nav = self.gallery.sides.nav.as_ref();
        let (room, rows) = nav.map_or((0.0, theme::NAVIGATOR_REST), |n| (n.room, n.height));
        let tucked = ((1.0 - unfold) * FILTER_ROW).round();
        let filter = (unfold < 1.0).then(|| {
            let open = self.popup_under("filter");
            let pill = ds::menu::picker("filter", ds::menu::Face::Pill, crate::gallery::filter::face(&self.gallery.filter), true, open, true);
            let pill = pill.on_click(cx.listener(|this, _e, _w, cx| this.filter_menu(crate::app::popup::Spot::Under("filter".into()), cx)));
            let row = div().absolute().left_0().bottom_0().w_full().px(px(theme::SPACE_MD)).pb(px(theme::SPACE_SM)).child(pill).opacity(1.0 - unfold);
            div().relative().flex_none().w_full().h(px(tucked)).overflow_hidden().child(row)
        });
        let body = (room - tucked).max(0.0);
        let rest = (body - rows).max(0.0);
        let shut = (body - unfold * rest).round();
        let folders = div().absolute().top_0().left_0().w_full().h(px(shut)).flex().flex_col().child(self.folder_rows(cx));
        let photos = drawer.then(|| {
            let open = (unfold * rest).round();
            let laid = div().absolute().top_0().left_0().w_full().h(px(rest.round())).flex().flex_col();
            let laid = laid.child(self.rows_divider(cx)).child(self.list_head(rows::Which::Archive, cx)).child(self.tree_view(rows::Which::Archive, cx));
            div().absolute().left_0().w_full().top(px(body.round() - open)).h(px(open)).overflow_hidden().child(laid)
        });
        let body = div().relative().flex_1().min_h_0().w_full().child(folders).children(photos);
        div().size_full().flex().flex_col().children(filter).child(body)
    }

    /// A photo's tile in a list: its picture three by two, greyed and faded while its original is out of reach under its
    /// state's disc, its medal and its RGB seal as the gallery's tile wears them and what holds it back said under the
    /// hand, ringed while open, its number and name under it.
    pub(crate) fn tile_cell(&self, id: SharedString, path: &str, width: f32, open: bool, number: usize) -> Stateful<Div> {
        let picture = div().relative().w(px(width)).h(px((width * 2.0 / 3.0).round())).rounded(theme::radius_card()).bg(c(theme::TILE));
        let (note, disc) = self.tile_absence(&id, path);
        let shown = self.gallery.tiles.get(path).map(|t| self.tile_picture(t.clone(), path));
        let picture = picture.children(shown).children(note).child(self.tile_watch(path)).children(self.tile_badge(path, None));
        let seal = self.gallery.seals.get(path).map(crate::gallery::tile_marks::seal_words);
        let seal = seal.map(|(words, metal, _)| div().absolute().right(px(ds::marks::INSET)).bottom(px(ds::marks::INSET)).child(ds::marks::seal(words, metal)));
        let picture = picture.children(seal).children(disc);
        let group = SharedString::from(format!("{id}-group"));
        let hand = ds::marks::hovered().invisible().group_hover(group.clone(), |s| s.visible());
        let picture = picture.child(if open { ds::marks::selected_round() } else { hand });
        let full = studio::name_of(path).to_string();
        let stem = full.rsplit_once('.').map_or(full.as_str(), |(s, _)| s).to_string();
        let name = div().min_w_0().overflow_hidden().text_ellipsis().text_color(c(if open { theme::TEXT } else { theme::TEXT_SECONDARY })).child(stem);
        let caption = div().h(px(theme::CAPTION_LINE)).mt(px(theme::SPACE_XXS)).flex().justify_center().gap(px(theme::SPACE_XS)).text_size(px(theme::CAPTION_SIZE)).whitespace_nowrap();
        let caption = caption.child(div().flex_none().text_color(c(theme::TEXT_TERTIARY)).child(number.to_string())).child(name);
        div().id(id).group(group).relative().w(px(width)).flex().flex_col().cursor_pointer().child(picture).child(caption)
    }
}
