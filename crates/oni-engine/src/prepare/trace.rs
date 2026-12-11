//! A histogram as the measure's screens draw it.


/// The columns drawn: the editor's 1024 bins summed eight at a time.
pub const BINS: usize = 128;

/// A histogram as a screen draws it: per bin the red, green and blue heights, 0 to 1, and for the
/// roll each channel's black and white on the same 0…1 axis.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawn {
    pub bins: Vec<[f32; 3]>,
    pub ends: Option<[[f32; 2]; 3]>,
}

