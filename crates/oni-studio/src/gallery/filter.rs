//! The gallery's one filter: a menu in three parts, the medals, then the bodies and the lenses the folder's
//! photos were shot with, one pick a part under All Photos, the projects' its medals alone; the tiles, the arrows, ⌘A
//! and the walk follow what it keeps.

use crate::app::popup::{Act, Entry, Popup, Spot};
use crate::studio::Studio;
use gpui::Context;
use oni_engine::library::{Filter, gear_names};
use oni_i18n::tr;
use oni_library::index::gear_key;
use oni_settings::Medal;
use std::collections::BTreeSet;

/// What a line of the filter's menu keeps.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    All,
    Medal(Medal),
    Body(String),
    Lens(String),
    /// The projects' rating line: this medal kept, or every photo, the body and the lens left as they are.
    Rated(Option<Medal>),
}

/// The next medal ⌃L lays: none, bronze, silver, gold, then none again, one medal and never a tier above.
pub fn next(filter: Option<Medal>) -> Option<Medal> {
    match filter {
        None => Some(Medal::Bronze),
        Some(Medal::Bronze) => Some(Medal::Silver),
        Some(Medal::Silver) => Some(Medal::Gold),
        _ => None,
    }
}

fn medal_word(medal: Medal) -> &'static str {
    match medal {
        Medal::None => tr("All Photos"),
        Medal::Gold => tr("Gold"),
        Medal::Silver => tr("Silver"),
        Medal::Bronze => tr("Bronze"),
    }
}

/// The projects' filter's face beside the layouts' pill, whose words leave it little room: All, or the medal kept.
pub(crate) fn rating_face(filter: &Filter) -> &'static str {
    filter.medal.map_or_else(|| tr("All"), medal_word)
}

/// What the filter keeps: All Photos, else its medal, body and lens one after the other.
pub(crate) fn face(filter: &Filter) -> String {
    let parts: Vec<String> = [filter.medal.map(|m| medal_word(m).to_string()), filter.body.clone(), filter.lens.clone()].into_iter().flatten().collect();
    if parts.is_empty() { tr("All Photos").into() } else { parts.join(" · ") }
}

/// The filter after `pick`: All Photos clears it; a line keeps its part, or lets it go when it kept it.
/// The photo `by` places from `from` among `shown`, held at either end; none while none is shown.
pub fn stepped(shown: &[usize], from: usize, by: isize) -> Option<usize> {
    let last = shown.len().checked_sub(1)?;
    let at = shown.iter().position(|&i| i >= from).unwrap_or(last);
    shown.get((at as isize + by).clamp(0, last as isize) as usize).copied()
}

pub fn picked(filter: &Filter, pick: Pick) -> Filter {
    let same = |held: &Option<String>, name: &str| held.as_deref().is_some_and(|h| gear_key(h) == gear_key(name));
    let mut next = filter.clone();
    match pick {
        Pick::All => return Filter::default(),
        Pick::Medal(m) => next.medal = (filter.medal != Some(m)).then_some(m),
        Pick::Body(name) => next.body = (!same(&filter.body, &name)).then_some(name),
        Pick::Lens(name) => next.lens = (!same(&filter.lens, &name)).then_some(name),
        Pick::Rated(medal) => next.medal = medal,
    }
    next
}

impl Studio {
    /// The photos the gallery shows, by index, in the folder's order: ascending, so a search halves it, as a whole roll
    /// picked would make a scan of it quadratic.
    pub fn shown(&self) -> Vec<usize> {
        let gear = Filter { medal: None, ..self.gallery.filter.clone() };
        let medal = |p: &String| self.gallery.filter.medal.is_none_or(|m| self.gallery.medals.get(p).copied().unwrap_or_default() == m);
        let kit = |p: &String| !gear.cuts() || self.gallery.gear.get(p).is_some_and(|e| gear.admits(e));
        let keeps = |p: &String| medal(p) && kit(p) && self.gallery.trashed.contains(p) == self.gallery.trash_open;
        self.paths.iter().enumerate().filter(|(_, p)| keeps(p)).map(|(i, _)| i).collect()
    }

    /// The photo `by` places from `from` among those shown, held at either end; none while none is shown.
    pub fn shown_from(&self, from: usize, by: isize) -> Option<usize> {
        stepped(&self.shown(), from, by)
    }

    /// ⌃L: the next medal, the body and the lens kept.
    pub fn cycle_filter(&mut self, cx: &mut Context<Self>) {
        self.gallery.filter.medal = next(self.gallery.filter.medal);
        self.filter_laid(cx);
    }

    /// A line of the filter's menu picked.
    pub fn filter_pick(&mut self, pick: Pick, cx: &mut Context<Self>) {
        self.gallery.filter = picked(&self.gallery.filter, pick);
        self.filter_laid(cx);
    }

    /// The selection kept to the photos the filter shows, none picked in their place, so Export reaches all it shows; the
    /// open photo and Prepare's roll stay, as only an opening moves them, and `back` lands on a photo it shows.
    fn filter_laid(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown();
        let mut kept: BTreeSet<usize> = self.selected.iter().copied().filter(|i| shown.binary_search(i).is_ok()).collect();
        let at = match shown.binary_search(&self.index) {
            Err(_) if !self.editing => shown.first().copied().unwrap_or(self.index),
            _ => self.index,
        };
        if self.editing {
            kept.insert(self.index);
        }
        self.select(kept, self.anchor(), at, crate::gallery::Moves::NONE);
        cx.notify();
    }

    /// The projects' filter's menu under its pill: All Photos, then the three medals, the one kept checked; the bodies
    /// and lenses are the archive's folder's, so none is offered beside the projects.
    pub fn rating_menu(&mut self, spot: Spot, cx: &mut Context<Self>) {
        let kept = self.gallery.filter.medal;
        let all = Entry::new(tr("All Photos"), Act::Filter(Pick::Rated(None))).checked(kept.is_none());
        let medals = [Medal::Gold, Medal::Silver, Medal::Bronze].into_iter().enumerate();
        let medals = medals.map(|(i, m)| Entry::new(medal_word(m), Act::Filter(Pick::Rated(Some(m)))).checked(kept == Some(m)).medal(i + 1));
        self.popup = Some(Popup::new(spot, std::iter::once(all).chain(medals).collect(), cx));
        cx.notify();
    }

    /// The filter's menu under its pill, in three parts: the medals, the bodies, the lenses, each part's name out of
    /// reach over it; a body or lens picked stays listed while no photo names it any more, so it stays seen and undone.
    pub fn filter_menu(&mut self, spot: Spot, cx: &mut Context<Self>) {
        let f = &self.gallery.filter;
        let mut entries = vec![Entry::new(tr("All Photos"), Act::Filter(Pick::All)).checked(!f.cuts())];
        for (i, m) in [Medal::Gold, Medal::Silver, Medal::Bronze].into_iter().enumerate() {
            entries.push(Entry::new(medal_word(m), Act::Filter(Pick::Medal(m))).checked(f.medal == Some(m)).medal(i + 1).ruled(i == 0));
        }
        let rows: Vec<oni_library::Entry> = self.paths.iter().filter_map(|p| self.gallery.gear.get(p)).cloned().collect();
        for lens in [false, true] {
            let held = if lens { f.lens.as_deref() } else { f.body.as_deref() };
            let mut names = gear_names(&rows, lens);
            if let Some(h) = held
                && !names.iter().any(|n| gear_key(n) == gear_key(h))
            {
                names.push(h.to_owned());
            }
            if names.is_empty() {
                continue;
            }
            entries.push(Entry::new(if lens { tr("Lens") } else { tr("Camera") }, Act::Heading).ruled(true));
            for name in names {
                let checked = held.is_some_and(|h| gear_key(h) == gear_key(&name));
                let pick = if lens { Pick::Lens(name.clone()) } else { Pick::Body(name.clone()) };
                entries.push(Entry::new(name, Act::Filter(pick)).checked(checked));
            }
        }
        self.popup = Some(Popup::new(spot, entries, cx));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{Pick, next, picked};
    use oni_engine::library::Filter;
    use oni_settings::Medal;

    #[test]
    fn the_filter_walks_one_medal_at_a_time_and_back_to_every_photo() {
        let mut f = None;
        let mut seen = Vec::new();
        for _ in 0..4 {
            f = next(f);
            seen.push(f);
        }
        assert_eq!(seen, [Some(Medal::Bronze), Some(Medal::Silver), Some(Medal::Gold), None]);
        // Twin: no filter ever keeps the photos with no medal alone.
        assert!(!seen.contains(&Some(Medal::None)));
    }

    #[test]
    fn a_line_keeps_its_part_and_lets_it_go_when_picked_again() {
        let leica = picked(&Filter { medal: Some(Medal::Gold), ..Filter::default() }, Pick::Body("Leica M6".into()));
        assert_eq!((leica.medal, leica.body.as_deref()), (Some(Medal::Gold), Some("Leica M6")), "a part picked keeps the others");
        let again = picked(&leica, Pick::Body("leica m6".into()));
        assert_eq!(again.body, None, "the body it keeps, picked again in another spelling, lets it go");
        // Twin: another body takes its place rather than letting it go.
        assert_eq!(picked(&leica, Pick::Body("Nikon FM2".into())).body.as_deref(), Some("Nikon FM2"));
        assert_eq!(picked(&leica, Pick::All), Filter::default());
    }

    #[test]
    fn the_projects_rating_line_lays_its_medal_and_keeps_the_gear() {
        let leica = Filter { medal: Some(Medal::Gold), body: Some("Leica M6".into()), ..Filter::default() };
        let silver = picked(&leica, Pick::Rated(Some(Medal::Silver)));
        assert_eq!((silver.medal, silver.body.as_deref()), (Some(Medal::Silver), Some("Leica M6")));
        let again = picked(&silver, Pick::Rated(Some(Medal::Silver)));
        assert_eq!(again.medal, Some(Medal::Silver), "the medal kept picked again stays, as a select's line does");
        let all = picked(&leica, Pick::Rated(None));
        assert_eq!((all.medal, all.body.as_deref()), (None, Some("Leica M6")), "All Photos lets the medal go alone");
        // Twin: the archive's All Photos lets every part go.
        assert_eq!(picked(&leica, Pick::All).body, None);
        assert_eq!(super::rating_face(&silver), "Silver");
        assert_eq!(super::rating_face(&all), "All");
    }
}
