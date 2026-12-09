//! The gallery's filter by medal, as the app's: every photo, or those wearing one medal; the tiles, the arrows, ⌘A
//! and the editor's walk follow the photos it keeps.

use crate::studio::Studio;
use crate::theme::{self, c};
use gpui::{Context, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement, Styled, div, px};
use oni_i18n::tr;
use oni_settings::Medal;

/// The next filter ⌃L lays: none, bronze, silver, gold, then none again, one medal and never a tier above.
pub fn next(filter: Option<Medal>) -> Option<Medal> {
    match filter {
        None => Some(Medal::Bronze),
        Some(Medal::Bronze) => Some(Medal::Silver),
        Some(Medal::Silver) => Some(Medal::Gold),
        _ => None,
    }
}

/// What the filter keeps, as the app's face says it.
fn face(filter: Option<Medal>) -> &'static str {
    match filter {
        None | Some(Medal::None) => tr("All Photos"),
        Some(Medal::Gold) => tr("Gold"),
        Some(Medal::Silver) => tr("Silver"),
        Some(Medal::Bronze) => tr("Bronze"),
    }
}

impl Studio {
    /// The photos the gallery shows, by index, in the folder's order.
    pub fn shown(&self) -> Vec<usize> {
        let medal = |p: &String| self.filter.is_none_or(|m| self.medals.get(p).copied().unwrap_or_default() == m);
        let keeps = |p: &String| medal(p) && self.trashed.contains(p) == self.trash_open;
        self.paths.iter().enumerate().filter(|(_, p)| keeps(p)).map(|(i, _)| i).collect()
    }

    /// The photo `by` places from `from` among those shown, held at either end; none while none is shown.
    pub fn shown_from(&self, from: usize, by: isize) -> Option<usize> {
        let shown = self.shown();
        let at = shown.iter().position(|&i| i >= from).unwrap_or(shown.len().saturating_sub(1));
        shown.get((at as isize + by).clamp(0, shown.len() as isize - 1) as usize).copied()
    }

    /// ⌃L and the bar's key: the next filter, the selection kept to the photos it shows.
    pub fn cycle_filter(&mut self, cx: &mut Context<Self>) {
        self.filter = next(self.filter);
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

    /// The bar's filter key, its face what the filter keeps.
    pub fn filter_key(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id("filter")
            .px(px(theme::SPACE_SM))
            .py(px(theme::SPACE_XS))
            .rounded(theme::radius_badge())
            .bg(c(theme::KEYCAP))
            .text_color(c(if self.filter.is_some() { theme::TEXT } else { theme::TEXT_SECONDARY }))
            .cursor_pointer()
            .child(face(self.filter))
            .on_click(cx.listener(|this, _e, _w, cx| this.cycle_filter(cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::next;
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
}
