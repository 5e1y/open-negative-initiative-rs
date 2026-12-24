//! The surface's steps: their order, titles and details, and which ones a roll walks.

use super::*;

/// `RollStep`, in the order the panel walks them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Film,
    Window,
}

impl Step {
    pub const ALL: [Step; 2] = [Step::Film, Step::Window];

    pub fn title(self) -> &'static str {
        match self {
            Step::Film => tr("Select the Film Type"),
            Step::Window => tr("Place the Measuring Window"),
        }
    }

    pub fn detail(self, film: ConversionMode) -> &'static str {
        match self {
            Step::Window if film == ConversionMode::Positive => tr("Draw the window on the picture's edges, clear of the holder and the film's border, and use the slider to check it on every scan. Every slide keeps it as its measuring window."),
            Step::Film if film == ConversionMode::Digital => {
                tr("A digital photo has no film to measure: PREPARE ROLL sets every photo of the roll as digital, its colour then set by Temperature and Tint.")
            }
            Step::Film => tr("Choose the film type, the film stock and what the roll was digitised with. The wrong film type converts every frame of the roll wrong; the stock names the film, in every frame's EXIF and on its box."),
            Step::Window => tr("Draw the window on the picture's edges, clear of the holder and the film's border, and use the slider to check it on every scan. An edge caught inside skews the whole roll."),
        }
    }

    /// The name a draft stores, so a step added later moves no stored one.
    pub fn name(self) -> &'static str {
        match self {
            Step::Film => "film",
            Step::Window => "window",
        }
    }

    /// The step a draft names; one stored at the flat-field, now the film step's, resumes there, one stored at the
    /// flags or the base, which no roll walks any more, on the window that followed them.
    pub fn named(name: &str) -> Option<Step> {
        match name {
            "flatField" => Some(Step::Film),
            "flags" | "base" => Some(Step::Window),
            _ => Step::ALL.into_iter().find(|s| s.name() == name),
        }
    }

}
