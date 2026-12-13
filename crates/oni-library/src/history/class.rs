//! What an edit of the frames open changed, at the grain of a setting: the next edit of the same one
//! within the window continues its gesture.

use oni_settings::PipelineSettings;

/// `Several` never coalesces, and a mode flip has no class, so it always falls there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Class {
    Geometry,
    Chroma,
    Gains,
    Levels,
    Print,
    Saturation,
    Sharpen,
    Correction,
    Several,
}

impl Class {
    pub fn between(from: &PipelineSettings, to: &PipelineSettings) -> Class {
        let notes = [
            (Class::Geometry, from.geometry != to.geometry),
            (Class::Chroma, from.chroma != to.chroma),
            (Class::Gains, from.gains != to.gains),
            (Class::Levels, from.levels != to.levels),
            (Class::Print, from.print != to.print),
            (Class::Saturation, from.saturation != to.saturation),
            (Class::Sharpen, from.sharpen != to.sharpen),
            (Class::Correction, from.corrections != to.corrections),
        ];
        let mut found = None;
        for (class, changed) in notes {
            if changed {
                found = Some(if found.is_none() { class } else { Class::Several });
            }
        }
        found.unwrap_or(Class::Several)
    }

    /// The class every frame's edit shares, each from its settings before to after; `Several` where they differ or
    /// none moved.
    pub fn of<'a>(edits: impl Iterator<Item = (&'a PipelineSettings, &'a PipelineSettings)>) -> Class {
        let mut classes = edits.filter(|(was, is)| was != is).map(|(was, is)| Class::between(was, is));
        let first = classes.next().unwrap_or(Class::Several);
        if classes.all(|c| c == first) { first } else { Class::Several }
    }
}
