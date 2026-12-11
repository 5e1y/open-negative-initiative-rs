//! A folder of rolls in the gallery: every photo under it, each roll's under a heading
//! naming the folders above it. A roll's own steps (its Info, its Prepare) act on the roll of the photo shown.

use crate::ds;
use crate::studio::Studio;
use crate::ds::theme::{self, c, px};
use gpui::{Context, ParentElement, Styled, div};
use oni_library::navigator::Computer;
use oni_library::{Entry, folders, paths};
use oni_settings::Date;
use std::collections::BTreeSet;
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

/// A folder's photos as the gallery lays them, and its rolls when it holds none of its own.
pub type Listed = (Vec<String>, Option<Bands>);

/// `folder`'s own photos, else every photo of the rolls under it, each roll's together. Reads the disk.
pub fn listed(folder: &Path) -> Listed {
    let own = crate::library::folder::photos(folder);
    if !own.is_empty() || !folder.is_dir() {
        return (own, None);
    }
    let root = paths::normal(&folder.to_string_lossy()).into_owned();
    let survey = oni_library::roots::surveyed(std::slice::from_ref(&root), &|| true, &Computer::system());
    let entries: Vec<Entry> = survey.images.iter().map(|p| Entry::new(p, survey.dated.get(p).copied().unwrap_or_else(Date::now), "")).collect();
    let (mut photos, mut rolls) = (Vec::new(), Vec::new());
    for g in folders::groups(&root, &entries, &survey.rolls, &survey.made) {
        let held = crate::library::folder::photos(Path::new(&g.folder));
        if !held.is_empty() {
            rolls.push(Band { title: g.heading_title(), trail: g.trail().unwrap_or_default(), folder: g.folder });
            photos.extend(held);
        }
    }
    let bands = (!rolls.is_empty()).then_some(Bands { folder: root, rolls });
    (photos, bands)
}

impl Studio {
    /// The rolls the gallery shows apart, none in a project or the ONI Trash, which lay their photos as one.
    pub fn bands(&self) -> Option<&Bands> {
        self.gallery.sides.bands.as_ref().filter(|_| !self.gallery.trash_open && self.projects.showing.is_none())
    }

    /// The folder the gallery shows: the folder of rolls, else the roll's own.
    pub fn shown_folder(&self) -> String {
        self.bands().map_or_else(|| self.paths.first().map(|p| paths::parent(p)).unwrap_or_default(), |b| b.folder.clone())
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
        let of = |r: &Band| shown.iter().copied().filter(|&i| paths::parent(&self.paths[i]) == r.folder).collect::<Vec<_>>();
        bands.rolls.iter().map(|r| (r.title.clone(), r.trail.clone(), of(r))).filter(|b| !b.2.is_empty()).collect()
    }

    /// Every roll's photos listed again, in the bands' order, the ONI Trash open or not.
    pub fn relisted_bands(&self) -> Option<Vec<String>> {
        Some(self.gallery.sides.bands.as_ref()?.rolls.iter().flat_map(|r| crate::library::folder::photos(Path::new(&r.folder))).collect())
    }

    /// The roll of the photo shown opened alone, the Prepare's choices kept and that photo picked, so a Prepare
    /// measures one roll.
    pub fn narrow_to_roll(&mut self, cx: &mut Context<Self>) {
        if self.bands().is_none() {
            return;
        }
        let (kept, shown, roll) = (std::mem::take(&mut self.prepare), self.path().to_string(), self.roll_folder());
        self.open_folder(Path::new(&roll), cx);
        self.prepare = kept;
        if let Some(i) = self.paths.iter().position(|p| *p == shown) {
            (self.index, self.selected) = (i, BTreeSet::from([i]));
        }
    }

    /// A band's heading: the folders above its roll in the secondary ink, then the roll's name.
    pub fn band_heading(&self, title: String, trail: String, m: oni_engine::gallery::Metrics) -> gpui::Div {
        let above = (!trail.is_empty()).then(|| ds::title(format!("{trail} / ")).text_color(c(theme::TEXT_SECONDARY)).flex_none());
        let row = div().h(px(m.header)).mb(px(m.gutter)).mx(px(m.margin)).flex().items_end().overflow_hidden().whitespace_nowrap();
        row.children(above).child(ds::title(title).min_w_0().text_ellipsis())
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
