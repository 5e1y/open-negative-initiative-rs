//! The archive's tree beside a photo: the folder the gallery shows at the top, its folders and rolls under it, each
//! roll's photos at their place on it; it follows the open photo, unfolding the folders above it and centring it.

use super::rows::{Kind, Row};
use crate::studio::Studio;
use gpui::{Context, MouseDownEvent};
use oni_library::paths;
use crate::library::navigator::ArchiveOn;
use std::collections::{BTreeSet, HashMap, HashSet};

/// A folder of the tree: its title, its folders and its own photos shown, each with its place on its roll.
#[derive(Debug, Default)]
struct Node {
    path: String,
    title: String,
    children: Vec<usize>,
    photos: Vec<(usize, usize)>,
}

/// The folders holding the photos shown, nested under `root` where one is given, else each at the top; `groups` are each
/// folder's title and photos in the gallery's order.
fn nest(root: Option<&str>, groups: Vec<(String, String, Vec<(usize, usize)>)>) -> (Vec<Node>, Vec<usize>) {
    let (mut nodes, mut tops, mut at) = (Vec::<Node>::new(), Vec::new(), HashMap::<String, usize>::new());
    fn made(path: &str, root: Option<&str>, nodes: &mut Vec<Node>, tops: &mut Vec<usize>, at: &mut HashMap<String, usize>) -> usize {
        if let Some(&k) = at.get(path) {
            return k;
        }
        let parent = paths::parent(path);
        // A folder under the root lies in its parent's node; the root, and a folder elsewhere, at the top.
        let inside = |r: &str| parent == r || parent.starts_with(&format!("{}/", r.trim_end_matches('/')));
        let above = root.filter(|r| path != *r && parent != path && inside(r));
        let up = above.map(|_| made(&parent, root, nodes, tops, at));
        let k = nodes.len();
        nodes.push(Node { path: path.to_string(), title: paths::name(path), ..Node::default() });
        at.insert(path.to_string(), k);
        match up {
            Some(u) => nodes[u].children.push(k),
            None => tops.push(k),
        }
        k
    }
    if let Some(r) = root {
        made(r, root, &mut nodes, &mut tops, &mut at);
    }
    for (folder, title, photos) in groups {
        let k = made(&folder, root, &mut nodes, &mut tops, &mut at);
        (nodes[k].title, nodes[k].photos) = (title, photos);
    }
    (nodes, tops)
}

/// What the rows read of the studio: the photos' names, the selection, the folds and the rolls' stocks.
struct Marks<'a> {
    paths: &'a [String],
    picked: &'a dyn Fn(usize) -> bool,
    folded: &'a HashSet<String>,
    stocks: &'a HashMap<String, Option<&'static str>>,
}

/// How many rolls' stocks have landed, each read once.
fn read(stocks: &HashMap<String, Option<&'static str>>) -> usize {
    stocks.values().filter(|s| s.is_some()).count()
}

/// The tree laid flat: a folder's row, then while it is open its folders' and its own photos', a level down.
fn flat(nodes: &[Node], tops: &[usize], marks: &Marks) -> Vec<Row> {
    fn count(nodes: &[Node], k: usize) -> usize {
        nodes[k].photos.len() + nodes[k].children.iter().map(|&c| count(nodes, c)).sum::<usize>()
    }
    fn walk(nodes: &[Node], k: usize, depth: usize, marks: &Marks, rows: &mut Vec<Row>) {
        let node = &nodes[k];
        let held = count(nodes, k);
        let expanded = held > 0 && !marks.folded.contains(&node.path);
        let kind = match marks.stocks.get(&node.path) {
            Some(Some(stock)) => Kind::Roll(stock),
            _ => Kind::Folder,
        };
        let title = node.title.clone();
        rows.push(Row { kind, key: node.path.clone(), depth, title, number: None, caption: held.to_string(), expandable: held > 0, expanded, selected: false });
        if !expanded {
            return;
        }
        node.children.iter().for_each(|&c| walk(nodes, c, depth + 1, marks, rows));
        for &(i, place) in &node.photos {
            let path = marks.paths[i].clone();
            let (title, selected) = (paths::name(&path), (marks.picked)(i));
            let row = Row { kind: Kind::Photo(path.clone()), key: path, depth: depth + 1, title, number: Some(place), caption: String::new(), expandable: false, expanded: false, selected };
            rows.push(row);
        }
    }
    let mut rows = Vec::new();
    tops.iter().for_each(|&k| walk(nodes, k, 0, marks, &mut rows));
    rows
}

impl Studio {
    /// The folders holding the photos shown, each with its title and its photos at their place: the rolls of the folder
    /// of rolls under it, else each folder the photos lie in.
    fn archive_groups(&self) -> (Option<String>, Vec<(String, String, Vec<(usize, usize)>)>) {
        let frame = &self.gallery.frame;
        let mut by_folder: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        let mut order = Vec::new();
        for (i, path) in frame.shown.iter().filter_map(|&i| Some((i, self.paths.get(i)?))) {
            let folder = paths::parent(path);
            if !by_folder.contains_key(&folder) {
                order.push(folder.clone());
            }
            by_folder.entry(folder).or_default().push((i, frame.place(i, self.paths.len()).0));
        }
        let Some(bands) = self.bands() else {
            return (None, order.into_iter().map(|f| (f.clone(), paths::name(&f), by_folder.remove(&f).unwrap_or_default())).collect());
        };
        let rolls = bands.rolls.iter().filter_map(|r| Some((r.folder.clone(), r.title.clone(), by_folder.remove(&r.folder)?)));
        (Some(bands.folder.clone()), rolls.collect())
    }

    /// The archive on the photos shown: its folds kept, its rows laid again once what they stand on moves, and the open
    /// photo followed: its folders unfolded and its row centred each time another opens.
    pub(crate) fn lay_archive(&mut self, cx: &mut Context<Self>) {
        if !self.editing {
            return;
        }
        let target = self.paths.get(self.index).cloned();
        // The photos lit: those open, one or several alike.
        let open = self.open_photos();
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        nav.archive.layout = nav.layouts[1];
        let follows = target.is_some() && nav.archive.height > 0.0 && (nav.archive.centred != target || nav.archive.asked);
        if let Some(t) = target.as_deref().filter(|_| follows) {
            // The folders above the photo followed open, whatever a hand folded.
            nav.folded.retain(|f| !paths::holds(f, t));
        }
        if !self.archive_stands(&open) {
            self.relay_archive(open, cx);
        }
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        if follows {
            if let Some(i) = target.as_deref().and_then(|t| nav.archive.row_of(t)) {
                nav.archive.centre(i);
            }
            (nav.archive.centred, nav.archive.asked) = (target, false);
        }
    }

    /// Whether the archive's rows stand on the photos, the frame's listing, the rolls, the folds, the stocks read, the
    /// photos `open` and the tree's layout and height as they are now.
    fn archive_stands(&self, open: &BTreeSet<usize>) -> bool {
        let (Some(nav), frame) = (self.gallery.sides.nav.as_ref(), &self.gallery.frame) else { return true };
        let Some(on) = nav.archive_on.as_ref() else { return false };
        let laid = on.paths == self.paths && on.shown == frame.shown && on.places == frame.places && on.rolls.as_ref() == self.bands();
        laid && on.folded == nav.folded && on.stocks == read(&nav.stocks) && on.open == *open && (on.layout, on.height) == (nav.archive.layout, nav.archive.height)
    }

    /// The archive's rows laid again on the frame's listing, the rolls' stocks asked once a folder.
    fn relay_archive(&mut self, open: BTreeSet<usize>, cx: &mut Context<Self>) {
        let (root, groups) = self.archive_groups();
        let asked: Vec<String> = match self.gallery.sides.nav.as_ref() {
            Some(nav) => groups.iter().map(|g| g.0.clone()).filter(|f| !nav.stocks.contains_key(f)).collect(),
            None => return,
        };
        self.ask_stocks(asked, cx);
        let rolls = self.bands().cloned();
        let (frame, names) = (&self.gallery.frame, &self.paths);
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        let (nodes, tops) = nest(root.as_deref(), groups);
        let picked = |i: usize| open.contains(&i);
        nav.archive.lay(flat(&nodes, &tops, &Marks { paths: names, picked: &picked, folded: &nav.folded, stocks: &nav.stocks }));
        let (shown, places, folded, stocks) = (frame.shown.clone(), frame.places.clone(), nav.folded.clone(), read(&nav.stocks));
        let (layout, height) = (nav.archive.layout, nav.archive.height);
        nav.archive_on = Some(ArchiveOn { paths: names.clone(), shown, places, rolls, folded, stocks, open, layout, height });
    }

    /// Each roll's stock read off its marker on the disk, off this thread, once a folder; its film's default while none.
    fn ask_stocks(&mut self, folders: Vec<String>, cx: &mut Context<Self>) {
        let Some(nav) = self.gallery.sides.nav.as_mut().filter(|_| !folders.is_empty()) else { return };
        nav.stocks.extend(folders.iter().map(|f| (f.clone(), None)));
        let read = cx.background_executor().spawn(async move {
            let stock = |f: &String| Some(oni_engine::library::roll_stock(oni_library::folders::roll(f).as_ref(), None));
            folders.iter().map(|f| (f.clone(), stock(f))).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(nav) = this.gallery.sides.nav.as_mut() {
                    nav.stocks.extend(read);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// An archive row pressed: a photo opens beside the one shown, ⌘ adding it to the photos shown together or taking
    /// it out, the open one as any other, ⇧ adding the run from the open photo; a folder opens its first photo.
    pub(super) fn archive_clicked(&mut self, i: usize, command: bool, shift: bool, cx: &mut Context<Self>) {
        let Some(row) = self.tree(super::rows::Which::Archive).and_then(|t| t.rows.get(i)).cloned() else { return };
        let photo = match row.photo() {
            Some(p) => Some(p.to_string()),
            None => self.first_photo_under(&row.key),
        };
        let Some(at) = photo.and_then(|p| self.paths.iter().position(|q| *q == p)) else { return };
        if row.photo().is_some() && (command || shift) {
            let shown = self.shown();
            let place = |k: usize| shown.iter().position(|&j| j == k);
            // The pick starts from the photos open.
            let mut picked = self.open_photos();
            if command && !picked.insert(at) {
                picked.remove(&at);
            }
            if let (true, Some(a), Some(b)) = (shift, place(self.index), place(at)) {
                picked.extend(shown[a.min(b)..=a.max(b)].iter().copied());
            }
            return self.join_selection(picked, cx);
        }
        self.walk_to(at, cx);
        cx.notify();
    }

    /// The first photo shown under a folder, in the gallery's order.
    fn first_photo_under(&self, folder: &str) -> Option<String> {
        self.shown().into_iter().map(|i| &self.paths[i]).find(|p| p.len() > folder.len() && p.starts_with(folder)).cloned()
    }

    /// A folder's chevron: its rows shown under it, or folded away.
    pub(super) fn archive_folded(&mut self, i: usize, cx: &mut Context<Self>) {
        let Some(nav) = self.gallery.sides.nav.as_mut() else { return };
        let Some(key) = nav.archive.rows.get(i).filter(|r| r.expandable).map(|r| r.key.clone()) else { return };
        if !nav.folded.remove(&key) {
            nav.folded.insert(key);
        }
        cx.notify();
    }

    /// Show the Selected Photo: the folders above it unfolded again, even those a hand folded, and its row centred.
    pub(crate) fn centre_archive(&mut self, cx: &mut Context<Self>) {
        if let Some(nav) = self.gallery.sides.nav.as_mut() {
            nav.archive.asked = true;
        }
        cx.notify();
    }

    /// A right click on an archive row: a photo's menu on the selection, a folder's own.
    pub(super) fn archive_menu(&mut self, i: usize, e: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(row) = self.tree(super::rows::Which::Archive).and_then(|t| t.rows.get(i)).cloned() else { return };
        match row.photo().and_then(|p| self.paths.iter().position(|q| q == p)) {
            Some(at) => self.tile_menu(at, e.position, cx),
            None => self.folder_menu(row.key.clone(), e.position, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(root: Option<&str>, groups: Vec<(&str, Vec<usize>)>, folded: &[&str]) -> Vec<(String, usize)> {
        let paths: Vec<String> = (0..10).map(|i| format!("/s/{i}.tif")).collect();
        let groups = groups.into_iter().map(|(f, p)| (f.to_string(), paths::name(f), p.into_iter().map(|i| (i, i + 1)).collect())).collect();
        let (nodes, tops) = nest(root, groups);
        let folded: HashSet<String> = folded.iter().map(|f| f.to_string()).collect();
        let marks = Marks { paths: &paths, picked: &|_| false, folded: &folded, stocks: &HashMap::new() };
        flat(&nodes, &tops, &marks).into_iter().map(|r| (r.title, r.depth)).collect()
    }

    #[test]
    fn a_folder_of_rolls_heads_its_folders_and_rolls_over_their_photos() {
        let laid = rows(Some("/s"), vec![("/s/2024/Roll B", vec![0, 1]), ("/s/2024/Roll A", vec![2]), ("/s/Loose", vec![3])], &[]);
        let names: Vec<(&str, usize)> = laid.iter().map(|(t, d)| (t.as_str(), *d)).collect();
        assert_eq!(names, [("s", 0), ("2024", 1), ("Roll B", 2), ("0.tif", 3), ("1.tif", 3), ("Roll A", 2), ("2.tif", 3), ("Loose", 1), ("3.tif", 2)]);
        // Twin: a roll folded keeps its row and hides its photos alone.
        let folded = rows(Some("/s"), vec![("/s/2024/Roll B", vec![0, 1]), ("/s/2024/Roll A", vec![2])], &["/s/2024/Roll B"]);
        assert_eq!(folded.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["s", "2024", "Roll B", "Roll A", "2.tif"]);
    }

    #[test]
    fn photos_from_several_folders_lay_each_folder_at_the_top() {
        let laid = rows(None, vec![("/a/One", vec![0]), ("/b/Two", vec![1, 2])], &[]);
        assert_eq!(laid, [("One".into(), 0), ("0.tif".into(), 1), ("Two".into(), 0), ("1.tif".into(), 1), ("2.tif".into(), 1)]);
        // Twin: nested under a root they would not stand at the top.
        assert_ne!(rows(Some("/a"), vec![("/a/One", vec![0])], &[])[0].1, rows(Some("/a"), vec![("/a/One", vec![0])], &[])[1].1);
    }
}
