//! The editor: the open photo on its canvas, the panel laid from the parameters' registry, its history, and the tools
//! of the bar.

pub mod canvas;
pub mod stand_in;
pub mod absent;
pub mod navigate;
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

/// The editor's own state, apart from the photo's store the gallery shares.
pub struct Editor {
    pub tab: oni_params::Tab,
    /// Compare's split, a fraction of the canvas's width, none while Compare is off.
    pub split: Option<f32>,
    /// The history column shown, and the states its keys chose, two of them compared.
    pub history_shown: bool,
    /// The slider whose value is typed over, and its field.
    pub typing: Option<(&'static str, gpui::Entity<crate::ds::text_field::Field>)>,
    /// The channel More Colour Settings shows, 0 for red.
    pub channel_tab: usize,
    /// The tab a canvas tool opened from, with the open photo and its settings then, whose part the tool moves Cancel
    /// puts back.
    pub tool_entry: Option<(oni_params::Tab, usize, oni_settings::PipelineSettings)>,
    pub chosen: Vec<crate::editor::history::Choice>,
    pub folded: std::collections::HashSet<&'static str>,
    /// The slider a hand holds, and where it took its knob.
    pub drag: Option<&'static str>,
    pub grip: crate::editor::panel::sliding::Grip,
    /// Where the hand took Straighten's dial and the angle it held then.
    pub dial: Option<(gpui::Pixels, f32)>,
    /// The Details tab's loupe: its ratio and the picture last landed.
    pub details: crate::editor::panel::details_band::DetailsBand,
    /// The Per-Channel Levels block's channel, handle held and plot.
    pub levels: crate::editor::panel::levels::LevelsState,
    pub plots: crate::editor::panel::plots::EditorsState,
    pub copying: crate::editor::copy_sheet::Copying,
    pub stock_search: Option<crate::editor::panel::stock_search::StockSearch>,
    /// The automation reading the photo, its key shown busy.
    pub reading: Option<&'static str>,
    /// The part of the photo the canvas shows.
    pub viewport: oni_engine::viewport::Viewport,
    /// What the hand holds on the canvas, from its press to its release.
    pub hold: Option<crate::editor::navigate::Hold>,
    pub histogram: gpui::Entity<crate::editor::histogram::HistogramView>,
    /// Edit Together's thread and the frames it drew.
    pub sheet: crate::editor::tools::sheet::Sheet,
    pub film_base: crate::editor::film_base::FilmBase,
    pub crop: crate::editor::tools::crop::Crop,
    /// Where the pointer last was over the canvas, for the brush drawn under it.
    pub pointer: Option<gpui::Point<gpui::Pixels>>,
    pub finder: crate::editor::tools::dedust::auto::Finder,
    /// The panel folded away.
    pub panel_hidden: bool,
    /// The library column folded away by the canvas's toggle.
    pub library_hidden: bool,
    /// The film strip one photo a row, else two.
    pub strip_singles: bool,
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
            folded,
            split: None,
            history_shown: false,
            tool_entry: None,
            channel_tab: 0,
            typing: None,
            details: Default::default(),
            levels: panel::levels::LevelsState::new(cx),
            plots: panel::plots::EditorsState::new(cx),
            copying: Default::default(),
            chosen: Vec::new(),
            drag: None,
            grip: Default::default(),
            dial: None,
            stock_search: None,
            reading: None,
            viewport: Default::default(),
            hold: None,
            histogram,
            sheet,
            film_base: Default::default(),
            crop: Default::default(),
            pointer: None,
            finder,
            panel_hidden: false,
            library_hidden: false,
            strip_singles: false,
        }
    }
}
