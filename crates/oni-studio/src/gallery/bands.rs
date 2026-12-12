//! A folder of rolls in the gallery: every photo under it, each roll's under a heading
//! naming the folders above it. A roll's own steps (its Info, its Prepare) act on the roll of the photo shown.

use crate::studio::Studio;
use gpui::Context;
use oni_library::navigator::Computer;
use oni_library::{Entry, folders, paths};
use oni_settings::Date;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

/// The folder the gallery shows and its rolls in the gallery's order.
#[derive(Clone, Debug, PartialEq)]
pub struct Bands {
    pub folder: String,
    pub rolls: Vec<Band>,
}

/// One roll's heading: its folder, its name, and the folders between the one shown and it.
#[derive(Clone, Debug, PartialEq)]
pub struct Band {
    pub folder: String,
    pub title: String,
    pub trail: String,
}

/// `folder`'s own photos, else each roll's under it in the gallery's order with its band and the folder of rolls,
/// handed to `each` as each is listed until it says stop, with the rolls looked at so far of all. Reads the disk.
pub fn each_roll(folder: &Path, mut each: impl FnMut(&str, Vec<String>, Option<Band>, (usize, usize)) -> bool) {
    let own = crate::library::folder::photos(folder);
    if !own.is_empty() || !folder.is_dir() {
        if !own.is_empty() {
            each("", own, None, (1, 1));
        }
        return;
    }
    let root = paths::normal(&folder.to_string_lossy()).into_owned();
    let survey = oni_library::roots::surveyed(std::slice::from_ref(&root), &|| true, &Computer::system());
    let entries: Vec<Entry> = survey.images.iter().map(|p| Entry::new(p, survey.dated.get(p).copied().unwrap_or_else(Date::now), "")).collect();
    let groups = folders::groups(&root, &entries, &survey.rolls, &survey.made);
    let of = groups.len();
    for (at, g) in groups.into_iter().enumerate() {
        let held = crate::library::folder::photos(Path::new(&g.folder));
        let band = Band { title: g.heading_title(), trail: g.trail().unwrap_or_default(), folder: g.folder };
        if !held.is_empty() && !each(&root, held, Some(band), (at + 1, of)) {
            return;
        }
    }
}

impl Studio {
    /// The rolls the gallery shows apart, none in a project or the ONI Trash, which lay their photos as one.
    pub fn bands(&self) -> Option<&Bands> {
        self.gallery.sides.bands.as_ref().filter(|_| !self.gallery.trash_open && self.projects.showing.is_none())
    }

    /// The folder the gallery shows: the folder of rolls, the folder that landed no roll, else the roll's own.
    pub fn shown_folder(&self) -> String {
        let held = |f: &String| self.projects.showing.is_none() && self.paths.first().is_none_or(|p| paths::holds(f, p));
        let unreached = self.gallery.unreached.as_ref().filter(|(f, _)| held(f));
        let landed = || unreached.map(|(f, _)| f.clone()).or_else(|| self.paths.first().map(|p| paths::parent(p)));
        self.bands().map_or_else(|| landed().unwrap_or_default(), |b| b.folder.clone())
    }

    /// The roll a roll's step acts on: the photo shown's among rolls, else the folder's.
    pub fn roll_folder(&self) -> String {
        let at = if self.bands().is_some() { self.index } else { 0 };
        self.paths.get(at).map(|p| paths::parent(p)).unwrap_or_default()
    }

    /// Whether `path` belongs to the roll a roll's step acts on.
    pub fn in_roll(&self, path: &str) -> bool {
        self.bands().is_none() || paths::parent(path) == self.roll_folder()
    }

    /// Whether the roll a roll's step acts on holds a photo waiting on its Prepare.
    pub fn roll_waits(&self) -> bool {
        self.prepare.unprepared.iter().any(|&i| self.paths.get(i).is_some_and(|p| self.in_roll(p)))
    }

    /// The gallery's bands of the photos `shown`: each roll's heading and its photos, else the folder's one.
    pub fn gallery_bands(&self, shown: &[usize]) -> Vec<(String, String, Vec<usize>)> {
        let Some(bands) = self.bands() else { return vec![(self.gallery_title(), String::new(), shown.to_vec())] };
        let at: std::collections::HashMap<&str, usize> = bands.rolls.iter().enumerate().map(|(k, r)| (r.folder.as_str(), k)).collect();
        let mut each = vec![Vec::new(); bands.rolls.len()];
        for &i in shown {
            if let Some(&k) = at.get(paths::parent(&self.paths[i]).as_str()) {
                each[k].push(i);
            }
        }
        bands.rolls.iter().zip(each).map(|(r, b)| (r.title.clone(), r.trail.clone(), b)).filter(|b| !b.2.is_empty()).collect()
    }

    /// Each photo's place on its roll from 1 and the roll's count, whatever the filter keeps: among rolls each roll's own,
    /// else the photos listed.
    pub fn places(&self) -> Vec<(usize, usize)> {
        let n = self.paths.len();
        let mut places: Vec<(usize, usize)> = (0..n).map(|i| (i + 1, n)).collect();
        for (_, _, photos) in self.gallery_bands(&(0..n).collect::<Vec<_>>()) {
            photos.iter().enumerate().for_each(|(k, &i)| places[i] = (k + 1, photos.len()));
        }
        places
    }

    /// Photo `i`'s place on its roll from 1 and the roll's count.
    pub fn place(&self, i: usize) -> (usize, usize) {
        self.places().get(i).copied().unwrap_or((i + 1, self.paths.len()))
    }

    /// The editor's film strip: each band's heading over its photos shown, each with its place on its roll.
    pub fn strip_rolls(&self) -> Vec<(String, Vec<(usize, usize)>)> {
        let places = self.places();
        let band = |(title, _, photos): (String, String, Vec<usize>)| (title, photos.into_iter().map(|i| (i, places[i].0)).collect());
        self.gallery_bands(&self.shown()).into_iter().map(band).collect()
    }

    /// The film strip's state, which the checks read: each heading, its count and its photos by name and place.
    pub fn strip_state(&self) -> serde_json::Value {
        let named = |photos: &[(usize, usize)]| photos.iter().map(|&(i, n)| serde_json::json!([paths::name(&self.paths[i]), n])).collect::<Vec<_>>();
        let roll = |(title, photos): (String, Vec<(usize, usize)>)| serde_json::json!({ "title": title, "count": photos.len(), "photos": named(&photos) });
        serde_json::json!(self.strip_rolls().into_iter().map(roll).collect::<Vec<_>>())
    }

    /// Every roll's photos listed again, in the bands' order, the ONI Trash open or not.
    pub fn relisted_bands(&self) -> Option<Vec<String>> {
        Some(self.gallery.sides.bands.as_ref()?.rolls.iter().flat_map(|r| crate::library::folder::photos(Path::new(&r.folder))).collect())
    }

    /// The roll of the photo shown laid alone out of the rolls listed, the Prepare's choices kept and that photo picked,
    /// so a Prepare measures one roll; a read under way is left, as it would lay the folder of rolls back.
    pub fn narrow_to_roll(&mut self, cx: &mut Context<Self>) {
        if self.bands().is_none() {
            return;
        }
        let (roll, shown) = (self.roll_folder(), self.path().to_string());
        self.leave_read();
        let _ = oni_engine::preferences::Preferences::load(&self.support).set(oni_engine::preferences::OPENED_FOLDER, roll.clone().into());
        let kept: Vec<usize> = (0..self.paths.len()).filter(|&i| paths::parent(&self.paths[i]) == roll).collect();
        let at: HashMap<usize, usize> = kept.iter().enumerate().map(|(n, &i)| (i, n)).collect();
        self.prepare.unprepared = self.prepare.unprepared.iter().filter_map(|i| at.get(i).copied()).collect();
        self.paths = kept.into_iter().map(|i| std::mem::take(&mut self.paths[i])).collect();
        self.gallery.sides.bands = None;
        self.store.set_archive_paths(self.paths.clone());
        let listed: HashSet<&String> = self.paths.iter().collect();
        let g = &mut self.gallery;
        g.medals.retain(|p, _| listed.contains(p));
        g.trashed.retain(|p| listed.contains(p));
        g.gear.retain(|p, _| listed.contains(p));
        g.seals.retain(|p, _| listed.contains(p));
        g.away.retain(|p, _| listed.contains(p));
        g.companions.retain(|p, _| listed.contains(p));
        let i = self.paths.iter().position(|p| *p == shown).unwrap_or(0);
        (self.index, self.selected, self.gallery.scroll) = (i, BTreeSet::from([i]), 0.0);
        self.info_stale();
        self.index_shown(cx);
        cx.notify();
    }

    /// The folder of rolls shown carried where `moved` sends its folders, then read again, the photo shown and those
    /// selected kept, so a roll renamed or made among them keeps its band and no roll's listing stands for the folder.
    pub fn rolls_followed(&mut self, moved: &dyn Fn(&str) -> Option<String>, cx: &mut Context<Self>) {
        let Some(bands) = self.gallery.sides.bands.as_mut() else { return };
        if let Some(to) = moved(&bands.folder) {
            bands.folder = to;
        }
        for r in &mut bands.rolls {
            if let Some(to) = moved(&r.folder) {
                (r.title, r.folder) = (paths::name(&to), to);
            }
        }
        let root = bands.folder.clone();
        let listed: HashSet<&String> = self.paths.iter().collect();
        for gone in self.gallery.tiles.retain(|p| listed.contains(p)) {
            cx.drop_image(gone, None);
        }
        self.read_folder(Path::new(&root), true, cx);
        cx.notify();
    }

    /// The bands' state, which the checks read: each roll's title, trail and photos by name.
    pub fn bands_state(&self) -> serde_json::Value {
        let shown: Vec<usize> = (0..self.paths.len()).collect();
        let band = |(title, trail, photos): (String, String, Vec<usize>)| {
            serde_json::json!({ "title": title, "trail": trail, "photos": photos.iter().map(|&i| paths::name(&self.paths[i])).collect::<Vec<_>>() })
        };
        serde_json::json!(self.bands().map(|_| self.gallery_bands(&shown).into_iter().map(band).collect::<Vec<_>>()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `folder`'s own photos, else every photo of the rolls under it, each roll's together, and its rolls.
    fn listed(folder: &Path) -> (Vec<String>, Option<Bands>) {
        let (mut photos, mut rolls, mut root) = (Vec::new(), Vec::new(), String::new());
        each_roll(folder, |under, held, band, _| {
            root = under.to_string();
            photos.extend(held);
            rolls.extend(band);
            true
        });
        let bands = (!rolls.is_empty()).then_some(Bands { folder: root, rolls });
        (photos, bands)
    }

    #[test]
    fn a_folder_of_rolls_lists_each_roll_under_its_heading() {
        let root = std::env::temp_dir().join(format!("oni-bands-{}", std::process::id()));
        for (roll, n) in [("2024/Roll 1", 2), ("2024/Roll 2", 1)] {
            std::fs::create_dir_all(root.join(roll)).unwrap();
            for i in 0..n {
                oni_fixtures::tiff::linear_tiff(&root.join(roll).join(format!("F{i}.tif")), 8, 8, 1.0);
            }
        }
        let (photos, bands) = listed(&root);
        let bands = bands.expect("rolls under the folder");
        assert_eq!(photos.len(), 3);
        let titles: BTreeSet<_> = bands.rolls.iter().map(|r| (r.title.clone(), r.trail.clone())).collect();
        assert_eq!(titles, BTreeSet::from([("Roll 1".into(), "2024".into()), ("Roll 2".into(), "2024".into())]), "{bands:?}");
        // Twin: a roll's own folder lists its photos alone, no band.
        let (own, none) = listed(&root.join("2024/Roll 1"));
        assert_eq!((own.len(), none), (2, None));
        let _ = std::fs::remove_dir_all(&root);
    }
}
