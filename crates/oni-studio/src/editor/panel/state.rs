//! The panel's own state, apart from the photo's settings it shows.

use super::{details_band, levels, plots, sliding, stock_search};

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
        }
    }
}
