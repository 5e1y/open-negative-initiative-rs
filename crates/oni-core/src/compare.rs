//! Compare's before: the bar's reset frame with its dust bare, so the after shows the dust each patch healed.

use crate::parameters::reset_blank;
use oni_settings::PipelineSettings;

pub fn reference(live: &PipelineSettings) -> PipelineSettings {
    PipelineSettings { corrections: Vec::new(), ..reset_blank(live) }
}
