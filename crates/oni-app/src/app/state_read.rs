//! What the state answers: the reads the panel, the benches and the checks make of it.

use super::*;

impl State {
    /// The gallery's picks as places in its order, which a batch walks.
    pub(crate) fn selection(&self) -> std::collections::BTreeSet<usize> {
        self.order.iter().enumerate().filter(|(_, p)| self.picks.selection.contains(*p)).map(|(i, _)| i).collect()
    }

    /// Whether `path` is marked in the tree: the selection the gallery shares, and the ring.
    pub(super) fn tree_marks(&self, path: &str) -> bool {
        self.picks.selection.contains(path) || self.picks.anchor.as_deref() == Some(path)
    }

    /// `designate(_:)`, which every load runs: the frame opened is the selection, cursor and ring.
    pub(super) fn designate(&mut self, path: &str) {
        // Read before the designation narrows it: a frame never measured prepares this selection.
        let among = self.picks.selection.len() > 1 && self.picks.selection.contains(path);
        self.prepare.opened_among = if among { self.picks.selection.clone() } else { HashSet::new() };
        self.picks.selection = HashSet::from([path.to_string()]);
        self.picks.anchor = Some(path.to_string());
        self.picks.cursor = Some(path.to_string());
    }

    /// The open frame's full resolution, once built.
    pub fn full_built(&self) -> bool {
        self.frame.as_ref().is_some_and(|f| f.full.is_some())
    }

    /// A full resolution held, which only the open frame may hold.
    pub fn full_resident(&self) -> bool {
        self.full_built()
    }

    /// The settings the canvas was last asked to show, a hovered preset's preview included.
    pub fn shown_settings(&self) -> Option<&oni_settings::PipelineSettings> {
        self.frame.as_ref()?.requests.requested_live.as_ref()
    }

    /// The stock the editor's menu lights, by its place in the catalogue, which the canvas shows unwritten.
    pub fn stock_lit(&self) -> Option<usize> {
        match self.lit? {
            super::stock_picker::Lit::Stock(i) => Some(i),
            super::stock_picker::Lit::Paper(_) => None,
        }
    }

    /// What the Colour tab's menu lights, a paper or no paper, which the canvas shows unwritten; none while it lights nothing.
    pub fn paper_lit(&self) -> Option<Option<oni_settings::PaperStock>> {
        match self.lit? {
            super::stock_picker::Lit::Paper(p) => Some(p),
            super::stock_picker::Lit::Stock(_) => None,
        }
    }

    /// Every preview kept in memory let go, as a launch finds them: the next opening decodes.
    pub fn forget_previews(&self) {
        self.previews.lock().expect("previews").clear();
    }

    pub fn renders(&self) -> usize {
        self.renders
    }

    /// How many times a photo was opened in the editor.
    pub fn opens(&self) -> usize {
        self.opens
    }

    /// The picture's histogram the plots trace, read by the checks.
    pub fn histogram(&self) -> Option<&oni_measure::histogram::Histogram> {
        self.frame.as_ref()?.requests.histogram.as_ref()
    }

    /// The store revision the canvas last showed.
    pub fn rendered(&self) -> u64 {
        self.frame.as_ref().map_or(0, |f| f.requests.rendered)
    }

    pub fn store(&self) -> &EditorStore {
        &self.store
    }

    /// What the window showed, written beside a block.
    pub fn witness(&self) -> String {
        match self.open_path() {
            Some(path) => format!("editing photo {}", crate::anonymity::token(path)),
            None => "the gallery".into(),
        }
    }

    /// The library column's height, which a check places a row in view against.
    pub fn tree_height(&self) -> f32 {
        self.tree.size.1
    }

    /// The projects' column's height, likewise.
    pub fn project_tree_height(&self) -> f32 {
        self.project_tree.size.1
    }

    /// The thumbnails of the opened folder settled so far: held in the folder, drawn, or refused.
    pub fn loaded(&self) -> usize {
        self.painted.0
    }

    /// Every thumbnail drawn and landed since launch, a redraw included.
    pub fn thumbnails_landed(&self) -> usize {
        self.org.thumbnails_landed
    }

    /// Whether a gesture's writes or moves are still running off the interface's thread.
    pub fn disk_busy(&self) -> bool {
        self.org.disk_busy.is_some()
    }

    /// Whether Prepare the Roll is shown.
    pub fn preparing(&self) -> bool {
        self.prepare.shown
    }

    /// The roll's frames shown on their own preview rather than their thumbnail.
    pub fn roll_previewed(&self) -> usize {
        self.prepare.previewed()
    }

    /// The frame on the card's top layer, the one it shows once its dissolve ends.
    pub fn roll_card(&self) -> Option<&str> {
        self.prepare.card_shown()
    }

    /// The frames whose full resolution the base step's loupe holds ready.
    pub fn roll_fulls(&self) -> Vec<String> {
        self.prepare.fulls.iter().map(|(p, _, _)| p.clone()).collect()
    }

    pub fn filter(&self) -> &crate::library::Filter {
        &self.filter
    }

    /// Under a rating filter, every photo it shows, in the gallery's order: the set it was turned on
    /// to find, which Select All picks whole; none in the ONI Trash, which no filter cuts.
    pub(super) fn filter_shows(&self) -> Option<Vec<String>> {
        (self.filter.cuts() && !self.trash_shown()).then(|| self.order.clone())
    }

    /// The thumbnails in memory dropped, as a long scroll drops them, so a check sees a tile read
    /// back from the folder.
    pub fn forget_tiles(&mut self) {
        self.thumbs.clear();
        self.asked.clear();
    }

    /// How many thumbnails memory holds, which only the rows and cells near a view ask.
    pub fn tiles_held(&self) -> usize {
        self.thumbs.len()
    }

    /// The photo's fingerprint as the index holds it, which names its thumbnail's file.
    pub fn fingerprint(&self, path: &str) -> Option<&str> {
        self.fingerprints.get(path).map(String::as_str)
    }

    /// Whether a thumbnail redraw is queued or drawing: an edit's, never the pass's.
    pub fn drawing(&self) -> bool {
        self.drawing > 0
    }

    /// The photos the open folder holds, which the thumbnails count up to.
    pub fn photos(&self) -> usize {
        self.order.len()
    }

    /// The photos in the grid's order, which a tile's index counts in.
    pub fn order(&self) -> &[String] {
        &self.order
    }

    pub fn visible(&self) -> std::ops::Range<usize> {
        self.visible.clone()
    }

    /// The gallery grid's width and height, as Slint last laid it.
    pub fn grid(&self) -> (f32, f32) {
        self.grid
    }

    pub fn brush(&self) -> f32 {
        self.brush
    }

    /// The gallery's selection, which the editor's ⌘A completes.
    pub fn picked(&self) -> &HashSet<String> {
        &self.picks.selection
    }

    /// The notch renders shown so far, the index `Notches::summary` starts from.
    pub fn notches(&self) -> &Notches {
        &self.notches
    }

    /// The zooms and pans shown, timed as the notches are.
    pub fn views(&self) -> &Notches {
        &self.views
    }

    pub fn placed(&self) -> Option<Placed> {
        self.frame.as_ref()?.placed
    }

    /// Whether the view last asked is the lighter one a moving hand gets.
    pub fn coarse(&self) -> bool {
        self.frame.as_ref().and_then(|f| f.requests.requested_view).is_some_and(|v| v.5)
    }

    /// Whether the open frame's dust patches are being generated.
    pub fn healing(&self) -> bool {
        self.frame.as_ref().is_some_and(|f| f.heal.is_some())
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    /// The last render's size in full-resolution pixels: a frame opened next is laid by it until its own lands.
    pub fn full_size(&self) -> Option<(f64, f64)> {
        self.full_size
    }

    /// The open frame's scan, its long side in full-resolution pixels, once its decode lands: what Grain size reads in.
    pub fn scan_long(&self) -> Option<f64> {
        let (w, h) = self.negative()?.full();
        Some(w.max(h)).filter(|l| *l > 0.0)
    }

    pub fn split(&self) -> Option<f32> {
        self.frame.as_ref()?.compare.split
    }

    pub fn befores(&self) -> usize {
        self.befores
    }

    pub fn phone(&self) -> Option<&Phone> {
        self.phone.as_ref()
    }

    /// `loadBar`: what the bar under the card shows loading, in every mode but export.
    pub fn load_bar(&self) -> Option<LoadBar> {
        if let Some(gesture) = &self.org.disk_busy {
            return Some(LoadBar::busy(gesture));
        }
        if let Some(bar) = balance_bar(self.balancing.run, std::time::Instant::now()) {
            return Some(bar);
        }
        let (done, total) = self.creating;
        if done < total {
            return Some(LoadBar::counted(tr("Creating thumbnails"), done, total));
        }
        // A folder asked counts the rows shown until its own land.
        if !self.read_done() && self.opened().is_some() {
            let rows = self.rows();
            let waiting = rows.iter().filter(|e| e.fingerprint.starts_with(thumbnails::PENDING)).count();
            return Some(LoadBar::counted(tr("Reading the library"), rows.len() - waiting, rows.len()));
        }
        if let Some((done, total)) = self.together.as_ref().map(|g| g.loaded()).filter(|(done, total)| done < total) {
            return Some(LoadBar::counted(tr("Opening the frames together"), done, total));
        }
        if let Some(f) = self.frame.as_ref().filter(|f| !f.failed) {
            let opening = f.decoded_at.map_or(self.opened_at.elapsed(), |at| at.duration_since(self.opened_at));
            let landed = f.decoded_at.map(|at| at.elapsed());
            if let Some(hope) = opening_hope(opening, landed, seeded(&f.path)) {
                return Some(LoadBar::hoped(tr("Loading the photo"), hope));
            }
        }
        self.building_full.as_ref().map(|(path, _, began)| LoadBar::hoped(tr("Loading full resolution"), hoped(began.elapsed(), seeded(path))))
    }

    /// the walk group: the open frame's group, which the arrows walk: its project on the Projects tab,
    /// read off its band laid, else its roll or day.
    pub(super) fn walk_frames(&self) -> std::borrow::Cow<'_, [oni_library::Entry]> {
        let Some(open) = self.open_path() else { return Default::default() };
        let project = self.org.editing_project.filter(|_| self.org.projects_surface).map(|id| id.to_string());
        let band = self.org.bands.iter().find(|b| project.as_ref() == Some(&b.key));
        let frames: Vec<oni_library::Entry> = band.map(|b| b.entries.clone()).unwrap_or_default();
        if !frames.is_empty() {
            return frames.into();
        }
        let group = self.archive.as_ref().and_then(|a| a.groups.iter().find(|g| g.entries.iter().any(|e| e.path == open)));
        group.map_or(&[][..], |g| &g.entries).into()
    }

    /// The frame the editor goes on to once `leaving` goes to the ONI Trash with the open one.
    pub(super) fn after_trash(&self, leaving: &[String]) -> Option<String> {
        let frames = self.walk_frames();
        let paths: Vec<&str> = frames.iter().map(|e| e.path.as_str()).collect();
        after_trash(&paths, self.open_path()?, leaving)
    }

    /// The open frame's place in its group, one-based, and the group's count.
    pub fn place(&self) -> Option<(usize, usize)> {
        let open = self.open_path()?;
        let frames = self.walk_frames();
        let at = frames.iter().position(|e| e.path == open)?;
        Some((at + 1, frames.len()))
    }
}

/// A line of the load bar: what loads, and its count when the work has one.
#[derive(Clone, Debug, PartialEq)]
pub struct LoadBar {
    pub title: String,
    pub progress: Option<(usize, usize)>,
    /// A load nothing counts, shown as `hoped` draws it.
    pub hope: Option<f32>,
}

impl LoadBar {
    fn counted(title: &str, done: usize, total: usize) -> LoadBar {
        LoadBar { title: title.into(), progress: Some((done, total)), hope: None }
    }

    fn busy(title: &str) -> LoadBar {
        LoadBar { title: title.into(), progress: None, hope: None }
    }

    fn hoped(title: &str, hope: f32) -> LoadBar {
        LoadBar { title: title.into(), progress: None, hope: Some(hope) }
    }

    /// The count on the glass, `3/38`; nothing when the work does not count.
    pub fn count(&self) -> String {
        self.progress.map(|(done, total)| format!("{done}/{total}")).unwrap_or_default()
    }

    /// The fraction done, below zero when the bar sweeps.
    pub fn fraction(&self) -> f32 {
        self.hope.unwrap_or_else(|| self.progress.map_or(-1.0, |(done, total)| done as f32 / total.max(1) as f32))
    }
}

/// The balance key's run in the status bar, once it has lasted past `BALANCE_BAR_AFTER`.
fn balance_bar(batch: Option<super::rolls::Batch>, now: std::time::Instant) -> Option<LoadBar> {
    let b = batch.filter(|b| now.duration_since(b.started) >= super::rolls::BALANCE_BAR_AFTER)?;
    Some(LoadBar::counted(tr("Auto white balance"), b.done, b.total))
}

/// The first frame of the roll after `open` that stays, else the last before it; none while `open`
/// itself stays.
fn after_trash(roll: &[&str], open: &str, leaving: &[String]) -> Option<String> {
    let at = roll.iter().position(|p| *p == open).filter(|_| leaving.iter().any(|l| l == open))?;
    let stays = |p: &&&str| !leaving.iter().any(|l| l == **p);
    roll[at + 1..].iter().find(stays).or_else(|| roll[..at].iter().rev().find(stays)).map(|p| (*p).to_owned())
}

#[cfg(test)]
mod tests {
    use super::{LoadBar, after_trash, balance_bar};
    use crate::app::rolls::{BALANCE_BAR_AFTER, Batch};
    use std::time::{Duration, Instant};

    #[test]
    fn a_balance_run_counts_in_the_status_bar_once_it_outlasts_its_delay() {
        let started = Instant::now();
        let run = Some(Batch { done: 2, total: 5, started });
        let late = balance_bar(run, started + BALANCE_BAR_AFTER + Duration::from_millis(1)).expect("a long run shows");
        assert_eq!((late.count(), late.fraction()), ("2/5".to_string(), 0.4));
        // Twin: a quick run stays off the bar, and no run never shows.
        assert!(balance_bar(run, started + BALANCE_BAR_AFTER - Duration::from_millis(1)).is_none());
        assert!(balance_bar(None, started + Duration::from_secs(5)).is_none());
    }

    #[test]
    fn a_frame_trashed_in_the_editor_hands_on_to_the_next_else_the_one_before() {
        let roll = ["a", "b", "c", "d"];
        let gone = |p: &[&str]| p.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(after_trash(&roll, "b", &gone(&["b"])).as_deref(), Some("c"));
        assert_eq!(after_trash(&roll, "b", &gone(&["b", "c"])).as_deref(), Some("d"), "past the others leaving with it");
        assert_eq!(after_trash(&roll, "d", &gone(&["d"])).as_deref(), Some("c"), "the roll's end: the one before");
        assert_eq!(after_trash(&roll, "c", &gone(&["c", "d", "b"])).as_deref(), Some("a"));
        // Twin: the whole roll gone, or the open frame staying, leaves none.
        assert_eq!(after_trash(&roll, "a", &gone(&roll)), None);
        assert_eq!(after_trash(&roll, "a", &gone(&["b"])), None);
    }

    #[test]
    fn a_counted_load_reads_its_count_and_fraction_and_a_busy_one_sweeps() {
        let counted = LoadBar::counted("Opening the frames together", 3, 8);
        assert_eq!((counted.count(), counted.fraction()), ("3/8".to_string(), 0.375));
        let busy = LoadBar::busy("Writing the file");
        // Twin: a busy bar never reads as a bar stalled at nothing done.
        assert_eq!((busy.count(), busy.fraction()), (String::new(), -1.0));
        assert_eq!(LoadBar::counted("Reading the library", 0, 0).fraction(), 0.0, "no work is not a sweep");
    }
}

mod hope;
use hope::{hoped, opening_hope, seeded};
