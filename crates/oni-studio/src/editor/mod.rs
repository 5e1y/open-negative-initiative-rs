//! The editor: the open photo on its canvas, the panel laid from the parameters' registry, its history, and the tools
//! of the bar.

pub mod canvas;
pub mod stand_in;
pub mod previews;
pub mod flight;
pub mod absent;
pub mod navigate;
pub mod resizing;
pub mod disc;
pub mod film_base;
pub mod reset;
pub mod reader;
pub mod balance_ahead;
pub mod decode_ahead;
pub mod balancing;
pub mod pasting;
pub mod copy_sheet;
pub mod clipboard;
pub mod history;
pub mod stripes;
pub mod histogram;
pub mod panel;
pub mod tools;

/// The editor's own state, apart from the photo's store the gallery shares: the canvas and what the hand holds on it,
/// the panel, the history column and the tools of the bar.
pub struct Editor {
    pub tab: oni_params::Tab,
    pub panel: panel::Panel,
    pub history: history::Column,
    /// Compare's split, a fraction of the canvas's width, none while Compare is off.
    pub split: Option<f32>,
    /// The tab a canvas tool opened from, with the open photo and its settings then, whose part the tool moves Cancel
    /// puts back.
    pub tool_entry: Option<(oni_params::Tab, usize, oni_settings::PipelineSettings)>,
    pub copying: crate::editor::copy_sheet::Copying,
    /// The automation reading the photo, its key shown busy.
    pub reading: Option<&'static str>,
    /// The part of the photo the canvas shows.
    pub viewport: oni_engine::viewport::Viewport,
    /// What the hand holds on the canvas, from its press to its release.
    pub hold: Option<crate::editor::navigate::Hold>,
    /// The hand's gesture or resize under way, each asking its sharp render once it rests.
    pub gesture: crate::editor::resizing::Gesture,
    /// Where the pointer last was over the canvas, for the brush and the loupe drawn under it.
    pub pointer: Option<gpui::Point<gpui::Pixels>>,
    pub histogram: gpui::Entity<crate::editor::histogram::HistogramView>,
    /// Edit Together's thread and the frames it drew.
    pub sheet: crate::editor::tools::sheet::Sheet,
    pub film_base: crate::editor::film_base::FilmBase,
    pub crop: crate::editor::tools::crop::Crop,
    pub finder: crate::editor::tools::dedust::auto::Finder,
    pub dust: crate::editor::tools::dedust::Dust,
    /// The library column folded away by the canvas's toggle.
    pub library_hidden: bool,
    /// The columns folded away, slid back over the card from its sides.
    pub floating: crate::app::floating::Floating,
    /// The blocks whose reset would move a frame shown beside the open one.
    pub beside: std::cell::RefCell<panel::Beside>,
    /// The photos opened, counted: an opening's readings stop once another photo opened.
    pub openings: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl Editor {
    /// The editor at rest on the Colour tab, nothing held, `folded` the blocks the hand left folded.
    pub fn new(
        folded: std::collections::HashSet<&'static str>,
        histogram: gpui::Entity<histogram::HistogramView>,
        sheet: tools::sheet::Sheet,
        finder: tools::dedust::auto::Finder,
        cx: &mut gpui::Context<crate::studio::Studio>,
    ) -> Editor {
        Editor {
            tab: oni_params::Tab::Colour,
            panel: panel::Panel::new(folded, cx),
            history: Default::default(),
            split: None,
            tool_entry: None,
            copying: Default::default(),
            reading: None,
            viewport: Default::default(),
            hold: None,
            gesture: Default::default(),
            pointer: None,
            histogram,
            sheet,
            film_base: Default::default(),
            crop: Default::default(),
            finder,
            dust: Default::default(),
            library_hidden: false,
            floating: Default::default(),
            beside: Default::default(),
            openings: Default::default(),
        }
    }
}
