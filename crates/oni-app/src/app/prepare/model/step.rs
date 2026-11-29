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

    pub fn index(self) -> usize {
        Step::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    pub fn title(self) -> &'static str {
        match self {
            Step::Film => tr("Select the Film Type"),
            Step::Window => tr("Place the Measuring Window"),
        }
    }

    pub fn detail(self, film: ConversionMode) -> &'static str {
        match self {
            Step::Window if film == ConversionMode::Positive => tr("Draw the window inside the picture, clear of the holder and the film's edges, and use the slider to check it on every scan. Every slide keeps it as its measuring window."),
            Step::Film if film == ConversionMode::Digital => {
                tr("A digital photo has no film to measure: PREPARE ROLL sets every photo of the roll as digital, its colour then set by Temperature and Tint.")
            }
            Step::Film => tr("Choose the film type, the film stock and what the roll was digitised with. The wrong film type converts every frame of the roll wrong; the stock names the film, in every frame's EXIF and on its box."),
            Step::Window => tr("Draw the window inside the picture, clear of the holder and the film's edges, and use the slider to check it on every scan. An edge caught inside skews the whole roll."),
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

    /// A digital photo has no film to measure: its roll walks the film step alone.
    pub fn skipped(self, film: ConversionMode) -> bool {
        self == Step::Window && film == ConversionMode::Digital
    }
}

/// One step either way past the skipped ones, held at either end.
pub fn neighbour(step: Step, way: i32, film: ConversionMode) -> Step {
    let at = |i: i32| usize::try_from(i).ok().and_then(|i| Step::ALL.get(i).copied());
    let mut next = at(step.index() as i32 + way).unwrap_or(step);
    while next.skipped(film)
        && let Some(further) = at(next.index() as i32 + way)
    {
        next = further;
    }
    if next.skipped(film) { step } else { next }
}

/// A step behind the current one the roll walks.
pub fn done(step: Step, current: Step, film: ConversionMode) -> bool {
    step.index() < current.index() && !step.skipped(film)
}

/// The last step the roll walks, where its keycap prepares the roll.
pub fn walk_ends(step: Step, film: ConversionMode) -> bool {
    neighbour(step, 1, film) == step
}

/// The step's keycap, in one place on every step: PREPARE ROLL ends the walk, NEXT goes on.
pub fn key(step: Step, film: ConversionMode) -> &'static str {
    if walk_ends(step, film) { tr("PREPARE ROLL") } else { tr("NEXT") }
}
