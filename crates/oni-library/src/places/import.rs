//! The library's first list, made once where none stands: the favourites, then the folder last opened
//! and the folders holding a photo ONI converted, as the indexes recorded them.

use super::{Places, VERSION};
use crate::navigator::Computer;
use crate::paths::{holds, same};

/// `favourites` kept whole, nested ones under the folder holding them; `opened` by the hand's rule, as the
/// person picked it last; then `converted`, the shallowest first, each beside them; all where `kept` says.
pub fn imported(favourites: &Places, opened: Option<&str>, converted: &[String], kept: impl Fn(&str) -> bool) -> Places {
    let mut library = Places { version: VERSION, places: Vec::new() };
    for place in &favourites.places {
        library.put_back(place.clone());
    }
    if let Some(opened) = opened.filter(|p| !p.is_empty() && kept(p)) {
        library.admit(opened);
    }
    let mut found: Vec<&str> = converted.iter().map(String::as_str).collect();
    found.sort_by_key(|p| (p.matches('/').count(), *p));
    for path in found.into_iter().filter(|p| !p.is_empty() && kept(p)) {
        library.admit_beside(path);
    }
    library
}

/// Whether a folder the import found joins the library: none of ONI's own `folders`, never a whole disk or
/// the home, and there on its disk, or on a disk away, which cannot say.
pub fn listable(path: &str, own: &[String], computer: &Computer, is_dir: impl Fn(&str) -> bool) -> bool {
    if own.iter().any(|o| same(o, path) || holds(o, path)) || computer.is_wide(path) {
        return false;
    }
    is_dir(path) || computer.volume_root(path).is_some_and(|root| !is_dir(&root))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::Place;

    fn listed(places: &Places) -> Vec<&str> {
        places.places.iter().map(|p| p.path.as_str()).collect()
    }

    #[test]
    fn favourites_lead_and_a_roll_under_one_is_never_listed_twice() {
        let mut favourites = Places::default();
        favourites.places = vec![Place { file_id: Some(7), ..Place::at("/T7/Scans") }, Place::at("/T7/Scans/Roll 3"), Place::at("/Home/Roll 8")];
        let converted = ["/T7/Scans/Juin/Roll 12", "/Home", "/Home/Romain 1", "/SD/DCIM"].map(String::from);
        let library = imported(&favourites, Some("/T7/Scans/Juin"), &converted, |p| p != "/SD/DCIM");
        assert_eq!(listed(&library), ["/T7/Scans", "/Home/Roll 8", "/Home/Romain 1"]);
        assert_eq!(library.places[0].file_id, Some(7), "a favourite keeps what is known of it");
        // Twin: the hand's rule would let the home take the favourite inside it under its own row.
        let mut hand = library.clone();
        assert!(hand.admit("/Home"));
        assert_eq!(listed(&hand), ["/T7/Scans", "/Home"]);
    }

    #[test]
    fn a_favourite_holding_an_earlier_one_takes_its_place() {
        let mut favourites = Places::default();
        favourites.places = vec![Place::at("/Scans/Roll 3"), Place::at("/Scans")];
        assert_eq!(listed(&imported(&favourites, None, &[], |_| true)), ["/Scans"]);
        // Twin: the import's rule would keep the first and drop the folder holding it.
        let mut beside = Places::default();
        beside.admit_beside("/Scans/Roll 3");
        assert!(!beside.admit_beside("/Scans"));
    }

    #[test]
    fn the_folder_opened_last_is_listed_even_holding_a_favourite_and_the_list_is_this_builds() {
        let mut favourites = Places { version: VERSION + 1, places: vec![Place::at("/T7/Scans/Roll 3")] };
        let library = imported(&favourites, Some("/T7/Scans"), &[], |_| true);
        assert_eq!(listed(&library), ["/T7/Scans"], "the launch opens a folder the library lists");
        assert!(!library.is_newer(), "a newer favourites file makes no library this build refuses to write");
        // Twin: found among the converted, the same folder would be left out beside the favourite.
        favourites.version = VERSION;
        let converted = ["/T7/Scans".to_string()];
        assert_eq!(listed(&imported(&favourites, None, &converted, |_| true)), ["/T7/Scans/Roll 3"]);
    }

    #[test]
    fn only_a_folder_there_or_on_a_disk_away_is_listable() {
        let computer = Computer { home: "/Users/me".into(), volumes: "/Volumes".into() };
        let own = ["/Users/me/Library/Caches/ONI".to_string()];
        let there = ["/Users/me/Scans", "/Volumes/T7", "/Volumes/T7/Scans/Roll 1", "/Users/me", "/Users/me/Library/Caches/ONI/Presets"];
        let is_dir = |p: &str| there.contains(&p);
        let listable = |p: &str| listable(p, &own, &computer, is_dir);
        assert!(listable("/Users/me/Scans") && listable("/Volumes/T7/Scans/Roll 1"));
        assert!(listable("/Volumes/LUMIX/DCIM/107_PANA"), "on a disk away, which cannot say it is gone");
        assert!(!listable("/Volumes/T7/Scans/Gone"), "gone from a disk that answers");
        assert!(!listable("/Users/me/Gone"), "gone from the home");
        assert!(!listable("/Users/me/Library/Caches/ONI/Presets"), "ONI's own");
        assert!(!listable("/Users/me") && !listable("/Volumes/T7") && !listable("/"), "a whole disk or the home");
    }
}
