//! The render's stages in the order a photo crosses them: where a parameter acts, and where its automation looks.

/// A stage of the render, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// The file read: LibRaw's pinned demosaic or a file's pixels, in the working space.
    Decode,
    /// Dust patches laid on the decoded scan.
    Heal,
    /// The capture evened: its exposure and the flat-field on a scan, the lens's vignetting on a digital photo.
    Capture,
    /// A digital photo shot on its virtual film: shooting exposure, halation, bloom, development, grain.
    Film,
    /// The frame: crop, turns, angle and the lens's map.
    Frame,
    /// Each channel's window: Prepare's black and white, the gains, the density ceiling.
    Window,
    /// Lighting and colour moving the negative's odds.
    Negative,
    /// Secret Sauce's dome on the window's shares.
    Shoulder,
    /// The paper's curves, or the pure inversion.
    Paper,
    /// The print finished: its saturated colours eased.
    Finish,
    /// Curves, vignette, denoise, sharpening, texture and Chrome.
    Effects,
    /// The output clip and the lifts past it.
    Ends,
    /// The screen's encode, dithered to 8 bits.
    Display,
}

impl Stage {
    pub const ALL: [Stage; 13] = [
        Stage::Decode,
        Stage::Heal,
        Stage::Capture,
        Stage::Film,
        Stage::Frame,
        Stage::Window,
        Stage::Negative,
        Stage::Shoulder,
        Stage::Paper,
        Stage::Finish,
        Stage::Effects,
        Stage::Ends,
        Stage::Display,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Stage::Decode => "Decode",
            Stage::Heal => "Heal",
            Stage::Capture => "Capture",
            Stage::Film => oni_i18n::marked("Film"),
            Stage::Frame => oni_i18n::marked("Frame"),
            Stage::Window => oni_i18n::marked("Window"),
            Stage::Negative => oni_i18n::marked("Negative"),
            Stage::Shoulder => "Shoulder",
            Stage::Paper => "Paper",
            Stage::Finish => "Finish",
            Stage::Effects => oni_i18n::marked("Effects"),
            Stage::Ends => "Ends",
            Stage::Display => oni_i18n::marked("Display"),
        }
    }
}
