//! What a hand, a key or a phone asks of the open frame. Steps are relative, so two hands on two
//! devices add up.

use crate::knob::Knob;
use oni_settings::{ConversionMode, PipelineSettings};
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// One knob at a value, clamped to its range.
    Set { knob: Knob, value: f32 },
    /// One knob moved by `by` from wherever it is.
    Step { knob: Knob, by: f32 },
    /// A structured edit a knob cannot carry, a curve or a crop, as the whole settings it leaves.
    Write(Box<PipelineSettings>),
    Mode(ConversionMode),
    /// One edit laid on each frame through its own settings: a reset lands on each one's own rest.
    Each(Each),
    /// The bar's reset: back to the imported state, framing, flat-field and dye family kept.
    Reset,
    /// Walks the open frame's group by `by`; the host opens the frame, the store has no list of them.
    Walk { by: i8 },
    Undo,
    Redo,
}

/// An edit of the stored settings, read off the frame it lands on and its path, so what is kept for that photo reaches
/// it, and the key a hand renews it under; two are equal when they are one.
#[derive(Clone)]
pub struct Each(Arc<dyn Fn(&str, &PipelineSettings) -> PipelineSettings + Send + Sync>, Option<&'static str>);

impl Each {
    pub fn new(edit: impl Fn(&str, &PipelineSettings) -> PipelineSettings + Send + Sync + 'static) -> Each {
        Each(Arc::new(edit), None)
    }

    /// An edit a hand renews as it goes on under `key`, each laid from where the step began: within one step the last
    /// stands for those before it, so a drag lands once on each frame's own value.
    pub fn renewed(key: &'static str, edit: impl Fn(&str, &PipelineSettings) -> PipelineSettings + Send + Sync + 'static) -> Each {
        Each(Arc::new(edit), Some(key))
    }

    /// Whether `next` stands for this edit within a step: both renewed under one key.
    pub fn renewed_by(&self, next: &Each) -> bool {
        self.1.is_some() && self.1 == next.1
    }

    pub fn on(&self, path: &str, settings: &PipelineSettings) -> PipelineSettings {
        (self.0)(path, settings)
    }
}

impl PartialEq for Each {
    fn eq(&self, other: &Each) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Each {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Each")
    }
}
