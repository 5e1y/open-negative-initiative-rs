//! The gallery's one filter: a menu in three parts, the medals, then the bodies and the lenses the folder's
//! photos were shot with, one pick a part under All Photos; the tiles, the arrows, ⌘A and the walk follow what it keeps.

use crate::app::popup::{Act, Popup};
use crate::studio::Studio;
use gpui::{Context, Pixels, Point, SharedString};
use oni_engine::library::{Filter, gear_names};
use oni_i18n::tr;
use oni_library::index::gear_key;
use oni_settings::Medal;

/// What a line of the filter's menu keeps.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    All,
    Medal(Medal),
    Body(String),
    Lens(String),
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

/// What the filter keeps: All Photos, else its medal, body and lens one after the other.
pub(crate) fn face(filter: &Filter) -> String {
    let parts: Vec<String> = [filter.medal.map(|m| medal_word(m).to_string()), filter.body.clone(), filter.lens.clone()].into_iter().flatten().collect();
    if parts.is_empty() { tr("All Photos").into() } else { parts.join(" · ") }
}

/// The filter after `pick`: All Photos clears it; a line keeps its part, or lets it go when it kept it.
pub fn picked(filter: &Filter, pick: Pick) -> Filter {
    let same = |held: &Option<String>, name: &str| held.as_deref().is_some_and(|h| gear_key(h) == gear_key(name));
    let mut next = filter.clone();
    match pick {
        Pick::All => return Filter::default(),
        Pick::Medal(m) => next.medal = (filter.medal != Some(m)).then_some(m),
        Pick::Body(name) => next.body = (!same(&filter.body, &name)).then_some(name),
        Pick::Lens(name) => next.lens = (!same(&filter.lens, &name)).then_some(name),
    }
    next
}

impl Studio {
    /// The photos the gallery shows, by index, in the folder's order.
    pub fn shown(&self) -> Vec<usize> {
        let gear = Filter { medal: None, ..self.gallery.filter.clone() };
        let medal = |p: &String| self.gallery.filter.medal.is_none_or(|m| self.gallery.medals.get(p).copied().unwrap_or_default() == m);
        let kit = |p: &String| !gear.cuts() || self.gallery.gear.get(p).is_some_and(|e| gear.admits(e));
        let keeps = |p: &String| medal(p) && kit(p) && self.gallery.trashed.contains(p) == self.gallery.trash_open;
        self.paths.iter().enumerate().filter(|(_, p)| keeps(p)).map(|(i, _)| i).collect()
    }

    /// The photo `by` places from `from` among those shown, held at either end; none while none is shown.
    pub fn shown_from(&self, from: usize, by: isize) -> Option<usize> {
        let shown = self.shown();
        let at = shown.iter().position(|&i| i >= from).unwrap_or(shown.len().saturating_sub(1));
        shown.get((at as isize + by).clamp(0, shown.len() as isize - 1) as usize).copied()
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

    /// The selection kept to the photos the filter shows.
    fn filter_laid(&mut self, cx: &mut Context<Self>) {
        let shown = self.shown();
        self.selected.retain(|i| shown.contains(i));
        if !shown.contains(&self.index) {
            self.index = shown.first().copied().unwrap_or(self.index);
        }
        if self.selected.is_empty() && !shown.is_empty() {
            self.selected.insert(self.index);
        }
        cx.notify();
    }

    /// The filter's menu where its pill was pressed; a body or lens picked stays listed while no photo names it any
    /// more, so the filter stays seen and undone in one pick.
    pub fn filter_menu(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let f = &self.gallery.filter;
        let mut lines: Vec<(SharedString, Act)> = vec![(tr("All Photos").into(), Act::Filter(Pick::All))];
        let (mut ticked, mut rules) = (if f.cuts() { Vec::new() } else { vec![0] }, vec![1]);
        for m in [Medal::Gold, Medal::Silver, Medal::Bronze] {
            if f.medal == Some(m) {
                ticked.push(lines.len());
            }
            lines.push((medal_word(m).into(), Act::Filter(Pick::Medal(m))));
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
            rules.push(lines.len());
            lines.push((if lens { tr("Lens") } else { tr("Camera") }.into(), Act::Heading));
            for name in names {
                if held.is_some_and(|h| gear_key(h) == gear_key(&name)) {
                    ticked.push(lines.len());
                }
                let pick = if lens { Pick::Lens(name.clone()) } else { Pick::Body(name.clone()) };
                lines.push((name.into(), Act::Filter(pick)));
            }
        }
        self.popup = Some(Popup { at, lines, rules, ticked });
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
}
