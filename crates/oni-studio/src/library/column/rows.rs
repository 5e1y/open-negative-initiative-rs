//! A tree of the library's column laid by hand (`oni_engine::sidebar`): only the rows near the view made, on a scroll
//! the studio keeps, the open row whose children pass under the top held there until the next one pushes it up.

use super::{INNER, STEP};
use crate::ds::geom::probe;
use crate::ds::icons::icon;
use crate::ds::theme::{self, c, px};
use crate::studio::Studio;
use gpui::{AnyElement, Bounds, ClickEvent, Context, Div, MouseButton, MouseDownEvent, Pixels, ScrollEvent, ScrollHandle, SharedString, Stateful, Window, canvas, div, point};
use gpui::prelude::*;
use oni_engine::sidebar::{self, Frame, Layout, Metrics};

/// The design system's lengths a tree is laid on.
pub(crate) const METRICS: Metrics = Metrics { row: theme::ROW, small: theme::SPACE_SM, tiny: theme::SPACE_XXS, caption: theme::CAPTION_LINE };

/// The column's two trees: the archive beside a photo, the projects on their tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Which {
    Archive,
    Projects,
}

impl Which {
    fn id(self) -> &'static str {
        match self {
            Which::Archive => "archive-tree",
            Which::Projects => "project-tree",
        }
    }
}

/// What a row stands for: a folder, a roll and its stock's canister, a photo by its path, a project.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Kind {
    Folder,
    Roll(&'static str),
    Photo(String),
    Project,
}

/// One row of a tree, its node named by `key` (a folder's or a photo's path, a project's id).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Row {
    pub kind: Kind,
    pub key: String,
    pub depth: usize,
    pub title: String,
    pub number: Option<usize>,
    pub caption: String,
    pub expandable: bool,
    pub expanded: bool,
    pub selected: bool,
}

impl Row {
    pub fn photo(&self) -> Option<&str> {
        if let Kind::Photo(p) = &self.kind { Some(p) } else { None }
    }
}

/// A tree laid: its rows and their frames, its scroll, held by its scroller, the view's height as last measured, the
/// node it last centred, so a scroll by hand stays while that node is followed, and whether a centring is asked.
pub(crate) struct Tree {
    pub rows: Vec<Row>,
    pub frames: Vec<Frame>,
    pub total: f32,
    pub scroll: ScrollHandle,
    pub height: f32,
    pub layout: Layout,
    pub centred: Option<String>,
    pub asked: bool,
}

/// The projects' tree, the one their state holds from its start.
impl Default for Tree {
    fn default() -> Tree {
        Tree::new(Which::Projects, Layout::List)
    }
}

impl Tree {
    pub fn new(which: Which, layout: Layout) -> Tree {
        let scroll = crate::ds::scroller::handle(which.id());
        Tree { rows: Vec::new(), frames: Vec::new(), total: 0.0, scroll, height: 0.0, layout, centred: None, asked: false }
    }

    /// How far the view has scrolled down the rows.
    pub fn top(&self) -> f32 {
        -f32::from(self.scroll.offset().y)
    }

    fn scroll_to(&self, top: f32) {
        self.scroll.set_offset(point(gpui::px(0.0), gpui::px(-top)));
    }

    /// The rows laid on the layout, the scroll kept inside them.
    pub fn lay(&mut self, rows: Vec<Row>) {
        let columns = self.layout.columns();
        let photos: Vec<bool> = rows.iter().map(|r| columns > 0 && r.photo().is_some()).collect();
        let depths: Vec<usize> = rows.iter().map(|r| r.depth).collect();
        (self.frames, self.total) = sidebar::frames(&photos, &depths, INNER, columns, METRICS);
        self.rows = rows;
        self.scroll_to(sidebar::clamped(self.top(), self.height, self.total));
    }

    /// The row whose node is `key`.
    pub fn row_of(&self, key: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.key == key)
    }

    /// The scroll centring row `i` in the view.
    pub fn centre(&mut self, i: usize) {
        if let Some(&frame) = self.frames.get(i) {
            self.scroll_to(sidebar::centred(frame, self.height, self.total));
        }
    }

    /// The open row held under the top and how far the next pushes it up.
    pub fn pinned(&self) -> Option<(usize, f32)> {
        let depths: Vec<usize> = self.rows.iter().map(|r| r.depth).collect();
        let open: Vec<bool> = self.rows.iter().map(|r| r.expandable && r.expanded).collect();
        sidebar::pinned(self.top(), &self.frames, self.total, &depths, &open, METRICS.row)
    }

    /// The rows as the checks read them: each title, its depth, whether open or lit, its frame's top; the row held.
    pub fn state(&self) -> serde_json::Value {
        let row = |(r, f): (&Row, &Frame)| serde_json::json!({ "title": r.title, "depth": r.depth, "open": r.expanded, "selected": r.selected, "y": f.y, "height": f.height });
        let pinned = self.pinned().map(|(i, push)| serde_json::json!({ "title": self.rows[i].title, "push": push }));
        let rows: Vec<_> = self.rows.iter().zip(&self.frames).map(row).collect();
        serde_json::json!({ "rows": rows, "top": self.top(), "height": self.height, "total": self.total, "pinned": pinned, "layout": self.layout.key() })
    }
}

/// A length laid between two document points scrolled by `top`, whole: neighbours share their edges.
fn span(from: f32, to: f32, top: f32) -> (f32, f32) {
    let (a, b) = ((from - top).round(), (to - top).round());
    (a, b - a)
}

/// A tree's row in the list's form: its fold, its glyph or canister, its number, its title cut in the middle so its
/// end stays whole, its caption; lit while selected, under the hand alike.
pub(crate) fn row_face(id: SharedString, which: Which, row: &Row) -> Stateful<Div> {
    let face = div().id(id).h(px(theme::ROW)).w_full().flex_none().pl(px(theme::SPACE_XS + STEP * row.depth as f32)).pr(px(theme::SPACE_SM));
    let face = face.flex().items_center().gap(px(theme::SPACE_XS)).rounded(theme::radius_badge()).text_size(px(theme::LABEL_SIZE)).cursor_pointer();
    let face = face.text_color(c(theme::TEXT)).when(row.selected, |d| d.bg(c(theme::TRACK))).when(!row.selected, |d| d.hover(|s| s.bg(c(theme::HAND))));
    let glyph = match &row.kind {
        &Kind::Roll(stock) if crate::ds::canisters::of(stock).is_some() => crate::ds::canisters::icon(stock, theme::STOCK_SLOT).into_any_element(),
        kind => {
            let name = match kind {
                Kind::Photo(_) => "film",
                Kind::Project => "sticky-note",
                _ if row.expanded => "folder-open",
                _ => "folder",
            };
            div().w(px(theme::STOCK_SLOT)).flex_none().flex().items_center().justify_center().child(icon(name, theme::ICON, theme::TEXT_SECONDARY)).into_any_element()
        }
    };
    let number = row.number.map(|n| div().flex_none().text_color(c(theme::TEXT_TERTIARY)).child(n.to_string()));
    let caption = (!row.caption.is_empty()).then(|| div().flex_none().text_size(px(theme::CAPTION_SIZE)).text_color(c(theme::TEXT_TERTIARY)).child(row.caption.clone()));
    let fold = row.expandable.then(|| chevron(&format!("{}-{}", which.id(), node(&row.key)), row.expanded, &row.title));
    face.child(div().w(px(theme::CHEVRON_ZONE)).flex_none().children(fold))
        .child(glyph)
        .children(number)
        .child(cut_title(&row.title))
        .children(caption)
}

/// A row's chevron, turning as it opens or folds what `title` names, keyed by `key` across frames.
pub(crate) fn chevron(key: &str, open: bool, title: &str) -> Div {
    let help = oni_i18n::tr(if open { oni_i18n::marked("Hide {}") } else { oni_i18n::marked("Show {}") }).replacen("{}", title, 1);
    crate::ds::fold::turning(key, open, help)
}

/// A node's key as an element's, hashed so no folder's name rides in it.
pub(crate) fn node(key: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hash);
    format!("{:x}", hash.finish())
}

/// A title cut in the middle: its head elides, its last characters stay whole, so names alike up to their end stay
/// apart; a short one elides at its end.
pub(crate) fn cut_title(title: &str) -> Div {
    let (head, tail) = sidebar::split_end(title);
    let head = div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(head);
    let tail = (!tail.is_empty()).then(|| div().flex_none().whitespace_nowrap().child(tail));
    div().flex_1().min_w_0().flex().child(head).children(tail)
}

impl Studio {
    pub(crate) fn tree(&self, which: Which) -> Option<&Tree> {
        match which {
            Which::Archive => self.gallery.sides.nav.as_ref().map(|n| &n.archive),
            Which::Projects => Some(&self.projects.tree),
        }
    }

    pub(crate) fn tree_mut(&mut self, which: Which) -> Option<&mut Tree> {
        match which {
            Which::Archive => self.gallery.sides.nav.as_mut().map(|n| &mut n.archive),
            Which::Projects => Some(&mut self.projects.tree),
        }
    }

    /// The wheel or the trackpad moved a tree, kept inside its rows.
    fn tree_scrolled(&mut self, which: Which, e: &ScrollEvent, window: &Window, cx: &mut Context<Self>) {
        let by = f32::from(e.delta.pixel_delta(window.line_height()).y);
        let Some(tree) = self.tree_mut(which) else { return };
        let next = sidebar::clamped(tree.top() - by, tree.height, tree.total);
        if next != tree.top() {
            tree.scroll_to(next);
            cx.notify();
        }
    }

    /// A row pressed, by its index, with what the hand held: the tree's own answer.
    fn tree_pressed(&mut self, which: Which, i: usize, e: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (command, shift) = (e.modifiers().platform || e.modifiers().control, e.modifiers().shift);
        match which {
            Which::Archive => self.archive_clicked(i, command, shift, cx),
            Which::Projects => self.project_row_clicked(i, e, window, cx),
        }
    }

    /// A right click on a row, a ⌃-click on a Mac: its tree's menu for it.
    fn tree_menu(&mut self, which: Which, i: usize, e: &MouseDownEvent, cx: &mut Context<Self>) {
        match which {
            Which::Archive => self.archive_menu(i, e, cx),
            Which::Projects => self.project_row_menu(i, e, cx),
        }
    }

    fn tree_folded(&mut self, which: Which, i: usize, cx: &mut Context<Self>) {
        match which {
            Which::Archive => self.archive_folded(i, cx),
            Which::Projects => self.project_row_folded(i, cx),
        }
    }

    /// A tree: the rows near the view on its scroll, each at its frame, and the open row held at the top.
    pub(crate) fn tree_view(&self, which: Which, cx: &Context<Self>) -> AnyElement {
        let me = cx.weak_entity();
        // Its height measured as laid, a change laying the tree again at once.
        let room = canvas(
            move |bounds: Bounds<Pixels>, _w, cx| {
                let height = f32::from(bounds.size.height);
                let _ = me.update(cx, |s, cx| {
                    if let Some(tree) = s.tree_mut(which).filter(|t| t.height != height) {
                        tree.height = height;
                        tree.scroll_to(sidebar::clamped(tree.top(), height, tree.total));
                        cx.notify();
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        let view = div().id(which.id()).relative().flex_1().min_h_0().mx(px(theme::SPACE_MD)).overflow_hidden().child(room).child(probe(which.id()));
        let mut view = view.on_scroll(cx.listener(move |this, e: &ScrollEvent, w, cx| this.tree_scrolled(which, e, w, cx)));
        if let Some(keys) = self.gallery.sides.nav.as_ref().map(|n| &n.project_keys).filter(|_| which == Which::Projects) {
            view = view.track_focus(keys).on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, w, cx| this.project_key(e, w, cx)));
        }
        let Some(tree) = self.tree(which) else { return view.into_any_element() };
        for i in sidebar::near(&tree.frames, tree.top(), tree.height) {
            view = view.child(self.tree_row(which, tree, i, cx));
        }
        view = view.child(crate::ds::scroller::over(which.id(), tree.total));
        if let Some((i, push)) = tree.pinned() {
            view = view.child(self.pinned_row(which, tree, i, push, cx));
        }
        view.into_any_element()
    }

    /// Row `i` at its frame: a name's row, or a photo's tile; a project's takes the photos dragged onto it, and gives
    /// way to its field while its name is typed.
    fn tree_row(&self, which: Which, tree: &Tree, i: usize, cx: &Context<Self>) -> AnyElement {
        let (row, frame) = (&tree.rows[i], tree.frames[i]);
        let (x, w) = span(frame.x, frame.x + frame.width, 0.0);
        let (y, h) = span(frame.y, frame.y + frame.height, tree.top());
        let place = div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h));
        if let Some(field) = (which == Which::Projects).then(|| self.project_row_field(i)).flatten() {
            return place.flex().items_center().child(field).into_any_element();
        }
        let id = SharedString::from(format!("{}-{i}", which.id()));
        let thumb = tree.layout.columns() > 0;
        let cell = match row.photo() {
            Some(path) if thumb => self.tile_cell(id.clone(), path, w, row.selected, row.number.unwrap_or(i + 1)),
            _ => {
                // A photo whose original is out of reach reads in the quietest ink, as its tile fades.
                let away = row.photo().is_some_and(|p| self.gallery.away.contains_key(p));
                self.folding(which, i, row_face(id.clone(), which, row).when(away, |d| d.text_color(c(theme::TEXT_TERTIARY))), cx)
            }
        };
        let cell = cell.child(probe(id.to_string())).on_click(cx.listener(move |this, e: &ClickEvent, w, cx| this.tree_pressed(which, i, e, w, cx)));
        let cell = cell.on_mouse_down(MouseButton::Right, cx.listener(move |this, e: &MouseDownEvent, _w, cx| this.tree_menu(which, i, e, cx)));
        let cell = if which == Which::Projects { self.project_row_drops(i, cell, cx) } else { cell };
        place.child(cell).into_any_element()
    }

    /// A name's row whose fold, pressed, folds it rather than open it.
    fn folding(&self, which: Which, i: usize, face: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let zone = div().absolute().left_0().top_0().h_full().w(px(theme::SPACE_XS + STEP * self.tree(which).map_or(0, |t| t.rows[i].depth) as f32 + theme::CHEVRON_ZONE));
        let zone = zone.id(SharedString::from(format!("{}-fold-{i}", which.id()))).on_click(cx.listener(move |this, _e, _w, cx| {
            cx.stop_propagation();
            this.tree_folded(which, i, cx);
        }));
        face.relative().child(zone)
    }

    /// The open row held under the top: a square ground covering the rows scrolled under it, its band laid over that,
    /// a rule at its foot; a press runs its row's and centres it.
    fn pinned_row(&self, which: Which, tree: &Tree, i: usize, push: f32, cx: &Context<Self>) -> AnyElement {
        let id = SharedString::from(format!("{}-pin", which.id()));
        let face = self.folding(which, i, row_face(id.clone(), which, &tree.rows[i]), cx).child(probe(id.to_string()));
        let face = face.on_click(cx.listener(move |this, e: &ClickEvent, w, cx| {
            this.tree_pressed(which, i, e, w, cx);
            if let Some(tree) = this.tree_mut(which) {
                tree.centre(i);
            }
        }));
        let rule = div().absolute().left_0().bottom_0().w_full().h(px(theme::RULE)).bg(c(theme::SEPARATOR));
        // It takes the presses over it, the scroller's strip's included, as the rows it hides would; the wheel passes.
        let ground = div().absolute().left_0().w_full().top(px(push.round())).h(px(theme::ROW)).bg(c(theme::PANEL)).block_mouse_except_scroll();
        ground.child(face).child(rule).into_any_element()
    }
}
