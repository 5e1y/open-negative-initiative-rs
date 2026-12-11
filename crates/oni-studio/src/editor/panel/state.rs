//! The panel's own state, apart from the photo's settings it shows.

use super::{details_band, levels, plots, sliding, stock_search};
use crate::ds::{motion, theme};
use oni_params::Tab;
use std::time::{Duration, Instant};

/// The panel's own state: its blocks folded, the slider a hand holds or types over, and what each block shows.
pub struct Panel {
    pub folded: std::collections::HashSet<&'static str>,
    /// The slider whose value is typed over, and its field.
    pub typing: Option<(&'static str, gpui::Entity<crate::ds::text_field::Field>)>,
    /// The slider a hand holds, and where it took its knob.
    pub drag: Option<&'static str>,
    pub grip: sliding::Grip,
    /// The channel More Colour Settings shows, 0 for red.
    pub channel_tab: usize,
    /// The Details tab's loupe: its ratio and the picture last landed.
    pub details: details_band::DetailsBand,
    /// The Per-Channel Levels block's channel, handle held and plot.
    pub levels: levels::LevelsState,
    pub plots: plots::EditorsState,
    pub stock_search: Option<stock_search::StockSearch>,
    /// The panel folded away.
    pub hidden: bool,
    /// How far the pane taken last stands from its place, sliding in from the side the tabs were crossed.
    pub pane: motion::Tween,
    /// The tab the panel showed last, none while no photo is open.
    pub seen: Option<Tab>,
}

impl Panel {
    /// The panel at rest, `folded` the blocks the hand left folded.
    pub fn new(folded: std::collections::HashSet<&'static str>, cx: &mut gpui::Context<crate::studio::Studio>) -> Panel {
        Panel {
            folded,
            typing: None,
            drag: None,
            grip: Default::default(),
            channel_tab: 0,
            details: Default::default(),
            levels: levels::LevelsState::new(cx),
            plots: plots::EditorsState::new(cx),
            stock_search: None,
            hidden: false,
            pane: motion::Tween::at_rest(0.0),
            seen: None,
        }
    }

    /// The panel showing `tab`, none while no photo is open: a pane taken comes in from the side the tabs were crossed,
    /// the one left gone at once; a canvas tool's pane, and the first a photo opens on, show in place.
    pub fn follow(&mut self, tab: Option<Tab>, now: Instant) {
        if let (Some(from), Some(to)) = (self.seen, tab)
            && let Some(pane) = entering(from, to, motion::PANE.get(), now)
        {
            self.pane = pane;
        }
        self.seen = tab;
    }
}

/// The slide of the pane `to` taken from `from` over `pace`, none where it shows in place.
fn entering(from: Tab, to: Tab, pace: Duration, now: Instant) -> Option<motion::Tween> {
    let (was, page) = (page(from)?, page(to)?);
    (was != page).then(|| {
        let mut pane = motion::Tween::at_rest(if page > was { theme::PANEL_WIDTH } else { -theme::PANEL_WIDTH });
        pane.aim(0.0, pace, motion::LIVELY, now);
        pane
    })
}

/// A pane's place in the tab bar, none for a canvas tool's.
fn page(tab: Tab) -> Option<usize> {
    [Tab::Roll, Tab::Colour, Tab::Details].iter().position(|t| *t == tab)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slide(from: Tab, to: Tab, after: u64) -> f32 {
        let t0 = Instant::now();
        entering(from, to, motion::PANE.full(), t0).map_or(0.0, |p| p.at(t0 + Duration::from_millis(after)))
    }

    #[test]
    fn a_pane_comes_in_from_the_side_the_tabs_were_crossed() {
        assert_eq!(slide(Tab::Roll, Tab::Details, 0), theme::PANEL_WIDTH, "crossed rightward, it enters from the right");
        assert_eq!(slide(Tab::Details, Tab::Colour, 0), -theme::PANEL_WIDTH, "crossed leftward, from the left");
        let landed = slide(Tab::Roll, Tab::Colour, 3000);
        assert!(landed.abs() < 0.5, "settled in its place: {landed}");
        // A lively spring overshoots its place once before it settles.
        let over = (1..60).map(|ms| slide(Tab::Roll, Tab::Colour, ms * 5)).fold(f32::INFINITY, f32::min);
        assert!(over < -1.0, "{over}");
        // Twins: a tool's pane shows in place, and so does the pane taken again.
        assert_eq!(slide(Tab::Colour, Tab::Crop, 0), 0.0);
        assert_eq!(slide(Tab::Colour, Tab::Colour, 0), 0.0);
    }
}
