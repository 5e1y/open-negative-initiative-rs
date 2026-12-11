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
use gpui::{AnyElement, Bounds, Context, Div, ObjectFit, Pixels, SharedString, Stateful, canvas, div, img, prelude::*};
use oni_i18n::tr;

/// Each level of the tree steps its row this far right.
pub(crate) const STEP: f32 = 16.0;
/// The folders' scrolled list, its rows the items its scroller's handle brings into view.
pub(crate) const FOLDERS: &str = "nav-rows";
/// The column's room inside its edges.
pub(crate) const INNER: f32 = theme::LIBRARY_WIDTH - 2.0 * theme::SPACE_MD;
/// The gallery's filter over the folders, its pill and the space under it.
const FILTER_ROW: f32 = theme::MINI_KEY + theme::SPACE_SM;

/// A row's ground: its fold's room, its glyph's slot and its words, lit while picked.
pub(crate) fn row(id: SharedString, depth: usize, picked: bool) -> gpui::Stateful<Div> {
    let row = div().id(id).h(px(theme::ROW)).flex_none().pl(px(theme::SPACE_XS + STEP * depth as f32)).pr(px(theme::SPACE_SM)).flex().items_center();
    let row = row.gap(px(theme::SPACE_XS)).rounded(theme::radius_badge()).text_size(px(theme::LABEL_SIZE)).cursor_pointer();
    row.when(picked, |d| d.bg(c(theme::TRACK)).text_color(c(theme::TEXT))).when(!picked, |d| d.text_color(c(theme::TEXT_SECONDARY)).hover(|s| s.bg(c(theme::HAND))))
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
        let on_projects = self.projects.tab;
        let tab = |id: &'static str, words: &'static str, on: bool| {
            ds::segment(id, tr(words), on).flex_1().on_click(cx.listener(move |this, _e, _w, cx| {
                this.projects.tab = id == "projects-tab";
                cx.notify();
            }))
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

    /// A photo's tile in a list: its picture three by two, ringed while open, its number and name under it.
    pub(crate) fn tile_cell(&self, id: SharedString, path: &str, width: f32, open: bool, number: usize) -> Stateful<Div> {
        let picture = div().relative().w(px(width)).h(px((width * 2.0 / 3.0).round())).rounded(theme::radius_card()).bg(c(theme::TILE));
        // An image paints its own corners, inside the open photo's ring: a clip rounds none.
        let inner = theme::radius_card() - px(if open { 2.0 } else { 0.0 });
        let picture = picture.children(self.gallery.tiles.get(path).map(|t| img(t.clone()).size_full().rounded(inner).object_fit(ObjectFit::Contain)));
        let picture = picture.child(self.tile_watch(path));
        let picture = picture.when(open, |d| d.border_2().border_color(c(theme::SELECTED)));
        let full = studio::name_of(path).to_string();
        let stem = full.rsplit_once('.').map_or(full.as_str(), |(s, _)| s).to_string();
        let name = div().min_w_0().overflow_hidden().text_ellipsis().text_color(c(if open { theme::TEXT } else { theme::TEXT_SECONDARY })).child(stem);
        let caption = div().h(px(theme::CAPTION_LINE)).mt(px(theme::SPACE_XXS)).flex().justify_center().gap(px(theme::SPACE_XS)).text_size(px(theme::CAPTION_SIZE)).whitespace_nowrap();
        let caption = caption.child(div().flex_none().text_color(c(theme::TEXT_TERTIARY)).child(number.to_string())).child(name);
        div().id(id).relative().w(px(width)).flex().flex_col().cursor_pointer().child(picture).child(caption)
    }
}
